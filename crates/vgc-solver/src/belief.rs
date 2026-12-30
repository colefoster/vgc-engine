//! Belief search: our root decision when the opponent's sets are hidden.
//!
//! On Switch the opponent's moves, item, ability, spread and tera are hidden
//! until revealed. The caller samples `K` worlds (belief battles that differ
//! only in those hidden fields) and weights them by the posterior (prior x
//! likelihood of what the log showed). This module then solves the
//! **Bayesian game at the root**:
//!
//! * we pick ONE mixed strategy `x` over our joint actions, the same in every
//!   world (we cannot tell the worlds apart);
//! * the opponent knows its own sets, so in each world `w` it picks its own
//!   strategy `y_w` (a best response to `x` in that world);
//! * the value is `max_x sum_w p_w min_{y_w} x' M_w y_w`, where `M_w[a][b]` is
//!   the expected value of the joint pair `(a, b)` in world `w`: chance
//!   enumerated by the configured chance mode, children solved
//!   `max_depth - 1` more plies by the recursive solver in that world (or
//!   scored by the leaf when `max_depth = 1`).
//!
//! That is a linear program ([`solve_bayes_lp`]) over the restricted
//! supports, expanded by double oracle ([`bayes_double_oracle`]): our best
//! response against the per-world opponent strategies, and in every world
//! the opponent's best response against `x`. Cells are evaluated lazily, so
//! full-width opponent action sets cost one best-response scan per world per
//! iteration, not a full matrix.
//!
//! What this fixes over [`crate::worlds`] (determinize, solve each world,
//! average): there each world's opponent strategy is an equilibrium against
//! OUR strategy for that world, as if we knew the world (strategy fusion),
//! and our actions are scored against those fixed strategies instead of
//! against an opponent who best-responds to what we actually play. Here the
//! root is exact for the one decision we take. Below the root each world is
//! still solved as if both sides knew it (determinized continuation); see
//! `docs/solver/belief-search-design.md`.
//!
//! With one world the result is the plain double-oracle root solve of that
//! world at the same depth (test `one_world_matches_the_plain_solve`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use vgc_engine_core::{Battle, Choice, SideRef};

use crate::budget::{self, BudgetGuard, StopReason};
use crate::parallel::{with_pool, Pool, Settings};
use crate::recursive::{joint_actions, CellCtx, SolvedNode, SolverConfig, SolverStats, Truncation};

const EPS: f64 = 1e-9;

// ---------------------------------------------------------------------------
// The restricted Bayesian game: one LP
// ---------------------------------------------------------------------------

/// Solution of [`solve_bayes_lp`].
#[derive(Debug, Clone)]
pub struct BayesLp {
    /// `sum_w p_w min_j (x' M_w)_j` at the optimum (the row player's value).
    pub value: f64,
    /// The row player's strategy (one per row; sums to 1).
    pub row: Vec<f64>,
    /// Each world's column strategy (one per column of that world).
    pub cols: Vec<Vec<f64>>,
    /// `x' M_w y_w` per world.
    pub world_values: Vec<f64>,
    pub pivots: u32,
}

/// The row player's maximin in a zero-sum Bayesian game where only the
/// column player knows the world:
///
/// ```text
/// max  sum_w p_w t_w
/// s.t. t_w <= sum_i x_i M_w[i][j]    for every world w and column j
///      sum_i x_i = 1, x >= 0
/// ```
///
/// `mats[w]` is world `w`'s `m x n_w` payoff matrix (row player's payoff),
/// every world with the same `m` rows. `p` are the world probabilities (sum
/// 1, each > 0). The column strategies are the LP duals: the dual of world
/// `w`'s constraints is `p_w y_w`.
///
/// Solved like [`crate::nash::solve_zero_sum`]: shift every entry to >= 1 so
/// that `sum x <= 1` binds at the optimum (the objective grows with `x`),
/// which puts the LP in `max c'z, Az <= b, b >= 0` form with the slack basis
/// feasible; tableau simplex with Bland's rule. With one world this is the
/// matrix game's value and strategies.
pub fn solve_bayes_lp(p: &[f64], mats: &[Vec<Vec<f64>>]) -> Option<BayesLp> {
    let nw = mats.len();
    if nw == 0 || p.len() != nw {
        return None;
    }
    let m = mats[0].len();
    if m == 0 || mats.iter().any(|mw| mw.len() != m || mw.is_empty() || mw[0].is_empty() || mw.iter().any(|r| r.len() != mw[0].len())) {
        return None;
    }
    if mats.iter().flatten().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    // The LP is highly degenerate (every world row starts at rhs 0). If the
    // first run's strategies do not certify the value (primal and dual
    // bounds apart), rerun with the zero right-hand sides perturbed.
    for perturb in [0.0, 1e-7] {
        if let Some((x, cols, pivots)) = bayes_simplex(p, mats, perturb) {
            let lp = certify(p, mats, x, cols, pivots);
            if lp.1 <= if perturb == 0.0 { 1e-7 } else { 1e-6 } {
                return Some(lp.0);
            }
        }
    }
    None
}

/// The LP's strategies with their value and duality gap: the value is
/// `sum_w p_w min_j (x' M_w)_j` (what `x` guarantees) and the gap is how far
/// the best row against the column strategies is above it.
fn certify(p: &[f64], mats: &[Vec<Vec<f64>>], row: Vec<f64>, cols: Vec<Vec<f64>>, pivots: u32) -> (BayesLp, f64) {
    let m = row.len();
    let colval = |w: usize, j: usize| -> f64 { (0..m).map(|i| row[i] * mats[w][i][j]).sum() };
    let value: f64 = (0..mats.len()).map(|w| p[w] * (0..cols[w].len()).map(|j| colval(w, j)).fold(f64::INFINITY, f64::min)).sum();
    let best_row = (0..m)
        .map(|i| (0..mats.len()).map(|w| p[w] * cols[w].iter().enumerate().map(|(j, q)| q * mats[w][i][j]).sum::<f64>()).sum::<f64>())
        .fold(f64::NEG_INFINITY, f64::max);
    let world_values: Vec<f64> = (0..mats.len()).map(|w| cols[w].iter().enumerate().map(|(j, q)| q * colval(w, j)).sum()).collect();
    let gap = (best_row - value).abs();
    (BayesLp { value, row, cols, world_values, pivots }, gap)
}

