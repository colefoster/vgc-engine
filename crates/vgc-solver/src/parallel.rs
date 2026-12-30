//! Several cores on ONE position, with the single-thread answer.
//!
//! The split is at the node whose children are one ply deep. When double
//! oracle opens an iteration there, the cells it is about to read are known
//! before its LP is solved (support x support, every row against the column
//! support, every column against the row support), so they form one batch:
//!
//! 1. enumerate every cell's chance frontier (one task per cell);
//! 2. walk the outcomes in the order one thread would and give a task to each
//!    child the transposition table cannot answer, once per canonical hash;
//! 3. solve those children (one task each);
//! 4. walk the outcomes again in the same order, filing results in the table
//!    and summing payoffs.
//!
//! A one-ply solve reads and writes no table entry but its own, so tasks are
//! independent and need no shared table. Steps 2 and 4 keep the table's
//! contents what one thread would have made them. That matters because the
//! table key buckets HP: which battle first reaches a key decides the value
//! stored under it, so a table filled in arrival order would give answers
//! that depend on timing. Deeper nodes stay on the calling thread and reach
//! this split below them. See `docs/solver/parallel-deep.md`.
//!
//! Solver modes and budgets are thread-local ([`crate::budget`],
//! [`crate::classes`], the engine's collapse toggles). Workers get them per
//! batch ([`Settings`]), and their counters are added back to the caller.

use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use vgc_engine_core::{Battle, Choice};

use crate::budget::{self, StopReason};
use crate::classes::{self, ClassStats, PopBombTen};
use crate::recursive::{cell_frontier, cell_value, solve, Provenance, SolvedNode, SolverConfig, SolverState, SolverStats};
use crate::OutcomeFrontier;

/// Makes one worker's leaf. Every leaf it makes must score a state alike, and
/// like the caller's own.
pub type ScalarLeafFactory<'f> = dyn Fn() -> Box<dyn FnMut(&Battle) -> f64 + 'f> + Sync + 'f;

/// The thread-local modes that change what a cell enumerates.
#[derive(Clone, Copy)]
pub(crate) struct Settings {
    ko_split_disabled: bool,
    crit_refine_disabled: bool,
    joint_collapse_disabled: bool,
    classes_disabled: bool,
    pop_bomb_ten: PopBombTen,
}

impl Settings {
    pub(crate) fn capture() -> Self {
        Settings {
            ko_split_disabled: vgc_engine_core::ko_split_disabled_state(),
            crit_refine_disabled: vgc_engine_core::crit_refine_disabled_state(),
            joint_collapse_disabled: crate::joint_collapse_disabled_state(),
            classes_disabled: classes::outcome_classes_disabled(),
            pop_bomb_ten: classes::pop_bomb_ten(),
        }
    }

    pub(crate) fn install(self) {
        vgc_engine_core::set_ko_split_disabled(self.ko_split_disabled);
        vgc_engine_core::set_crit_refine_disabled(self.crit_refine_disabled);
        crate::set_joint_collapse_disabled(self.joint_collapse_disabled);
        classes::set_outcome_classes_disabled(self.classes_disabled);
        classes::set_pop_bomb_ten(self.pop_bomb_ten);
    }
}

/// Thread-local counters a worker ran up, for the caller's own.
#[derive(Clone, Copy, Default)]
struct Counters {
    replays: u64,
    assumed: u64,
    classes: ClassStats,
}

impl Counters {
    fn read() -> Self {
        Counters { replays: budget::replays_total(), assumed: classes::assumed_cells(), classes: classes::class_stats() }
    }

    fn credit_since(self, before: Counters) {
        budget::credit_replays(self.replays - before.replays);
        classes::credit(self.assumed - before.assumed, self.classes, before.classes);
    }
}

type Joint = Vec<Choice>;

enum Work {
    /// Enumerate cell `i`; with `value`, also score its outcomes by the leaf.
    Cells { battle: Arc<Battle>, node_hash: u64, cells: Arc<Vec<(Joint, Joint)>>, value: bool },
    /// Solve outcome `tasks[i]` = (cell, outcome) one ply deep.
    Children { frontiers: Arc<Vec<Option<OutcomeFrontier>>>, tasks: Vec<(usize, usize)> },
}

enum Done {
    Frontier(Option<OutcomeFrontier>),
    Value(f64, bool),
    /// The node, and whether the solver would have stored it in the table.
    Child(SolvedNode, bool),
    /// Not run: the batch was stopping.
    Skipped,
}

struct TaskOut {
    idx: usize,
    done: Done,
    nodes: u64,
    stats: SolverStats,
    counters: Option<(Counters, Counters)>,
    trip: Option<StopReason>,
    busy_ns: u64,
}

struct Batch {
    n: usize,
    next: AtomicUsize,
    left: AtomicUsize,
    stop: AtomicBool,
    settings: Settings,
    pot: Option<Arc<AtomicU64>>,
    work: Work,
    out: Mutex<Vec<TaskOut>>,
    panic: Mutex<Option<Box<dyn Any + Send>>>,
}

