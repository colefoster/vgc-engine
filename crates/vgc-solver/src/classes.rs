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
//! rolls in one segment can end the turn in different buckets. In the census
//! (`examples/chance_census.rs`) that frontier differed from the full cross
//! product on 92 of 1,320 real-position cells and 20 of 232 generated 2v2
//! cells.
//!
//! This module enumerates damaging hits by **interval classes that are
//! verified, not assumed**:
//!
//! 1. Each damage roll is grouped with the same hit's crit and accuracy draws
//!    into one *chain* whose values are ordered by damage dealt: miss, the 16
//!    non-crit rolls, the 16 crit rolls. Every other site (secondaries,
//!    ranges, ties, gates) keeps its raw outcomes.
//! 2. Chains are refined separately in each *context*: each combination of
//!    the other sites' outcomes. Within a context every chain starts as one
//!    interval; a *box* is one interval per chain, and every box's corners
//!    (each interval's two ends) are replayed. A box whose corners all reach
//!    the same canonical state is one outcome carrying its whole mass.
//! 3. A box whose corners disagree has an edge (two corners differing at one
//!    chain) with different states. That interval is bisected in the edge's
//!    context and cut where the state changes. Repeat until every box is
//!    uniform. Worst case this is the full cross product.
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
//! module picks the same combo and replays it,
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

/// One recorded draw (a `per_site` entry): its key and raw outcomes, in the
/// full enumerator's order (all 16 rolls for a damage draw).
struct Atom {
    key: RngKey,
    vals: Vec<(RngEvent, u32, u32)>,
}

impl Atom {
    fn new(key: RngKey, space: DrawSpace, drawn: RngEvent) -> Self {
        let vals = match space {
            DrawSpace::UniformDamage { .. } => (0..16u8).map(|r| (RngEvent::DamageRoll(r), 1, 16)).collect(),
            _ => expand(space, drawn, LOSSLESS),
        };
        Atom { key, vals }
    }
    fn w(&self, v: u16) -> f64 {
        let (_, n, d) = self.vals[v as usize];
        n as f64 / d as f64
    }
    /// Highest-weight value, lowest index on ties.
    fn modal(&self) -> u16 {
        (0..self.vals.len() as u16).fold(0, |b, v| if self.w(v) > self.w(b) { v } else { b })
    }
}

/// An enumerated dimension: one atom, or one hit's chain of atoms
/// (accuracy → crit → damage roll) whose values are ordered by the damage
/// dealt: miss, then the 16 non-crit rolls, then the 16 crit rolls. Each
/// value assigns every atom of the site (an unused atom gets its modal value,
/// as the full enumerator's representative would).
#[derive(Clone)]
struct Site {
    /// Atom indices, ascending.
    atoms: Vec<usize>,
    /// Per value: one atom value index per `atoms` entry, its probability
    /// mass (unused atoms summed out), and its prior as one full-enumerator
    /// combo (every atom's weight; picks the representative).
    vals: Vec<(Vec<u16>, f64, f64)>,
    /// Interval starts, ascending, `starts[0] == 0`. For a site with no
    /// damage order to exploit, every value is its own interval.
    starts: Vec<u16>,
    /// One past the last interval's end (`vals.len()` unless pinned).
    hi: u16,
    /// A hit chain (intervals are refined); otherwise every value is its own
    /// interval.
    chain: bool,
}

impl Site {
    fn single(a: usize, atom: &Atom) -> Self {
        let n = atom.vals.len() as u16;
        Site { atoms: vec![a], vals: (0..n).map(|v| (vec![v], atom.w(v), atom.w(v))).collect(), starts: (0..n).collect(), hi: n, chain: false }
    }