/// One simplex run of [`solve_bayes_lp`]'s LP: `(x, y_w, pivots)`.
fn bayes_simplex(p: &[f64], mats: &[Vec<Vec<f64>>], perturb: f64) -> Option<(Vec<f64>, Vec<Vec<f64>>, u32)> {
    let nw = mats.len();
    let m = mats[0].len();
    let ncols: Vec<usize> = mats.iter().map(|mw| mw[0].len()).collect();
    let min_entry = mats.iter().flatten().flatten().copied().fold(f64::INFINITY, f64::min);
    let s = if min_entry < 1.0 { 1.0 - min_entry } else { 0.0 };

    // Variables: x_0..x_{m-1}, t_0..t_{nw-1}; then one slack per constraint.
    let nv = m + nw;
    let nr: usize = ncols.iter().sum::<usize>() + 1;
    let rhs = nv + nr;
    let width = rhs + 1;
    let mut t = vec![vec![0.0_f64; width]; nr + 1];
    let mut r = 0;
    for (w, mw) in mats.iter().enumerate() {
        for j in 0..ncols[w] {
            for i in 0..m {
                t[r][i] = -(mw[i][j] + s);
            }
            t[r][m + w] = 1.0;
            t[r][nv + r] = 1.0;
            t[r][rhs] = perturb * (1.0 + r as f64 / nr as f64);
            r += 1;
        }
    }
    for i in 0..m {
        t[r][i] = 1.0;
    }
    t[r][nv + r] = 1.0;
    t[r][rhs] = 1.0;
    let obj = nr;
    for w in 0..nw {
        t[obj][m + w] = -p[w];
    }
    let mut basis: Vec<usize> = (0..nr).map(|k| nv + k).collect();

    // Reduced-cost and ratio-tie tolerance; pivots on entries below
    // PIVOT_TOL are refused (a 1e-12 pivot wrecked the tableau on a real
    // 4x4 two-world game).
    const TOL: f64 = 1e-12;
    const PIVOT_TOL: f64 = 1e-9;
    const MAX_PIVOTS: u32 = 200_000;
    let mut pivots = 0u32;
    loop {
        let Some(pc) = (0..nv + nr).find(|&c| t[obj][c] < -TOL) else { break };
        let mut best = f64::INFINITY;
        let mut pr: Option<usize> = None;
        for row in 0..nr {
            let a = t[row][pc];
            if a > PIVOT_TOL {
                let ratio = t[row][rhs] / a;
                if ratio < best - TOL || ((ratio - best).abs() <= TOL && pr.is_none_or(|q| basis[row] < basis[q])) {
                    best = ratio;
                    pr = Some(row);
                }
            }
        }
        let pr = pr?;
        let pv = t[pr][pc];
        for c in 0..width {
            t[pr][c] /= pv;
        }
        for row in 0..=nr {
            if row == pr {
                continue;
            }
            let f = t[row][pc];
            if f == 0.0 {
                continue;
            }
            for c in 0..width {
                t[row][c] -= f * t[pr][c];
            }
        }
        basis[pr] = pc;
        pivots += 1;
        if pivots >= MAX_PIVOTS {
            return None;
        }
    }

    let mut x = vec![0.0; m];
    for (row, &b) in basis.iter().enumerate() {
        if b < m {
            x[b] = t[row][rhs].max(0.0);
        }
    }
    let sx: f64 = x.iter().sum();
    if sx <= TOL {
        return None;
    }
    x.iter_mut().for_each(|v| *v /= sx);
    let mut cols = Vec::with_capacity(nw);
    let mut r = 0;
    for (w, &n) in ncols.iter().enumerate() {
        let mut y: Vec<f64> = (0..n).map(|j| t[obj][nv + r + j].max(0.0)).collect();
        r += n;
        let sy: f64 = y.iter().sum();
        if sy <= TOL {
            // Degenerate dual: a best response to x in that world.
            let vals: Vec<f64> = (0..n).map(|j| (0..m).map(|i| x[i] * mats[w][i][j]).sum()).collect();
            let jb = argmin(&vals);
            y = (0..n).map(|j| (j == jb) as u8 as f64).collect();
        } else {
            y.iter_mut().for_each(|v| *v /= sy);
        }
        cols.push(y);
    }
    Some((x, cols, pivots))
}

fn argmin(v: &[f64]) -> usize {
    let mut k = 0;
    for (i, &x) in v.iter().enumerate() {
        if x < v[k] {
            k = i;
        }
    }
    k
}

fn argmax(v: &[f64]) -> usize {
    let mut k = 0;
    for (i, &x) in v.iter().enumerate() {
        if x > v[k] {
            k = i;
        }
    }
    k
}

// ---------------------------------------------------------------------------
// Double oracle over the Bayesian game
// ---------------------------------------------------------------------------

/// A zero-sum Bayesian game with lazy payoffs: the row player does not see
/// the world, the column player does.
pub trait BayesGame {
    fn worlds(&self) -> usize;
    /// World probability (> 0 for every world).
    fn weight(&self, w: usize) -> f64;
    fn rows(&self) -> usize;
    fn cols(&self, w: usize) -> usize;
    /// Row player's payoff in world `w` for `(i, j)`; same value on repeats.
    fn payoff(&mut self, w: usize, i: usize, j: usize) -> f64;
    /// The `(w, i, j)` cells the solve is about to read, none of them read
    /// before. A game may compute them ahead (in parallel, say) as long as
    /// `payoff` then returns the same values.
    fn prefetch(&mut self, _cells: &[(usize, usize, usize)]) {}
    /// Polled between cells and iterations; `true` stops the solve.
    fn should_abort(&mut self) -> bool {
        false
    }
}

/// Result of [`bayes_double_oracle`].
#[derive(Debug, Clone)]
pub struct BayesSolution {
    /// Value of the last restricted game solved (= the full game's value
    /// when `converged`).
    pub value: f64,
    /// Row strategy over its support: `(row, p)`.
    pub row: Vec<(usize, f64)>,
    /// Per world, the column strategy over its support.
    pub cols: Vec<Vec<(usize, f64)>>,
    pub world_values: Vec<f64>,
    /// Every row's payoff against the final column strategies (empty when
    /// the last best-response pass did not finish).
    pub row_values: Vec<f64>,
    /// `max_i row_values[i] - sum_w p_w min_j (x' M_w)_j` over the FULL game
    /// for the final strategies: 0 at an equilibrium. `None` when the last
    /// best-response pass did not finish.
    pub exploitability: Option<f64>,
    /// No best response improved on the restricted game.
    pub converged: bool,
    /// The solve was cut short by [`BayesGame::should_abort`].
    pub aborted: bool,
    pub iterations: u32,
    pub row_support: Vec<usize>,
    pub col_support: Vec<Vec<usize>>,
}