#[derive(Default)]
struct Board {
    epoch: u64,
    batch: Option<Arc<Batch>>,
    shutdown: bool,
}

/// Worker threads that live for one solve.
pub(crate) struct Pool {
    cfg: SolverConfig,
    threads: usize,
    board: Mutex<Board>,
    posted: Condvar,
    finished: Condvar,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // Tasks catch their panics, so a poisoned lock still guards sound data.
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Run `f` with a pool of `threads` cores (the caller is one of them; 0 or 1 =
/// no pool). The workers are joined before this returns, panics included.
pub(crate) fn with_pool<R>(
    threads: usize,
    cfg: &SolverConfig,
    make_leaf: &ScalarLeafFactory<'_>,
    f: impl FnOnce(Option<&Pool>) -> R,
) -> R {
    if threads < 2 {
        return f(None);
    }
    let pool = Pool { cfg: cfg.clone(), threads, board: Mutex::default(), posted: Condvar::new(), finished: Condvar::new() };
    struct Shutdown<'a>(&'a Pool);
    impl Drop for Shutdown<'_> {
        fn drop(&mut self) {
            lock(&self.0.board).shutdown = true;
            self.0.posted.notify_all();
        }
    }
    std::thread::scope(|s| {
        let _stop = Shutdown(&pool);
        for _ in 1..threads {
            // A thread the OS refuses only costs speed.
            let _ = std::thread::Builder::new().stack_size(8 << 20).spawn_scoped(s, || pool.worker(&mut *make_leaf()));
        }
        f(Some(&pool))
    })
}

impl Pool {
    fn worker(&self, leaf: &mut dyn FnMut(&Battle) -> f64) {
        let mut seen = 0;
        loop {
            let batch = {
                let mut b = lock(&self.board);
                loop {
                    if b.shutdown {
                        return;
                    }
                    if b.epoch != seen {
                        seen = b.epoch;
                        if let Some(batch) = b.batch.clone() {
                            break batch;
                        }
                    }
                    b = self.posted.wait(b).unwrap_or_else(PoisonError::into_inner);
                }
            };
            batch.settings.install();
            budget::join_solve(self.cfg.deadline, batch.pot.clone());
            self.drain(&batch, leaf, true);
        }
    }

    fn drain(&self, batch: &Batch, leaf: &mut dyn FnMut(&Battle) -> f64, worker: bool) {
        loop {
            let idx = batch.next.fetch_add(1, Relaxed);
            if idx >= batch.n {
                return;
            }
            let ran = catch_unwind(AssertUnwindSafe(|| self.run_task(batch, idx, &mut *leaf, worker)));
            match ran {
                Ok(out) => {
                    if out.trip.is_some() {
                        batch.stop.store(true, Relaxed);
                    }
                    lock(&batch.out).push(out);
                }
                Err(p) => {
                    batch.stop.store(true, Relaxed);
                    lock(&batch.panic).get_or_insert(p);
                }
            }
            if batch.left.fetch_sub(1, AcqRel) == 1 {
                let _b = lock(&self.board);
                self.finished.notify_all();
            }
        }
    }

    fn run_task(&self, batch: &Batch, idx: usize, leaf: &mut dyn FnMut(&Battle) -> f64, worker: bool) -> TaskOut {
        let t0 = Instant::now();
        let mut stats = SolverStats::default();
        if batch.stop.load(Relaxed) {
            return TaskOut { idx, done: Done::Skipped, nodes: 0, stats, counters: None, trip: budget::tripped(), busy_ns: 0 };
        }
        let before = worker.then(Counters::read);
        let mut tt = HashMap::new();
        let mut state = SolverState::new(&self.cfg, leaf, &mut tt, &mut stats, None);
        let done = match &batch.work {
            Work::Cells { battle, node_hash, cells, value } => {
                let (row, col) = &cells[idx];
                if *value {
                    let (v, est) = cell_value(&mut state, battle, *node_hash, row, col, 0);
                    Done::Value(v, est)
                } else {
                    Done::Frontier(cell_frontier(&mut state, battle, *node_hash, row, col))
                }
            }
            Work::Children { frontiers, tasks } => {
                let (c, o) = tasks[idx];
                let outcome = &frontiers[c].as_ref().expect("a task's cell was enumerated").outcomes[o];
                let node = solve(&outcome.battle, 1, &mut state);
                let stored = state.tt.contains_key(&outcome.hash);
                Done::Child(node, stored)
            }
        };
        let nodes = state.nodes;
        TaskOut {
            idx,
            done,
            nodes,
            stats,
            counters: before.map(|b| (b, Counters::read())),
            trip: budget::check(),
            busy_ns: t0.elapsed().as_nanos() as u64,
        }
    }