    /// A hit chain. `acc` and `crit` are optional; `dmg` is a damage atom.
    fn chain(acc: Option<usize>, crit: Option<usize>, dmg: usize, atoms: &[Atom]) -> Self {
        let mut idx: Vec<usize> = acc.into_iter().chain(crit).chain(std::iter::once(dmg)).collect();
        idx.sort_unstable();
        let slot = |a: usize| idx.iter().position(|&x| x == a).unwrap();
        let mut vals = Vec::new();
        let mut push = |set: &[(usize, u16)]| {
            let mut v: Vec<u16> = idx.iter().map(|&a| atoms[a].modal()).collect();
            for &(a, x) in set {
                v[slot(a)] = x;
            }
            // Weight as the product in atom order (as the full enumerator multiplies).
            let mass = idx.iter().zip(&v).fold(1.0f64, |p, (&a, &x)| if set.iter().any(|s| s.0 == a) { p * atoms[a].w(x) } else { p });
            let prior = idx.iter().zip(&v).fold(1.0f64, |p, (&a, &x)| p * atoms[a].w(x));
            vals.push((v, mass, prior));
        };
        // Accuracy: value 0 = hit (roll <= threshold), 1 = miss; a 1-value
        // accuracy site always hits.
        let hit_miss = acc.filter(|&a| atoms[a].vals.len() == 2);
        if let Some(a) = hit_miss {
            push(&[(a, 1)]);
        }
        // Crit: value 0 = crit, 1 = no crit (expand order).
        let crits: Vec<Option<u16>> = match crit {
            Some(c) if atoms[c].vals.len() == 2 => vec![Some(1), Some(0)],
            _ => vec![None],
        };
        for c in crits {
            for r in 0..16u16 {
                let mut set = vec![(dmg, r)];
                if let Some(a) = acc { set.push((a, 0)); }
                if let (Some(ci), Some(cv)) = (crit, c) { set.push((ci, cv)); }
                set.sort_unstable();
                push(&set);
            }
        }
        let hi = vals.len() as u16;
        Site { atoms: idx, vals, starts: vec![0], hi, chain: true }
    }