/// Solve a [`BayesGame`] by double oracle from the given seeds (out-of-range
/// or missing seeds fall back to index 0). Returns `None` when the game is
/// empty or the abort came before the first restricted game was solved;
/// otherwise the last solved restricted game, with `converged` / `aborted`
/// saying how far it got.
pub fn bayes_double_oracle<G: BayesGame>(g: &mut G, seed_rows: &[usize], seed_cols: &[Vec<usize>]) -> Option<BayesSolution> {
    let nw = g.worlds();
    let m = g.rows();
    if nw == 0 || m == 0 || (0..nw).any(|w| g.cols(w) == 0) {
        return None;
    }
    let p: Vec<f64> = (0..nw).map(|w| g.weight(w)).collect();
    let mut rs: Vec<usize> = Vec::new();
    for &i in seed_rows {
        if i < m && !rs.contains(&i) {
            rs.push(i);
        }
    }
    if rs.is_empty() {
        rs.push(0);
    }
    let mut cs: Vec<Vec<usize>> = (0..nw)
        .map(|w| {
            let mut v: Vec<usize> = Vec::new();
            for &j in seed_cols.get(w).map(|x| x.as_slice()).unwrap_or(&[]) {
                if j < g.cols(w) && !v.contains(&j) {
                    v.push(j);
                }
            }
            if v.is_empty() {
                v.push(0);
            }
            v
        })
        .collect();
    let mut cache: HashMap<(usize, usize, usize), f64> = HashMap::new();
    fn cell<G: BayesGame>(cache: &mut HashMap<(usize, usize, usize), f64>, g: &mut G, w: usize, i: usize, j: usize) -> f64 {
        *cache.entry((w, i, j)).or_insert_with(|| g.payoff(w, i, j))
    }
    fn unread(cache: &HashMap<(usize, usize, usize), f64>, cells: impl Iterator<Item = (usize, usize, usize)>) -> Vec<(usize, usize, usize)> {
        let mut seen = std::collections::HashSet::new();
        cells.filter(|c| !cache.contains_key(c) && seen.insert(*c)).collect()
    }
    let cap = (m + (0..nw).map(|w| g.cols(w)).sum::<usize>()).max(8) as u32;
    let mut best: Option<BayesSolution> = None;
    let stop = |best: Option<BayesSolution>| best.map(|mut b| {
        b.aborted = true;
        b
    });
    let mut iterations = 0u32;
    loop {
        if g.should_abort() {
            return stop(best);
        }
        iterations += 1;
        let (rs_, cs_) = (&rs, &cs);
        let want = unread(&cache, (0..nw).flat_map(|w| rs_.iter().flat_map(move |&i| cs_[w].iter().map(move |&j| (w, i, j)))));
        g.prefetch(&want);
        let mats: Vec<Vec<Vec<f64>>> = (0..nw)
            .map(|w| rs.iter().map(|&i| cs[w].iter().map(|&j| cell(&mut cache, g, w, i, j)).collect()).collect())
            .collect();
        if g.should_abort() {
            return stop(best);
        }
        let Some(lp) = solve_bayes_lp(&p, &mats) else { return stop(best) };
        let row: Vec<(usize, f64)> = rs.iter().zip(&lp.row).filter(|x| *x.1 > EPS).map(|(&i, &q)| (i, q)).collect();
        let cols: Vec<Vec<(usize, f64)>> =
            (0..nw).map(|w| cs[w].iter().zip(&lp.cols[w]).filter(|x| *x.1 > EPS).map(|(&j, &q)| (j, q)).collect()).collect();
        let mut sol = BayesSolution {
            value: lp.value,
            row,
            cols,
            world_values: lp.world_values,
            row_values: Vec::new(),
            exploitability: None,
            converged: false,
            aborted: false,
            iterations,
            row_support: rs.clone(),
            col_support: cs.clone(),
        };
        best = Some(sol.clone());
        // Both best-response passes below read exactly these cells.
        let sol_ = &sol;
        let want = unread(
            &cache,
            (0..nw)
                .flat_map(|w| (0..m).flat_map(move |i| sol_.cols[w].iter().map(move |&(j, _)| (w, i, j))))
                .chain((0..nw).flat_map(|w| (0..g.cols(w)).flat_map(move |j| sol_.row.iter().map(move |&(i, _)| (w, i, j))))),
        );
        g.prefetch(&want);
        // Our best response against every world's column strategy.
        let mut row_values = vec![0.0; m];
        for (i, rv) in row_values.iter_mut().enumerate() {
            for w in 0..nw {
                for &(j, q) in &sol.cols[w] {
                    *rv += p[w] * q * cell(&mut cache, g, w, i, j);
                }
            }
            if g.should_abort() {
                return stop(best);
            }
        }
        // Each world's best response against our strategy.
        let mut col_min = vec![0.0; nw];
        let mut col_br = vec![0usize; nw];
        for w in 0..nw {
            let vals: Vec<f64> = (0..g.cols(w)).map(|j| sol.row.iter().map(|&(i, q)| q * cell(&mut cache, g, w, i, j)).sum()).collect();
            if g.should_abort() {
                return stop(best);
            }
            col_br[w] = argmin(&vals);
            col_min[w] = vals[col_br[w]];
        }
        let br_row = argmax(&row_values);
        let lower: f64 = (0..nw).map(|w| p[w] * col_min[w]).sum();
        sol.exploitability = Some((row_values[br_row] - lower).max(0.0));
        let mut added = false;
        if row_values[br_row] > sol.value + EPS && !rs.contains(&br_row) {
            rs.push(br_row);
            added = true;
        }
        for w in 0..nw {
            if col_min[w] < sol.world_values[w] - EPS && !cs[w].contains(&col_br[w]) {
                cs[w].push(col_br[w]);
                added = true;
            }
        }
        sol.row_values = row_values;
        sol.converged = !added;
        best = Some(sol);
        if !added || iterations >= cap {
            return best;
        }
    }
}

// ---------------------------------------------------------------------------
// The engine-backed search
// ---------------------------------------------------------------------------

/// Knobs for [`belief_solve`].
#[derive(Debug, Clone, Default)]
pub struct BeliefConfig {
    /// Chance mode, `max_depth` (plies including the root turn; 1 = one turn
    /// then the leaf), `deadline` and `replay_budget` for the whole search
    /// (every world), and the knobs the per-world continuation solves use.
    /// `root_menu` is ignored (use the menus below).
    pub solver: SolverConfig,
    /// Our root joint actions, in preference order (ties in our strategy
    /// go to the earlier entry). Entries illegal in any world are dropped;
    /// `None` or no legal entry = every joint action legal in all worlds.
    pub own_menu: Option<Vec<Vec<Choice>>>,
    /// Per world, the opponent's root joint actions. `None` / missing /
    /// no legal entry = every legal joint action (full width: the opponent
    /// is an equilibrium player, not a model of one).
    pub opp_menus: Vec<Option<Vec<Vec<Choice>>>>,
    /// Iterative deepening `1..=max_depth` (keeps the deepest finished
    /// depth when the deadline cuts a deeper one). `false` = only
    /// `max_depth`.
    pub anytime: bool,
    /// Memoize leaf values per world by canonical hash (worth it for an
    /// expensive leaf; the plain solver does not, so leave it off to
    /// reproduce plain solves exactly).
    pub memo_leaf: bool,
    /// A model of how the opponent plays, per world: `(joint, probability)`.
    /// With `opp_prior_weight = a`, the opponent plays this model with
    /// probability `a` and otherwise its equilibrium strategy (a restricted
    /// Nash response, Johanson et al. 2007), so the root value becomes
    /// `max_x sum_w p_w [a x'M_w q_w + (1 - a |q_w|) min_y x'M_w y]`. `q_w` is
    /// not renormalized: probability on joints that are not legal in the world
    /// (or missing from a `q_w` that sums below 1) goes to the equilibrium part.
    pub opp_prior: Vec<Vec<(Vec<Choice>, f64)>>,
    /// `a` above, clamped to `[0, 1]`; 0 = the plain search.
    pub opp_prior_weight: f64,
}

/// Makes one worker's batched leaf; every leaf it makes must score alike.
pub type LeafFactory<'f> = dyn Fn() -> Box<dyn FnMut(&[&Battle]) -> Vec<f64> + 'f> + Sync + 'f;

/// Counters for [`BeliefSolve`].
#[derive(Debug, Clone, Default)]
pub struct BeliefStats {
    /// Root cells evaluated (all worlds, all depths).
    pub root_cells: u64,
    /// Leaf states sent to the batched leaf, and the batches.
    pub leaf_states: u64,
    pub leaf_batches: u64,
    pub leaf_memo_hits: u64,
    /// Summed over worlds.
    pub solver: SolverStats,
}