    /// Run `n` tasks on every core and return them in index order; `None` when
    /// the deadline or replay budget cut the batch.
    fn run(&self, state: &mut SolverState, work: Work, n: usize) -> Option<Vec<TaskOut>> {
        let t0 = Instant::now();
        let pot = budget::pool_replays();
        let batch = Arc::new(Batch {
            n,
            next: AtomicUsize::new(0),
            left: AtomicUsize::new(n),
            stop: AtomicBool::new(false),
            settings: Settings::capture(),
            pot: pot.clone(),
            work,
            out: Mutex::new(Vec::with_capacity(n)),
            panic: Mutex::new(None),
        });
        if n > 1 {
            let mut b = lock(&self.board);
            b.epoch += 1;
            b.batch = Some(Arc::clone(&batch));
            drop(b);
            self.posted.notify_all();
        }
        self.drain(&batch, &mut *state.leaf, false);
        {
            let mut b = lock(&self.board);
            while batch.left.load(Acquire) > 0 {
                b = self.finished.wait(b).unwrap_or_else(PoisonError::into_inner);
            }
            b.batch = None;
        }
        budget::unpool_replays(pot);
        if let Some(p) = lock(&batch.panic).take() {
            resume_unwind(p);
        }
        let mut out = std::mem::take(&mut *lock(&batch.out));
        out.sort_unstable_by_key(|t| t.idx);
        state.stats.par_batches += 1;
        state.stats.par_tasks += n as u64;
        state.stats.par_wall_ns += t0.elapsed().as_nanos() as u64;
        for t in &out {
            state.stats.par_busy_ns += t.busy_ns;
            if let Some((before, after)) = t.counters {
                after.credit_since(before);
            }
            if let Some(r) = t.trip {
                budget::trip(r);
            }
        }
        if budget::check().is_some() {
            return None;
        }
        Some(out)
    }

    /// `(P1 value, estimated)` of each cell at `battle`, children
    /// `depth_below` (0 or 1) plies deep: what evaluating them one by one in
    /// this order returns, with `state` (table, nodes, stats) left the same.
    /// `None` when the deadline or replay budget tripped.
    pub(crate) fn cell_values(
        &self,
        state: &mut SolverState,
        battle: &Battle,
        node_hash: u64,
        cells: Vec<(Joint, Joint)>,
        depth_below: u32,
    ) -> Option<Vec<(f64, bool)>> {
        debug_assert!(depth_below <= 1);
        let (n, cells, budget) = (cells.len(), Arc::new(cells), state.cfg.node_budget);
        let value = depth_below == 0;
        let work = Work::Cells { battle: Arc::new(battle.clone()), node_hash, cells: Arc::clone(&cells), value };
        let done = self.run(state, work, n)?;
        if value {
            let mut vals = Vec::with_capacity(n);
            for t in done {
                let Done::Value(v, est) = t.done else { return None };
                // One thread would have hit the node budget inside this cell.
                vals.push(if state.nodes.saturating_add(t.nodes) >= budget {
                    let (row, col) = &cells[t.idx];
                    cell_value(state, battle, node_hash, row, col, 0)
                } else {
                    state.nodes += t.nodes;
                    state.stats.add(&t.stats);
                    (v, est)
                });
            }
            return Some(vals);
        }

        let mut frontiers = Vec::with_capacity(n);
        for t in done {
            let Done::Frontier(f) = t.done else { return None };
            state.stats.add(&t.stats);
            frontiers.push(f);
        }
        let frontiers = Arc::new(frontiers);
        let mut claimed = HashSet::new();
        let mut tasks = Vec::new();
        for (c, f) in frontiers.iter().enumerate() {
            for (o, out) in f.iter().flat_map(|f| &f.outcomes).enumerate() {
                if !out.battle.is_terminal() && state.table_value(out.hash, 1).is_none() && (state.cfg.exact_hp || claimed.insert(out.hash)) {
                    tasks.push((c, o));
                }
            }
        }
        // Too few children to go round: solve them here, each one's own cells
        // being the batch.
        if tasks.len() < self.threads || state.nodes >= budget {
            tasks.clear();
        }
        let mut solved = if tasks.is_empty() {
            Vec::new()
        } else {
            let n = tasks.len();
            self.run(state, Work::Children { frontiers: Arc::clone(&frontiers), tasks: tasks.clone() }, n)?
        }
        .into_iter()
        .peekable();

        let mut vals = Vec::with_capacity(n);
        for (c, f) in frontiers.iter().enumerate() {
            let Some(f) = f else {
                vals.push((state.leaf_eval(battle), true));
                continue;
            };
            let (mut acc, mut est) = (0.0, false);
            for (o, out) in f.outcomes.iter().enumerate() {
                let task = solved.next_if(|t| tasks[t.idx] == (c, o));
                let (v, e) = match task {
                    Some(t) if state.nodes.saturating_add(t.nodes) < budget => {
                        let Done::Child(node, stored) = t.done else { return None };
                        state.nodes += t.nodes;
                        state.stats.add(&t.stats);
                        let r = (node.value, matches!(node.provenance, Provenance::Estimated(_)));
                        if stored {
                            state.tt.insert(out.hash, node);
                        }
                        r
                    }
                    _ => state.child_value(&out.battle, out.hash, 1),
                };
                est |= e;
                acc += out.prob * v;
            }
            if budget::check().is_some() {
                return None;
            }
            vals.push((acc, est));
        }
        Some(vals)
    }
}
