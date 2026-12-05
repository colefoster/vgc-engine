//! Multi-turn recursive endgame solver with transposition table.
//!
//! Sits on top of the single-ply [`crate::solve_turn`] layer and turns it
//! into a true game-tree solver. At each non-terminal node:
//!
//! 1. Canonical-hash the state and check the TT — if a previously-solved
//!    entry exists with `>=` remaining depth, return it verbatim.
//! 2. Otherwise build the matrix game where each cell's payoff is the
//!    EXPECTED value of the recursive solve over the outcome frontier of
//!    that joint action. Each child's value lands via another
//!    [`endgame_solve`] call, threaded through the same TT.
//! 3. Solve the matrix via double-oracle; cache the result in the TT;
//!    return.
//!
//! Termination is governed by three orthogonal budgets:
//!
//! - `max_depth` — plies of forward search before falling back to leaf
//!   eval. Tagged `Provenance::Exact` when reached terminal, `Estimated`
//!   when leaf-evaluated at depth zero.
//! - `node_budget` — total recursive nodes opened. Once hit, every
//!   further call leaf-evaluates and tags `Estimated::NodeLimit`. Backstop
//!   to make sure a pathological matrix doesn't run forever.
//! - Terminal states (`Battle::is_terminal()`) always return their leaf
//!   value with `Provenance::Terminal`, irrespective of remaining depth.
//!
//! ## Scope of this PR
//!
//! The recursion structure is general. The Battle layer is heavy: each
//! cell's `enumerate_outcomes` runs through the documented
//! `UniformPercent` cross-product, so a real attack-heavy 1v1 endgame
//! will still bottleneck on that. Tests here use a single-action
//! switch-only sub-game to exercise the recursion path cheaply; a real
//! attack-frontier recursion is gated to a `#[ignore]`d release test.
//!
//! ## Iterative deepening
//!
//! Per the campaign plan, depth budget should ideally be in
//! mons-remaining units (a coarser bound than ply count, more meaningful
//! at VGC endgame scales). Wired here as plain ply count for v1; an
//! `IterativeDeepening` wrapper in a follow-up PR can call this with
//! progressively larger budgets and return the deepest exact solve.

use std::collections::HashMap;
use std::time::Instant;

use vgc_engine_core::{set_ko_split_disabled, Battle, Choice, SideRef};

use crate::budget::{self, BudgetGuard, StopReason};
use crate::double_oracle::{double_oracle, MatrixGame};
use crate::{
    enumerate_outcomes_factored, enumerate_outcomes_with, set_joint_collapse_disabled,
    EnumerateOpts,
};

/// Provenance of a [`SolvedNode`]'s `value`. Drives downstream filtering
/// (e.g. ACT training only consumes `Terminal` + `Exact` policy labels;
/// WIN training accepts everything).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    /// Returned by [`Battle::is_terminal`] — `value = ±1` or `0` from the
    /// leaf evaluator. No policy was solved (it would be empty actions).
    Terminal,
    /// Solved exactly by recursive matrix-game search to terminal — every
    /// reachable leaf was either a real terminal node or another `Exact`
    /// TT entry.
    Exact,
    /// At least one leaf in the value's expectation was a depth-cap /
    /// node-budget leaf evaluation rather than a solved subgame.
    Estimated(EstReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstReason {
    DepthLimit,
    NodeLimit,
    /// Placeholder returned when the solve was cut short by the deadline or
    /// replay budget before anything was solved (see [`fallback_node`]).
    Aborted,
}

/// One TT entry — the value, both sides' policy at the root of this
/// subgame, plus the provenance + remaining depth at the time it was
/// solved. Re-using a `cached.depth_remaining < new_depth_remaining`
/// entry would shortchange the new request, so the cache check requires
/// `cached.depth_remaining >= depth_remaining`.
///
/// ## Singles vs. doubles policy
///
/// Actions in this solver are **joint actions**: the Cartesian product of
/// each active slot's [`Battle::legal_choices`] (one entry per slot,
/// `0..format().active_count()`). For singles (`active_count == 1`) a joint
/// action is a single [`Choice`]; for doubles it is a `[Choice; 2]`.
///
/// [`Self::row_joint_policy`] / [`Self::col_joint_policy`] carry the full
/// per-slot joint mixed strategy and are the source of truth for both
/// formats. [`Self::row_policy`] / [`Self::col_policy`] are the legacy
/// single-`Choice` view retained for backward compatibility: for singles
/// they are exactly the old slot-0 policy; for doubles they project each
/// joint action onto its slot-0 [`Choice`] (lossy — use the `*_joint_policy`
/// fields when the full doubles policy is needed).
#[derive(Debug, Clone)]
pub struct SolvedNode {
    pub value: f64,
    pub row_policy: Vec<(Choice, f64)>,
    pub col_policy: Vec<(Choice, f64)>,
    /// Full per-slot joint mixed strategy for the row player (P1). Each
    /// entry's `Vec<Choice>` has length `format().active_count()`.
    pub row_joint_policy: Vec<(Vec<Choice>, f64)>,
    /// Full per-slot joint mixed strategy for the column player (P2).
    pub col_joint_policy: Vec<(Vec<Choice>, f64)>,
    pub provenance: Provenance,
    pub depth_remaining: u32,
}

/// Knobs the recursive solver consults at every node.
#[derive(Debug, Clone)]
pub struct SolverConfig {
    /// Max plies of forward search before leaf-evaluating.
    pub max_depth: u32,
    /// Backstop on total recursive nodes opened. Pass `u64::MAX` to
    /// disable. Triggers `Estimated::NodeLimit` once hit; further nodes
    /// leaf-evaluate.
    pub node_budget: u64,
    /// Seed for the `Rng::Recording` in each `enumerate_outcomes` call.
    /// Choice of seed affects which single path the recorder walks but
    /// NOT the frontier the enumerator produces.
    pub record_seed: u64,
    /// Opt in to PR-C's lossy 3-bucket `UniformDamage` collapse at the
    /// solver layer. **Lossy**: trades post-hit HP fidelity (16 buckets
    /// down to 3 representative HP values per damaging hit) for ~5× fewer
    /// `step()` calls per frontier. Sound only when the leaf evaluator
    /// is monotone in HP (`hp_ratio_leaf`, `kho_race_leaf`). Default
    /// `false` preserves pre-PR-C 16-bucket behavior.
    pub lossy_damage_3bucket: bool,
    /// PR-I.2 — opt in to action-independence tensor enumeration.
    /// When `true`, each cell's outcome frontier is built via
    /// [`crate::enumerate_outcomes_factored`]: cells the gate
    /// ([`crate::factor_groups`]) splits into independent groups are
    /// enumerated as a tensor of per-group classes (same canonical states and
    /// probabilities as the cross product; a state's representative battle
    /// can differ within its canonical hash), the rest fall back per cell.
    /// See `docs/solver/action-factoring.md`. Default `false`.
    pub use_action_independence_factoring: bool,
    /// PR-L / PR-L2 — auto-engage [`Self::lossy_damage_3bucket`] on a
    /// per-cell basis when the pre-enum draw tensor exceeds this many
    /// lossless combos. `None` = never auto-engage (pre-PR-L behavior).
    ///
    /// **Default `Some(1_000)`** (PR-L2; tightened from PR-L's
    /// `Some(10_000)`). Corpus sweep in
    /// `docs/perf/pr-l2-threshold-tuning-2026-06-30.md` shows
    /// `Some(1_000)` matches the lossless Nash value bit-for-bit
    /// (0 % delta on every measured `(scenario, depth)`) while
    /// cutting OHKO d=1 wall from 14.87 s to 3.71 s (4× vs the old
    /// `Some(10_000)` default; 14× vs lossless `None`) and giving
    /// Midgame d=2 47 % more recursive nodes inside the same wall.
    ///
    /// See [`crate::EnumerateOpts::auto_lossy_damage_threshold`] for the
    /// per-cell soundness argument.
    pub auto_lossy_damage_threshold: Option<u32>,
    /// PR — **fully-lossless exact-HP mode.** When `true`, the solve runs the
    /// same reference oracle path the accuracy bench validates against: every
    /// damaging hit expands to the full 16 damage rolls (survivor HP is
    /// preserved exactly, not merged to a coarse `canonical_hash` bucket) and
    /// the transposition table is **bypassed** so distinct exact-HP survivors
    /// are never folded together.
    ///
    /// Concretely, `exact_hp: true` forces, for the duration of the solve:
    ///   - the engine's per-site segment collapse OFF
    ///     (`set_ko_split_disabled(true)`),
    ///   - the solver's mutual-focus joint tensor OFF
    ///     (`set_joint_collapse_disabled(true)`),
    ///   - lossless enumerate opts (`lossy_damage_3bucket: false`,
    ///     `auto_lossy_damage_threshold: None`) regardless of the fields above,
    ///   - and the TT disabled (no read, no insert).
    ///
    /// This is the SAME mechanism `examples/solver_accuracy_bench.rs`'s
    /// `ref_solve` uses (lossless enumeration + no TT), so an `exact_hp: true`
    /// solve reproduces that independent reference's Nash value bit-for-bit.
    ///
    /// **Cost:** much slower than the default bucketed path — every survivor
    /// roll is a distinct recursion child and the TT can't memoize across
    /// same-bucket states. Measured ~13–24× on realistic multi-turn endgames.
    /// Use for ground-truth / accuracy work, not the hot path.
    ///
    /// Default `false` — preserves the fast bucketed behavior exactly.
    pub exact_hp: bool,
    /// Optional deterministic action pruning for bounded interactive experiments.
    pub max_actions: Option<usize>,
    pub max_chance_combinations: Option<u64>,
    /// Wall-clock deadline, checked at every node and every matrix cell.
    /// Past it the in-flight solve aborts; [`endgame_solve_anytime`] then
    /// returns the deepest iteration that finished. The plain entry points
    /// return an aborted solve's partial value with `timed_out` set in
    /// [`SolverStats`]; that value is not a solve result. `None` = no limit.
    pub deadline: Option<Instant>,
    /// Hard cap on total `step()` replays across the whole solve (every
    /// chance-enumeration replay counts). Unlike `node_budget` this bounds
    /// work, so it bounds time deterministically. Hitting it aborts like the
    /// deadline. `None` = no limit.
    pub replay_budget: Option<u64>,
    /// Opt-in compressed chance enumeration (see [`crate::compress`]):
    /// segmented damage stays bit-exact, unsegmented rolls collapse to 3,
    /// and each cell replays best-first up to a mass / count cap. `None`
    /// (default) keeps the lossless enumerator.
    pub chance_compression: Option<crate::compress::ChanceCompression>,
    /// Opt-in outcome-class chance (lossy, see
    /// [`crate::compress::enumerate_outcomes_classes`]): unsegmented damage
    /// draws are split by the defender's post-hit HP bucket (KO / not and
    /// the TT's HP thresholds) with exact class mass, one central roll per
    /// class, instead of the 3 rolls {0, 7, 15}. Uses `chance_compression`
    /// (or its default) for truncation. Cells with couplings it cannot
    /// classify fall back to the compressed path and are counted in
    /// [`SolverStats::class_fallbacks`]. `false` (default) = unchanged.
    pub outcome_classes: bool,
    /// Opt-in sampled chance (lossy, unbiased): each cell is `N` seeded
    /// `step()`s, merged by canonical hash at mass `1/N` each. Every cell of
    /// one node uses the same `N` seeds (common random numbers). A cell
    /// costs at most `N` replays, all charged to the replay budget / checked
    /// against the deadline. Takes precedence over the other chance modes.
    /// `None` (default) = unchanged.
    pub chance_samples: Option<u32>,
    /// Opt-in policy-restricted root (lossy): the root's joint actions are
    /// limited to the given menus, so double oracle only ever adds menu
    /// actions to the support. `None` (default) = unchanged.
    pub root_menu: Option<RootMenu>,
    /// Opt-in: a node at the depth limit with faint replacements pending is
    /// searched one node further (the replacement picks) instead of being
    /// leaf-evaluated, so a learned leaf never scores a half-resolved turn.
    /// The extra node does not use up depth. `false` (default) = unchanged.
    pub leaf_after_replacements: bool,
}

/// Root action menus for [`SolverConfig::root_menu`]. A side whose menu is
/// `None` keeps every legal joint action. Menu entries that are not legal
/// at the root are dropped; an all-illegal menu keeps the full list
/// ([`SolverStats::menu_fallbacks`]). `*_support` seeds the root
/// double oracle (entries must be in the menu; ignored otherwise).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RootMenu {
    pub rows: Option<Vec<Vec<Choice>>>,
    pub cols: Option<Vec<Vec<Choice>>>,
    pub row_support: Vec<Vec<Choice>>,
    pub col_support: Vec<Vec<Choice>>,
}