/// Result of [`belief_solve`]. Values are from `side`'s perspective.
#[derive(Debug, Clone)]
pub struct BeliefSolve {
    pub side: SideRef,
    /// The normalized world weights used (0 for dropped worlds).
    pub weights: Vec<f64>,
    /// Our root joint actions searched, in order.
    pub own_actions: Vec<Vec<Choice>>,
    /// Opponent root joint actions per world (0 for dropped worlds).
    pub opp_action_counts: Vec<usize>,
    /// Highest-probability action of `policy` (ties: earlier in
    /// `own_actions`). `None` when nothing finished.
    pub chosen: Option<Vec<Choice>>,
    pub value: Option<f64>,
    pub policy: Vec<(Vec<Choice>, f64)>,
    /// Every own action's value against the final per-world opponent
    /// strategies (empty when the last best-response pass was cut).
    pub action_values: Vec<(Vec<Choice>, f64)>,
    /// Per world (input order), the opponent's strategy; empty when dropped.
    pub opp_policies: Vec<Vec<(Vec<Choice>, f64)>>,
    /// Per world (input order), `x' M_w y_w`; `NaN` when dropped.
    pub world_values: Vec<f64>,
    pub exploitability: Option<f64>,
    pub converged: bool,
    /// Plies of the depth the result came from (0 = nothing finished).
    pub depth_completed: u32,
    /// Every root cell bottomed out on terminals (no leaf value used).
    pub exact: bool,
    pub iterations: u32,
    pub truncated: Option<Truncation>,
    /// Worlds where `opp_prior` was used. `value`, `action_values` and
    /// `world_values` are then the blended game's, and `opp_policies` holds
    /// only the opponent's equilibrium part.
    pub opp_prior_worlds: usize,
    pub stats: BeliefStats,
}

struct WorldCtx<'a> {
    battle: &'a Battle,
    hash: u64,
    opp: Vec<Vec<Choice>>,
    tt: HashMap<u64, SolvedNode>,
    stats: SolverStats,
    nodes: u64,
    memo: HashMap<u64, f64>,
}

type BatchLeaf<'l> = RefCell<&'l mut dyn FnMut(&[&Battle]) -> Vec<f64>>;

struct EngineGame<'a, 'l> {
    worlds: Vec<WorldCtx<'a>>,
    p: Vec<f64>,
    own: Vec<Vec<Choice>>,
    side: SideRef,
    depth_below: u32,
    cfg: &'a SolverConfig,
    leaf: &'l BatchLeaf<'l>,
    memo_leaf: bool,
    estimated: bool,
    counters: BeliefStats,
    /// Worker count and leaf factory for [`BayesGame::prefetch`].
    workers: Option<(usize, &'a LeafFactory<'a>)>,
    /// The same workers for deeper plies (see [`crate::parallel`]).
    pool: Option<&'l Pool>,
    /// P1 values computed ahead, taken by `payoff`.
    ahead: HashMap<(usize, usize, usize), f64>,
}

fn winner_value(b: &Battle) -> Option<f64> {
    b.winner().map(|w| match w {
        Some(SideRef::P1) => 1.0,
        Some(SideRef::P2) => -1.0,
        None => 0.0,
    })
}

impl EngineGame<'_, '_> {
    /// Two-ply root cells on the pool, world by world: each world has its own
    /// table, so only the order inside a world matters.
    fn prefetch_children(&mut self, cells: &[(usize, usize, usize)]) {
        for w in 0..self.worlds.len() {
            let mine: Vec<_> = cells.iter().copied().filter(|c| c.0 == w).collect();
            if mine.is_empty() {
                continue;
            }
            let wc = &mut self.worlds[w];
            let joints = mine
                .iter()
                .map(|&(_, i, j)| {
                    let (own, opp) = (self.own[i].clone(), wc.opp[j].clone());
                    if self.side == SideRef::P1 { (own, opp) } else { (opp, own) }
                })
                .collect();
            let leaf = self.leaf;
            let mut scored = 0;
            let mut scalar = |b: &Battle| match winner_value(b) {
                Some(v) => v,
                None => {
                    scored += 1;
                    (leaf.borrow_mut())(&[b])[0]
                }
            };
            let mut ctx = CellCtx { cfg: self.cfg, leaf: &mut scalar, tt: &mut wc.tt, stats: &mut wc.stats, nodes: &mut wc.nodes, pool: self.pool };
            let vals = ctx.cell_values(wc.battle, wc.hash, joints, self.depth_below);
            self.counters.leaf_states += scored;
            self.counters.leaf_batches += scored;
            let Some(vals) = vals else { return };
            self.counters.root_cells += mine.len() as u64;
            for (c, (v, estimated)) in mine.into_iter().zip(vals) {
                self.estimated |= estimated;
                self.ahead.insert(c, v);
            }
        }
    }

    /// P1 value of `(row, col)` in world `w`.
    fn cell_p1(&mut self, w: usize, own_i: usize, opp_j: usize) -> f64 {
        let leaf = self.leaf;
        let cfg = self.cfg;
        let depth_below = self.depth_below;
        let wc = &mut self.worlds[w];
        let (row, col) = if self.side == SideRef::P1 { (&self.own[own_i], &wc.opp[opp_j]) } else { (&wc.opp[opp_j], &self.own[own_i]) };
        let memo_on = self.memo_leaf;
        let memo = &mut wc.memo;
        let memo_hits = &mut self.counters.leaf_memo_hits;
        let leaf_states = &mut self.counters.leaf_states;
        let leaf_batches = &mut self.counters.leaf_batches;
        let mut scalar = |b: &Battle| -> f64 {
            if let Some(v) = winner_value(b) {
                return v;
            }
            let h = if memo_on { b.canonical_hash() } else { 0 };
            if memo_on {
                if let Some(&v) = memo.get(&h) {
                    *memo_hits += 1;
                    return v;
                }
            }
            *leaf_states += 1;
            *leaf_batches += 1;
            let v = (leaf.borrow_mut())(&[b])[0];
            if memo_on {
                memo.insert(h, v);
            }
            v
        };
        let mut ctx = CellCtx { cfg, leaf: &mut scalar, tt: &mut wc.tt, stats: &mut wc.stats, nodes: &mut wc.nodes, pool: self.pool };
        if ctx.aborted() {
            return 0.0;
        }
        self.counters.root_cells += 1;
        let Some(frontier) = ctx.frontier(wc.battle, wc.hash, row, col) else {
            self.estimated = true;
            return ctx.leaf(wc.battle);
        };
        if depth_below > 0 {
            let mut acc = 0.0;
            for o in &frontier.outcomes {
                let (v, est) = ctx.solve_child(&o.battle, depth_below);
                self.estimated |= est;
                acc += o.prob * v;
            }
            return acc;
        }
        drop(ctx);
        drop(scalar);
        // Depth limit: terminals in Rust, the rest in one leaf call.
        let mut acc = 0.0;
        let mut pending: Vec<(usize, u64)> = Vec::new();
        for (k, o) in frontier.outcomes.iter().enumerate() {
            if let Some(v) = winner_value(&o.battle) {
                acc += o.prob * v;
                continue;
            }
            self.estimated = true;
            let h = if self.memo_leaf { o.battle.canonical_hash() } else { 0 };
            match wc.memo.get(&h).filter(|_| self.memo_leaf) {
                Some(&v) => {
                    self.counters.leaf_memo_hits += 1;
                    acc += o.prob * v;
                }
                None => pending.push((k, h)),
            }
        }
        if !pending.is_empty() {
            let states: Vec<&Battle> = pending.iter().map(|&(k, _)| &frontier.outcomes[k].battle).collect();
            let vals = (leaf.borrow_mut())(&states);
            assert_eq!(vals.len(), states.len(), "batched leaf returned {} values for {} states", vals.len(), states.len());
            self.counters.leaf_states += states.len() as u64;
            self.counters.leaf_batches += 1;
            for (&(k, h), v) in pending.iter().zip(vals) {
                if self.memo_leaf {
                    wc.memo.insert(h, v);
                }
                acc += frontier.outcomes[k].prob * v;
            }
        }
        acc
    }
}

