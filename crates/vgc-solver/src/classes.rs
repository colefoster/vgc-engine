//! Lossless chance enumeration by verified outcome class.
//!
//! The flat enumerator replays the cross product of every draw site's raw
//! outcomes: 16 rolls per damage hit, so a 2v2 spread turn is 16^4 × crits ×
//! accuracy replays that dedup to a handful of canonical states. The engine
//! records `DamageSegments` (rolls grouped by the defender's post-hit HP
//! bucket) for simple single-hit sites, and the old path replayed one roll
//! per segment. That partition is computed from one HP snapshot at the draw
//! site, so it is wrong whenever the defender's HP changes again later in the
//! turn (Leftovers, weather / burn chip, its own Life Orb recoil, ...): two
//! rolls in one segment can end the turn in different buckets. On the census
//! cells (`examples/chance_census.rs`) 25 of 496 such frontiers differed from
//! the full cross product.
//!
//! This module enumerates damage rolls by **interval classes that are
//! verified, not assumed**:
//!
//! 1. Each damage site's 16 rolls are split into contiguous intervals (the
//!    engine's segments when present, else one interval). Every other site
//!    keeps its raw outcomes as singletons.
//! 2. A *box* is one interval per site. Every box's corners (each interval's
//!    first and last roll) are replayed. A box whose corners all reach the
//!    same canonical state is accepted as one outcome carrying the box's
//!    whole probability mass.
//! 3. A box whose corners disagree has an edge (two corners differing at one
//!    site) with different states. That site's interval is probed roll by
//!    roll in that corner's context and cut where the state changes. Repeat
//!    until every box is uniform. Worst case this is the full cross product.
//!
//! **Why corners suffice.** Damage is monotone in the roll, and everything a
//! roll feeds within a turn is monotone in the damage: HP after later fixed
//! chip / heals / hits, KOs, threshold triggers (berries, Emergency Exit,
//! Berserk, Substitute breaking), drain and Counter amounts. A threshold
//! trigger changes a hashed field (item consumed, boost, active mon, fainted),
//! so a box that straddles one has corners that differ. Each hashed field is
//! then monotone in each roll across the box, so its minimum and maximum over
//! the box are at corners: equal corners mean a constant box. This is an
//! argument about the engine, not a proof; the census and
//! `tests/outcome_classes.rs` check it frontier-for-frontier against the full
//! cross product.
//!
//! **Bit-exact representative.** A frontier entry carries one `Battle` for
//! its canonical state. The full enumerator keeps the state's highest-prior
//! combo, first in odometer order on ties ([`crate::merge_outcome`]). This
//! module picks the same combo (it is always a box corner) and replays it,
//! so the frontier equals the full one in states, masses and representative
//! battles.

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};

use vgc_engine_core::{Battle, Choice, DrawSpace, RecordedDraw, Rng, RngEvent, RngKey};

use crate::{budget, discover_new_sites, expand, EnumerateOpts, Outcome, OutcomeFrontier, MAX_LAZY_ITERATIONS};

const LOSSLESS: EnumerateOpts = EnumerateOpts { lossy_damage_3bucket: false, auto_lossy_damage_threshold: None };

thread_local! {
    static DISABLED: Cell<bool> = const { Cell::new(false) };
    static STATS: Cell<ClassStats> = const { Cell::new(ClassStats { cells: 0, replays: 0, probes: 0, refinements: 0 }) };
}

/// Turn verified outcome classes off (on by default) for this thread: the
/// lossless enumerator falls back to the flat path (segments + mutual-focus
/// tensor). For A/B measurement.
pub fn set_outcome_classes_disabled(disabled: bool) {
    DISABLED.with(|d| d.set(disabled));
}

pub fn outcome_classes_disabled() -> bool {
    DISABLED.with(|d| d.get())
}

/// Per-thread counters of the class enumerator (telemetry only).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClassStats {
    /// Cells enumerated by this module.
    pub cells: u64,
    /// `step()` replays, probes included.
    pub replays: u64,
    /// Replays spent probing a disagreeing edge.
    pub probes: u64,
    /// Intervals split.
    pub refinements: u64,
}

pub fn take_class_stats() -> ClassStats {
    STATS.with(|s| s.replace(ClassStats::default()))
}

fn bump(f: impl FnOnce(&mut ClassStats)) {
    STATS.with(|s| {
        let mut v = s.get();
        f(&mut v);
        s.set(v);
    });
}