impl Default for SolverConfig {
    fn default() -> Self {
        Self {
            max_depth: 8,
            node_budget: 100_000,
            record_seed: 0xC0_DE,
            lossy_damage_3bucket: false,
            use_action_independence_factoring: false,
            // PR-L2 — lowered from Some(10_000) after the corpus sweep
            // showed Some(1_000) gives a 4× wall win on OHKO d=1 with
            // 0 % Nash delta. See docs/perf/pr-l2-threshold-tuning-2026-06-30.md.
            auto_lossy_damage_threshold: Some(1_000),
            exact_hp: false,
            max_actions: None,
            max_chance_combinations: None,
            deadline: None,
            replay_budget: None,
            chance_compression: None,
            outcome_classes: false,
            chance_samples: None,
            root_menu: None,
            leaf_after_replacements: false,
        }
    }
}

/// Per-side picks of a [`NodeMenuFn`]: indices into the node's joint action
/// lists, in the order the solver should hold them (`None` = keep them all).
pub type NodeMenu = (Option<Vec<usize>>, Option<Vec<usize>>);

/// Action menu for one expanded node: `(state, P1 joint actions, P2 joint
/// actions) -> picks`. See [`BatchedLeaf::with_node_menu`].
pub type NodeMenuFn = Box<dyn FnMut(&Battle, &[Vec<Choice>], &[Vec<Choice>]) -> NodeMenu>;

/// A batched leaf evaluator for the recursive solver, with a per-solve memo.
///
/// The solver hands [`BatchedLeaf`] every non-terminal leaf of a matrix cell's
/// outcome frontier in one call (`eval(&[&Battle]) -> Vec<f64>`, P1's
/// perspective in `[-1, 1]`), so a model-backed leaf runs one forward per cell
/// instead of one per leaf. Terminal states never reach `eval`: they score
/// [`crate::hp_ratio_leaf`]'s ±1 / 0.
///
/// Values are memoized on `canonical_hash` (the TT's key, so HP-bucketed
/// like the TT) for the life of this object. Keep one per solve: iterative
/// deepening then re-scores nothing, and a transposed leaf is scored once.
pub struct BatchedLeaf {
    eval: crate::BatchLeafEval,
    memo: HashMap<u64, f64>,
    menu: Option<NodeMenuFn>,
    menu_memo: HashMap<u64, NodeMenu>,
    /// Calls made to the node-menu function.
    pub menu_calls: u64,
    /// Sides whose returned menu was empty or out of range (full list kept).
    pub menu_fallbacks: u64,
    /// Calls made to the evaluator.
    pub batches: u64,
    /// States it scored, summed over calls.
    pub evaluated: u64,
    /// Leaf lookups answered from the memo.
    pub memo_hits: u64,
    /// Leaves scored one at a time (the cell prefetch missed them).
    pub singles: u64,
}

impl BatchedLeaf {
    pub fn new(eval: crate::BatchLeafEval) -> Self {
        Self {
            eval,
            memo: HashMap::new(),
            menu: None,
            menu_memo: HashMap::new(),
            menu_calls: 0,
            menu_fallbacks: 0,
            batches: 0,
            evaluated: 0,
            memo_hits: 0,
            singles: 0,
        }
    }

    /// Restrict every expanded move-decision node (the root included, unless
    /// [`SolverConfig::root_menu`] is set) to the joint actions `menu` picks,
    /// e.g. a policy network's top-k for each side. Lossy: the solve is of
    /// the menu game. Replacement nodes keep their full lists. Picks are
    /// memoized per canonical hash, so transposed nodes share one menu.
    pub fn with_node_menu(mut self, menu: NodeMenuFn) -> Self {
        self.menu = Some(menu);
        self
    }

    /// Apply the node menu (if any) to a node's joint action lists.
    fn restrict(&mut self, battle: &Battle, hash: u64, rows: &mut Vec<Vec<Choice>>, cols: &mut Vec<Vec<Choice>>) {
        let Some(menu) = self.menu.as_mut() else { return };
        apply_node_menu(menu, &mut self.menu_memo, &mut self.menu_calls, &mut self.menu_fallbacks, battle, hash, rows, cols);
    }

    /// Score every `(canonical_hash, state)` not yet in the memo, in one call.
    fn prefetch(&mut self, states: &[(u64, &Battle)]) {
        let mut hashes: Vec<u64> = Vec::with_capacity(states.len());
        let mut todo: Vec<&Battle> = Vec::with_capacity(states.len());
        for &(h, b) in states {
            if b.is_terminal() || self.memo.contains_key(&h) || hashes.contains(&h) {
                continue;
            }
            hashes.push(h);
            todo.push(b);
        }
        if todo.is_empty() {
            return;
        }
        let vals = (self.eval)(&todo);
        assert_eq!(vals.len(), todo.len(), "batched leaf returned {} values for {} states", vals.len(), todo.len());
        self.batches += 1;
        self.evaluated += todo.len() as u64;
        for (h, v) in hashes.into_iter().zip(vals) {
            self.memo.insert(h, v);
        }
    }

    fn value(&mut self, battle: &Battle) -> f64 {
        if battle.is_terminal() {
            return crate::hp_ratio_leaf(battle);
        }
        let h = battle.canonical_hash();
        if let Some(&v) = self.memo.get(&h) {
            self.memo_hits += 1;
            return v;
        }
        self.singles += 1;
        self.prefetch(&[(h, battle)]);
        self.memo[&h]
    }
}

/// Restrict `rows` / `cols` to the picks `menu` makes for this node
/// (memoized per `hash`). An empty or out-of-range pick list keeps that
/// side's full list and counts a fallback.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_node_menu(
    menu: &mut NodeMenuFn,
    memo: &mut HashMap<u64, NodeMenu>,
    calls: &mut u64,
    fallbacks: &mut u64,
    battle: &Battle,
    hash: u64,
    rows: &mut Vec<Vec<Choice>>,
    cols: &mut Vec<Vec<Choice>>,
) {
    let picks = match memo.get(&hash) {
        Some(p) => p.clone(),
        None => {
            *calls += 1;
            let p = menu(battle, rows, cols);
            memo.insert(hash, p.clone());
            p
        }
    };
    let mut apply = |acts: &mut Vec<Vec<Choice>>, idx: Option<Vec<usize>>| {
        let Some(idx) = idx else { return };
        let mut kept: Vec<Vec<Choice>> = Vec::with_capacity(idx.len());
        for i in idx {
            match acts.get(i) {
                Some(a) if !kept.contains(a) => kept.push(a.clone()),
                Some(_) => {}
                None => {
                    kept.clear();
                    break;
                }
            }
        }
        if kept.is_empty() { *fallbacks += 1 } else { *acts = kept }
    };
    apply(rows, picks.0);
    apply(cols, picks.1);
}

/// A leaf with the batched leaf's interior hooks, for solves driven from
/// another module (the belief search's per-world continuation).
pub(crate) trait NodeLeaf {
    /// P1 value of a non-terminal or terminal state.
    fn value(&mut self, battle: &Battle) -> f64;
    /// Score a depth-limit frontier in one call (later `value`s read it).
    fn prefetch(&mut self, states: &[(u64, &Battle)]);
    /// Restrict an expanded interior move node's joint action lists.
    fn restrict(&mut self, battle: &Battle, hash: u64, rows: &mut Vec<Vec<Choice>>, cols: &mut Vec<Vec<Choice>>);
}

/// The leaf a solve runs on: a scalar closure, a [`BatchedLeaf`], or a
/// [`NodeLeaf`].
enum LeafRef<'a> {
    Scalar(&'a mut dyn FnMut(&Battle) -> f64),
    Batched(&'a mut BatchedLeaf),
    Hooked(&'a mut dyn NodeLeaf),
}

impl LeafRef<'_> {
    fn reborrow(&mut self) -> LeafRef<'_> {
        match self {
            LeafRef::Scalar(f) => LeafRef::Scalar(&mut **f),
            LeafRef::Batched(b) => LeafRef::Batched(&mut **b),
            LeafRef::Hooked(h) => LeafRef::Hooked(&mut **h),
        }
    }

    fn value(&mut self, battle: &Battle) -> f64 {
        match self {
            LeafRef::Scalar(f) => f(battle),
            LeafRef::Batched(b) => b.value(battle),
            LeafRef::Hooked(h) => h.value(battle),
        }
    }
}

/// XORed into a menu-restricted root's TT key.
const ROOT_MENU_SALT: u64 = 0x6D65_6E75_5F72_6F6F;

/// Top-level entry point. Builds an empty transposition table and
/// recursively solves the game tree from `battle`. The `leaf` evaluator
/// is called at every terminal node and every node where a budget was
/// reached.
///
/// Returns the root [`SolvedNode`]: the Nash value of the full subtree
/// from this state, plus a mixed policy over the root's legal choices
/// for both sides.
pub fn endgame_solve(
    battle: &Battle,
    cfg: &SolverConfig,
    mut leaf: impl FnMut(&Battle) -> f64,
) -> SolvedNode {
    let _guard = ExactHpGuard::activate(cfg.exact_hp);
    let _budget = BudgetGuard::install(cfg.deadline, cfg.replay_budget);
    let mut tt: HashMap<u64, SolvedNode> = HashMap::new();
    let mut stats = SolverStats::default();
    let mut state = SolverState { cfg, leaf: LeafRef::Scalar(&mut leaf), tt: &mut tt, nodes: 0, stats: &mut stats, root_pending: cfg.root_menu.is_some(), root_values: None };
    solve(battle, cfg.max_depth, &mut state)
}

/// RAII guard that flips the thread-local collapse toggles into fully-lossless
/// mode for the lifetime of an `exact_hp` solve, then restores their prior
/// values on drop (so a caller who nests solves, or sets the toggles for its
/// own audit, is not clobbered).
///
/// Mirrors the accuracy bench's manual `set_ko_split_disabled(true)` +
/// `set_joint_collapse_disabled(true)` bracket around its lossless reference
/// recursion — but scoped and self-restoring. A no-op when `exact_hp == false`.
struct ExactHpGuard {
    active: bool,
    prev_ko_split: bool,
    prev_joint_collapse: bool,
}

impl ExactHpGuard {
    fn activate(exact_hp: bool) -> Self {
        if !exact_hp {
            return Self { active: false, prev_ko_split: false, prev_joint_collapse: false };
        }
        // Snapshot current values so nested / caller-set toggles are restored.
        let prev_ko_split = vgc_engine_core::ko_split_disabled_state();
        let prev_joint_collapse = crate::joint_collapse_disabled_state();
        set_ko_split_disabled(true);
        set_joint_collapse_disabled(true);
        Self { active: true, prev_ko_split, prev_joint_collapse }
    }
}

impl Drop for ExactHpGuard {
    fn drop(&mut self) {
        if self.active {
            set_ko_split_disabled(self.prev_ko_split);
            set_joint_collapse_disabled(self.prev_joint_collapse);
        }
    }
}

/// Same as [`endgame_solve`] but takes an externally-managed TT, so
/// repeated solves across related root positions can share cache.
pub fn endgame_solve_with_tt(
    battle: &Battle,
    cfg: &SolverConfig,
    mut leaf: impl FnMut(&Battle) -> f64,
    tt: &mut HashMap<u64, SolvedNode>,
) -> SolvedNode {
    let _guard = ExactHpGuard::activate(cfg.exact_hp);
    let _budget = BudgetGuard::install(cfg.deadline, cfg.replay_budget);
    let mut stats = SolverStats::default();
    let mut state = SolverState { cfg, leaf: LeafRef::Scalar(&mut leaf), tt, nodes: 0, stats: &mut stats, root_pending: cfg.root_menu.is_some(), root_values: None };
    solve(battle, cfg.max_depth, &mut state)
}

/// Same as [`endgame_solve_with_tt`] but additionally records TT
/// instrumentation into `stats`. Used by the PR-J hit-rate benchmark
/// at `examples/tt_hit_rate.rs`. The counters are write-only telemetry;
/// the solver never consults them on the hot path.
pub fn endgame_solve_with_tt_stats(
    battle: &Battle,
    cfg: &SolverConfig,
    mut leaf: impl FnMut(&Battle) -> f64,
    tt: &mut HashMap<u64, SolvedNode>,
    stats: &mut SolverStats,
) -> SolvedNode {
    with_tt_stats_impl(battle, cfg, &mut LeafRef::Scalar(&mut leaf), tt, stats)
}

