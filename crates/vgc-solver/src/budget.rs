//! Hard per-solve budget: a wall-clock deadline and a cap on total `step()`
//! replays, checked inside every chance-enumeration loop.
//!
//! Why inside the enumerators: the recursive solver's `node_budget` counts
//! `solve` calls, but nearly all the time goes to enumerating one matrix
//! cell's chance frontier (a 2v2 spread-move cell can replay 10^5+ combos).
//! Checking the deadline only between nodes / cells let a single cell run for
//! seconds past it, and `node_budget` never bounded time at all.
//!
//! The budget is thread-local (like the engine's collapse toggles) so the
//! enumerators keep their signatures. A [`BudgetGuard`] installs it for one
//! solve and restores the previous one on drop (unwinding included).
//! Outside a guard nothing is limited.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// Why a solve was cut short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// [`crate::SolverConfig::deadline`] passed.
    Deadline,
    /// [`crate::SolverConfig::replay_budget`] `step()` replays were spent.
    ReplayBudget,
}

impl StopReason {
    pub fn as_str(self) -> &'static str {
        match self {
            StopReason::Deadline => "deadline",
            StopReason::ReplayBudget => "replay_budget",
        }
    }
}

/// `REPLAYS_LEFT` while the count is in [`POOL`].
const POOLED: u64 = u64::MAX - 1;

thread_local! {
    /// The replays left, when several threads work on one solve.
    static POOL: RefCell<Option<Arc<AtomicU64>>> = const { RefCell::new(None) };
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
    static REPLAYS_LEFT: Cell<u64> = const { Cell::new(u64::MAX) };
    static TRIPPED: Cell<Option<StopReason>> = const { Cell::new(None) };
    static REPLAYS_TOTAL: Cell<u64> = const { Cell::new(0) };
}

/// Installs a budget for the current thread; restores the previous one on drop.
pub struct BudgetGuard {
    prev: (Option<Instant>, u64, Option<StopReason>),
}

impl BudgetGuard {
    pub fn install(deadline: Option<Instant>, replay_budget: Option<u64>) -> Self {
        let prev = (DEADLINE.get(), REPLAYS_LEFT.get(), TRIPPED.get());
        DEADLINE.set(deadline);
        REPLAYS_LEFT.set(replay_budget.map_or(u64::MAX, |n| if n == POOLED { u64::MAX } else { n }));
        TRIPPED.set(None);
        Self { prev }
    }
}

impl Drop for BudgetGuard {
    fn drop(&mut self) {
        DEADLINE.set(self.prev.0);
        REPLAYS_LEFT.set(self.prev.1);
        TRIPPED.set(self.prev.2);
    }
}

/// The reason the budget tripped, checking the deadline now.
#[inline]
pub fn check() -> Option<StopReason> {
    if let Some(r) = TRIPPED.get() {
        return Some(r);
    }
    if DEADLINE.get().is_some_and(|d| Instant::now() >= d) {
        TRIPPED.set(Some(StopReason::Deadline));
        return Some(StopReason::Deadline);
    }
    None
}

/// Call before each `step()` replay inside an enumerator. `true` = stop now
/// (do not replay). Spends one unit of the replay budget otherwise.
#[inline]
#[allow(deprecated)] // `try_update` is newer than our rust-version
pub(crate) fn tick() -> bool {
    if check().is_some() {
        return true;
    }
    REPLAYS_TOTAL.set(REPLAYS_TOTAL.get() + 1);
    let left = REPLAYS_LEFT.get();
    if left == POOLED {
        let took = POOL.with_borrow(|p| {
            p.as_ref().is_some_and(|p| p.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1)).is_ok())
        });
        if !took {
            TRIPPED.set(Some(StopReason::ReplayBudget));
        }
        return !took;
    }
    if left == 0 {
        TRIPPED.set(Some(StopReason::ReplayBudget));
        return true;
    }
    if left != u64::MAX {
        REPLAYS_LEFT.set(left - 1);
    }
    false
}

/// Move this thread's replay budget into a count other threads can draw on
/// too (`None` = no replay budget). Undo with [`unpool_replays`].
pub(crate) fn pool_replays() -> Option<Arc<AtomicU64>> {
    let left = REPLAYS_LEFT.get();
    if left == u64::MAX {
        return None;
    }
    let pot = Arc::new(AtomicU64::new(left));
    POOL.set(Some(Arc::clone(&pot)));
    REPLAYS_LEFT.set(POOLED);
    Some(pot)
}

pub(crate) fn unpool_replays(pot: Option<Arc<AtomicU64>>) {
    if let Some(p) = pot {
        POOL.set(None);
        REPLAYS_LEFT.set(p.load(Ordering::Relaxed));
    }
}

/// Put this worker thread under another thread's solve budget.
pub(crate) fn join_solve(deadline: Option<Instant>, pot: Option<Arc<AtomicU64>>) {
    DEADLINE.set(deadline);
    REPLAYS_LEFT.set(if pot.is_some() { POOLED } else { u64::MAX });
    TRIPPED.set(None);
    POOL.set(pot);
}

/// Trip this thread's budget for a reason a worker found.
pub(crate) fn trip(why: StopReason) {
    if TRIPPED.get().is_none() {
        TRIPPED.set(Some(why));
    }
}

/// Count replays a worker ran for this thread's solve.
pub(crate) fn credit_replays(n: u64) {
    REPLAYS_TOTAL.set(REPLAYS_TOTAL.get() + n);
}

/// Replays started on this thread since it began (every enumerator ticks
/// before each `step()` replay). Diff two reads to count a solve's replays.
pub fn replays_total() -> u64 {
    REPLAYS_TOTAL.get()
}

/// Replays left in the current budget (`u64::MAX` = unlimited). Lets a
/// measurement count replays: install a large finite budget, diff after.
pub fn replays_left() -> u64 {
    REPLAYS_LEFT.get()
}

/// Has the current budget tripped (without re-reading the clock)?
#[inline]
pub(crate) fn tripped() -> Option<StopReason> {
    TRIPPED.get()
}
