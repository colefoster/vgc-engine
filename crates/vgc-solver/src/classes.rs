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
use std::collections::HashMap;

use vgc_engine_core::{Battle, Choice, DrawSpace, RecordedDraw, Rng, RngEvent, RngKey};

use crate::{budget, discover_new_sites, expand, EnumerateOpts, Outcome, OutcomeFrontier, MAX_LAZY_ITERATIONS};

const LOSSLESS: EnumerateOpts = EnumerateOpts { lossy_damage_3bucket: false, auto_lossy_damage_threshold: None };

thread_local! {
    static DISABLED: Cell<bool> = const { Cell::new(false) };
    static STATS: Cell<ClassStats> = const { Cell::new(ClassStats { cells: 0, replays: 0, probes: 0, refinements: 0, pop_bomb_ten: 0 }) };
    static POP_BOMB_TEN: Cell<PopBombTen> = const { Cell::new(PopBombTen::Served) };
    static ASSUMED: Cell<u64> = const { Cell::new(0) };
}

/// Where the enumerator assumes Population Bomb hits all 10 times (Cole,
/// 2026-12-03: it is usually run with an accuracy item such as Wide Lens).
/// Under the assumption every Population Bomb accuracy check after the first
/// hits, and a Loaded Dice hit count is 10; the first check, and each hit's
/// crit and roll, are enumerated as usual. Only the enumeration changes: the
/// engine's `step()` is untouched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopBombTen {
    /// Served compressed path only (default). The lossless path stays exact.
    Served,
    /// Served and lossless paths.
    Always,
    /// Nowhere.
    Never,
}

/// Set where the Population Bomb assumption applies, for this thread.
pub fn set_pop_bomb_ten(mode: PopBombTen) {
    POP_BOMB_TEN.with(|c| c.set(mode));
}

pub fn pop_bomb_ten() -> PopBombTen {
    POP_BOMB_TEN.with(|c| c.get())
}

/// Cells enumerated under the Population Bomb assumption on this thread so
/// far (a monotone counter: diff two reads).
pub fn assumed_cells() -> u64 {
    ASSUMED.with(|c| c.get())
}

/// Pin Population Bomb's later accuracy checks to a hit and a Loaded Dice
/// hit count to 10. Returns the true probability of the pinned outcomes (1
/// when nothing was pinned); `1 - q` bounds the total-variation distance
/// between the true frontier and the assumed one.
fn assume_pop_bomb_ten(atoms: &mut [Atom]) -> f64 {
    use vgc_engine_core::{data::move_id::POPULATIONBOMB, RngDecision as D};
    let mut seen: Vec<(u32, vgc_engine_core::SlotRef, vgc_engine_core::SlotRef)> = Vec::new();
    let mut q = 1.0f64;
    for a in atoms.iter_mut() {
        let k = a.key;
        if k.move_id != POPULATIONBOMB {
            continue;
        }
        let pin = match k.decision {
            // The first check of a use stays; the rest hit (value 0 = roll
            // within the threshold).
            D::Accuracy => {
                let base = (k.turn, k.actor, k.target);
                if !seen.contains(&base) {
                    seen.push(base);
                    false
                } else {
                    a.vals.len() == 2
                }
            }
            // Loaded Dice: `10 - range(7)` hits.
            D::Range => a.vals.len() == 7,
            _ => false,
        };
        if pin {
            q *= a.w(0);
            a.vals.truncate(1);
            a.vals[0].1 = 1;
            a.vals[0].2 = 1;
        }
    }
    q
}

fn pop_bomb_ten_applies(served: bool) -> bool {
    match pop_bomb_ten() {
        PopBombTen::Always => true,
        PopBombTen::Served => served,
        PopBombTen::Never => false,
    }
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
    /// Cells where the Population Bomb assumption pinned a draw.
    pub pop_bomb_ten: u64,
}

pub fn take_class_stats() -> ClassStats {
    STATS.with(|s| s.replace(ClassStats::default()))
}

/// This thread's counters, not cleared.
pub(crate) fn class_stats() -> ClassStats {
    STATS.with(|s| s.get())
}