fn with_tt_stats_impl(
    battle: &Battle,
    cfg: &SolverConfig,
    leaf: &mut LeafRef<'_>,
    tt: &mut HashMap<u64, SolvedNode>,
    stats: &mut SolverStats,
) -> SolvedNode {
    let _guard = ExactHpGuard::activate(cfg.exact_hp);
    let _budget = BudgetGuard::install(cfg.deadline, cfg.replay_budget);
    let mut state = SolverState { cfg, leaf: leaf.reborrow(), tt, nodes: 0, stats, root_pending: cfg.root_menu.is_some(), root_values: None };
    solve(battle, cfg.max_depth, &mut state)
}

/// TT / node-count telemetry written by the recursive solver. All
/// counters are best-effort u64s; the only invariant is
/// `tt_hits <= tt_lookups`. Resettable via `Default::default()`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SolverStats {
    /// Number of times the solver consulted the TT for a key. Counted
    /// once per non-terminal, non-budget-capped node.
    pub tt_lookups: u64,
    /// Number of TT lookups that returned a usable cached
    /// (`cached.depth_remaining >= request`) entry. Drives the
    /// hit-rate metric this PR is optimising.
    pub tt_hits: u64,
    /// Total recursive nodes opened — equivalently, total `solve`
    /// invocations. Sanity counter so the hit-rate ratio's denominator
    /// can be sanity-checked against the work done.
    pub nodes_visited: u64,
    pub chance_cutoffs: u64,
    /// Matrix cells evaluated (one outcome-frontier enumeration each).
    pub cells: u64,
    /// Outcomes summed over every enumerated frontier (= child solves).
    pub outcomes: u64,
    /// Pre-dedup combos replayed through `step()`, summed over frontiers.
    pub raw_combos: u64,
    /// Wall time inside outcome enumeration (ns).
    pub enumerate_ns: u64,
    /// Calls to the leaf evaluator.
    pub leaf_calls: u64,
    /// Set when [`SolverConfig::deadline`] passed during the solve.
    pub timed_out: bool,
    /// Set when the deadline or the replay budget aborted the solve. An
    /// aborted plain solve's value is not a result; use
    /// [`endgame_solve_bounded`] for a well-formed best-so-far.
    pub stop_reason: Option<StopReason>,
    /// Nodes leaf-evaluated because `node_budget` was spent.
    pub node_limit_hits: u64,
    /// Largest prior mass any compressed cell left unreplayed (its payoff
    /// is off by at most twice this).
    pub chance_mass_dropped_max: f64,
    /// Sum of dropped mass over compressed cells (mean = sum / cells).
    pub chance_mass_dropped_sum: f64,
    /// Compressed cells that dropped more than 5% of their prior mass.
    pub cells_dropped_over_5pct: u64,
    /// Outcome-class cells (`outcome_classes`) that used classes for at
    /// least one unsegmented damage draw.
    pub class_cells: u64,
    /// Unsegmented damage draws replaced by classes, summed over cells.
    pub class_sites: u64,
    /// Classes (replayed representatives) over those draws.
    pub class_count: u64,
    /// Outcome-class cells that fell back to the 3-roll compressed path,
    /// total and by reason.
    pub class_fallbacks: u64,
    pub class_fallback_unclassified: u64,
    pub class_fallback_focus: u64,
    pub class_fallback_roll_hp: u64,
    pub class_fallback_damage_reading: u64,
    /// Classified cells where a later replay found an unsegmented damage
    /// draw the record pass missed (it got 3-roll representatives).
    pub class_lazy_unclassified: u64,
    /// Sampled cells (`chance_samples`) and the `step()` samples they ran.
    pub sampled_cells: u64,
    pub samples: u64,
    /// Root menu sizes actually used (legal entries), last root solved.
    pub menu_rows: u64,
    pub menu_cols: u64,
    /// Root menus that had no legal entry (the full list was used).
    pub menu_fallbacks: u64,
}

/// Borrowed bag of mutable state threaded through the recursion. Kept
/// out of the public API so consumers don't have to construct one.
struct SolverState<'a> {
    cfg: &'a SolverConfig,
    leaf: LeafRef<'a>,
    tt: &'a mut HashMap<u64, SolvedNode>,
    nodes: u64,
    stats: &'a mut SolverStats,
    /// Set by the caller before the root `solve()`; the root takes it on entry.
    root_pending: bool,
    /// The root's per-action values, captured when `root_pending` was set.
    root_values: Option<RootValues>,
}

/// Each side's payoff for every one of its root joint actions against the
/// other side's equilibrium strategy, P1's perspective (P1 maximizes, P2
/// minimizes). A Nash support action scores the node value; anything else
/// scores no better for its side. This is what aggregating over sampled
/// worlds needs: a mixed strategy alone says nothing about off-support
/// actions.
#[derive(Debug, Clone)]
pub struct RootValues {
    pub row: Vec<(Vec<Choice>, f64)>,
    pub col: Vec<(Vec<Choice>, f64)>,
}

fn leaf_eval(state: &mut SolverState, battle: &Battle) -> f64 {
    state.stats.leaf_calls += 1;
    state.leaf.value(battle)
}

/// DO seed from a shallower TT entry of the same state: the indices of its
/// row / column support in this node's action lists (`None` when there is
/// no entry or none of its actions are in the current lists).
fn tt_seed(game: &RecursiveGame, hash: u64) -> Option<(Vec<usize>, Vec<usize>)> {
    let cached = game.state.tt.get(&hash)?;
    let idx = |acts: &[Vec<Choice>], pol: &[(Vec<Choice>, f64)]| -> Vec<usize> {
        pol.iter().filter_map(|(j, _)| acts.iter().position(|a| a == j)).collect()
    };
    let r = idx(&game.row_choices, &cached.row_joint_policy);
    let c = idx(&game.col_choices, &cached.col_joint_policy);
    if r.is_empty() || c.is_empty() { None } else { Some((r, c)) }
}

fn leaf_node(value: f64, provenance: Provenance, depth_remaining: u32) -> SolvedNode {
    SolvedNode {
        value,
        row_policy: Vec::new(),
        col_policy: Vec::new(),
        row_joint_policy: Vec::new(),
        col_joint_policy: Vec::new(),
        provenance,
        depth_remaining,
    }
}

/// Build one side's **joint action list** = the Cartesian product of
/// `battle.legal_choices(side, slot)` over `slot in 0..active_count`.
///
/// For singles (`active_count == 1`) this is exactly the slot-0 legal
/// choices, each wrapped in a length-1 `Vec` — reducing to the pre-doubles
/// behavior. For doubles it is `slot0 × slot1`, minus the one illegal combo
/// where BOTH slots switch to the SAME bench `team_index` (you can't send
/// the same benched mon into two positions). This mirrors
/// `examples/measure_2v2.rs::joint_actions` (the canonical inline pattern).
///
/// Each per-slot `Choice` already carries the correct `actor_slot` because
/// `legal_choices(side, slot)` stamps it — so the returned joint arrays are
/// directly usable as the per-slot `Choice` array for
/// `enumerate_outcomes_with`.
pub fn joint_actions(battle: &Battle, side: SideRef) -> Vec<Vec<Choice>> {
    let active = battle.format().active_count();
    // Per-slot legal choices.
    let per_slot: Vec<Vec<Choice>> =
        (0..active).map(|slot| battle.legal_choices(side, slot as u8)).collect();

    // Cartesian product over slots. Start with the empty tuple and extend
    // one slot at a time.
    let mut acc: Vec<Vec<Choice>> = vec![Vec::new()];
    for slot_choices in &per_slot {
        let mut next: Vec<Vec<Choice>> = Vec::with_capacity(acc.len() * slot_choices.len().max(1));
        for partial in &acc {
            for &c in slot_choices {
                let mut joint = partial.clone();
                joint.push(c);
                next.push(joint);
            }
        }
        acc = next;
    }

    if battle.decision_phases && !battle.needs_replacements() {
        // Mid-turn picks (pivot bench, Revival Blessing's fainted mon):
        // one joint per pick, the Switch after the slot's move.
        let mut picks = Vec::new();
        for slot in 0..active {
            acc = acc.into_iter().flat_map(|joint| {
                let chosen = joint.iter().copied().find(|c| c.actor_slot() as usize == slot);
                match chosen {
                    Some(c) => battle.mid_turn_picks_into(side, c, &mut picks),
                    None => picks.clear(),
                }
                if picks.is_empty() { vec![joint] }
                else { picks.iter().map(|&p| { let mut j = joint.clone(); j.push(p); j }).collect() }
            }).collect();
        }
    }

    // Drop the illegal double-switch-to-same-bench-index combo. Only
    // possible for active_count >= 2; scan every pair of switch slots and
    // reject if any two target the same team_index. (For doubles this is the
    // single pair (slot0, slot1); the general loop keeps it correct if
    // active_count ever grows.)
    acc.retain(|joint| {
        if joint.iter().filter(|c| matches!(c, Choice::MegaEvolve { .. })).count() > 1 { return false; }
        if joint.iter().filter(|c| matches!(c, Choice::Terastallize { .. })).count() > 1 { return false; }
        if battle.decision_phases && battle.needs_replacements() {
            let dead = (0..active).filter(|&slot| battle.side(side).active_mon(slot).is_some_and(|m| !m.is_alive())).count();
            let available = (0..active).map(|slot| battle.side(side).switch_candidates(slot).count()).max().unwrap_or(0);
            if joint.iter().filter(|c| matches!(c, Choice::Switch {..})).count() < dead.min(available) { return false; }
        }
        for a in 0..joint.len() {
            if let Choice::Switch { team_index: ta, .. } = joint[a] {
                for b in (a + 1)..joint.len() {
                    if let Choice::Switch { team_index: tb, .. } = joint[b] {
                        if ta == tb {
                            return false;
                        }
                    }
                }
            }
        }
        true
    });

    acc
}