/// One draw site: its raw outcomes (the full enumerator's expansion, in the
/// same order) and, for a damage roll, the interval partition of the rolls.
struct Site {
    key: RngKey,
    vals: Vec<(RngEvent, u32, u32)>,
    /// Interval starts, ascending, `starts[0] == 0`. Every index for a site
    /// that is not a damage roll (no order to exploit).
    starts: Vec<u16>,
}

impl Site {
    fn new(key: RngKey, space: DrawSpace, drawn: RngEvent) -> Self {
        match space {
            DrawSpace::UniformDamage { segments, .. } => {
                let vals = (0..16u8).map(|r| (RngEvent::DamageRoll(r), 1, 16)).collect();
                // The engine's segments as the initial cut points (free and
                // usually right); verification fixes them where they are not.
                let mut starts = vec![0u16];
                if let Some(seg) = segments {
                    let mut at = 0u16;
                    for &(_, n) in seg.as_slice() {
                        at += n as u16;
                        if at < 16 {
                            starts.push(at);
                        }
                    }
                }
                Site { key, vals, starts }
            }
            _ => {
                let vals = expand(space, drawn, LOSSLESS);
                let starts = (0..vals.len() as u16).collect();
                Site { key, vals, starts }
            }
        }
    }

    fn end(&self, j: usize) -> u16 {
        self.starts.get(j + 1).map_or(self.vals.len() as u16, |s| *s) - 1
    }

    /// Interval endpoints: the values whose combos are replayed.
    fn endpoints(&self) -> Vec<u16> {
        let mut e = Vec::with_capacity(self.starts.len() * 2);
        for j in 0..self.starts.len() {
            e.push(self.starts[j]);
            if self.end(j) != self.starts[j] {
                e.push(self.end(j));
            }
        }
        e
    }

    fn weight(&self, v: u16) -> f64 {
        let (_, n, d) = self.vals[v as usize];
        n as f64 / d as f64
    }

    fn cut(&mut self, at: u16) -> bool {
        match self.starts.binary_search(&at) {
            Ok(_) => false,
            Err(i) => {
                self.starts.insert(i, at);
                true
            }
        }
    }
}

/// Replays on the classed path, given the sites a record pass found: the
/// product of each site's interval endpoints. What the PR-L auto-lossy check
/// should compare to its threshold when classes are on.
pub(crate) fn initial_corner_count(log: &[(RngKey, DrawSpace, RngEvent)]) -> u64 {
    log.iter()
        .map(|&(k, s, d)| Site::new(k, s, d).endpoints().len() as u64)
        .fold(1u64, |a, n| a.saturating_mul(n))
}

struct Replay {
    hash: u64,
    misses: Vec<RecordedDraw>,
}

fn replay(base: &Battle, p1: &[Choice], p2: &[Choice], seed: u64, sites: &[Site], combo: &[u16]) -> Option<Replay> {
    if budget::tick() {
        return None;
    }
    let mut table: HashMap<RngKey, VecDeque<RngEvent>> = HashMap::new();
    for (s, &v) in sites.iter().zip(combo) {
        table.entry(s.key).or_default().push_back(s.vals[v as usize].0);
    }
    let mut b = base.clone();
    b.set_rng(Rng::oracle_keyed(table, seed));
    let _ = b.step(p1, p2);
    let misses = b.rng_mut().take_miss_log().unwrap_or_default();
    bump(|s| s.replays += 1);
    Some(Replay { hash: b.canonical_hash(), misses })
}

/// Advance a mixed-radix counter (index 0 fastest). `false` when it wraps.
fn odometer(pos: &mut [usize], radix: impl Fn(usize) -> usize) -> bool {
    for k in 0..pos.len() {
        pos[k] += 1;
        if pos[k] < radix(k) {
            return true;
        }
        pos[k] = 0;
    }
    false
}