/// Add what another thread counted between two reads to this thread's counters.
pub(crate) fn credit(assumed: u64, after: ClassStats, before: ClassStats) {
    ASSUMED.with(|c| c.set(c.get() + assumed));
    bump(|s| {
        s.cells += after.cells - before.cells;
        s.replays += after.replays - before.replays;
        s.probes += after.probes - before.probes;
        s.refinements += after.refinements - before.refinements;
        s.pop_bomb_ten += after.pop_bomb_ten - before.pop_bomb_ten;
    });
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
    /// A damage draw's engine segment starts (rolls), when recorded.
    seg_starts: Vec<u16>,
}

impl Atom {
    fn new(key: RngKey, space: DrawSpace, drawn: RngEvent) -> Self {
        let vals = match space {
            DrawSpace::UniformDamage { .. } => (0..16u8).map(|r| (RngEvent::DamageRoll(r), 1, 16)).collect(),
            _ => expand(space, drawn, LOSSLESS),
        };
        let mut seg_starts = Vec::new();
        if let DrawSpace::UniformDamage { segments: Some(seg), .. } = space {
            let mut at = 0u16;
            for &(_, n) in seg.as_slice() {
                at += n as u16;
                if at < 16 {
                    seg_starts.push(at);
                }
            }
        }
        Atom { key, vals, seg_starts }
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
    /// Likely cut points of a chain (first value of a new state): hit after
    /// miss, crit after non-crit, the engine's segment starts in each half.
    /// They only steer the served path's bisection; every cut is still found
    /// by replay.
    hints: Vec<u16>,
}

impl Site {
    fn single(a: usize, atom: &Atom) -> Self {
        let n = atom.vals.len() as u16;
        Site { atoms: vec![a], vals: (0..n).map(|v| (vec![v], atom.w(v), atom.w(v))).collect(), starts: (0..n).collect(), hi: n, chain: false, hints: Vec::new() }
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
        let nc0 = hit_miss.is_some() as u16;
        let mut hints: Vec<u16> = Vec::new();
        if nc0 > 0 {
            hints.push(nc0);
        }
        for (h, c) in crits.into_iter().enumerate() {
            let base = nc0 + 16 * h as u16;
            if h > 0 {
                hints.push(base);
            }
            hints.extend(atoms[dmg].seg_starts.iter().map(|&s| base + s));
            for r in 0..16u16 {
                let mut set = vec![(dmg, r)];
                if let Some(a) = acc { set.push((a, 0)); }
                if let (Some(ci), Some(cv)) = (crit, c) { set.push((ci, cv)); }
                set.sort_unstable();
                push(&set);
            }
        }
        let hi = vals.len() as u16;
        hints.sort_unstable();
        Site { atoms: idx, vals, starts: vec![0], hi, chain: true, hints }
    }