impl BayesGame for EngineGame<'_, '_> {
    fn worlds(&self) -> usize {
        self.worlds.len()
    }
    fn weight(&self, w: usize) -> f64 {
        self.p[w]
    }
    fn rows(&self) -> usize {
        self.own.len()
    }
    fn cols(&self, w: usize) -> usize {
        self.worlds[w].opp.len()
    }
    fn payoff(&mut self, w: usize, i: usize, j: usize) -> f64 {
        let sign = if self.side == SideRef::P1 { 1.0 } else { -1.0 };
        let v = match self.ahead.remove(&(w, i, j)) {
            Some(v) => v,
            None => self.cell_p1(w, i, j),
        };
        sign * v
    }
    fn prefetch(&mut self, cells: &[(usize, usize, usize)]) {
        if self.depth_below == 1 && self.pool.is_some() {
            return self.prefetch_children(cells);
        }
        let Some((threads, make_leaf)) = self.workers else { return };
        let n = threads.min(cells.len());
        if n < 2 || self.depth_below > 0 || self.memo_leaf {
            return;
        }
        let next = AtomicUsize::new(0);
        let settings = Settings::capture();
        let shared: Vec<(&Battle, u64, &Vec<Vec<Choice>>)> = self.worlds.iter().map(|w| (w.battle, w.hash, &w.opp)).collect();
        let (shared, next, p, own, side, cfg) = (&shared, &next, &self.p, &self.own, self.side, self.cfg);
        let done = std::thread::scope(|s| {
            let work = move || {
                settings.install();
                // The budget is thread-local: same deadline, so a worker that
                // trips it has tripped it for the caller too.
                let _budget = BudgetGuard::install(cfg.deadline, None);
                let mut leaf = make_leaf();
                let leaf: BatchLeaf = RefCell::new(&mut *leaf);
                let mut g = EngineGame {
                    worlds: shared
                        .iter()
                        .map(|&(battle, hash, opp)| WorldCtx {
                            battle,
                            hash,
                            opp: opp.clone(),
                            tt: HashMap::new(),
                            stats: SolverStats::default(),
                            nodes: 0,
                            memo: HashMap::new(),
                        })
                        .collect(),
                    p: p.clone(),
                    own: own.clone(),
                    side,
                    depth_below: 0,
                    cfg,
                    leaf: &leaf,
                    memo_leaf: false,
                    estimated: false,
                    counters: BeliefStats::default(),
                    workers: None,
                    pool: None,
                    ahead: HashMap::new(),
                };
                let mut vals = Vec::new();
                while budget::check().is_none() {
                    let Some(&(w, i, j)) = cells.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                    let v = g.cell_p1(w, i, j);
                    if budget::check().is_none() {
                        vals.push(((w, i, j), v));
                    }
                }
                let stats: Vec<(SolverStats, u64)> = g.worlds.into_iter().map(|w| (w.stats, w.nodes)).collect();
                (vals, g.estimated, g.counters, stats)
            };
            let hs: Vec<_> = (0..n).map(|_| s.spawn(work)).collect();
            hs.into_iter().map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect::<Vec<_>>()
        });
        for (vals, estimated, counters, stats) in done {
            self.ahead.extend(vals);
            self.estimated |= estimated;
            self.counters.root_cells += counters.root_cells;
            self.counters.leaf_states += counters.leaf_states;
            self.counters.leaf_batches += counters.leaf_batches;
            for (wc, (st, nodes)) in self.worlds.iter_mut().zip(stats) {
                wc.stats.add(&st);
                wc.nodes += nodes;
            }
        }
    }
    fn should_abort(&mut self) -> bool {
        budget::check().is_some()
    }
}

/// `game` against an opponent that follows `model[w]` with probability `a`
/// and plays on as before otherwise: the same game with each row's payoff
/// pulled toward its sum against the model, so every solver guarantee
/// (equilibrium, exploitability, gap) holds for the blended game.
struct ModelBlend<'g, G> {
    game: &'g mut G,
    a: f64,
    model: &'g [Vec<(usize, f64)>],
    /// Per world, the model's total probability.
    mass: Vec<f64>,
    raw: HashMap<(usize, usize, usize), f64>,
    row_sum: HashMap<(usize, usize), f64>,
}

impl<'g, G: BayesGame> ModelBlend<'g, G> {
    fn new(game: &'g mut G, a: f64, model: &'g [Vec<(usize, f64)>]) -> Self {
        let mass = model.iter().map(|m| m.iter().map(|x| x.1).sum()).collect();
        ModelBlend { game, a, model, mass, raw: HashMap::new(), row_sum: HashMap::new() }
    }
    fn raw(&mut self, w: usize, i: usize, j: usize) -> f64 {
        let game = &mut *self.game;
        *self.raw.entry((w, i, j)).or_insert_with(|| game.payoff(w, i, j))
    }
}

impl<G: BayesGame> BayesGame for ModelBlend<'_, G> {
    fn worlds(&self) -> usize {
        self.game.worlds()
    }
    fn weight(&self, w: usize) -> f64 {
        self.game.weight(w)
    }
    fn rows(&self) -> usize {
        self.game.rows()
    }
    fn cols(&self, w: usize) -> usize {
        self.game.cols(w)
    }
    fn payoff(&mut self, w: usize, i: usize, j: usize) -> f64 {
        let v = self.raw(w, i, j);
        let model = self.model;
        if model[w].is_empty() {
            return v;
        }
        let sum = match self.row_sum.get(&(w, i)) {
            Some(&x) => x,
            None => {
                let x = model[w].iter().map(|&(k, q)| q * self.raw(w, i, k)).sum();
                self.row_sum.insert((w, i), x);
                x
            }
        };
        self.a * sum + (1.0 - self.a * self.mass[w]) * v
    }
    fn prefetch(&mut self, cells: &[(usize, usize, usize)]) {
        let model = self.model;
        let mut seen = std::collections::HashSet::new();
        let want: Vec<_> = cells
            .iter()
            .flat_map(|&(w, i, j)| std::iter::once((w, i, j)).chain(model[w].iter().map(move |&(k, _)| (w, i, k))))
            .filter(|c| !self.raw.contains_key(c) && seen.insert(*c))
            .collect();
        self.game.prefetch(&want);
    }
    fn should_abort(&mut self) -> bool {
        self.game.should_abort()
    }
}

/// A scalar leaf as a batched one (`hp_ratio_leaf` etc.).
pub fn batch_leaf(mut f: impl FnMut(&Battle) -> f64) -> impl FnMut(&[&Battle]) -> Vec<f64> {
    move |s: &[&Battle]| s.iter().map(|b| f(b)).collect()
}

fn restrict(all: Vec<Vec<Choice>>, menu: Option<&Vec<Vec<Choice>>>) -> Vec<Vec<Choice>> {
    match menu {
        Some(menu) => {
            let mut kept: Vec<Vec<Choice>> = Vec::new();
            for a in menu {
                if all.contains(a) && !kept.contains(a) {
                    kept.push(a.clone());
                }
            }
            if kept.is_empty() { all } else { kept }
        }
        None => all,
    }
}