/// Enumerate one cell's outcome frontier by verified classes. `per_site` is
/// the record pass's site list (as built by `enumerate_outcomes_bounded`).
/// `Err(n)`: the endpoint grid needs `n` replays, over `max_combinations`.
/// A tripped solve budget returns an aborted (empty) frontier.
pub(crate) fn enumerate(
    base: &Battle,
    p1: &[Choice],
    p2: &[Choice],
    seed: u64,
    per_site: &[(RngKey, DrawSpace, RngEvent)],
    max_combinations: Option<u64>,
) -> Result<OutcomeFrontier, u64> {
    bump(|s| s.cells += 1);
    let mut sites: Vec<Site> = per_site.iter().map(|&(k, s, d)| Site::new(k, s, d)).collect();
    let mut lazy_iterations = 0u32;
    'sites: loop {
        // combo -> state hash. Kept across refinement rounds: a combo's
        // replay does not depend on the partition.
        let mut memo: HashMap<Vec<u16>, u64> = HashMap::new();
        let mut misses: Vec<Vec<RecordedDraw>> = Vec::new();
        let mut unmatched_total = 0u32;
        let raw_combos;
        loop {
            let eps: Vec<Vec<u16>> = sites.iter().map(Site::endpoints).collect();
            let grid = eps.iter().fold(1u64, |a, e| a.saturating_mul(e.len() as u64));
            if max_combinations.is_some_and(|l| grid > l) {
                return Err(grid);
            }
            // 1. Replay every corner of every box.
            let mut pos = vec![0usize; sites.len()];
            loop {
                let combo: Vec<u16> = pos.iter().zip(&eps).map(|(&p, e)| e[p]).collect();
                if !memo.contains_key(&combo) {
                    let Some(r) = replay(base, p1, p2, seed, &sites, &combo) else {
                        return Ok(OutcomeFrontier::aborted());
                    };
                    if !r.misses.is_empty() {
                        unmatched_total += r.misses.len() as u32;
                        misses.push(r.misses);
                    }
                    memo.insert(combo, r.hash);
                }
                if !odometer(&mut pos, |k| eps[k].len()) {
                    break;
                }
            }
            // 2. A combo read a site the record pass never saw: extend the
            //    site list (as the flat path does) and start over.
            if !misses.is_empty() && lazy_iterations < MAX_LAZY_ITERATIONS {
                let site_list: Vec<_> = sites.iter().map(|s| (s.key, Vec::new(), DrawSpace::Crit { num: 0, denom: 1 }, RngEvent::Crit(false))).collect();
                let new_sites = discover_new_sites(&site_list, &misses, LOSSLESS);
                if !new_sites.is_empty() {
                    sites.extend(new_sites.into_iter().map(|(k, _, s, d)| Site::new(k, s, d)));
                    lazy_iterations += 1;
                    continue 'sites;
                }
            }
            // 3. Verify every box; probe and cut the ones that disagree.
            let cuts = disagreeing_edges(&sites, &memo);
            if cuts.is_empty() {
                raw_combos = memo.len();
                break;
            }
            let mut refined = false;
            for (i, ctx) in cuts {
                let (lo, hi) = {
                    let j = sites[i].starts.partition_point(|&s| s <= ctx[i]) - 1;
                    (sites[i].starts[j], sites[i].end(j))
                };
                let mut prev: Option<u64> = None;
                for v in lo..=hi {
                    let mut combo = ctx.clone();
                    combo[i] = v;
                    let h = match memo.get(&combo) {
                        Some(&h) => h,
                        None => {
                            let Some(r) = replay(base, p1, p2, seed, &sites, &combo) else {
                                return Ok(OutcomeFrontier::aborted());
                            };
                            bump(|s| s.probes += 1);
                            if !r.misses.is_empty() {
                                misses.push(r.misses);
                            }
                            memo.insert(combo, r.hash);
                            r.hash
                        }
                    };
                    if prev.is_some_and(|p| p != h) && sites[i].cut(v) {
                        refined = true;
                        bump(|s| s.refinements += 1);
                    }
                    prev = Some(h);
                }
            }
            if !misses.is_empty() && lazy_iterations < MAX_LAZY_ITERATIONS {
                continue;
            }
            if !refined {
                // Out of lazy iterations with a site still unmatched: the
                // edge cannot be resolved by cutting. Accept as is (the flat
                // path reports the same leak through `unmatched_total`).
                raw_combos = memo.len();
                break;
            }
        }
        return Ok(build_frontier(base, p1, p2, seed, &sites, &memo, raw_combos, unmatched_total, lazy_iterations)
            .unwrap_or_else(OutcomeFrontier::aborted));
    }
}