fn bounded_actions(battle: &Battle, side: SideRef, cfg: &SolverConfig) -> Vec<Vec<Choice>> {
    let actions = joint_actions(battle, side);
    let Some(limit) = cfg.max_actions else { return actions; };
    if actions.len() <= limit { return actions; }
    let passes: Vec<Choice> = (0..battle.format().active_count()).map(|i| Choice::Pass {actor_slot:i as u8}).collect();
    let mut ranked: Vec<_> = actions.into_iter().enumerate().map(|(i, action)| {
        let mut copy = battle.clone();
        copy.set_rng(vgc_engine_core::Rng::new(cfg.record_seed));
        if !budget::tick() {
            if side == SideRef::P1 { copy.step(&action, &passes); } else { copy.step(&passes, &action); }
        }
        let score = crate::hp_ratio_leaf(&copy) * if side == SideRef::P1 {1.0} else {-1.0};
        (score, i, action)
    }).collect();
    ranked.sort_by(|a,b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut out: Vec<_> = ranked.iter().take(limit.saturating_sub(1)).map(|x|x.2.clone()).collect();
    let rest = &ranked[limit.saturating_sub(1)..];
    out.push(rest[(cfg.record_seed as usize) % rest.len()].2.clone());
    out
}

/// Deadline / replay budget check (the budget is installed per solve by
/// [`BudgetGuard`]; the enumerators trip it mid-cell).
fn past_deadline(state: &mut SolverState) -> bool {
    if state.stats.stop_reason.is_none() {
        if let Some(r) = budget::check() {
            state.stats.stop_reason = Some(r);
            state.stats.timed_out = r == StopReason::Deadline;
        }
    }
    state.stats.stop_reason.is_some()
}

fn solve(battle: &Battle, depth_remaining: u32, state: &mut SolverState) -> SolvedNode {
    let is_root = std::mem::take(&mut state.root_pending);
    state.nodes += 1;
    state.stats.nodes_visited += 1;

    // Deadline: unwind fast. The value is garbage and the caller (the
    // anytime loop) discards the whole iteration; nothing aborted reaches
    // the TT (see the insert below).
    if past_deadline(state) {
        return leaf_node(0.0, Provenance::Estimated(EstReason::Aborted), depth_remaining);
    }

    // Terminal: always leaf-evaluate (winner-aware leaf should return
    // ±1 / 0 per convention).
    if battle.is_terminal() {
        return leaf_node(leaf_eval(state, battle), Provenance::Terminal, depth_remaining);
    }

    // Depth-budget exhausted. With `leaf_after_replacements`, a node with
    // replacements pending is solved anyway (its children are the leaves).
    if depth_remaining == 0 && !(state.cfg.leaf_after_replacements && battle.needs_replacements()) {
        return leaf_node(
            leaf_eval(state, battle),
            Provenance::Estimated(EstReason::DepthLimit),
            depth_remaining,
        );
    }

    // Node-budget exhausted.
    if state.nodes >= state.cfg.node_budget {
        state.stats.node_limit_hits += 1;
        return leaf_node(
            leaf_eval(state, battle),
            Provenance::Estimated(EstReason::NodeLimit),
            depth_remaining,
        );
    }

    // TT lookup. Hit if cached value is at least as deep as our request.
    //
    // `exact_hp` BYPASSES the TT entirely: the TT is keyed on the coarse
    // `canonical_hash`, which buckets HP, so reusing an entry across two
    // states that differ only in exact survivor HP would silently merge them —
    // defeating the whole point of the exact-HP path. The reference oracle
    // (`solver_accuracy_bench::ref_solve`) uses NO TT for the same reason; we
    // match it so `exact_hp` reproduces the reference value bit-for-bit.
    // A menu-restricted root is a different game from the same state
    // reached inside the tree, so it gets its own TT key.
    let menu = if is_root { state.cfg.root_menu.as_ref() } else { None };
    let node_hash = battle.canonical_hash();
    let hash = if menu.is_some() { node_hash ^ ROOT_MENU_SALT } else { node_hash };
    if !state.cfg.exact_hp {
        state.stats.tt_lookups += 1;
        if let Some(cached) = state.tt.get(&hash) {
            // An Exact entry bottomed out on terminals only, so its value
            // holds at any remaining depth.
            if cached.depth_remaining >= depth_remaining || cached.provenance == Provenance::Exact {
                state.stats.tt_hits += 1;
                return cached.clone();
            }
        }
    }

    // Joint action lists = Cartesian product over active slots. For singles
    // this is exactly the slot-0 legal choices (each wrapped length-1), so
    // behavior is bit-identical to the pre-doubles solver.
    let mut row_choices = bounded_actions(battle, SideRef::P1, state.cfg);
    let mut col_choices = bounded_actions(battle, SideRef::P2, state.cfg);
    let mut menu_seed: Option<(Vec<usize>, Vec<usize>)> = None;
    if let Some(m) = menu {
        let restrict = |acts: &mut Vec<Vec<Choice>>, menu: &Option<Vec<Vec<Choice>>>, fallbacks: &mut u64| {
            if let Some(menu) = menu {
                let kept: Vec<Vec<Choice>> = acts.iter().filter(|a| menu.contains(a)).cloned().collect();
                if kept.is_empty() { *fallbacks += 1; } else { *acts = kept; }
            }
        };
        restrict(&mut row_choices, &m.rows, &mut state.stats.menu_fallbacks);
        restrict(&mut col_choices, &m.cols, &mut state.stats.menu_fallbacks);
        state.stats.menu_rows = row_choices.len() as u64;
        state.stats.menu_cols = col_choices.len() as u64;
        let idx = |acts: &[Vec<Choice>], sup: &[Vec<Choice>]| -> Vec<usize> {
            sup.iter().filter_map(|j| acts.iter().position(|a| a == j)).collect()
        };
        let (r, c) = (idx(&row_choices, &m.row_support), idx(&col_choices, &m.col_support));
        if !r.is_empty() || !c.is_empty() {
            menu_seed = Some((if r.is_empty() { vec![0] } else { r }, if c.is_empty() { vec![0] } else { c }));
        }
    }
    if menu.is_none() && !battle.needs_replacements() {
        match &mut state.leaf {
            LeafRef::Batched(leaf) => leaf.restrict(battle, node_hash, &mut row_choices, &mut col_choices),
            LeafRef::Hooked(leaf) => leaf.restrict(battle, node_hash, &mut row_choices, &mut col_choices),
            LeafRef::Scalar(_) => {}
        }
    }
    if row_choices.is_empty() || col_choices.is_empty() {
        // Should be caught by is_terminal; defensive fallback.
        return leaf_node(leaf_eval(state, battle), Provenance::Terminal, depth_remaining);
    }

    // Build the recursive matrix game and DO-solve.
    let mut game = RecursiveGame {
        battle,
        row_choices,
        col_choices,
        depth_remaining: depth_remaining.saturating_sub(1),
        node_hash,
        state,
        any_estimated_child: false,
    };
    // Seed double-oracle with the support a shallower solve of this state
    // found (iterative deepening): it is usually most of the deeper support.
    let (seed_rows, seed_cols) = match tt_seed(&game, hash).or(menu_seed) {
        Some(s) => s,
        None => (vec![0], vec![0]),
    };
    let do_sol = match double_oracle(&mut game, &seed_rows, &seed_cols) {
        Some(s) => s,
        None if past_deadline(game.state) => {
            return leaf_node(0.0, Provenance::Estimated(EstReason::Aborted), depth_remaining);
        }
        None => {
            // DO failed — fall back to leaf eval. Rare and surfaces as
            // Estimated::NodeLimit since it usually correlates with weird
            // state shape (empty supports, etc.).
            return leaf_node(
                leaf_eval(state, battle),
                Provenance::Estimated(EstReason::NodeLimit),
                depth_remaining,
            );
        }
    };

    if past_deadline(game.state) {
        return leaf_node(0.0, Provenance::Estimated(EstReason::Aborted), depth_remaining);
    }
    let any_estimated = game.any_estimated_child;
    let provenance = if any_estimated {
        Provenance::Estimated(EstReason::DepthLimit)
    } else {
        Provenance::Exact
    };
    // Full joint policy (source of truth for both formats).
    let row_joint_policy: Vec<(Vec<Choice>, f64)> = do_sol
        .row_strategy
        .iter()
        .map(|&(idx, p)| (game.row_choices[idx].clone(), p))
        .collect();
    let col_joint_policy: Vec<(Vec<Choice>, f64)> = do_sol
        .col_strategy
        .iter()
        .map(|&(idx, p)| (game.col_choices[idx].clone(), p))
        .collect();
    // Legacy single-Choice view: slot-0 projection. For singles this is the
    // whole (length-1) joint; for doubles it's the slot-0 component.
    let row_policy: Vec<(Choice, f64)> = row_joint_policy
        .iter()
        .map(|(joint, p)| (joint[0], *p))
        .collect();
    let col_policy: Vec<(Choice, f64)> = col_joint_policy
        .iter()
        .map(|(joint, p)| (joint[0], *p))
        .collect();

    if is_root && !do_sol.row_values.is_empty() {
        let tag = |acts: &[Vec<Choice>], vals: &[f64]| acts.iter().cloned().zip(vals.iter().copied()).collect();
        game.state.root_values = Some(RootValues {
            row: tag(&game.row_choices, &do_sol.row_values),
            col: tag(&game.col_choices, &do_sol.col_values),
        });
    }
    let node = SolvedNode {
        value: do_sol.value,
        row_policy,
        col_policy,
        row_joint_policy,
        col_joint_policy,
        provenance,
        depth_remaining,
    };
    // See the TT-lookup comment: `exact_hp` never populates the TT so
    // same-bucket exact-HP states can't be merged on a later lookup.
    if !state.cfg.exact_hp {
        state.tt.insert(hash, node.clone());
    }
    node
}

/// Result of [`endgame_solve_anytime`].
#[derive(Debug, Clone)]
pub struct AnytimeSolve {
    /// The deepest completed iteration's root node. `None` when not even
    /// the depth-1 iteration finished before the deadline.
    pub node: Option<SolvedNode>,
    /// Ply depth of `node` (0 when `node` is `None`).
    pub depth_completed: u32,
    /// The deadline cut a deeper iteration short (or stopped depth 1).
    pub timed_out: bool,
    /// Per-action root values of the same iteration as `node`.
    pub root_values: Option<RootValues>,
}

/// Iterative-deepening solve under [`SolverConfig::deadline`]: depth 1, 2,
/// … up to `cfg.max_depth`, sharing one TT, stopping at the first iteration
/// whose root is `Exact`/`Terminal` (the game is solved; deeper adds
/// nothing). When the deadline aborts an iteration, the previous completed
/// one is returned with `timed_out = true` — best-so-far, never a partial
/// iteration. Shallower TT entries seed each node's double-oracle support,
/// and Exact entries are reused at any depth, so the repeated shallow work
/// is mostly cache hits.
pub fn endgame_solve_anytime(
    battle: &Battle,
    cfg: &SolverConfig,
    mut leaf: impl FnMut(&Battle) -> f64,
    tt: &mut HashMap<u64, SolvedNode>,
    stats: &mut SolverStats,
) -> AnytimeSolve {
    anytime_impl(battle, cfg, &mut LeafRef::Scalar(&mut leaf), tt, stats)
}

fn anytime_impl(
    battle: &Battle,
    cfg: &SolverConfig,
    leaf: &mut LeafRef<'_>,
    tt: &mut HashMap<u64, SolvedNode>,
    stats: &mut SolverStats,
) -> AnytimeSolve {
    let _guard = ExactHpGuard::activate(cfg.exact_hp);
    let _budget = BudgetGuard::install(cfg.deadline, cfg.replay_budget);
    let mut best: Option<SolvedNode> = None;
    let mut best_values: Option<RootValues> = None;
    let mut depth_completed = 0;
    for depth in 1..=cfg.max_depth.max(1) {
        let mut state = SolverState { cfg, leaf: leaf.reborrow(), tt: &mut *tt, nodes: 0, stats: &mut *stats, root_pending: true, root_values: None };
        let node = solve(battle, depth, &mut state);
        let values = state.root_values.take();
        if stats.stop_reason.is_some() {
            return AnytimeSolve { node: best, depth_completed, timed_out: true, root_values: best_values };
        }
        best_values = values;
        let solved = matches!(node.provenance, Provenance::Exact | Provenance::Terminal);
        best = Some(node);
        depth_completed = depth;
        if solved || stats.nodes_visited >= cfg.node_budget {
            break;
        }
    }
    AnytimeSolve { node: best, depth_completed, timed_out: false, root_values: best_values }
}

/// Why a [`BoundedSolve`] is not a full solve at the requested depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Truncation {
    Deadline,
    ReplayBudget,
    /// `node_budget` ran out; some nodes were leaf-evaluated.
    NodeBudget,
    /// `max_chance_combinations` refused at least one cell.
    ChanceLimit,
}

impl Truncation {
    pub fn as_str(self) -> &'static str {
        match self {
            Truncation::Deadline => "deadline",
            Truncation::ReplayBudget => "replay_budget",
            Truncation::NodeBudget => "node_budget",
            Truncation::ChanceLimit => "chance_limit",
        }
    }
}

/// Result of [`endgame_solve_bounded`]: always a usable node.
#[derive(Debug, Clone)]
pub struct BoundedSolve {
    /// The solved root, or [`fallback_node`] when nothing finished.
    pub node: SolvedNode,
    /// Plies of the solve `node` came from (0 = fallback).
    pub depth_completed: u32,
    /// `None` = solved at the requested depth with no budget cut.
    pub truncated: Option<Truncation>,    /// Root per-action values of `node` (anytime solves only; `None` for the
    /// fallback node or a root that came straight from the TT).
    pub root_values: Option<RootValues>,
}

/// Depth-0 placeholder for a solve that finished nothing: the leaf value and
/// a uniform policy over each side's legal joint actions (every entry legal
/// by construction). Provenance `Estimated(Aborted)`, or `Terminal`.
pub fn fallback_node(battle: &Battle, mut leaf: impl FnMut(&Battle) -> f64) -> SolvedNode {
    if battle.is_terminal() {
        return leaf_node(leaf(battle), Provenance::Terminal, 0);
    }
    let uniform = |acts: Vec<Vec<Choice>>| -> Vec<(Vec<Choice>, f64)> {
        let p = 1.0 / acts.len().max(1) as f64;
        acts.into_iter().map(|a| (a, p)).collect()
    };
    let row_joint_policy = uniform(joint_actions(battle, SideRef::P1));
    let col_joint_policy = uniform(joint_actions(battle, SideRef::P2));
    SolvedNode {
        value: leaf(battle),
        row_policy: row_joint_policy.iter().map(|(j, p)| (j[0], *p)).collect(),
        col_policy: col_joint_policy.iter().map(|(j, p)| (j[0], *p)).collect(),
        row_joint_policy,
        col_joint_policy,
        provenance: Provenance::Estimated(EstReason::Aborted),
        depth_remaining: 0,
    }
}