    fn end(&self, j: usize) -> u16 {
        self.starts.get(j + 1).map_or(self.hi, |s| *s) - 1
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
    let sites = build_sites(&atoms);
    let groups = site_groups(&atoms, &sites);
    let mut seen: Vec<usize> = Vec::new();
    sites.iter().zip(&groups).fold(1u64, |a, (s, &g)| {
        if !s.chain {
            a.saturating_mul(s.vals.len() as u64)
        } else if seen.contains(&g) {
            a
        } else {
            seen.push(g);
            a.saturating_mul(2)
        }
    })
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

fn table(atoms: &[Atom], ac: &[u16]) -> vgc_engine_core::KeyedTable {
    let mut t = crate::keyed_table(atoms.len());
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
    b.set_rng(Rng::oracle_keyed_table(table(atoms, &atom_combo(atoms, sites, combo)), seed));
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
    let assume = pop_bomb_ten_applies(false);
    let mut assumed = false;
    'sites: loop {
        if assume && assume_pop_bomb_ten(&mut atoms) < 1.0 && !assumed {
            assumed = true;
            bump(|s| s.pop_bomb_ten += 1);
            ASSUMED.with(|c| c.set(c.get() + 1));
        }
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
            // Contexts whose corners are all memoized replay (and tick) nothing.
            if budget::check().is_some() {
                return Ok(OutcomeFrontier::aborted());
            }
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

/// Corner group of each site. All hit chains of one move use on one target
/// (a multi-hit move's hits) form one group: more damage on any of its hits
/// pushes every hashed field the same way, so a box's extremes over the group
/// are at its all-low and all-high corners and the group costs 2 corners, not
/// 2^hits. Every other site is its own group.
fn site_groups(atoms: &[Atom], sites: &[Site]) -> Vec<usize> {
    let mut bases: Vec<(u32, vgc_engine_core::SlotRef, vgc_engine_core::SlotRef, u16)> = Vec::new();
    sites
        .iter()
        .enumerate()
        .map(|(i, s)| {
            if !s.chain {
                return usize::MAX - i;
            }
            let k = atoms[s.atoms[0]].key;
            let base = (k.turn, k.actor, k.target, k.move_id);
            match bases.iter().position(|b| *b == base) {
                Some(g) => g,
                None => {
                    bases.push(base);
                    bases.len() - 1
                }
            }
        })
        .collect()
}

enum BoxCheck {
    /// Every group corner reached this state.
    Uniform(u64),
    /// Flipping site `.0` alone from combo `.1` changes the state.
    Edge(usize, Vec<u16>),
    /// `stop` asked to stop mid-box.
    Stop,
    /// The solve budget tripped.
    Abort,
}

/// Replay a box's group corners (Gray-code order over the groups); on the
/// first disagreement, walk the flipped group's sites one at a time to the
/// single site whose flip changes the state.
fn check_box(
    iv: &[(u16, u16)],
    groups: &[usize],
    look: &mut dyn FnMut(&[u16]) -> Option<u64>,
    stop: &mut dyn FnMut() -> bool,
) -> BoxCheck {
    let dims: Vec<usize> = (0..iv.len()).filter(|&i| iv[i].0 != iv[i].1).collect();
    let mut gs: Vec<usize> = Vec::new();
    for &i in &dims {
        if !gs.contains(&groups[i]) {
            gs.push(groups[i]);
        }
    }
    let corner = |mask: u64| -> Vec<u16> {
        let mut c: Vec<u16> = iv.iter().map(|&(lo, _)| lo).collect();
        for &i in &dims {
            let g = gs.iter().position(|&x| x == groups[i]).unwrap();
            if mask >> g & 1 == 1 {
                c[i] = iv[i].1;
            }
        }
        c
    };
    let Some(mut prev) = look(&corner(0)) else { return BoxCheck::Abort };
    let mut prev_mask = 0u64;
    for k in 1..(1u64 << gs.len()) {
        if stop() {
            return BoxCheck::Stop;
        }
        // Memoized corners skip `look`'s tick.
        if k % 256 == 0 && budget::check().is_some() {
            return BoxCheck::Abort;
        }
        let mask = k ^ (k >> 1);
        let Some(h) = look(&corner(mask)) else { return BoxCheck::Abort };
        if h != prev {
            let g = (mask ^ prev_mask).trailing_zeros() as usize;
            let up = mask >> g & 1 == 1;
            let mut cur = corner(prev_mask);
            let mut hc = prev;
            for &i in dims.iter().filter(|&&i| groups[i] == gs[g]) {
                let mut next = cur.clone();
                next[i] = if up { iv[i].1 } else { iv[i].0 };
                let Some(hn) = look(&next) else { return BoxCheck::Abort };
                if hn != hc {
                    return BoxCheck::Edge(i, cur);
                }
                cur = next;
                hc = hn;
            }
            unreachable!("the group flip changed the state");
        }
        prev = h;
        prev_mask = mask;
    }
    BoxCheck::Uniform(prev)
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
    let groups = site_groups(atoms, sites);
    loop {
        // 1. Check every box at its group corners; one disagreeing edge per box.
        let mut cuts: Vec<(usize, Vec<u16>)> = Vec::new();
        let mut bi = vec![0usize; sites.len()];
        loop {
            let iv: Vec<(u16, u16)> = (0..sites.len()).map(|i| (sites[i].starts[bi[i]], sites[i].end(bi[i]))).collect();
            let mut over = false;
            let mut look = |combo: &[u16]| -> Option<u64> {
                if let Some(&h) = memo.get(combo) {
                    return Some(h);
                }
                *spent += 1;
                if max_combinations.is_some_and(|l| *spent > l) {
                    over = true;
                    return None;
                }
                let r = replay(base, p1, p2, seed, atoms, sites, combo)?;
                if !r.misses.is_empty() {
                    *unmatched_total += r.misses.len() as u32;
                    misses.push(r.misses);
                }
                memo.insert(combo.to_vec(), r.hash);
                Some(r.hash)
            };
            match check_box(&iv, &groups, &mut look, &mut || false) {
                BoxCheck::Uniform(_) | BoxCheck::Stop => {}
                BoxCheck::Edge(i, ctx) => cuts.push((i, ctx)),
                BoxCheck::Abort if over => return Refined::Over(*spent),
                BoxCheck::Abort => return Refined::Aborted,
            }
            if !odometer(&mut bi, |k| sites[k].starts.len()) {
                break;
            }
        }
        // 2. Unseen sites: let the caller extend the atoms first.
        if can_extend && !misses.is_empty() {
            return Refined::Done;
        }
        // 3. Probe and cut the boxes that disagree.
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
                let at = |v: u16, memo: &mut HashMap<Vec<u16>, u64>, misses: &mut Vec<Vec<RecordedDraw>>| -> Option<u64> {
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
        b.set_rng(Rng::oracle_keyed_table(table(atoms, &ac), seed));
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

// ---------------------------------------------------------------------------
// Served (compressed) path: verified classes under a replay cap.
// ---------------------------------------------------------------------------

/// A pending box: one value interval per site, and its probability mass.
struct PBox {
    iv: Vec<(u16, u16)>,
    mass: f64,
    /// A replayed combo inside the box, if any.
    wit: Option<Vec<u16>>,
}
impl PartialEq for PBox {
    fn eq(&self, o: &Self) -> bool {
        self.mass == o.mass
    }
}
impl Eq for PBox {}
impl PartialOrd for PBox {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for PBox {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.mass.total_cmp(&o.mass)
    }
}

/// Verified outcome classes under [`crate::ChanceCompression`]'s caps: the
/// served path's chance enumeration (see `docs/solver/chance-classes.md`).
///
/// Boxes are processed heaviest first. A box's non-chain sites are split
/// into single values (no replay); a box of chain intervals is replayed at
/// its corners and, when they agree, accepted as one exact outcome. When two
/// corners differ at one chain, the box is split at that chain's cuts found
/// earlier in this cell when any fall inside it (independent hits share
/// their thresholds), else the interval is bisected in the corner's context
/// and the box split at the new cuts. Only that box is split.
///
/// It stops at `1 - mass_eps` verified mass; or past `max_combos` replays
/// once verified plus *witnessed* mass (pending boxes holding a replayed
/// combo) reaches [`crate::compress::MIN_MASS`]; or at 4 × `max_combos`.
///
/// Returns the frontier and the mass not verified. A leftover box holding a
/// replayed combo keeps its mass on that combo's state (an approximation,
/// like the legacy 3-roll representatives, but reported); the rest is
/// dropped and the frontier renormalized. Leaf values are in [−1, 1], so the
/// cell's expected payoff moves by at most 2 × the reported mass (the
/// frontier is within that mass of the full one in total variation). With no
/// cap binding the frontier equals [`enumerate`]'s in states and masses
/// (representatives can differ: the highest-prior replayed combo).
pub(crate) fn enumerate_compressed(
    base: &Battle,
    p1: &[Choice],
    p2: &[Choice],
    seed: u64,
    cc: crate::ChanceCompression,
) -> (OutcomeFrontier, f64) {
    bump(|s| s.cells += 1);
    if budget::tick() {
        return (OutcomeFrontier::aborted(), 1.0);
    }
    let mut rec = base.clone();
    rec.set_rng(Rng::recording(seed));
    let _ = rec.step(p1, p2);
    let log = rec.rng_mut().take_recording_log().expect("RNG was set to Recording above");
    if log.is_empty() {
        let h = rec.canonical_hash();
        let f = OutcomeFrontier { outcomes: vec![Outcome { hash: h, battle: rec, prob: 1.0 }], raw_combos: 1, unmatched_total: 0, lazy_iterations: 0 };
        return (f, 0.0);
    }
    let mut atoms: Vec<Atom> = log.iter().map(|d| Atom::new(d.key, d.space, d.drawn)).collect();
    let mut replays_total = 1usize;
    let mut lazy = 0u32;
    let assume = pop_bomb_ten_applies(true);
    // Probability of the pinned Population Bomb outcomes (1 = none pinned).
    let mut q = 1.0f64;
    loop {
        if assume {
            q *= assume_pop_bomb_ten(&mut atoms);
        }
        let sites = build_sites(&atoms);
        let pass = compressed_pass(base, p1, p2, seed, &atoms, &sites, cc);
        let Some(pass) = pass else {
            return (OutcomeFrontier::aborted(), 1.0);
        };
        replays_total += pass.replays;
        if !pass.misses.is_empty() && lazy < MAX_LAZY_ITERATIONS && budget::tripped().is_none() {
            let new_sites = discover_new_sites(&[], &pass.misses, LOSSLESS);
            if !new_sites.is_empty() {
                atoms.extend(new_sites.into_iter().map(|(k, _, s, d)| Atom::new(k, s, d)));
                lazy += 1;
                continue;
            }
        }
        let mut outcomes: Vec<Outcome> = pass.states.into_iter().map(|(h, (m, _, b))| Outcome { hash: h, battle: b, prob: m }).collect();
        outcomes.sort_by_key(|o| o.hash);
        // Summed in hash order, so the renormalization is deterministic.
        let kept: f64 = outcomes.iter().map(|o| o.prob).sum();
        for o in &mut outcomes {
            o.prob /= kept.max(f64::MIN_POSITIVE);
        }
        let f = OutcomeFrontier { outcomes, raw_combos: replays_total, unmatched_total: pass.unmatched, lazy_iterations: lazy };
        if q < 1.0 {
            bump(|s| s.pop_bomb_ten += 1);
            ASSUMED.with(|c| c.set(c.get() + 1));
        }
        // Reported: the unverified mass plus the probability that some pinned
        // Population Bomb draw would have gone the other way (TV bound).
        return (f, ((1.0 - pass.exact) + (1.0 - q)).clamp(0.0, 1.0));
    }
}

struct Pass {
    /// hash -> (mass, representative prior, representative battle)
    states: HashMap<u64, (f64, f64, Battle)>,
    /// Mass accepted exactly (verified boxes).
    exact: f64,
    replays: usize,
    unmatched: u32,
    misses: Vec<Vec<RecordedDraw>>,
}

/// Bisection point strictly inside `(a, b)`: at a hinted cut (either side of
/// it) when one is inside, nearest the middle; else the middle. A right hint
/// finds its cut in two replays instead of a full bisection.
fn pivot(hints: &[u16], a: u16, b: u16) -> u16 {
    let mid = a + (b - a) / 2;
    hints
        .iter()
        .flat_map(|&h| [h.wrapping_sub(1), h])
        .filter(|&m| a < m && m < b)
        .min_by_key(|&m| (m as i32 - mid as i32).abs())
        .unwrap_or(mid)
}

fn stop_rule(cc: crate::ChanceCompression, exact: f64, covered: f64, replays: usize) -> bool {
    exact >= 1.0 - cc.mass_eps - 1e-12
        || (replays >= cc.max_combos && covered >= crate::compress::MIN_MASS)
        || replays >= cc.max_combos.saturating_mul(HARD_CAP)
}

/// Hard replay cap per pass, in units of `max_combos` (the legacy
/// compressor's is 8; verified classes reach lower error with 4).
const HARD_CAP: usize = 4;

fn compressed_pass(
    base: &Battle,
    p1: &[Choice],
    p2: &[Choice],
    seed: u64,
    atoms: &[Atom],
    sites: &[Site],
    cc: crate::ChanceCompression,
) -> Option<Pass> {
    use std::collections::BinaryHeap;
    let n = sites.len();
    let mut pass = Pass { states: HashMap::new(), exact: 0.0, replays: 0, unmatched: 0, misses: Vec::new() };
    let mut memo: HashMap<Vec<u16>, u64> = HashMap::new();
    let mass_of = |iv: &[(u16, u16)]| -> f64 {
        iv.iter().zip(sites).map(|(&(lo, hi), s)| (lo..=hi).map(|v| s.vals[v as usize].1).sum::<f64>()).product()
    };
    // Pending boxes, and the mass of those holding a replayed combo (a
    // witness whose state can stand in for the box if replays run out).
    let mut heap: BinaryHeap<PBox> = BinaryHeap::new();
    let mut witnessed = 0.0f64;
    // Cuts found so far per chain: a disagreeing box is first split at the
    // ones inside it (independent chains share their cut points), and only
    // bisected when none are.
    let mut learned: Vec<Vec<u16>> = vec![Vec::new(); n];
    let groups = site_groups(atoms, sites);
    let iv0: Vec<(u16, u16)> = sites.iter().map(|s| (0, s.vals.len() as u16 - 1)).collect();
    heap.push(PBox { mass: mass_of(&iv0), iv: iv0, wit: None });
    // Replay a combo (memoized), keeping the best representative per state.
    let look = |combo: &[u16], pass: &mut Pass, memo: &mut HashMap<Vec<u16>, u64>| -> Option<u64> {
        if let Some(&h) = memo.get(combo) {
            return Some(h);
        }
        if budget::tick() {
            return None;
        }
        let ac = atom_combo(atoms, sites, combo);
        let mut b = base.clone();
        b.set_rng(Rng::oracle_keyed_table(table(atoms, &ac), seed));
        let _ = b.step(p1, p2);
        bump(|s| s.replays += 1);
        pass.replays += 1;
        pass.unmatched += b.rng().unmatched_draws().unwrap_or(0);
        let m = b.rng_mut().take_miss_log().unwrap_or_default();
        if !m.is_empty() {
            pass.misses.push(m);
        }
        let h = b.canonical_hash();
        let prior = atoms.iter().zip(&ac).fold(1.0f64, |p, (a, &v)| p * a.w(v));
        match pass.states.get_mut(&h) {
            Some(e) if prior <= e.1 => {}
            Some(e) => {
                e.1 = prior;
                e.2 = b;
            }
            None => {
                pass.states.insert(h, (0.0, prior, b));
            }
        }
        memo.insert(combo.to_vec(), h);
        Some(h)
    };
    // Stop at `1 - mass_eps` verified; or past `max_combos` replays once
    // verified + witnessed mass reaches MIN_MASS (a witnessed box stands in
    // as the legacy compressor's replayed 3-roll representative did); or at
    // `4 × max_combos`. The mass reported dropped is everything not verified.
    let done = |pass: &Pass, witnessed: f64| stop_rule(cc, pass.exact, pass.exact + witnessed, pass.replays);
    let push = |heap: &mut BinaryHeap<PBox>, witnessed: &mut f64, bx: PBox| {
        if bx.wit.is_some() {
            *witnessed += bx.mass;
        }
        heap.push(bx);
    };
    let mut pops = 0u32;
    'boxes: while let Some(bx) = heap.pop() {
        // Splitting non-chain boxes and re-checking memoized corners replay
        // nothing, so `look`'s tick never runs; a cell with many non-chain
        // sites (speed ties) spent ~1 s here past the deadline. Every 64th
        // pop: reading the clock on each one was ~14% of this loop.
        pops = pops.wrapping_add(1);
        if pops % 64 == 0 && budget::check().is_some() {
            return None;
        }
        if bx.wit.is_some() {
            witnessed -= bx.mass;
        }
        if done(&pass, witnessed) {
            push(&mut heap, &mut witnessed, bx);
            break;
        }
        // Non-chain sites: one box per value (no replay).
        if let Some(i) = (0..n).find(|&i| !sites[i].chain && bx.iv[i].0 != bx.iv[i].1) {
            for v in bx.iv[i].0..=bx.iv[i].1 {
                let mut iv = bx.iv.clone();
                iv[i] = (v, v);
                push(&mut heap, &mut witnessed, PBox { mass: mass_of(&iv), iv, wit: None });
            }
            continue;
        }
        // Group corners (see `check_box`); the first disagreement names the
        // edge. Out of replays mid-box: leave it pending, witnessed.
        let (exact0, cover0, replays0) = (pass.exact, pass.exact + witnessed + bx.mass, pass.replays);
        let spent = std::cell::Cell::new(0usize);
        let checked = {
            let mut lk = |c: &[u16]| {
                let before = pass.replays;
                let h = look(c, &mut pass, &mut memo);
                spent.set(spent.get() + pass.replays - before);
                h
            };
            check_box(&bx.iv, &groups, &mut lk, &mut || stop_rule(cc, exact0, cover0, replays0 + spent.get()))
        };
        let (i, ctx) = match checked {
            BoxCheck::Abort => return None,
            BoxCheck::Stop => {
                let wit = Some(bx.iv.iter().map(|&(lo, _)| lo).collect());
                push(&mut heap, &mut witnessed, PBox { wit, ..bx });
                break 'boxes;
            }
            BoxCheck::Uniform(h) => {
                pass.exact += bx.mass;
                pass.states.get_mut(&h).expect("replayed").0 += bx.mass;
                continue;
            }
            BoxCheck::Edge(i, ctx) => (i, ctx),
        };
        let (lo, hi) = bx.iv[i];
        let known: Vec<u16> = learned[i].iter().copied().filter(|&c| c > lo && c <= hi).collect();
        if !known.is_empty() {
            let mut start = lo;
            for &c in known.iter().chain(std::iter::once(&(hi + 1))) {
                let mut iv = bx.iv.clone();
                iv[i] = (start, c - 1);
                push(&mut heap, &mut witnessed, PBox { mass: mass_of(&iv), iv, wit: None });
                start = c;
            }
            continue;
        }
        // Bisect chain i in that corner's context; split this box at the
        // cuts. Each part's first value was replayed in that context: its
        // witness.
        let mut cuts: Vec<u16> = Vec::new();
        let mut stack = vec![(lo, hi)];
        while let Some((a, b)) = stack.pop() {
            let mut at = |v: u16| {
                let mut c = ctx.clone();
                c[i] = v;
                look(&c, &mut pass, &mut memo)
            };
            let (ha, hb) = (at(a)?, at(b)?);
            if ha == hb || b == a {
                continue;
            }
            if b == a + 1 {
                cuts.push(b);
                bump(|s| s.refinements += 1);
                continue;
            }
            let m = pivot(&sites[i].hints, a, b);
            stack.push((m, b));
            stack.push((a, m));
        }
        cuts.sort_unstable();
        for &c in &cuts {
            if let Err(p) = learned[i].binary_search(&c) {
                learned[i].insert(p, c);
            }
        }
        let mut start = lo;
        for &c in cuts.iter().chain(std::iter::once(&(hi + 1))) {
            let mut iv = bx.iv.clone();
            iv[i] = (start, c - 1);
            let mut wit = ctx.clone();
            wit[i] = start;
            push(&mut heap, &mut witnessed, PBox { mass: mass_of(&iv), iv, wit: Some(wit) });
            start = c;
        }
    }
    // Leftover boxes: a witnessed box keeps its mass on its witness's state
    // (not exact, so reported dropped); the rest is dropped.
    for (k, bx) in heap.into_iter().enumerate() {
        // O(boxes x memo): can be millions of boxes left after a cell stops early.
        if k % 256 == 0 && budget::check().is_some() {
            return None;
        }
        let inside = |c: &Vec<u16>| c.iter().zip(&bx.iv).all(|(&v, &(lo, hi))| lo <= v && v <= hi);
        let h = bx.wit.as_ref().and_then(|w| memo.get(w)).or_else(|| memo.iter().filter(|(c, _)| inside(c)).min_by(|a, b| a.0.cmp(b.0)).map(|(_, h)| h));
        if let Some(h) = h {
            pass.states.get_mut(h).expect("replayed").0 += bx.mass;
        }
    }
    pass.states.retain(|_, s| s.0 > 0.0);
    Some(pass)
}