    fn end(&self, j: usize) -> u16 {
        self.starts.get(j + 1).map_or(self.hi, |s| *s) - 1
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

    /// This site restricted to value `v` (one interval `[v, v]`).
    fn pinned(&self, v: u16) -> Self {
        Site { starts: vec![v], hi: v + 1, ..self.clone() }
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

    /// The interval's representative: highest weight, then first in the full
    /// enumerator's odometer order (last atom most significant).
    fn modal_in(&self, lo: u16, hi: u16) -> u16 {
        (lo..=hi).fold(lo, |b, v| {
            let (wv, wb) = (self.vals[v as usize].2, self.vals[b as usize].2);
            if wv > wb || (wv == wb && odometer_before(&self.vals[v as usize].0, &self.vals[b as usize].0)) { v } else { b }
        })
    }
}

/// Group the atoms into sites: each damage draw with the crit and accuracy
/// draws of the same hit (same turn, actor, target and move; the k-th of
/// each in draw order, when the counts line up), everything else alone.
fn build_sites(atoms: &[Atom]) -> Vec<Site> {
    use vgc_engine_core::RngDecision as D;
    type Base = (u32, vgc_engine_core::SlotRef, vgc_engine_core::SlotRef, u16);
    let mut by_base: HashMap<Base, [Vec<usize>; 3]> = HashMap::new();
    for (i, a) in atoms.iter().enumerate() {
        let k = a.key;
        let slot = match k.decision {
            D::Accuracy => 0,
            D::Crit => 1,
            D::Damage => 2,
            _ => continue,
        };
        by_base.entry((k.turn, k.actor, k.target, k.move_id)).or_default()[slot].push(i);
    }
    let mut taken = vec![false; atoms.len()];
    let mut sites = Vec::new();
    for [acc, crit, dmg] in by_base.values() {
        if dmg.is_empty() {
            continue;
        }
        let with_acc = acc.len() == dmg.len();
        let with_crit = crit.len() == dmg.len();
        for (k, &d) in dmg.iter().enumerate() {
            let a = with_acc.then(|| acc[k]);
            let c = with_crit.then(|| crit[k]);
            for x in a.into_iter().chain(c).chain(std::iter::once(d)) {
                taken[x] = true;
            }
            sites.push(Site::chain(a, c, d, atoms));
        }
    }
    for (i, a) in atoms.iter().enumerate() {
        if !taken[i] {
            sites.push(Site::single(i, a));
        }
    }
    sites.sort_by_key(|s| s.atoms[0]);
    sites
}

/// Replays on the classed path, given the sites a record pass found: the
/// product of each site's interval endpoints. What the PR-L auto-lossy check
/// should compare to its threshold when classes are on.
pub(crate) fn initial_corner_count(log: &[(RngKey, DrawSpace, RngEvent)]) -> u64 {
    let atoms: Vec<Atom> = log.iter().map(|&(k, s, d)| Atom::new(k, s, d)).collect();
    build_sites(&atoms).iter().map(|s| s.endpoints().len() as u64).fold(1u64, |a, n| a.saturating_mul(n))
}

/// Atom-level value indices of a site-level combo.
fn atom_combo(atoms: &[Atom], sites: &[Site], combo: &[u16]) -> Vec<u16> {
    let mut out = vec![0u16; atoms.len()];
    for (s, &v) in sites.iter().zip(combo) {
        for (&a, &x) in s.atoms.iter().zip(&s.vals[v as usize].0) {
            out[a] = x;
        }
    }
    out
}

fn table(atoms: &[Atom], ac: &[u16]) -> HashMap<RngKey, VecDeque<RngEvent>> {
    let mut t: HashMap<RngKey, VecDeque<RngEvent>> = HashMap::new();
    for (a, &v) in atoms.iter().zip(ac) {
        t.entry(a.key).or_default().push_back(a.vals[v as usize].0);
    }
    t
}

struct Replay {
    hash: u64,
    misses: Vec<RecordedDraw>,
}

fn replay(base: &Battle, p1: &[Choice], p2: &[Choice], seed: u64, atoms: &[Atom], sites: &[Site], combo: &[u16]) -> Option<Replay> {
    if budget::tick() {
        return None;
    }
    let mut b = base.clone();
    b.set_rng(Rng::oracle_keyed(table(atoms, &atom_combo(atoms, sites, combo)), seed));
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
    let mut atoms: Vec<Atom> = per_site.iter().map(|&(k, s, d)| Atom::new(k, s, d)).collect();
    let mut lazy_iterations = 0u32;
    'sites: loop {
        let sites = build_sites(&atoms);
        // Chains are refined separately in every context: each combination
        // of the other (few-valued) sites' outcomes. A cut one context needs
        // (a KO threshold that exists only when the tie goes one way) then
        // does not multiply the grid of every other context.
        let flat: Vec<usize> = (0..sites.len()).filter(|&i| !sites[i].chain).collect();
        // combo -> state hash, shared by every context.
        let mut memo: HashMap<Vec<u16>, u64> = HashMap::new();
        let mut misses: Vec<Vec<RecordedDraw>> = Vec::new();
        let mut unmatched_total = 0u32;
        let mut states: States = HashMap::new();
        let mut spent = 0u64;
        let mut fpos = vec![0usize; flat.len()];
        loop {
            let mut local: Vec<Site> = sites.clone();
            for (k, &i) in flat.iter().enumerate() {
                local[i] = sites[i].pinned(fpos[k] as u16);
            }
            let can_extend = lazy_iterations < MAX_LAZY_ITERATIONS;
            match refine(base, p1, p2, seed, &atoms, &mut local, &mut memo, &mut misses, &mut unmatched_total, &mut spent, max_combinations, can_extend) {
                Refined::Done => {}
                Refined::Aborted => return Ok(OutcomeFrontier::aborted()),
                Refined::Over(n) => return Err(n),
            }
            // A combo read a site the record pass never saw: extend the atom
            // list (as the flat path does) and start over.
            if !misses.is_empty() && can_extend {
                let new_sites = discover_new_sites(&[], &misses, LOSSLESS);
                if !new_sites.is_empty() {
                    atoms.extend(new_sites.into_iter().map(|(k, _, s, d)| Atom::new(k, s, d)));
                    lazy_iterations += 1;
                    continue 'sites;
                }
            }
            collect_boxes(&atoms, &local, &memo, &mut states);
            if !odometer(&mut fpos, |k| sites[flat[k]].vals.len()) {
                break;
            }
        }
        let raw_combos = memo.len();
        return Ok(build_frontier(base, p1, p2, seed, &atoms, states, raw_combos, unmatched_total, lazy_iterations)
            .unwrap_or_else(OutcomeFrontier::aborted));
    }
}

enum Refined {
    Done,
    Aborted,
    Over(u64),
}

/// Replay every box corner of `sites`, then cut disagreeing intervals until
/// every box is uniform (or, while `can_extend`, a site the record pass
/// missed shows up: the caller extends the atoms and restarts). `spent`
/// accumulates corner grids against `max_combinations`.
#[allow(clippy::too_many_arguments)]
fn refine(
    base: &Battle,
    p1: &[Choice],
    p2: &[Choice],
    seed: u64,
    atoms: &[Atom],
    sites: &mut [Site],
    memo: &mut HashMap<Vec<u16>, u64>,
    misses: &mut Vec<Vec<RecordedDraw>>,
    unmatched_total: &mut u32,
    spent: &mut u64,
    max_combinations: Option<u64>,
    can_extend: bool,
) -> Refined {
    let mut counted = 0u64;
    loop {
        let eps: Vec<Vec<u16>> = sites.iter().map(Site::endpoints).collect();
        let grid = eps.iter().fold(1u64, |a, e| a.saturating_mul(e.len() as u64));
        // Charge only this context's growth since its last round.
        *spent = spent.saturating_add(grid.saturating_sub(counted));
        counted = grid;
        if max_combinations.is_some_and(|l| *spent > l) {
            return Refined::Over(*spent);
        }
        // 1. Replay every corner of every box.
        let mut pos = vec![0usize; sites.len()];
        loop {
            let combo: Vec<u16> = pos.iter().zip(&eps).map(|(&p, e)| e[p]).collect();
            if !memo.contains_key(&combo) {
                let Some(r) = replay(base, p1, p2, seed, atoms, sites, &combo) else {
                    return Refined::Aborted;
                };
                if !r.misses.is_empty() {
                    *unmatched_total += r.misses.len() as u32;
                    misses.push(r.misses);
                }
                memo.insert(combo, r.hash);
            }
            if !odometer(&mut pos, |k| eps[k].len()) {
                break;
            }
        }
        // 2. Unseen sites: let the caller extend the atoms first.
        if can_extend && !misses.is_empty() {
            return Refined::Done;
        }
        // 3. Verify every box; probe and cut the ones that disagree.
        let cuts = disagreeing_edges(sites, memo);
        if cuts.is_empty() {
            return Refined::Done;
        }
        let mut refined = false;
        for (i, ctx) in cuts {
            let (lo, hi) = {
                let j = sites[i].starts.partition_point(|&s| s <= ctx[i]) - 1;
                (sites[i].starts[j], sites[i].end(j))
            };
            // Find where the state changes along [lo, hi] in this context by
            // bisection (equal ends => constant, the same monotone argument
            // the box check rests on), and cut there.
            let mut stack = vec![(lo, hi)];
            while let Some((a, b)) = stack.pop() {
                let mut at = |v: u16, memo: &mut HashMap<Vec<u16>, u64>, misses: &mut Vec<Vec<RecordedDraw>>| -> Option<u64> {
                    let mut combo = ctx.clone();
                    combo[i] = v;
                    if let Some(&h) = memo.get(&combo) {
                        return Some(h);
                    }
                    let r = replay(base, p1, p2, seed, atoms, sites, &combo)?;
                    bump(|s| s.probes += 1);
                    if !r.misses.is_empty() {
                        misses.push(r.misses);
                    }
                    memo.insert(combo, r.hash);
                    Some(r.hash)
                };
                let (Some(ha), Some(hb)) = (at(a, memo, misses), at(b, memo, misses)) else {
                    return Refined::Aborted;
                };
                if ha == hb || b == a {
                    continue;
                }
                if b == a + 1 {
                    if sites[i].cut(b) {
                        refined = true;
                        bump(|s| s.refinements += 1);
                    }
                    continue;
                }
                let m = a + (b - a) / 2;
                stack.push((m, b));
                stack.push((a, m));
            }
        }
        if (can_extend && !misses.is_empty()) || !refined {
            // Unseen sites (caller extends), or out of lazy iterations with
            // a site still unmatched: the edge cannot be resolved by cutting;
            // accept as is (the flat path reports the same leak through
            // `unmatched_total`).
            return Refined::Done;
        }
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

/// hash -> (mass, representative prior, representative atom combo).
type States = HashMap<u64, (f64, f64, Vec<u16>)>;

/// Add every (uniform) box of `sites` to `states`: its mass, and the full
/// enumerator's representative (highest-prior combo, earliest in its
/// odometer order on ties).
fn collect_boxes(atoms: &[Atom], sites: &[Site], memo: &HashMap<Vec<u16>, u64>, states: &mut States) {
    let mut bi = vec![0usize; sites.len()];
    loop {
        let mut mass = 1.0f64;
        let mut rep: Vec<u16> = Vec::with_capacity(sites.len());
        let mut first: Vec<u16> = Vec::with_capacity(sites.len());
        for (i, s) in sites.iter().enumerate() {
            let (lo, hi) = (s.starts[bi[i]], s.end(bi[i]));
            mass *= (lo..=hi).map(|v| s.vals[v as usize].1).sum::<f64>();
            rep.push(s.modal_in(lo, hi));
            first.push(lo);
        }
        // The box is uniform, so its first corner's state is every combo's.
        // (The representative can be interior: a miss + rolls interval whose
        // likeliest value is its lowest roll.)
        let h = memo[&first];
        let ac = atom_combo(atoms, sites, &rep);
        // The prior exactly as the full enumerator computes it.
        let prior = atoms.iter().zip(&ac).fold(1.0f64, |p, (a, &v)| p * a.w(v));
        match states.get_mut(&h) {
            None => {
                states.insert(h, (mass, prior, ac));
            }
            Some(e) => {
                e.0 += mass;
                if prior > e.1 || (prior == e.1 && odometer_before(&ac, &e.2)) {
                    e.1 = prior;
                    e.2 = ac;
                }
            }
        }
        if !odometer(&mut bi, |k| sites[k].starts.len()) {
            break;
        }
    }
}

/// One frontier entry per state, its representative replayed.
#[allow(clippy::too_many_arguments)]
fn build_frontier(
    base: &Battle,
    p1: &[Choice],
    p2: &[Choice],
    seed: u64,
    atoms: &[Atom],
    states: States,
    raw_combos: usize,
    unmatched_total: u32,
    lazy_iterations: u32,
) -> Option<OutcomeFrontier> {
    let mut outcomes = Vec::with_capacity(states.len());
    for (h, (prob, _, ac)) in states {
        if budget::tick() {
            return None;
        }
        let mut b = base.clone();
        b.set_rng(Rng::oracle_keyed(table(atoms, &ac), seed));
        let _ = b.step(p1, p2);
        bump(|s| s.replays += 1);
        debug_assert_eq!(b.canonical_hash(), h, "representative left its verified box");
        outcomes.push(Outcome { hash: h, battle: b, prob });
    }
    outcomes.sort_by_key(|o| o.hash);
    Some(OutcomeFrontier { outcomes, raw_combos, unmatched_total, lazy_iterations })
}

/// `a` comes before `b` in the flat enumerator's odometer (index 0 fastest).
fn odometer_before(a: &[u16], b: &[u16]) -> bool {
    a.iter().rev().cmp(b.iter().rev()) == std::cmp::Ordering::Less
}

/// Does the lossless enumerator take the classed path for these opts? Not
/// for a lossy collapse, and not while the engine's segments are disabled
/// (`set_ko_split_disabled`: the full-cross-product reference and `exact_hp`).
pub(crate) fn classes_apply(opts: EnumerateOpts) -> bool {
    !opts.lossy_damage_3bucket && !outcome_classes_disabled() && !vgc_engine_core::ko_split_disabled_state()
}