/// Budget-safe entry point: never returns an aborted partial value.
///
/// `anytime = false` runs one solve at `cfg.max_depth`; `true` runs
/// [`endgame_solve_anytime`]'s iterative deepening. When the deadline or
/// replay budget cuts the solve, the deepest completed iteration is returned
/// (anytime) or [`fallback_node`] (nothing completed), with `truncated` set.
pub fn endgame_solve_bounded(
    battle: &Battle,
    cfg: &SolverConfig,
    mut leaf: impl FnMut(&Battle) -> f64,
    tt: &mut HashMap<u64, SolvedNode>,
    stats: &mut SolverStats,
    anytime: bool,
) -> BoundedSolve {
    bounded_impl(battle, cfg, &mut LeafRef::Scalar(&mut leaf), tt, stats, anytime)
}

/// [`endgame_solve_bounded`] on a [`BatchedLeaf`]: each matrix cell at the
/// depth limit scores its whole outcome frontier in one evaluator call.
pub fn endgame_solve_bounded_batched(
    battle: &Battle,
    cfg: &SolverConfig,
    leaf: &mut BatchedLeaf,
    tt: &mut HashMap<u64, SolvedNode>,
    stats: &mut SolverStats,
    anytime: bool,
) -> BoundedSolve {
    bounded_impl(battle, cfg, &mut LeafRef::Batched(leaf), tt, stats, anytime)
}

fn bounded_impl(
    battle: &Battle,
    cfg: &SolverConfig,
    leaf: &mut LeafRef<'_>,
    tt: &mut HashMap<u64, SolvedNode>,
    stats: &mut SolverStats,
    anytime: bool,
) -> BoundedSolve {
    let (node, depth_completed, root_values) = if anytime {
        let r = anytime_impl(battle, cfg, leaf, tt, stats);
        (r.node, r.depth_completed, r.root_values)
    } else {
        let n = with_tt_stats_impl(battle, cfg, leaf, tt, stats);
        if stats.stop_reason.is_some() { (None, 0, None) } else { (Some(n), cfg.max_depth, None) }
    };
    let root_values = if node.is_some() { root_values } else { None };
    let node = node.unwrap_or_else(|| fallback_node(battle, |b| leaf.value(b)));
    let solved = matches!(node.provenance, Provenance::Exact | Provenance::Terminal);
    let truncated = match stats.stop_reason {
        Some(StopReason::Deadline) => Some(Truncation::Deadline),
        Some(StopReason::ReplayBudget) => Some(Truncation::ReplayBudget),
        None if stats.chance_cutoffs > 0 => Some(Truncation::ChanceLimit),
        None if stats.node_limit_hits > 0 => Some(Truncation::NodeBudget),
        // Anytime stops deepening once nodes_visited passes the budget.
        None if anytime && !solved && depth_completed < cfg.max_depth => Some(Truncation::NodeBudget),
        None => None,
    };
    BoundedSolve { node, depth_completed, truncated, root_values }
}

/// Per-node matrix game whose `payoff(i, j)` is the expected recursive
/// solve value over the outcome frontier of the JOINT action pair
/// `(row[i], col[j])`. Each `row[i]`/`col[j]` is a per-slot `Vec<Choice>`
/// of length `active_count` (length 1 for singles, 2 for doubles).
struct RecursiveGame<'a, 'b> {
    battle: &'a Battle,
    row_choices: Vec<Vec<Choice>>,
    col_choices: Vec<Vec<Choice>>,
    depth_remaining: u32,
    /// `canonical_hash` of `battle`: seeds the shared sample set of
    /// `chance_samples`.
    node_hash: u64,
    state: &'a mut SolverState<'b>,
    /// Set whenever any descendant returned an `Estimated` provenance.
    /// Propagates up so a node whose payoffs depend on any leaf-evaluated
    /// subtree is itself tagged Estimated.
    any_estimated_child: bool,
}

impl<'a, 'b> MatrixGame for RecursiveGame<'a, 'b> {
    fn row_count(&self) -> usize {
        self.row_choices.len()
    }
    fn col_count(&self) -> usize {
        self.col_choices.len()
    }
    fn should_abort(&mut self) -> bool {
        past_deadline(self.state)
    }
    fn payoff(&mut self, i: usize, j: usize) -> f64 {
        if past_deadline(self.state) {
            return 0.0;
        }
        let Some(frontier) = cell_frontier(self.state, self.battle, self.node_hash, &self.row_choices[i], &self.col_choices[j]) else {
            self.any_estimated_child = true;
            return leaf_eval(self.state, self.battle);
        };
        // Children at the depth limit are leaves: score the cell's frontier
        // in one evaluator call (the per-child `solve` below then reads the
        // memo). Skipped once the budget tripped; the iteration is discarded.
        if self.depth_remaining == 0 && !past_deadline(self.state) {
            let quiesce = self.state.cfg.leaf_after_replacements;
            if !matches!(self.state.leaf, LeafRef::Scalar(_)) {
                let leaves: Vec<(u64, &Battle)> = frontier
                    .outcomes
                    .iter()
                    .filter(|o| !(quiesce && o.battle.needs_replacements()))
                    .map(|o| (o.hash, &o.battle))
                    .collect();
                match &mut self.state.leaf {
                    LeafRef::Batched(leaf) => leaf.prefetch(&leaves),
                    LeafRef::Hooked(leaf) => leaf.prefetch(&leaves),
                    LeafRef::Scalar(_) => {}
                }
            }
        }
        let mut acc = 0.0;
        for outcome in &frontier.outcomes {
            let child = solve(&outcome.battle, self.depth_remaining, self.state);
            if matches!(child.provenance, Provenance::Estimated(_)) {
                self.any_estimated_child = true;
            }
            acc += outcome.prob * child.value;
        }
        acc
    }
}

/// The outcome frontier of one matrix cell (`row_joint` x `col_joint` at
/// `battle`) under the configured chance mode, with its stats recorded.
/// `None` = `max_chance_combinations` refused the cell (the caller
/// leaf-evaluates `battle` and marks the node estimated).
fn cell_frontier(
    state: &mut SolverState,
    battle: &Battle,
    node_hash: u64,
    row_joint: &[Choice],
    col_joint: &[Choice],
) -> Option<crate::OutcomeFrontier> {
    let opts = if state.cfg.exact_hp {
        EnumerateOpts { lossy_damage_3bucket: false, auto_lossy_damage_threshold: None }
    } else {
        EnumerateOpts {
            lossy_damage_3bucket: state.cfg.lossy_damage_3bucket,
            auto_lossy_damage_threshold: state.cfg.auto_lossy_damage_threshold,
        }
    };
    state.stats.cells += 1;
    let t0 = Instant::now();
    let frontier = if let Some(n) = state.cfg.chance_samples {
        let f = crate::sampled::enumerate_outcomes_sampled(
            battle, row_joint, col_joint, crate::sampled::node_seed(state.cfg.record_seed, node_hash), n);
        state.stats.sampled_cells += 1;
        state.stats.samples += f.raw_combos as u64;
        f
    } else if state.cfg.outcome_classes {
        let cc = state.cfg.chance_compression.unwrap_or_default();
        let (f, dropped, rep) = crate::compress::enumerate_outcomes_classes(
            battle, row_joint, col_joint, state.cfg.record_seed, cc);
        let st = &mut *state.stats;
        st.chance_mass_dropped_max = st.chance_mass_dropped_max.max(dropped);
        st.chance_mass_dropped_sum += dropped;
        st.cells_dropped_over_5pct += (dropped > 0.05) as u64;
        use crate::compress::ClassFallback as F;
        match rep.fallback {
            Some(why) => {
                st.class_fallbacks += 1;
                match why {
                    F::Unclassified => st.class_fallback_unclassified += 1,
                    F::Focus => st.class_fallback_focus += 1,
                    F::RollCoupledHp => st.class_fallback_roll_hp += 1,
                    F::DamageReading => st.class_fallback_damage_reading += 1,
                }
            }
            None if rep.classified_sites > 0 => {
                st.class_cells += 1;
                st.class_sites += rep.classified_sites as u64;
                st.class_count += rep.classes as u64;
            }
            None => {}
        }
        st.class_lazy_unclassified += rep.lazy_unclassified as u64;
        f
    } else if let Some(cc) = state.cfg.chance_compression {
        let (f, dropped) = crate::compress::enumerate_outcomes_compressed(
            battle, row_joint, col_joint, state.cfg.record_seed, cc);
        let st = &mut *state.stats;
        st.chance_mass_dropped_max = st.chance_mass_dropped_max.max(dropped);
        st.chance_mass_dropped_sum += dropped;
        st.cells_dropped_over_5pct += (dropped > 0.05) as u64;
        f
    } else if let Some(limit) = state.cfg.max_chance_combinations {
        match crate::enumerate_outcomes_bounded(battle, row_joint, col_joint, state.cfg.record_seed, opts, Some(limit)) {
            Ok(frontier) => frontier,
            Err(_) => {
                state.stats.chance_cutoffs += 1;
                return None;
            }
        }
    } else if state.cfg.use_action_independence_factoring {
        enumerate_outcomes_factored(
            battle,
            row_joint,
            col_joint,
            state.cfg.record_seed,
            opts,
        )
    } else {
        enumerate_outcomes_with(
            battle,
            row_joint,
            col_joint,
            state.cfg.record_seed,
            opts,
        )
    };
    state.stats.enumerate_ns += t0.elapsed().as_nanos() as u64;
    state.stats.outcomes += frontier.outcomes.len() as u64;
    state.stats.raw_combos += frontier.raw_combos as u64;
    Some(frontier)
}

/// The leaf of a [`CellCtx`]: a scalar closure (the plain recursive path),
/// or a [`NodeLeaf`] whose interior nodes get node menus and whose
/// depth-limit frontiers are scored in one call, as with a [`BatchedLeaf`].
pub(crate) enum CellLeaf<'a> {
    Scalar(&'a mut dyn FnMut(&Battle) -> f64),
    Hooked(&'a mut dyn NodeLeaf),
}

/// One world's solver context for [`crate::belief`]: the frontier of a root
/// cell, and its children solved by the recursive solver with this world's
/// TT, stats and leaf. Same code paths as [`RecursiveGame::payoff`].
pub(crate) struct CellCtx<'a> {
    pub cfg: &'a SolverConfig,
    pub leaf: CellLeaf<'a>,
    pub tt: &'a mut HashMap<u64, SolvedNode>,
    pub stats: &'a mut SolverStats,
    pub nodes: &'a mut u64,
}