/// For every box whose corners do not all share one state: a site whose
/// flip changes the state, and the corner (full combo) to probe it from.
/// At most one edge per box.
fn disagreeing_edges(sites: &[Site], memo: &HashMap<Vec<u16>, u64>) -> Vec<(usize, Vec<u16>)> {
    let mut out = Vec::new();
    let mut bi = vec![0usize; sites.len()];
    loop {
        // Sites whose interval in this box has two endpoints.
        let dims: Vec<usize> = (0..sites.len()).filter(|&i| sites[i].end(bi[i]) != sites[i].starts[bi[i]]).collect();
        if !dims.is_empty() {
            let corner = |mask: u64| -> Vec<u16> {
                let mut c: Vec<u16> = (0..sites.len()).map(|i| sites[i].starts[bi[i]]).collect();
                for (d, &i) in dims.iter().enumerate() {
                    if mask >> d & 1 == 1 {
                        c[i] = sites[i].end(bi[i]);
                    }
                }
                c
            };
            let n = 1u64 << dims.len();
            let hashes: Vec<u64> = (0..n).map(|m| memo[&corner(m)]).collect();
            if hashes.iter().any(|&h| h != hashes[0]) {
                'edge: for m in 0..n {
                    for (d, &i) in dims.iter().enumerate() {
                        if hashes[m as usize] != hashes[(m ^ (1 << d)) as usize] {
                            out.push((i, corner(m)));
                            break 'edge;
                        }
                    }
                }
            }
        }
        if !odometer(&mut bi, |k| sites[k].starts.len()) {
            break;
        }
    }
    out
}

/// One frontier entry per state: summed box masses, and the full
/// enumerator's representative (highest-prior combo, earliest in its
/// odometer order on ties), replayed.
#[allow(clippy::too_many_arguments)]
fn build_frontier(
    base: &Battle,
    p1: &[Choice],
    p2: &[Choice],
    seed: u64,
    sites: &[Site],
    memo: &HashMap<Vec<u16>, u64>,
    raw_combos: usize,
    unmatched_total: u32,
    lazy_iterations: u32,
) -> Option<OutcomeFrontier> {
    // hash -> (mass, representative prior, representative combo)
    let mut states: HashMap<u64, (f64, f64, Vec<u16>)> = HashMap::new();
    let mut bi = vec![0usize; sites.len()];
    loop {
        let mut mass = 1.0f64;
        let mut rep: Vec<u16> = Vec::with_capacity(sites.len());
        let mut rep_prior = 1.0f64;
        for (i, s) in sites.iter().enumerate() {
            let (lo, hi) = (s.starts[bi[i]], s.end(bi[i]));
            mass *= (lo..=hi).map(|v| s.weight(v)).sum::<f64>();
            // Highest weight in the interval, lowest index on ties.
            let best = (lo..=hi).fold(lo, |b, v| if s.weight(v) > s.weight(b) { v } else { b });
            rep.push(best);
            rep_prior *= s.weight(best);
        }
        let h = memo[&rep];
        match states.get_mut(&h) {
            None => {
                states.insert(h, (mass, rep_prior, rep));
            }
            Some(e) => {
                e.0 += mass;
                if rep_prior > e.1 || (rep_prior == e.1 && odometer_before(&rep, &e.2)) {
                    e.1 = rep_prior;
                    e.2 = rep;
                }
            }
        }
        if !odometer(&mut bi, |k| sites[k].starts.len()) {
            break;
        }
    }
    let mut outcomes = Vec::with_capacity(states.len());
    for (h, (prob, _, rep)) in states {
        let mut table: HashMap<RngKey, VecDeque<RngEvent>> = HashMap::new();
        for (s, &v) in sites.iter().zip(&rep) {
            table.entry(s.key).or_default().push_back(s.vals[v as usize].0);
        }
        if budget::tick() {
            return None;
        }
        let mut b = base.clone();
        b.set_rng(Rng::oracle_keyed(table, seed));
        let _ = b.step(p1, p2);
        bump(|s| s.replays += 1);
        debug_assert_eq!(b.canonical_hash(), h, "representative left its verified box");
        outcomes.push(Outcome { hash: h, battle: b, prob });
    }
    outcomes.sort_by_key(|o| o.hash);
    Some(OutcomeFrontier { outcomes, raw_combos, unmatched_total, lazy_iterations })
}

/// `a` comes before `b` in the flat enumerator's odometer (site 0 fastest).
fn odometer_before(a: &[u16], b: &[u16]) -> bool {
    a.iter().rev().cmp(b.iter().rev()) == std::cmp::Ordering::Less
}

/// Does the lossless enumerator take the classed path for these opts? Not
/// for a lossy collapse, and not while the engine's segments are disabled
/// (`set_ko_split_disabled`: the full-cross-product reference and `exact_hp`).
pub(crate) fn classes_apply(opts: EnumerateOpts) -> bool {
    !opts.lossy_damage_3bucket && !outcome_classes_disabled() && !vgc_engine_core::ko_split_disabled_state()
}