/// Solve our root decision over belief `worlds` (`(battle, weight)`; the
/// battles differ only in the opponent's hidden fields, `weight` is the
/// unnormalized posterior). `leaf` scores non-terminal states at the depth
/// limit, P1's perspective, one call per root cell (states memoized per
/// world by canonical hash); terminals are scored ±1 / 0 in Rust.
pub fn belief_solve(
    worlds: &[(&Battle, f64)],
    side: SideRef,
    cfg: &BeliefConfig,
    leaf: &mut dyn FnMut(&[&Battle]) -> Vec<f64>,
) -> BeliefSolve {
    solve_inner(worlds, side, cfg, leaf, None, None)
}

/// [`belief_solve`] on `threads` cores (0 or 1 = the calling thread alone),
/// each scoring with its own leaf from `make_leaf`. Depth 1 spreads the root
/// cells, deeper plies the solves one ply above the depth limit
/// ([`crate::parallel`]); the result is the same at any count. One thread is
/// used with `replay_budget` or `memo_leaf` (one shared running state).
pub fn belief_solve_threaded<'a>(
    worlds: &[(&'a Battle, f64)],
    side: SideRef,
    cfg: &'a BeliefConfig,
    threads: usize,
    make_leaf: &'a LeafFactory<'a>,
) -> BeliefSolve {
    let mut leaf = make_leaf();
    let workers = (threads > 1 && cfg.solver.replay_budget.is_none()).then_some((threads, make_leaf));
    // Leaf calls of the pool's workers; the caller's own are counted as usual.
    let scored = AtomicU64::new(0);
    let scalar = || {
        let (mut leaf, scored) = (make_leaf(), &scored);
        Box::new(move |b: &Battle| match winner_value(b) {
            Some(v) => v,
            None => {
                scored.fetch_add(1, Ordering::Relaxed);
                leaf(&[b])[0]
            }
        }) as Box<dyn FnMut(&Battle) -> f64>
    };
    let deep = if workers.is_some() && !cfg.memo_leaf && cfg.solver.max_depth > 1 { threads } else { 1 };
    let mut out = with_pool(deep, &cfg.solver, &scalar, |pool| solve_inner(worlds, side, cfg, &mut *leaf, workers, pool));
    out.stats.leaf_states += scored.load(Ordering::Relaxed);
    out.stats.leaf_batches += scored.load(Ordering::Relaxed);
    out
}

fn solve_inner<'a>(
    worlds: &[(&'a Battle, f64)],
    side: SideRef,
    cfg: &'a BeliefConfig,
    leaf: &mut dyn FnMut(&[&Battle]) -> Vec<f64>,
    workers: Option<(usize, &'a LeafFactory<'a>)>,
    pool: Option<&Pool>,
) -> BeliefSolve {
    let _budget = BudgetGuard::install(cfg.solver.deadline, cfg.solver.replay_budget);
    let opp_side = if side == SideRef::P1 { SideRef::P2 } else { SideRef::P1 };
    let total: f64 = worlds.iter().map(|w| if w.1.is_finite() && w.1 > 0.0 { w.1 } else { 0.0 }).sum();
    let weights: Vec<f64> =
        worlds.iter().map(|w| if total > 0.0 && w.1.is_finite() && w.1 > 0.0 { w.1 / total } else { 0.0 }).collect();
    let used: Vec<usize> = (0..worlds.len()).filter(|&k| weights[k] > 0.0 && !worlds[k].0.is_terminal()).collect();
    let mut out = BeliefSolve {
        side,
        weights: weights.clone(),
        own_actions: Vec::new(),
        opp_action_counts: vec![0; worlds.len()],
        chosen: None,
        value: None,
        policy: Vec::new(),
        action_values: Vec::new(),
        opp_policies: vec![Vec::new(); worlds.len()],
        world_values: vec![f64::NAN; worlds.len()],
        exploitability: None,
        converged: false,
        depth_completed: 0,
        exact: false,
        iterations: 0,
        truncated: None,
        opp_prior_worlds: 0,
        stats: BeliefStats::default(),
    };
    if used.is_empty() {
        return out;
    }
    // Our actions: legal in every used world.
    let first = joint_actions(worlds[used[0]].0, side);
    let per_world: Vec<Vec<Vec<Choice>>> = used.iter().skip(1).map(|&k| joint_actions(worlds[k].0, side)).collect();
    let common: Vec<Vec<Choice>> = first.into_iter().filter(|a| per_world.iter().all(|acts| acts.contains(a))).collect();
    let own = restrict(common, cfg.own_menu.as_ref());
    out.own_actions = own.clone();
    if own.is_empty() {
        return out;
    }
    let pw_sum: f64 = used.iter().map(|&k| weights[k]).sum();
    let leaf_cell: BatchLeaf = RefCell::new(leaf);
    let mut game = EngineGame {
        worlds: used
            .iter()
            .map(|&k| {
                let b = worlds[k].0;
                let opp = restrict(joint_actions(b, opp_side), cfg.opp_menus.get(k).and_then(|m| m.as_ref()));
                out.opp_action_counts[k] = opp.len();
                WorldCtx { battle: b, hash: b.canonical_hash(), opp, tt: HashMap::new(), stats: SolverStats::default(), nodes: 0, memo: HashMap::new() }
            })
            .collect(),
        p: used.iter().map(|&k| weights[k] / pw_sum).collect(),
        own,
        side,
        depth_below: 0,
        cfg: &cfg.solver,
        leaf: &leaf_cell,
        memo_leaf: cfg.memo_leaf,
        estimated: false,
        counters: BeliefStats::default(),
        workers,
        pool,
        ahead: HashMap::new(),
    };
    let a = if cfg.opp_prior_weight.is_finite() { cfg.opp_prior_weight.clamp(0.0, 1.0) } else { 0.0 };
    let model: Vec<Vec<(usize, f64)>> = used
        .iter()
        .enumerate()
        .map(|(u, &k)| {
            let mut m: Vec<(usize, f64)> = Vec::new();
            for (joint, q) in cfg.opp_prior.get(k).map(|v| v.as_slice()).unwrap_or(&[]) {
                if let Some(j) = game.worlds[u].opp.iter().position(|o| o == joint).filter(|_| q.is_finite() && *q > 0.0) {
                    match m.iter_mut().find(|x| x.0 == j) {
                        Some(x) => x.1 += q,
                        None => m.push((j, *q)),
                    }
                }
            }
            let z: f64 = m.iter().map(|x| x.1).sum();
            if z > 1.0 {
                m.iter_mut().for_each(|x| x.1 /= z);
            }
            m
        })
        .collect();
    let blend = a > 0.0 && model.iter().any(|m| !m.is_empty());
    out.opp_prior_worlds = if a > 0.0 { model.iter().filter(|m| !m.is_empty()).count() } else { 0 };
    let max_depth = cfg.solver.max_depth.max(1);
    let depths: Vec<u32> = if cfg.anytime { (1..=max_depth).collect() } else { vec![max_depth] };
    let mut seed_rows: Vec<usize> = vec![0];
    let mut seed_cols: Vec<Vec<usize>> = vec![vec![0]; used.len()];
    let mut result: Option<(BayesSolution, u32, bool)> = None;
    for depth in depths {
        game.depth_below = depth - 1;
        game.estimated = false;
        let sol = if blend {
            let mut g = ModelBlend::new(&mut game, a, &model);
            bayes_double_oracle(&mut g, &seed_rows, &seed_cols)
        } else {
            bayes_double_oracle(&mut game, &seed_rows, &seed_cols)
        };
        let Some(sol) = sol else { break };
        if sol.aborted {
            // A deeper depth cut short: keep the shallower finished one. With
            // nothing finished, the partial restricted solve is the answer.
            if result.is_none() {
                result = Some((sol, 0, false));
            }
            break;
        }
        seed_rows = sol.row_support.clone();
        seed_cols = sol.col_support.clone();
        let exact = !game.estimated;
        result = Some((sol, depth, exact));
        if exact {
            break;
        }
    }
    out.truncated = match budget::tripped() {
        Some(StopReason::Deadline) => Some(Truncation::Deadline),
        Some(StopReason::ReplayBudget) => Some(Truncation::ReplayBudget),
        None => None,
    };
    let mut stats = std::mem::take(&mut game.counters);
    for wc in &game.worlds {
        stats.solver.add(&wc.stats);
    }
    out.stats = stats;
    let Some((sol, depth, exact)) = result else { return out };
    out.depth_completed = depth;
    out.exact = exact;
    out.value = Some(sol.value);
    out.converged = sol.converged;
    out.iterations = sol.iterations;
    out.exploitability = sol.exploitability;
    out.policy = sol.row.iter().map(|&(i, q)| (game.own[i].clone(), q)).collect();
    // Highest probability; ties to the earlier own action (menu order).
    let best = sol.row.iter().fold(None::<(usize, f64)>, |acc, &(i, q)| match acc {
        Some((bi, bq)) if bq > q + EPS || ((bq - q).abs() <= EPS && bi < i) => Some((bi, bq)),
        _ => Some((i, q)),
    });
    out.chosen = best.map(|(i, _)| game.own[i].clone());
    out.action_values = sol.row_values.iter().enumerate().map(|(i, &v)| (game.own[i].clone(), v)).collect();
    for (u, &k) in used.iter().enumerate() {
        out.opp_policies[k] = sol.cols[u].iter().map(|&(j, q)| (game.worlds[u].opp[j].clone(), q)).collect();
        out.world_values[k] = sol.world_values[u];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nash::solve_zero_sum;

    struct Dense {
        p: Vec<f64>,
        m: Vec<Vec<Vec<f64>>>,
        calls: usize,
    }

    impl BayesGame for Dense {
        fn worlds(&self) -> usize {
            self.m.len()
        }
        fn weight(&self, w: usize) -> f64 {
            self.p[w]
        }
        fn rows(&self) -> usize {
            self.m[0].len()
        }
        fn cols(&self, w: usize) -> usize {
            self.m[w][0].len()
        }
        fn payoff(&mut self, w: usize, i: usize, j: usize) -> f64 {
            self.calls += 1;
            self.m[w][i][j]
        }
    }

    /// The Bayesian game as one matrix game: the column player's pure
    /// strategies are tuples (one column per world).
    fn brute_force(p: &[f64], m: &[Vec<Vec<f64>>]) -> f64 {
        let rows = m[0].len();
        let mut tuples: Vec<Vec<usize>> = vec![vec![]];
        for mw in m {
            tuples = tuples.into_iter().flat_map(|t| (0..mw[0].len()).map(move |j| { let mut u = t.clone(); u.push(j); u })).collect();
        }
        let mat: Vec<Vec<f64>> = (0..rows).map(|i| tuples.iter().map(|t| t.iter().enumerate().map(|(w, &j)| p[w] * m[w][i][j]).sum()).collect()).collect();
        solve_zero_sum(&mat).unwrap().value
    }

    fn lcg(seed: &mut u64) -> f64 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((*seed >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    }

    #[test]
    fn one_world_is_the_matrix_game() {
        let mut seed = 7u64;
        for _ in 0..50 {
            let (r, c) = (1 + (lcg(&mut seed).abs() * 6.0) as usize, 1 + (lcg(&mut seed).abs() * 6.0) as usize);
            let m: Vec<Vec<f64>> = (0..r).map(|_| (0..c).map(|_| lcg(&mut seed)).collect()).collect();
            let lp = solve_bayes_lp(&[1.0], &[m.clone()]).unwrap();
            let ns = solve_zero_sum(&m).unwrap();
            assert!((lp.value - ns.value).abs() < 1e-9, "{} vs {}", lp.value, ns.value);
        }
    }

    #[test]
    fn lp_matches_brute_force_and_is_unexploitable() {
        let mut seed = 11u64;
        for case in 0..60 {
            let nw = 1 + case % 3;
            let r = 1 + (lcg(&mut seed).abs() * 5.0) as usize;
            let m: Vec<Vec<Vec<f64>>> = (0..nw)
                .map(|_| {
                    let c = 1 + (lcg(&mut seed).abs() * 4.0) as usize;
                    (0..r).map(|_| (0..c).map(|_| lcg(&mut seed)).collect()).collect()
                })
                .collect();
            let raw: Vec<f64> = (0..nw).map(|_| 0.1 + lcg(&mut seed).abs()).collect();
            let s: f64 = raw.iter().sum();
            let p: Vec<f64> = raw.iter().map(|x| x / s).collect();
            let lp = solve_bayes_lp(&p, &m).unwrap();
            let bf = brute_force(&p, &m);
            assert!((lp.value - bf).abs() < 1e-8, "case {case}: lp {} brute {}", lp.value, bf);
            // Exploitability of the LP strategies is 0: no row beats the
            // value against the dual column strategies, and no world's
            // column beats its part against x.
            for i in 0..r {
                let u: f64 = (0..nw).map(|w| p[w] * (0..m[w][0].len()).map(|j| lp.cols[w][j] * m[w][i][j]).sum::<f64>()).sum();
                assert!(u <= lp.value + 1e-8, "case {case}: row {i} gets {u} > {}", lp.value);
            }
            // DO reaches the same value lazily.
            let mut g = Dense { p: p.clone(), m: m.clone(), calls: 0 };
            let d = bayes_double_oracle(&mut g, &[0], &[]).unwrap();
            assert!(d.converged);
            assert!((d.value - bf).abs() < 1e-8, "case {case}: do {} brute {}", d.value, bf);
            assert!(d.exploitability.unwrap() < 1e-8, "case {case}: exploitability {:?}", d.exploitability);
        }
    }

    /// [`crate::worlds`]' rule: solve each world as if we knew it, score our
    /// rows against those worlds' equilibrium columns, play the argmax.
    /// Against an opponent who knows the world and replies to what we
    /// actually play, that pick is often worse than the best pure row of the
    /// Bayesian game, and never better than the Bayesian maximin.
    #[test]
    fn averaging_per_world_equilibria_is_exploitable() {
        let mut seed = 23u64;
        let (mut worse, mut worst_gap, n) = (0, 0.0f64, 300);
        for _ in 0..n {
            let p = vec![0.5, 0.5];
            let m: Vec<Vec<Vec<f64>>> = (0..2).map(|_| (0..3).map(|_| (0..3).map(|_| lcg(&mut seed)).collect()).collect()).collect();
            let lp = solve_bayes_lp(&p, &m).unwrap();
            let ys: Vec<Vec<f64>> = m.iter().map(|mw| solve_zero_sum(mw).unwrap().col_strategy).collect();
            let score: Vec<f64> = (0..3).map(|i| (0..2).map(|w| p[w] * (0..3).map(|j| ys[w][j] * m[w][i][j]).sum::<f64>()).sum()).collect();
            let br = |i: usize| -> f64 { (0..2).map(|w| p[w] * m[w][i].iter().copied().fold(f64::INFINITY, f64::min)).sum() };
            let avg_pick = br(argmax(&score));
            let best_pure = (0..3).map(br).fold(f64::NEG_INFINITY, f64::max);
            assert!(avg_pick <= lp.value + 1e-9 && best_pure <= lp.value + 1e-9);
            if avg_pick < best_pure - 1e-6 {
                worse += 1;
                worst_gap = worst_gap.max(best_pure - avg_pick);
            }
        }
        eprintln!("averaging pick worse than the best pure Bayesian row in {worse}/{n} games, by up to {worst_gap:.3}");
        assert!(worse >= n / 20, "only {worse}/{n}");
    }

    /// Matching pennies where the opponent's payoff depends on the world:
    /// the opponent must mix in one world and not the other, and our
    /// strategy must account for both. Brute force agrees and nobody can
    /// gain by deviating.
    #[test]
    fn worlds_disagree_on_the_best_reply() {
        let w1 = vec![vec![1.0, -1.0], vec![-1.0, 1.0]];
        let w2 = vec![vec![0.5, 0.5], vec![-1.0, -1.0]];
        for p0 in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let p = vec![p0, 1.0 - p0];
            let m = vec![w1.clone(), w2.clone()];
            let lp = solve_bayes_lp(&p, &m).unwrap();
            assert!((lp.value - brute_force(&p, &m)).abs() < 1e-9);
            // Row 0 is always better in world 2, so the more weight on
            // world 2, the more row 0.
            let mut g = Dense { p: p.clone(), m: m.clone(), calls: 0 };
            let d = bayes_double_oracle(&mut g, &[1], &[vec![1], vec![1]]).unwrap();
            assert!((d.value - lp.value).abs() < 1e-9);
            assert!(d.exploitability.unwrap() < 1e-9);
        }
    }

    /// A real two-world 4x4 restricted game (two 2v2 fixtures, depth 1) on
    /// which a 1e-12 pivot corrupted the tableau.
    #[test]
    fn degenerate_real_game_regression() {
        let m = vec![
            vec![vec![-0.018806678132341006, -0.043243243243243246, -0.018918918918918948, -0.018918918918918948], vec![0.0, -0.043243243243243246, 0.0, 0.09463276836158191], vec![-0.02751485279575132, -0.043243243243243246, -0.7474469821913471, -0.7474469821913471], vec![0.0, -0.043243243243243246, 0.0, -0.13015129475960205]],
            vec![vec![-0.03576658269431833, -0.058108108108108125, -0.03378378378378377, -0.03378378378378377], vec![0.0, -0.019714370859409032, 0.0, 0.11016949152542371], vec![-0.03162557814945412, -0.01913196495505671, -0.7474469821913471, -0.7474469821913471], vec![0.0, -0.01913196495505671, 0.0, -0.11461457159576022]],
        ];
        let p = [0.5, 0.5];
        let lp = solve_bayes_lp(&p, &m).unwrap();
        assert!((lp.value - brute_force(&p, &m)).abs() < 1e-9, "{}", lp.value);
        assert!((lp.value - -0.031310980114470595).abs() < 1e-9);
    }

    /// Degenerate games (few distinct payoffs, many ties) against brute force.
    #[test]
    fn degenerate_games_match_brute_force() {
        let mut seed = 5u64;
        let vals = [-1.0, -0.5, 0.0, 0.0, 0.25, 0.5, 1.0];
        for case in 0..300 {
            let nw = 1 + case % 3;
            let r = 1 + (lcg(&mut seed).abs() * 6.0) as usize;
            let m: Vec<Vec<Vec<f64>>> = (0..nw)
                .map(|_| {
                    let c = 1 + (lcg(&mut seed).abs() * 4.0) as usize;
                    (0..r).map(|_| (0..c).map(|_| vals[((lcg(&mut seed).abs() * 7.0) as usize).min(6)]).collect()).collect()
                })
                .collect();
            let raw: Vec<f64> = (0..nw).map(|_| 0.05 + lcg(&mut seed).abs()).collect();
            let s: f64 = raw.iter().sum();
            let p: Vec<f64> = raw.iter().map(|x| x / s).collect();
            let lp = solve_bayes_lp(&p, &m).unwrap_or_else(|| panic!("case {case} failed"));
            assert!((lp.value - brute_force(&p, &m)).abs() < 1e-7, "case {case}");
        }
    }

    #[test]
    fn double_oracle_is_lazy_on_a_wide_dominated_game() {
        // 40 columns per world, only one ever worth playing: DO must not
        // fill the restricted matrix beyond a few columns.
        let n = 40;
        let mk = |good: usize| -> Vec<Vec<f64>> {
            (0..3).map(|i| (0..n).map(|j| if j == good { -0.5 + 0.1 * i as f64 } else { 0.9 }).collect()).collect()
        };
        let mut g = Dense { p: vec![0.5, 0.5], m: vec![mk(7), mk(31)], calls: 0 };
        let d = bayes_double_oracle(&mut g, &[0], &[]).unwrap();
        assert!(d.converged);
        assert!((d.value - -0.3).abs() < 1e-9, "value {}", d.value);
        assert!(d.col_support.iter().all(|c| c.len() <= 2), "{:?}", d.col_support);
        assert!(g.calls < 3 * 2 * n + 20, "calls {}", g.calls);
    }

    /// The blended solve equals the plain solve of the explicitly blended
    /// matrices, with the model's missing mass left to the equilibrium part.
    #[test]
    fn model_blend_is_the_blended_matrix_game() {
        let mut x = 7u64;
        let mut rnd = || {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (x >> 33) as f64 / (1u64 << 31) as f64
        };
        for _ in 0..40 {
            let m: Vec<Vec<Vec<f64>>> = (0..2).map(|_| (0..4).map(|_| (0..5).map(|_| 2.0 * rnd() - 1.0).collect()).collect()).collect();
            let model = vec![vec![(1, 0.7), (3, 0.3)], vec![(0, 0.6)]];
            let mass = [1.0, 0.6];
            for a in [0.25, 0.5, 1.0] {
                let avg = |w: usize, i: usize| -> f64 { model[w].iter().map(|&(j, q): &(usize, f64)| q * m[w][i][j]).sum() };
                let mixed: Vec<Vec<Vec<f64>>> = (0..2)
                    .map(|w| (0..4).map(|i| (0..5).map(|j| a * avg(w, i) + (1.0 - a * mass[w]) * m[w][i][j]).collect()).collect())
                    .collect();
                let p = vec![0.6, 0.4];
                let mut d = Dense { p: p.clone(), m: m.clone(), calls: 0 };
                let mut g = ModelBlend::new(&mut d, a, &model);
                let s = bayes_double_oracle(&mut g, &[0], &[vec![0], vec![0]]).unwrap();
                assert!(s.converged);
                assert!((s.value - solve_bayes_lp(&p, &mixed).unwrap().value).abs() < 1e-6);
                assert!(d.calls <= 40, "each cell is read once");
            }
        }
    }
}