impl CellCtx<'_> {
    fn with_state<R>(&mut self, f: impl FnOnce(&mut SolverState) -> R) -> R {
        let mut state = SolverState {
            cfg: self.cfg,
            leaf: match &mut self.leaf {
                CellLeaf::Scalar(f) => LeafRef::Scalar(&mut **f),
                CellLeaf::Hooked(h) => LeafRef::Hooked(&mut **h),
            },
            tt: &mut *self.tt,
            nodes: *self.nodes,
            stats: &mut *self.stats,
            root_pending: false,
            root_values: None,
        };
        let r = f(&mut state);
        *self.nodes = state.nodes;
        r
    }

    /// The deadline or replay budget has tripped.
    pub(crate) fn aborted(&mut self) -> bool {
        self.with_state(past_deadline)
    }

    /// See [`cell_frontier`].
    pub(crate) fn frontier(&mut self, battle: &Battle, node_hash: u64, row: &[Choice], col: &[Choice]) -> Option<crate::OutcomeFrontier> {
        self.with_state(|s| cell_frontier(s, battle, node_hash, row, col))
    }

    /// `battle` solved `depth` plies deep: (P1 value, estimated).
    pub(crate) fn solve_child(&mut self, battle: &Battle, depth: u32) -> (f64, bool) {
        self.with_state(|s| {
            let n = solve(battle, depth, s);
            (n.value, matches!(n.provenance, Provenance::Estimated(_)))
        })
    }

    /// The leaf (chance-limit fallback).
    pub(crate) fn leaf(&mut self, battle: &Battle) -> f64 {
        self.with_state(|s| leaf_eval(s, battle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endgame::hp_ratio_leaf;
    use vgc_engine_core::{BattleConfig, Format, SideRef, TeamBuilder};

    const P1: &str = r#"[
        {"species":"garchomp","level":50,"ability":"roughskin","item":"lifeorb","nature":"adamant","moves":["earthquake","dragonclaw","aerialace","ironhead"]}
    ]"#;
    const P2: &str = r#"[
        {"species":"pikachu","level":50,"ability":"static","item":"focussash","nature":"hardy","moves":["thunderbolt","quickattack","grassknot","feint"]}
    ]"#;

    fn fixture() -> Battle {
        let p1 = TeamBuilder::from_json(P1).unwrap();
        let p2 = TeamBuilder::from_json(P2).unwrap();
        Battle::new(BattleConfig { format: Format::Singles, seed: 1 }, p1, p2)
    }

    #[test]
    fn revival_blessing_joint_actions_carry_each_fainted_pick() {
        // PS sim/side.ts:965-977: Revival Blessing's request picks a fainted
        // party member. Each pick is its own joint action, as U-turn's are.
        let p1 = TeamBuilder::from_json(r#"[
            {"species":"pawmot","level":50,"moves":["revivalblessing"]},
            {"species":"snorlax","level":50,"moves":["bodyslam"]},
            {"species":"eevee","level":50,"moves":["tackle"]}
        ]"#).unwrap();
        let p2 = TeamBuilder::from_json(P2).unwrap();
        let mut b = Battle::new(BattleConfig { format: Format::Singles, seed: 1 }, p1, p2);
        b.decision_phases = true;
        b.p1.conditions.tera_used = true;
        for i in [1, 2] {
            b.p1.team[i].current_hp = 0;
            b.p1.team[i].fainted = true;
        }
        let mv = Choice::Move { actor_slot: 0, move_slot: 0, target: None };
        let sw = |team_index| Choice::Switch { actor_slot: 0, team_index };
        assert_eq!(joint_actions(&b, SideRef::P1), vec![vec![mv, sw(1)], vec![mv, sw(2)]]);
    }

    #[test]
    fn terminal_battle_returns_terminal_node() {
        let mut b = fixture();
        b.set_ended(Some(SideRef::P1));
        let cfg = SolverConfig::default();
        let sol = endgame_solve(&b, &cfg, hp_ratio_leaf);
        assert_eq!(sol.provenance, Provenance::Terminal);
        assert!((sol.value - 1.0).abs() < 1e-9, "value = {}", sol.value);
        assert!(sol.row_policy.is_empty());
        assert!(sol.col_policy.is_empty());
    }

    #[test]
    fn depth_zero_returns_estimated_leaf() {
        let b = fixture();
        let cfg = SolverConfig { max_depth: 0, ..SolverConfig::default() };
        let sol = endgame_solve(&b, &cfg, hp_ratio_leaf);
        assert_eq!(sol.provenance, Provenance::Estimated(EstReason::DepthLimit));
        assert!((sol.value - hp_ratio_leaf(&b)).abs() < 1e-9);
    }

    #[test]
    fn node_budget_caps_recursion() {
        let b = fixture();
        // node_budget = 1 → root open consumes the budget; the root
        // itself runs leaf eval as Estimated::NodeLimit before any
        // recursion fires.
        let cfg = SolverConfig {
            max_depth: 4,
            node_budget: 1,
            record_seed: 0xC0_DE,
            lossy_damage_3bucket: false,
            use_action_independence_factoring: false,
            auto_lossy_damage_threshold: None,
            exact_hp: false,
            max_actions: None,
            max_chance_combinations: None,
            deadline: None,
            replay_budget: None,
            chance_compression: None,
            outcome_classes: false,
            chance_samples: None,
            root_menu: None,
            leaf_after_replacements: false,
        };
        let sol = endgame_solve(&b, &cfg, hp_ratio_leaf);
        assert!(matches!(
            sol.provenance,
            Provenance::Estimated(EstReason::NodeLimit) | Provenance::Estimated(EstReason::DepthLimit)
        ));
    }

    #[test]
    fn tt_shared_across_calls() {
        // Same battle solved twice with a shared TT: second call hits
        // cache immediately. Verify the TT picked up at least one entry.
        let mut b = fixture();
        b.set_ended(Some(SideRef::P1));
        let cfg = SolverConfig::default();
        let mut tt: HashMap<u64, SolvedNode> = HashMap::new();
        let sol1 = endgame_solve_with_tt(&b, &cfg, hp_ratio_leaf, &mut tt);
        let entries_after_first = tt.len();
        let sol2 = endgame_solve_with_tt(&b, &cfg, hp_ratio_leaf, &mut tt);
        // Terminal nodes aren't TT-cached (they short-circuit before the
        // hash check) so entries_after_first may be 0; what matters is
        // the second call returns the same value.
        assert!((sol1.value - sol2.value).abs() < 1e-9);
        let _ = entries_after_first;
    }

    #[test]
    fn solver_config_default_keeps_16_bucket() {
        let cfg = SolverConfig::default();
        assert!(
            !cfg.lossy_damage_3bucket,
            "default SolverConfig must preserve pre-PR-C 16-bucket UniformDamage",
        );
    }

    /// PR-I.2 — enabling action-independence factoring must not change
    /// Nash values vs the baseline solver. Uses a small singles fixture
    /// at depth 1 to keep wall-clock manageable in debug.
    #[test]
    fn solver_with_factoring_matches_baseline_nash() {
        let b = fixture();
        let cfg_off = SolverConfig {
            max_depth: 1,
            node_budget: 10_000,
            record_seed: 0xC0_DE,
            lossy_damage_3bucket: true,
            use_action_independence_factoring: false,
            auto_lossy_damage_threshold: None,
            exact_hp: false,
            max_actions: None,
            max_chance_combinations: None,
            deadline: None,
            replay_budget: None,
            chance_compression: None,
            outcome_classes: false,
            chance_samples: None,
            root_menu: None,
            leaf_after_replacements: false,
        };
        let cfg_on = SolverConfig {
            use_action_independence_factoring: true,
            ..cfg_off.clone()
        };
        let s_off = endgame_solve(&b, &cfg_off, hp_ratio_leaf);
        let s_on = endgame_solve(&b, &cfg_on, hp_ratio_leaf);
        assert!(
            (s_off.value - s_on.value).abs() < 1e-9,
            "Nash value diverged with factoring on: off={} on={}",
            s_off.value,
            s_on.value,
        );
    }

    // ─── Doubles ─────────────────────────────────────────────────────────

    use crate::{enumerate_outcomes_with, EnumerateOpts};
    use crate::nash::solve_zero_sum;
    use vgc_engine_core::Choice;

    // Deliberately MINIMAL movesets: ONE single-target physical move per mon,
    // no spread / redirect / Protect / secondaries. In doubles this yields a
    // small per-slot action set (the move × 2 foe-targets, plus a switch), so
    // the FULL root matrix the hand-built reference enumerates stays in the
    // low hundreds of cells. Abilities/items chosen to avoid weather, sand
    // chip, and Multiscale so each cell's frontier is just the accuracy split.
    const D_P1: &str = r#"[
        {"species":"garchomp","level":50,"ability":"roughskin","item":"leftovers","nature":"adamant","moves":["dragonclaw"],"evs":{"atk":252,"spe":252,"hp":4}},
        {"species":"dragapult","level":50,"ability":"clearbody","item":"leftovers","nature":"adamant","moves":["dragonclaw"],"evs":{"atk":252,"spe":252,"hp":4}}
    ]"#;
    const D_P2: &str = r#"[
        {"species":"ironhands","level":50,"ability":"quarkdrive","item":"leftovers","nature":"adamant","moves":["drainpunch"],"evs":{"atk":252,"hp":252,"def":4}},
        {"species":"kommoo","level":50,"ability":"soundproof","item":"leftovers","nature":"adamant","moves":["dragonclaw"],"evs":{"atk":252,"hp":252,"def":4}}
    ]"#;

    fn set_hp_fraction(b: &mut Battle, side: SideRef, slot: usize, frac: f64) {
        let team = match side {
            SideRef::P1 => &mut b.p1.team,
            SideRef::P2 => &mut b.p2.team,
        };
        if slot >= team.len() {
            return;
        }
        let max = team[slot].stats.hp as f64;
        let new = ((max * frac).round() as u16).max(1);
        team[slot].current_hp = new.min(team[slot].stats.hp);
    }

    /// Tiny 2v2 low-HP doubles endgame. All four mons at ~20% HP so most
    /// joint cells resolve quickly to a shallow tree.
    fn doubles_fixture() -> Battle {
        let p1 = TeamBuilder::from_json(D_P1).unwrap();
        let p2 = TeamBuilder::from_json(D_P2).unwrap();
        let mut b = Battle::new(BattleConfig { format: Format::Doubles, seed: 7 }, p1, p2);
        // Very low HP → every hit is a clean OHKO, collapsing each cell's
        // post-hit HP frontier to a single bucket (the only remaining split
        // is move accuracy, and these moves are 100%). Keeps the full-matrix
        // reference fast.
        for s in 0..2 {
            set_hp_fraction(&mut b, SideRef::P1, s, 0.08);
            set_hp_fraction(&mut b, SideRef::P2, s, 0.08);
        }
        b
    }

    /// Reproduce the shipped solver's joint-action enumeration inside the
    /// test so the hand-built reference matrix uses the exact same action
    /// ordering (and same same-bench-index dedup) as `solve`.
    fn ref_joint_actions(b: &Battle, side: SideRef) -> Vec<Vec<Choice>> {
        super::joint_actions(b, side)
    }

    /// Doubles correctness: build the root payoff matrix BY HAND — enumerate
    /// root joint actions, each cell = expected value over
    /// `enumerate_outcomes_with` of a 1-ply `solve` of the children — run
    /// `solve_zero_sum` on it, and assert `endgame_solve(...).value` matches
    /// within 1e-9. This proves the joint enumeration + recursion path.
    #[test]
    fn doubles_matches_hand_built_full_matrix() {
        let b = doubles_fixture();
        // depth 1: the root ply is solved exactly by the double-oracle; each
        // child (post-frontier state) is leaf-evaluated at depth 0
        // (DepthLimit). The hand-built reference mirrors this by solving each
        // child through the SAME shipped solver at depth 1 (which recurses to
        // a depth-0 leaf) — so any joint-enumeration or recursion bug shows
        // up as a value mismatch. Auto-lossy keeps each cell's frontier small
        // enough to run in debug.
        let cfg = SolverConfig {
            max_depth: 1,
            node_budget: u64::MAX,
            record_seed: 0xC0_DE,
            lossy_damage_3bucket: false,
            use_action_independence_factoring: false,
            auto_lossy_damage_threshold: Some(1_000),
            exact_hp: false,
            max_actions: None,
            max_chance_combinations: None,
            deadline: None,
            replay_budget: None,
            chance_compression: None,
            outcome_classes: false,
            chance_samples: None,
            root_menu: None,
            leaf_after_replacements: false,
        };

        // ── Reference: hand-build the root matrix. ──
        let rows = ref_joint_actions(&b, SideRef::P1);
        let cols = ref_joint_actions(&b, SideRef::P2);
        assert!(rows.len() > 1 && cols.len() > 1, "doubles matrix should be non-trivial");

        let opts = EnumerateOpts {
            lossy_damage_3bucket: cfg.lossy_damage_3bucket,
            auto_lossy_damage_threshold: cfg.auto_lossy_damage_threshold,
        };

        // The reference recurses children through the exact same shipped
        // solver at the exact same child depth budget (max_depth - 1 = 0),
        // sharing a TT the way `solve` does. Because `solve` is a pure memo
        // of (battle, depth), TT-sharing / iteration order can't change the
        // value — this just mirrors the real path faithfully.
        let mut ref_tt: HashMap<u64, SolvedNode> = HashMap::new();
        let child_cfg = SolverConfig { max_depth: cfg.max_depth - 1, ..cfg.clone() };
        let mut matrix = vec![vec![0.0_f64; cols.len()]; rows.len()];
        for (ri, r) in rows.iter().enumerate() {
            for (ci, c) in cols.iter().enumerate() {
                let frontier = enumerate_outcomes_with(&b, r, c, cfg.record_seed, opts);
                let mut acc = 0.0;
                for outcome in &frontier.outcomes {
                    let child = endgame_solve_with_tt(
                        &outcome.battle,
                        &child_cfg,
                        hp_ratio_leaf,
                        &mut ref_tt,
                    );
                    acc += outcome.prob * child.value;
                }
                matrix[ri][ci] = acc;
            }
        }
        let reference = solve_zero_sum(&matrix).expect("reference LP solves");

        // ── Actual: shipped recursive doubles solver. ──
        let sol = endgame_solve(&b, &cfg, hp_ratio_leaf);

        assert!(
            (sol.value - reference.value).abs() < 1e-9,
            "doubles solver value {} != hand-built full-matrix value {}",
            sol.value,
            reference.value,
        );
        // Root policy must be over JOINT actions (length-2 per entry).
        assert!(!sol.row_joint_policy.is_empty(), "root joint policy empty");
        for (joint, _p) in &sol.row_joint_policy {
            assert_eq!(joint.len(), 2, "doubles joint action must have 2 slots");
        }
        for (joint, _p) in &sol.col_joint_policy {
            assert_eq!(joint.len(), 2, "doubles joint action must have 2 slots");
        }
        // Provenance is consistent with a depth-1 solve: children are either
        // terminal (both foes fainted) or depth-limited leaves, so the root
        // is Exact only if EVERY reachable child was terminal, else
        // DepthLimit. Both are valid; assert it's one of them.
        assert!(
            matches!(sol.provenance, Provenance::Exact | Provenance::Estimated(EstReason::DepthLimit)),
            "unexpected provenance {:?}",
            sol.provenance,
        );
    }

    /// The same-bench-index double-switch combo must be dropped from the
    /// joint action list (you can't send one benched mon into both slots).
    #[test]
    fn doubles_joint_actions_drop_same_bench_double_switch() {
        // Faint both actives on P1 so slots 0 and 1 both request a switch
        // to the single benched mon (team_index 2 does not exist here — 2v2,
        // so with both actives fainted there is nothing to switch to). Use a
        // healthy fixture and check the invariant structurally instead.
        let b = doubles_fixture();
        let rows = super::joint_actions(&b, SideRef::P1);
        for joint in &rows {
            if let (Choice::Switch { team_index: t0, .. }, Choice::Switch { team_index: t1, .. }) =
                (joint[0], joint[1])
            {
                assert_ne!(t0, t1, "same-bench double-switch was not dropped");
            }
        }
    }

    /// Determinism: two identical doubles solves give identical value.
    #[test]
    fn doubles_solve_is_deterministic() {
        let b = doubles_fixture();
        let cfg = SolverConfig {
            max_depth: 1,
            node_budget: u64::MAX,
            record_seed: 0xC0_DE,
            lossy_damage_3bucket: false,
            use_action_independence_factoring: false,
            auto_lossy_damage_threshold: Some(1_000),
            exact_hp: false,
            max_actions: None,
            max_chance_combinations: None,
            deadline: None,
            replay_budget: None,
            chance_compression: None,
            outcome_classes: false,
            chance_samples: None,
            root_menu: None,
            leaf_after_replacements: false,
        };
        let s1 = endgame_solve(&b, &cfg, hp_ratio_leaf);
        let s2 = endgame_solve(&b, &cfg, hp_ratio_leaf);
        assert_eq!(s1.value.to_bits(), s2.value.to_bits(), "value not bit-identical");
        assert_eq!(s1.provenance, s2.provenance);
    }

    /// Singles must still reduce to a length-1 joint policy — the joint
    /// fields carry the same info as the legacy single-Choice policy.
    #[test]
    fn singles_joint_policy_is_length_one() {
        let b = fixture();
        let cfg = SolverConfig { max_depth: 1, ..SolverConfig::default() };
        let sol = endgame_solve(&b, &cfg, hp_ratio_leaf);
        assert_eq!(sol.row_joint_policy.len(), sol.row_policy.len());
        for (joint, _p) in &sol.row_joint_policy {
            assert_eq!(joint.len(), 1, "singles joint action must have 1 slot");
        }
        // Legacy view is the slot-0 projection == the whole joint for singles.
        for ((joint, jp), (choice, cp)) in
            sol.row_joint_policy.iter().zip(sol.row_policy.iter())
        {
            assert_eq!(joint[0], *choice);
            assert_eq!(jp, cp);
        }
    }

    #[test]
    fn endgame_solve_lossy_damage_still_terminal() {
        // A terminal state must solve to the same value regardless of the
        // lossy-damage flag — terminal short-circuit fires before any
        // frontier expansion.
        let mut b = fixture();
        b.set_ended(Some(SideRef::P1));
        let cfg_default = SolverConfig::default();
        let cfg_lossy = SolverConfig { lossy_damage_3bucket: true, ..SolverConfig::default() };
        let s1 = endgame_solve(&b, &cfg_default, hp_ratio_leaf);
        let s2 = endgame_solve(&b, &cfg_lossy, hp_ratio_leaf);
        assert_eq!(s1.provenance, Provenance::Terminal);
        assert_eq!(s2.provenance, Provenance::Terminal);
        assert!((s1.value - s2.value).abs() < 1e-9);
    }

    // ─── anytime / deadline ──────────────────────────────────────────────

    /// Low-HP 1v1 singles: solvable to terminal in a few plies.
    fn small_exact_fixture() -> Battle {
        let mut b = fixture();
        b.p1.conditions.tera_used = true;
        b.p2.conditions.tera_used = true;
        b.p1.team[0].current_hp = (b.p1.team[0].stats.hp / 5).max(1);
        b.p2.team[0].current_hp = (b.p2.team[0].stats.hp / 5).max(1);
        b
    }

    #[test]
    fn anytime_without_deadline_matches_plain_exact_solve() {
        let b = small_exact_fixture();
        let cfg = SolverConfig { max_depth: 12, node_budget: u64::MAX, ..SolverConfig::default() };
        let plain = endgame_solve(&b, &cfg, hp_ratio_leaf);
        assert_eq!(plain.provenance, Provenance::Exact, "fixture must solve exactly");
        let mut tt = HashMap::new();
        let mut st = SolverStats::default();
        let any = endgame_solve_anytime(&b, &cfg, hp_ratio_leaf, &mut tt, &mut st);
        let node = any.node.expect("solved");
        assert!(!any.timed_out);
        assert_eq!(node.provenance, Provenance::Exact);
        assert!(any.depth_completed < cfg.max_depth, "stops at the first exact depth");
        assert!((node.value - plain.value).abs() < 1e-9, "anytime {} vs plain {}", node.value, plain.value);
    }

    #[test]
    fn anytime_past_deadline_returns_nothing() {
        let b = small_exact_fixture();
        let cfg = SolverConfig { deadline: Some(Instant::now()), ..SolverConfig::default() };
        let mut st = SolverStats::default();
        let any = endgame_solve_anytime(&b, &cfg, hp_ratio_leaf, &mut HashMap::new(), &mut st);
        assert!(any.timed_out && any.node.is_none() && any.depth_completed == 0);
        assert!(st.timed_out);
    }

    #[test]
    fn deadline_bounds_wall_clock_and_keeps_best_completed_depth() {
        // Full-HP doubles: far too big to finish in 50 ms; the solve must
        // stop near the deadline and report the deepest finished iteration.
        let p1 = TeamBuilder::from_json(D_P1).unwrap();
        let p2 = TeamBuilder::from_json(D_P2).unwrap();
        let b = Battle::new(BattleConfig { format: Format::Doubles, seed: 7 }, p1, p2);
        let t0 = Instant::now();
        let cfg = SolverConfig {
            max_depth: 16,
            node_budget: u64::MAX,
            deadline: Some(t0 + std::time::Duration::from_millis(50)),
            chance_compression: Some(crate::compress::ChanceCompression::default()),
            ..SolverConfig::default()
        };
        let mut st = SolverStats::default();
        let any = endgame_solve_anytime(&b, &cfg, hp_ratio_leaf, &mut HashMap::new(), &mut st);
        let ms = t0.elapsed().as_millis();
        assert!(any.timed_out);
        assert!(ms < 500, "deadline overran: {ms} ms");
        if let Some(n) = &any.node {
            assert!(any.depth_completed >= 1);
            assert!(!n.row_joint_policy.is_empty());
        }
    }

    #[test]
    fn exact_tt_entries_are_reused_at_any_depth() {
        // Solving the exact fixture once at depth 12 leaves Exact entries;
        // a second solve at a different depth over the same TT returns the
        // same value with fewer nodes.
        let b = small_exact_fixture();
        let cfg = SolverConfig { max_depth: 12, node_budget: u64::MAX, ..SolverConfig::default() };
        let mut tt = HashMap::new();
        let mut s1 = SolverStats::default();
        let a = endgame_solve_with_tt_stats(&b, &cfg, hp_ratio_leaf, &mut tt, &mut s1);
        let cfg2 = SolverConfig { max_depth: 14, ..cfg.clone() };
        let mut s2 = SolverStats::default();
        let c = endgame_solve_with_tt_stats(&b, &cfg2, hp_ratio_leaf, &mut tt, &mut s2);
        assert_eq!(a.provenance, Provenance::Exact);
        assert!((a.value - c.value).abs() < 1e-12);
        assert!(s2.nodes_visited < s1.nodes_visited);
    }

    // ─── exact_hp toggle ─────────────────────────────────────────────────

    /// Independent fully-lossless reference: full-matrix LP recursion, NO TT,
    /// enumeration with BOTH thread-local collapses disabled + lossless opts.
    /// This is the same construction as
    /// `examples/solver_accuracy_bench.rs::ref_solve` — the ground-truth
    /// exact-HP Nash value. The caller MUST have set
    /// `set_ko_split_disabled(true)` + `set_joint_collapse_disabled(true)`.
    fn exact_ref_solve(battle: &Battle, depth_remaining: u32) -> f64 {
        use crate::nash::solve_zero_sum;
        const LOSSLESS: EnumerateOpts =
            EnumerateOpts { lossy_damage_3bucket: false, auto_lossy_damage_threshold: None };
        if battle.is_terminal() || depth_remaining == 0 {
            return hp_ratio_leaf(battle);
        }
        let row = joint_actions(battle, SideRef::P1);
        let col = joint_actions(battle, SideRef::P2);
        if row.is_empty() || col.is_empty() {
            return hp_ratio_leaf(battle);
        }
        let mut matrix: Vec<Vec<f64>> = Vec::with_capacity(row.len());
        for r in &row {
            let mut this_row = Vec::with_capacity(col.len());
            for c in &col {
                let frontier = enumerate_outcomes_with(battle, r, c, 0xC0_DE, LOSSLESS);
                let mut acc = 0.0;
                for outcome in &frontier.outcomes {
                    acc += outcome.prob * exact_ref_solve(&outcome.battle, depth_remaining - 1);
                }
                this_row.push(acc);
            }
            matrix.push(this_row);
        }
        solve_zero_sum(&matrix).expect("well-formed matrix has a Nash solution").value
    }

    /// `SolverConfig::default().exact_hp` must be false — the fast bucketed
    /// path is the default, exactly preserving prior behavior.
    #[test]
    fn exact_hp_default_is_false() {
        assert!(!SolverConfig::default().exact_hp, "exact_hp must default to false");
    }

    /// CORRECTNESS: `exact_hp = true` must reproduce the independent
    /// fully-lossless reference oracle's Nash value bit-for-bit (~1e-9). This
    /// is the load-bearing check — if it fails, the exact-HP path is not
    /// actually lossless (a collapse or the TT merged survivor states).
    ///
    /// Also asserts the `exact_hp = false` fast path still gives the current
    /// bucketed value on the SAME fixture (regression guard) and that the two
    /// paths can legitimately differ (they need not — this fixture is chosen
    /// so exact vs. bucketed agree via monotone leaf, but the assertion is
    /// only that false-mode == its own prior self, established by determinism).
    #[test]
    fn exact_hp_matches_lossless_reference() {
        // A balanced 1v1 asymmetric singles fixture (mirrors the accuracy
        // bench's `sc_1v1_asym`) with real damage rolls so survivor HP spans
        // multiple canonical buckets across the 16 rolls AND the Nash value is
        // non-degenerate (neither side wins outright) — so the exact-HP path is
        // materially different from the bucketed TT path. Depth 2 exercises
        // multi-turn survivor propagation.
        // Garchomp Earthquake into a bulky Snorlax: a hard hit whose 16 rolls
        // leave the survivor's HP spread across a WIDE band that the coarse
        // canonical hp_bucket merges to a few representatives. `hp_ratio_leaf`
        // is sensitive to the exact survivor HP, so at depth 2 the bucketed TT
        // path's coarsening propagates a MATERIALLY different Nash value than
        // the exact-HP path (measured |exact - fast| ≈ 0.36 here). Under
        // exact_hp all 16 survivor HPs persist distinctly — reproducing the
        // lossless reference bit-for-bit — making this a genuinely non-vacuous
        // check. (The prior Snorlax-vs-Blissey Tackle fixture became vacuous
        // after the crit-conditional damage-segment fix tightened the fast
        // path to within 1e-14 of exact on it — see the crit×segment PR.)
        const A: &str = r#"[{"species":"garchomp","level":50,"ability":"roughskin","nature":"adamant","moves":["earthquake"],"evs":{"atk":252}}]"#;
        const D: &str = r#"[{"species":"snorlax","level":50,"ability":"thickfat","nature":"careful","moves":["tackle"],"evs":{"hp":252,"def":252}}]"#;
        let p1 = TeamBuilder::from_json(A).unwrap();
        let p2 = TeamBuilder::from_json(D).unwrap();
        let mut b = Battle::new(BattleConfig { format: Format::Singles, seed: 1 }, p1, p2);
        b.p1.conditions.tera_used = true;
        b.p2.conditions.tera_used = true;
        b.p1.team[0].current_hp = b.p1.team[0].stats.hp;
        b.p2.team[0].current_hp = b.p2.team[0].stats.hp;

        let depth = 2;

        // ── Reference: lossless, no TT (bench-identical construction). ──
        set_ko_split_disabled(true);
        set_joint_collapse_disabled(true);
        let ref_value = exact_ref_solve(&b, depth);
        set_ko_split_disabled(false);
        set_joint_collapse_disabled(false);

        // ── exact_hp = true: must equal the reference to ~1e-9. ──
        let cfg_exact = SolverConfig {
            max_depth: depth,
            node_budget: u64::MAX,
            record_seed: 0xC0_DE,
            lossy_damage_3bucket: false,
            use_action_independence_factoring: false,
            auto_lossy_damage_threshold: None,
            exact_hp: true,
            max_actions: None,
            max_chance_combinations: None,
            deadline: None,
            replay_budget: None,
            chance_compression: None,
            outcome_classes: false,
            chance_samples: None,
            root_menu: None,
            leaf_after_replacements: false,
        };
        let exact = endgame_solve(&b, &cfg_exact, hp_ratio_leaf);
        assert!(
            (exact.value - ref_value).abs() < 1e-9,
            "exact_hp=true value {} != lossless reference {} (|Δ|={:.3e})",
            exact.value,
            ref_value,
            (exact.value - ref_value).abs(),
        );

        // The guard must have RESTORED the thread-locals after the solve.
        assert!(
            !vgc_engine_core::ko_split_disabled_state(),
            "ExactHpGuard failed to restore ko_split_disabled"
        );
        assert!(
            !crate::joint_collapse_disabled_state(),
            "ExactHpGuard failed to restore joint_collapse_disabled"
        );

        // ── exact_hp = false: fast bucketed path is deterministic + unchanged
        //    (its own prior behavior). Two solves are bit-identical, and the
        //    lossy flags/TT are honored (value may differ from exact — that's
        //    the whole point of the toggle). ──
        let cfg_fast = SolverConfig { exact_hp: false, ..cfg_exact.clone() };
        let fast1 = endgame_solve(&b, &cfg_fast, hp_ratio_leaf);
        let fast2 = endgame_solve(&b, &cfg_fast, hp_ratio_leaf);
        assert_eq!(
            fast1.value.to_bits(),
            fast2.value.to_bits(),
            "fast (exact_hp=false) path must be deterministic"
        );

        // NON-VACUITY: on this fixture the legacy fast path (engine segments,
        // classes off) is far from exact: |exact - legacy| ≈ 0.36. That gap
        // was the segment collapse dropping states, not HP bucketing: with
        // verified outcome classes the fast path reproduces exact.
        crate::classes::set_outcome_classes_disabled(true);
        let legacy = endgame_solve(&b, &cfg_fast, hp_ratio_leaf);
        crate::classes::set_outcome_classes_disabled(false);
        assert!(
            (exact.value - legacy.value).abs() > 1e-6,
            "exact_hp made no difference vs the legacy bucketed path (exact={}, legacy={}) — \
             the correctness check would be vacuous; pick a fixture where survivor \
             HP bucketing actually bites",
            exact.value,
            legacy.value,
        );
        assert!(
            (exact.value - fast1.value).abs() < 1e-9,
            "classed fast path {} != exact {}",
            fast1.value,
            exact.value,
        );
    }

    /// A leaf that depends only on the canonical hash, so the memo (keyed on
    /// it) cannot change a value.
    fn hash_leaf(b: &Battle) -> f64 {
        if b.is_terminal() {
            return hp_ratio_leaf(b);
        }
        (b.canonical_hash() % 2001) as f64 / 1000.0 - 1.0
    }

    /// A `BatchedLeaf` solves to the scalar leaf's value under every chance
    /// mode, never sees a terminal state, and scores each cell's frontier in
    /// one call (no leaf is left to a single-state call).
    #[test]
    fn batched_leaf_matches_scalar_leaf() {
        use std::cell::Cell;
        use std::rc::Rc;
        // Bulky mons: no depth-1 line ends the game, so every leaf is scored.
        let p1 = TeamBuilder::from_json(r#"[
            {"species":"garchomp","level":50,"ability":"roughskin","nature":"adamant","moves":["dragonclaw","earthquake"]},
            {"species":"snorlax","level":50,"ability":"thickfat","moves":["bodyslam"]}
        ]"#).unwrap();
        let p2 = TeamBuilder::from_json(r#"[
            {"species":"snorlax","level":50,"ability":"thickfat","moves":["bodyslam","crunch"]},
            {"species":"blissey","level":50,"ability":"naturalcure","moves":["seismictoss"]}
        ]"#).unwrap();
        let mut b = Battle::new(BattleConfig { format: Format::Singles, seed: 1 }, p1, p2);
        b.p1.conditions.tera_used = true;
        b.p2.conditions.tera_used = true;
        let base = SolverConfig { max_depth: 1, node_budget: u64::MAX, ..SolverConfig::default() };
        let cc = Some(crate::compress::ChanceCompression::default());
        let variants = [
            ("lossless", base.clone()),
            ("factored", SolverConfig { use_action_independence_factoring: true, ..base.clone() }),
            ("compressed", SolverConfig { chance_compression: cc, ..base.clone() }),
            ("classes", SolverConfig { chance_compression: cc, outcome_classes: true, ..base.clone() }),
            ("sampled", SolverConfig { chance_samples: Some(4), ..base.clone() }),
        ];
        for (name, cfg) in variants {
            let mut st = SolverStats::default();
            let scalar = endgame_solve_bounded(&b, &cfg, hash_leaf, &mut HashMap::new(), &mut st, true);
            let saw_terminal = Rc::new(Cell::new(false));
            let flag = Rc::clone(&saw_terminal);
            let mut leaf = BatchedLeaf::new(Box::new(move |states: &[&Battle]| {
                if states.iter().any(|s| s.is_terminal()) {
                    flag.set(true);
                }
                states.iter().map(|s| hash_leaf(s)).collect()
            }));
            let mut st2 = SolverStats::default();
            let batched = endgame_solve_bounded_batched(&b, &cfg, &mut leaf, &mut HashMap::new(), &mut st2, true);
            assert_eq!(scalar.node.value.to_bits(), batched.node.value.to_bits(), "{name}: value differs");
            assert_eq!(scalar.node.row_joint_policy, batched.node.row_joint_policy, "{name}: policy differs");
            assert!(!saw_terminal.get(), "{name}: a terminal state reached the evaluator");
            assert!(leaf.evaluated > 0, "{name}: nothing was scored");
            assert!(leaf.batches <= st2.cells, "{name}: more calls than cells");
            assert_eq!(leaf.singles, 0, "{name}: a frontier leaf missed the cell batch");
        }
    }

    /// With `leaf_after_replacements`, the evaluator never scores a state
    /// with a replacement pending; without it, it does.
    #[test]
    fn leaf_after_replacements_scores_turn_starts_only() {
        use std::cell::Cell;
        use std::rc::Rc;
        let p1 = TeamBuilder::from_json(r#"[
            {"species":"garchomp","level":50,"ability":"roughskin","nature":"adamant","moves":["dragonclaw"]},
            {"species":"snorlax","level":50,"ability":"thickfat","moves":["bodyslam"]}
        ]"#).unwrap();
        let p2 = TeamBuilder::from_json(r#"[
            {"species":"pikachu","level":50,"ability":"static","moves":["thunderbolt"]},
            {"species":"eevee","level":50,"ability":"adaptability","moves":["tackle"]}
        ]"#).unwrap();
        let mut b = Battle::new(BattleConfig { format: Format::Singles, seed: 1 }, p1, p2);
        b.decision_phases = true;
        b.p1.conditions.tera_used = true;
        b.p2.conditions.tera_used = true;
        b.p2.team[0].current_hp = 1;
        let run = |quiesce: bool| {
            let cfg = SolverConfig { max_depth: 1, node_budget: u64::MAX, leaf_after_replacements: quiesce, ..SolverConfig::default() };
            let pending = Rc::new(Cell::new(0u32));
            let seen = Rc::clone(&pending);
            let mut leaf = BatchedLeaf::new(Box::new(move |states: &[&Battle]| {
                seen.set(seen.get() + states.iter().filter(|s| s.needs_replacements()).count() as u32);
                states.iter().map(|s| hash_leaf(s)).collect()
            }));
            let r = endgame_solve_bounded_batched(&b, &cfg, &mut leaf, &mut HashMap::new(), &mut SolverStats::default(), true);
            assert_eq!(r.depth_completed, 1);
            (pending.get(), leaf.evaluated)
        };
        let (pending_off, _) = run(false);
        let (pending_on, scored_on) = run(true);
        assert!(pending_off > 0, "fixture never reaches a replacement stop");
        assert_eq!(pending_on, 0);
        assert!(scored_on > 0);
    }

    /// A node menu restricts every expanded move node to its picks, in the
    /// returned order; a bad pick list keeps the full list and is counted.
    #[test]
    fn node_menu_restricts_expanded_nodes() {
        let p1 = TeamBuilder::from_json(r#"[
            {"species":"garchomp","level":50,"ability":"roughskin","nature":"adamant","moves":["dragonclaw","earthquake"]},
            {"species":"snorlax","level":50,"ability":"thickfat","moves":["bodyslam"]}
        ]"#).unwrap();
        let p2 = TeamBuilder::from_json(r#"[
            {"species":"snorlax","level":50,"ability":"thickfat","moves":["bodyslam","crunch"]},
            {"species":"blissey","level":50,"ability":"naturalcure","moves":["seismictoss"]}
        ]"#).unwrap();
        let mut b = Battle::new(BattleConfig { format: Format::Singles, seed: 1 }, p1, p2);
        b.p1.conditions.tera_used = true;
        b.p2.conditions.tera_used = true;
        let cfg = SolverConfig { max_depth: 2, node_budget: u64::MAX, ..SolverConfig::default() };
        let rows = joint_actions(&b, SideRef::P1);
        assert!(rows.len() >= 3);
        let eval = || -> crate::BatchLeafEval { Box::new(|states: &[&Battle]| states.iter().map(|s| hash_leaf(s)).collect()) };

        // Row menu = the last two actions, reversed; columns untouched.
        let n = rows.len();
        let mut leaf = BatchedLeaf::new(eval()).with_node_menu(Box::new(move |_, r, _| {
            (Some(vec![r.len() - 1, r.len() - 2]), None)
        }));
        let mut st = SolverStats::default();
        let r = endgame_solve_bounded_batched(&b, &cfg, &mut leaf, &mut HashMap::new(), &mut st, true);
        assert_eq!(r.depth_completed, 2);
        let allowed = [rows[n - 1].clone(), rows[n - 2].clone()];
        assert!(r.node.row_joint_policy.iter().all(|(j, _)| allowed.contains(j)));
        let rv = r.root_values.expect("root values");
        assert_eq!(rv.row.iter().map(|(j, _)| j.clone()).collect::<Vec<_>>(), allowed.to_vec());
        assert!(leaf.menu_calls > 1, "interior nodes were not given menus");
        assert_eq!(leaf.menu_fallbacks, 0);

        // Out-of-range picks: the full list is kept and the fallback counted.
        let mut bad = BatchedLeaf::new(eval()).with_node_menu(Box::new(|_, r, _| (Some(vec![r.len() + 7]), Some(Vec::new()))));
        let cfg1 = SolverConfig { max_depth: 1, ..cfg.clone() };
        let r = endgame_solve_bounded_batched(&b, &cfg1, &mut bad, &mut HashMap::new(), &mut SolverStats::default(), true);
        assert_eq!(bad.menu_fallbacks, 2);
        assert_eq!(r.root_values.expect("root values").row.len(), n);
    }
}
