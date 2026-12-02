//! Action-independence tensor enumeration (PR-I.2).
//!
//! Design: `docs/design/pr-i-action-independence.md`; results and the
//! soundness argument: `docs/solver/action-factoring.md`.
//!
//! The flat enumerator replays the full cross-product of a cell's draw
//! sites. When the acting slots of a turn split into groups whose draws
//! change nothing another group's draws also change or read, the frontier
//! factors:
//!
//! 1. **Per-group classes.** Group the draw sites by the gate's group of
//!    their acting slot (`RngKey::actor`, [`crate::factoring::factor_groups`]).
//!    For each group, replay the cross-product of ITS sites with every other
//!    site pinned to the recorded value, and merge the group's event tuples
//!    by the real `canonical_hash` of the result. Each merged class keeps one
//!    representative tuple and its summed mass.
//! 2. **Product.** Replay one REAL `step()` per combination of class
//!    representatives (the combined keyed draws), hash the result, and
//!    dedup with probability = ∏ class masses.
//!
//! States are never composed by hand: every frontier state is a real
//! replay. Only the probability factorization rests on independence, which
//! the gate ([`crate::factoring::classify_factorability`]) has to prove.
//! The saving is `∏ sites` replays down to `Σ group sites + ∏ classes`.
//!
//! Runtime guards (each a bail to the flat path, never a silent result):
//! - every site belongs to an acting slot (no `NO_SLOT` field / tiebreak
//!   draw) and, when the gate is on, is keyed against a slot that action can
//!   change (or none / itself);
//! - a product replay that draws a site the table lacks (a counter-factual
//!   path no group pass saw) bails;
//! - a product replay that consumes a group's draws differently from that
//!   group's own pass bails, unless the group did not act at all (it fainted
//!   first). This catches a recorded context that hid a group's effect
//!   (e.g. the recorder's KO of a slower actor);
//! - classes merge states after the whole turn; a product cell where the
//!   battle ends (so later actions and end-of-turn residuals are skipped)
//!   replays all member combinations instead of the representatives.

use std::collections::HashMap;

use vgc_engine_core::{Battle, Choice, DrawSpace, RecordedDraw, Rng, RngDecision, RngEvent, RngKey, SlotRef, NO_SLOT};

use crate::factoring::{factor_groups, FactorGroups};
use crate::{
    budget, discover_new_sites, enumerate_outcomes_with, expand, note_auto_lossy_engaged, outcome_count_lossless,
    EnumerateOpts, Outcome, OutcomeFrontier, MAX_LAZY_ITERATIONS,
};

type Site = (RngKey, Vec<(RngEvent, u32, u32)>, DrawSpace, RngEvent);

/// Why the tensor path handed a cell to the flat enumerator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactorBail {
    /// The gate refused the cell (`factorability_refusal` says why).
    Classifier,
    /// Outcome classes ([`crate::classes`]) apply to this cell: the default
    /// lossless path already enumerates it by verified class, so factoring
    /// (defined over per-site segment expansions) defers to it.
    Classes,
    /// A draw with no acting slot (tiebreak shuffle, field / residual draw).
    Unattributed,
    /// A draw the gate does not model (not accuracy / crit / damage of the
    /// actor against its declared target).
    SiteShape,
    /// All draws belong to one actor: factoring saves nothing.
    SingleGroup,
    /// `∏ classes` would not be cheaper than the flat cross product.
    NotSmaller,
    /// A product replay drew a site no group pass recorded.
    CrossGroupSite,
    /// A product replay consumed a group's draws differently from its pass.
    ConsumptionMismatch,
    /// The lazy re-record loop hit [`MAX_LAZY_ITERATIONS`].
    LazyCap,
    /// The solve budget tripped mid-enumeration.
    Budget,
}

impl FactorBail {
    pub fn as_str(self) -> &'static str {
        match self {
            FactorBail::Classifier => "classifier",
            FactorBail::Classes => "classes",
            FactorBail::Unattributed => "unattributed",
            FactorBail::SiteShape => "site_shape",
            FactorBail::SingleGroup => "single_group",
            FactorBail::NotSmaller => "not_smaller",
            FactorBail::CrossGroupSite => "cross_group_site",
            FactorBail::ConsumptionMismatch => "consumption_mismatch",
            FactorBail::LazyCap => "lazy_cap",
            FactorBail::Budget => "budget",
        }
    }
}

/// Diagnostics for one factored enumeration.
#[derive(Debug, Clone, Default)]
pub struct FactorReport {
    /// `None` = the tensor produced the frontier.
    pub bail: Option<FactorBail>,
    /// Actor groups (after lazy re-record).
    pub groups: usize,
    /// Replays spent on the per-group passes (all lazy iterations).
    pub group_replays: usize,
    /// Classes per group in the final pass.
    pub classes: Vec<usize>,
    /// Replays spent on the class product.
    pub product_replays: usize,
    /// `∏` site outcome counts of the final site list (what the flat pass
    /// over the same sites would replay), saturating.
    pub flat_combos: u64,
    /// Product cells replayed member by member (the battle ended there).
    pub expanded_cells: usize,
}

impl FactorReport {
    /// Every replay the tensor path made (record pass excluded).
    pub fn replays(&self) -> usize {
        self.group_replays + self.product_replays
    }
}

/// [`crate::enumerate_outcomes_with`], but cells the gate splits into
/// independent groups are enumerated as a tensor of per-group classes. Any bail
/// falls back to the flat enumerator, so the result is always a full
/// frontier. The tensor works over the per-site expansions (`expand`: damage
/// segments), so it engages only where outcome classes do not apply (classes
/// disabled, or a lossy damage collapse); with classes on it defers to them.
pub fn enumerate_outcomes_factored(
    base: &Battle,
    p1_choices: &[Choice],
    p2_choices: &[Choice],
    record_seed: u64,
    opts: EnumerateOpts,
) -> OutcomeFrontier {
    enumerate_outcomes_factored_report(base, p1_choices, p2_choices, record_seed, opts).0
}

/// [`enumerate_outcomes_factored`] plus its [`FactorReport`].
pub fn enumerate_outcomes_factored_report(
    base: &Battle,
    p1_choices: &[Choice],
    p2_choices: &[Choice],
    record_seed: u64,
    opts: EnumerateOpts,
) -> (OutcomeFrontier, FactorReport) {
    let mut report = FactorReport::default();
    if crate::classes::classes_apply(opts) {
        report.bail = Some(FactorBail::Classes);
        return (enumerate_outcomes_with(base, p1_choices, p2_choices, record_seed, opts), report);
    }
    match factor_groups(base, p1_choices, p2_choices) {
        Err(_) => report.bail = Some(FactorBail::Classifier),
        Ok(g) => match tensor(base, p1_choices, p2_choices, record_seed, opts, Some(&g), &mut report) {
            Ok(f) => return (f, report),
            Err(b) => report.bail = Some(b),
        },
    }
    if report.bail == Some(FactorBail::Budget) {
        return (OutcomeFrontier::aborted(), report);
    }
    (enumerate_outcomes_with(base, p1_choices, p2_choices, record_seed, opts), report)
}

/// AUDIT ONLY: the tensor with the classifier and the site-shape check
/// switched off (the consumption / counter-factual guards stay on). Used to
/// measure how often independence actually holds and to prove the gate
/// load-bearing; never call it from a solver path.
#[doc(hidden)]
pub fn tensor_enumerate_ungated(
    base: &Battle,
    p1_choices: &[Choice],
    p2_choices: &[Choice],
    record_seed: u64,
    opts: EnumerateOpts,
) -> (Result<OutcomeFrontier, FactorBail>, FactorReport) {
    let mut report = FactorReport::default();
    let r = tensor(base, p1_choices, p2_choices, record_seed, opts, None, &mut report);
    if let Err(b) = r {
        report.bail = Some(b);
    }
    (r, report)
}

/// The draws the gate's argument covers: keyed to an acting slot, against
/// one of the slots its move can change (or no / its own slot, for the
/// actor's own participation draws), and not a tiebreak.
fn site_shape_ok(key: &RngKey, g: &FactorGroups) -> bool {
    key.decision != RngDecision::Tiebreak
        && key.actor < 4
        && g.acting & (1 << key.actor) != 0
        && (key.target == NO_SLOT || key.target == key.actor || (key.target < 4 && g.targets[key.actor as usize] & (1 << key.target) != 0))
}

/// One merged class of a group's event tuples.
struct Class {
    /// Events at the group's site indices (positional).
    events: Vec<RngEvent>,
    /// Summed prior mass of the tuples that hashed here.
    prob: f64,
    /// Largest single-tuple prior in the class (representative choice).
    best: f64,
    /// The group's leftover draws after the representative's pass replay.
    leftovers: Vec<(usize, usize)>,
    /// Every tuple merged here, with its prior.
    members: Vec<(Vec<RngEvent>, f64)>,
    /// The pass replays ended the battle.
    terminal: bool,
}

/// Leftover (unconsumed) draw count per group site key, as
/// `(group-local key index, count)`, sorted.
fn group_leftovers(rng: &Rng, keys: &[RngKey]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = rng
        .keyed_leftovers()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(k, n)| keys.iter().position(|x| *x == k).map(|i| (i, n)))
        .collect();
    out.sort_unstable();
    out
}

fn build_table(per_site: &[Site], events: &[RngEvent]) -> vgc_engine_core::KeyedTable {
    let mut table = crate::keyed_table(per_site.len());
    for (i, (key, _, _, _)) in per_site.iter().enumerate() {
        table.entry(*key).or_default().push_back(events[i]);
    }
    table
}

/// Odometer step over `dims`; `false` when it wraps (enumeration done).
fn advance(idx: &mut [usize], dims: impl Fn(usize) -> usize) -> bool {
    for k in 0..idx.len() {
        idx[k] += 1;
        if idx[k] < dims(k) {
            return true;
        }
        idx[k] = 0;
    }
    false
}

/// The tensor itself. With the gate's split (`gates`), sites group by the
/// gate's groups and must pass [`site_shape_ok`]; without (audit), every
/// acting slot is its own group.
fn tensor(
    base: &Battle,
    p1: &[Choice],
    p2: &[Choice],
    record_seed: u64,
    opts: EnumerateOpts,
    gates: Option<&FactorGroups>,
    report: &mut FactorReport,
) -> Result<OutcomeFrontier, FactorBail> {
    // Cheap pre-check: the gate's split must have two groups with an action
    // that can draw, or there is nothing to factor.
    if let Some(g) = gates {
        let mut ids: Vec<u8> = (0..4).filter(|&s| g.acting & (1 << s) != 0).map(|s| g.group[s]).collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.len() < 2 {
            return Err(FactorBail::SingleGroup);
        }
    }
    if budget::tick() {
        return Err(FactorBail::Budget);
    }
    let mut rec = base.clone();
    rec.set_rng(Rng::recording(record_seed));
    let _ = rec.step(p1, p2);
    let initial_log = rec.rng_mut().take_recording_log().expect("RNG was set to Recording above");
    if initial_log.is_empty() {
        // No draws: the recorded path is the only outcome (as the flat
        // path's degenerate case), so return it rather than re-recording.
        let hash = rec.canonical_hash();
        return Ok(OutcomeFrontier { outcomes: vec![Outcome { hash, battle: rec, prob: 1.0 }], raw_combos: 1, unmatched_total: 0, lazy_iterations: 0 });
    }

    // Same auto-lossy decision as the flat path, so a cell the flat path
    // would collapse is collapsed identically here.
    let mut eff = opts;
    if !eff.lossy_damage_3bucket {
        if let Some(threshold) = opts.auto_lossy_damage_threshold {
            let tensor = initial_log
                .iter()
                .fold(1u64, |n, d| n.saturating_mul(outcome_count_lossless(d.space) as u64));
            if tensor > threshold as u64 {
                eff.lossy_damage_3bucket = true;
                note_auto_lossy_engaged();
            }
        }
    }

    let mut per_site: Vec<Site> =
        initial_log.into_iter().map(|d| (d.key, expand(d.space, d.drawn, eff), d.space, d.drawn)).collect();
    let mut lazy = 0u32;

    loop {
        // Group site indices by the gate's group of the acting slot (by
        // acting slot when ungated).
        let mut actors: Vec<SlotRef> = Vec::new();
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for (i, (key, _, _, _)) in per_site.iter().enumerate() {
            if key.actor == NO_SLOT {
                return Err(FactorBail::Unattributed);
            }
            let gid = match gates {
                Some(g) => {
                    if !site_shape_ok(key, g) {
                        return Err(FactorBail::SiteShape);
                    }
                    g.group[key.actor as usize]
                }
                None => key.actor,
            };
            match actors.iter().position(|a| *a == gid) {
                Some(g) => groups[g].push(i),
                None => {
                    actors.push(gid);
                    groups.push(vec![i]);
                }
            }
        }
        report.groups = groups.len();
        if groups.len() < 2 {
            return Err(FactorBail::SingleGroup);
        }
        report.flat_combos = per_site.iter().fold(1u64, |n, s| n.saturating_mul(s.1.len() as u64));

        let recorded: Vec<RngEvent> = per_site.iter().map(|s| s.3).collect();
        // Distinct keys per group, and the group's full (untouched) leftover
        // signature: every queued draw of every key still in the table.
        let mut group_keys: Vec<Vec<RngKey>> = Vec::with_capacity(groups.len());
        let mut untouched: Vec<Vec<(usize, usize)>> = Vec::with_capacity(groups.len());
        for g in &groups {
            let mut ks: Vec<RngKey> = Vec::new();
            let mut counts: Vec<usize> = Vec::new();
            for &i in g {
                match ks.iter().position(|k| *k == per_site[i].0) {
                    Some(p) => counts[p] += 1,
                    None => {
                        ks.push(per_site[i].0);
                        counts.push(1);
                    }
                }
            }
            group_keys.push(ks);
            untouched.push(counts.into_iter().enumerate().collect());
        }

        // 1. Per-group passes, every other site pinned to its recorded value.
        let mut misses: Vec<Vec<RecordedDraw>> = Vec::new();
        let mut classes: Vec<Vec<Class>> = Vec::with_capacity(groups.len());
        for (g, sites) in groups.iter().enumerate() {
            let mut by_hash: HashMap<(u64, bool), usize> = HashMap::new();
            let mut cls: Vec<Class> = Vec::new();
            let mut idx = vec![0usize; sites.len()];
            loop {
                let mut events = recorded.clone();
                let mut prob = 1.0f64;
                for (pos, &si) in sites.iter().enumerate() {
                    let (e, num, den) = per_site[si].1[idx[pos]];
                    events[si] = e;
                    prob *= num as f64 / den as f64;
                }
                if budget::tick() {
                    return Err(FactorBail::Budget);
                }
                let mut combo = base.clone();
                combo.set_rng(Rng::oracle_keyed_table(build_table(&per_site, &events), record_seed));
                let _ = combo.step(p1, p2);
                report.group_replays += 1;
                let miss = combo.rng_mut().take_miss_log().unwrap_or_default();
                if !miss.is_empty() {
                    misses.push(miss);
                }
                let key = (combo.canonical_hash(), combo.is_terminal());
                let tuple: Vec<RngEvent> = sites.iter().map(|&si| events[si]).collect();
                match by_hash.get(&key) {
                    Some(&c) => {
                        let cl = &mut cls[c];
                        cl.prob += prob;
                        cl.members.push((tuple.clone(), prob));
                        // Larger single-tuple prior wins the representative
                        // (as `merge_outcome`); ties keep the first.
                        if prob > cl.best {
                            cl.best = prob;
                            cl.events = tuple;
                            cl.leftovers = group_leftovers(combo.rng(), &group_keys[g]);
                        }
                    }
                    None => {
                        by_hash.insert(key, cls.len());
                        let leftovers = group_leftovers(combo.rng(), &group_keys[g]);
                        let members = vec![(tuple.clone(), prob)];
                        cls.push(Class { events: tuple, prob, best: prob, leftovers, members, terminal: key.1 });
                    }
                }
                if !advance(&mut idx, |k| per_site[sites[k]].1.len()) {
                    break;
                }
            }
            classes.push(cls);
        }

        // Counter-factual sites seen in a group pass: extend and redo.
        if !misses.is_empty() {
            if lazy >= MAX_LAZY_ITERATIONS {
                return Err(FactorBail::LazyCap);
            }
            per_site.extend(discover_new_sites(&per_site, &misses, eff));
            lazy += 1;
            continue;
        }

        report.classes = classes.iter().map(|c| c.len()).collect();
        let product = classes.iter().fold(1u64, |n, c| n.saturating_mul(c.len() as u64));
        if product.saturating_add(report.group_replays as u64) >= report.flat_combos {
            return Err(FactorBail::NotSmaller);
        }

        // 2. Product of class representatives: one real replay each.
        let mut dedup: HashMap<u64, Outcome> = HashMap::new();
        let mut best: HashMap<u64, f64> = HashMap::new();
        let mut idx = vec![0usize; groups.len()];
        loop {
            let mut events = recorded.clone();
            let mut prob = 1.0f64;
            let mut rep_prob = 1.0f64;
            for (g, sites) in groups.iter().enumerate() {
                let cl = &classes[g][idx[g]];
                for (pos, &si) in sites.iter().enumerate() {
                    events[si] = cl.events[pos];
                }
                prob *= cl.prob;
                rep_prob *= cl.best;
            }
            if budget::tick() {
                return Err(FactorBail::Budget);
            }
            let mut combo = base.clone();
            combo.set_rng(Rng::oracle_keyed_table(build_table(&per_site, &events), record_seed));
            let _ = combo.step(p1, p2);
            report.product_replays += 1;
            if combo.rng().unmatched_draws().unwrap_or(0) > 0 {
                return Err(FactorBail::CrossGroupSite);
            }
            for (g, keys) in group_keys.iter().enumerate() {
                let left = group_leftovers(combo.rng(), keys);
                // Same draws consumed as in the group's own pass, or none at
                // all (the actor fainted / never moved in this context).
                if left != classes[g][idx[g]].leftovers && left != untouched[g] {
                    return Err(FactorBail::ConsumptionMismatch);
                }
            }
            // A class merged tuples whose states agreed after the whole
            // turn ran. If this cell's battle ends (or a class formed where it
            // ended), the processing after the end (later actions, end-of-turn
            // residuals) differs from where the class formed, so its members
            // may not agree here: replay every member combination of the cell.
            if combo.is_terminal() || (0..groups.len()).any(|g| classes[g][idx[g]].terminal) {
                let dims: Vec<usize> = (0..groups.len()).map(|g| classes[g][idx[g]].members.len()).collect();
                let n = dims.iter().fold(1u64, |a, &d| a.saturating_mul(d as u64));
                if (report.group_replays + report.product_replays) as u64 + n >= report.flat_combos {
                    return Err(FactorBail::NotSmaller);
                }
                report.expanded_cells += 1;
                let mut m = vec![0usize; groups.len()];
                loop {
                    let mut events = recorded.clone();
                    let mut p = 1.0f64;
                    for (g, sites) in groups.iter().enumerate() {
                        let (tuple, tp) = &classes[g][idx[g]].members[m[g]];
                        for (pos, &si) in sites.iter().enumerate() {
                            events[si] = tuple[pos];
                        }
                        p *= tp;
                    }
                    if budget::tick() {
                        return Err(FactorBail::Budget);
                    }
                    let mut c = base.clone();
                    c.set_rng(Rng::oracle_keyed_table(build_table(&per_site, &events), record_seed));
                    let _ = c.step(p1, p2);
                    report.product_replays += 1;
                    if c.rng().unmatched_draws().unwrap_or(0) > 0 {
                        return Err(FactorBail::CrossGroupSite);
                    }
                    let h = c.canonical_hash();
                    merge_by_rep(&mut dedup, &mut best, h, c, p, p);
                    if !advance(&mut m, |k| dims[k]) {
                        break;
                    }
                }
            } else {
                let h = combo.canonical_hash();
                merge_by_rep(&mut dedup, &mut best, h, combo, prob, rep_prob);
            }
            if !advance(&mut idx, |k| classes[k].len()) {
                break;
            }
        }

        let mut outcomes: Vec<Outcome> = dedup.into_values().collect();
        outcomes.sort_by_key(|o| o.hash);
        return Ok(OutcomeFrontier { outcomes, raw_combos: report.product_replays, unmatched_total: 0, lazy_iterations: lazy });
    }
}

/// `merge_outcome` with the representative chosen by `rep_prob` (the
/// product of the classes' largest single-tuple priors, i.e. the largest
/// single combo behind this product cell) instead of the cell's mass.
fn merge_by_rep(dedup: &mut HashMap<u64, Outcome>, best: &mut HashMap<u64, f64>, h: u64, battle: Battle, prob: f64, rep_prob: f64) {
    match dedup.get_mut(&h) {
        Some(e) => {
            e.prob += prob;
            let b = best.get_mut(&h).expect("best tracks dedup");
            if rep_prob > *b {
                *b = rep_prob;
                e.battle = battle;
            }
        }
        None => {
            best.insert(h, rep_prob);
            dedup.insert(h, Outcome { hash: h, battle, prob });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::set_joint_collapse_disabled;
    use vgc_engine_core::{BattleConfig, Format, SideRef, Target, TeamBuilder};

    const LOSSLESS: EnumerateOpts = EnumerateOpts { lossy_damage_3bucket: false, auto_lossy_damage_threshold: None };

    fn battle(format: Format, p1: &str, p2: &str) -> Battle {
        Battle::new(
            BattleConfig { format, seed: 1 },
            TeamBuilder::from_json(p1).unwrap(),
            TeamBuilder::from_json(p2).unwrap(),
        )
    }

    fn mv(actor_slot: u8, move_slot: u8, side: SideRef, slot: u8) -> Choice {
        Choice::Move { actor_slot, move_slot, target: Some(Target { side, slot }) }
    }

    /// The flat cross product over per-site expansions (mutual-focus tensor
    /// and outcome classes off): the reference. Also switches classes off for
    /// the factored call that follows on this thread.
    fn flat(b: &Battle, p1: &[Choice], p2: &[Choice], seed: u64) -> OutcomeFrontier {
        crate::classes::set_outcome_classes_disabled(true);
        set_joint_collapse_disabled(true);
        let f = crate::enumerate_outcomes_with(b, p1, p2, seed, LOSSLESS);
        set_joint_collapse_disabled(false);
        f
    }

    /// L1 distance between two frontiers' canonical-state distributions
    /// (a state missing on one side counts its full mass).
    fn l1(a: &OutcomeFrontier, b: &OutcomeFrontier) -> f64 {
        let mut m: HashMap<u64, f64> = HashMap::new();
        for o in &a.outcomes {
            *m.entry(o.hash).or_default() += o.prob;
        }
        for o in &b.outcomes {
            *m.entry(o.hash).or_default() -= o.prob;
        }
        m.values().map(|v| v.abs()).sum()
    }

    fn assert_exact_and_engaged(b: &Battle, p1: &[Choice], p2: &[Choice]) -> FactorReport {
        for seed in [0xC0DE, 1, 7, 0xBEEF] {
            let reference = flat(b, p1, p2, seed);
            let (f, rep) = enumerate_outcomes_factored_report(b, p1, p2, seed, LOSSLESS);
            assert!(
                rep.bail.is_none() || rep.bail == Some(FactorBail::NotSmaller),
                "tensor must engage (seed {seed}): {rep:?}"
            );
            assert_eq!(f.outcomes.len(), reference.outcomes.len(), "state count (seed {seed})");
            let d = l1(&f, &reference);
            assert!(d < 1e-9, "factored frontier differs from the flat one: L1 {d} (seed {seed})");
            for o in &f.outcomes {
                assert_eq!(o.hash, o.battle.canonical_hash());
            }
            if seed == 0xC0DE && rep.bail.is_none() {
                assert!(rep.replays() < reference.raw_combos, "no saving: {rep:?} vs {}", reference.raw_combos);
            }
        }
        enumerate_outcomes_factored_report(b, p1, p2, 0xC0DE, LOSSLESS).1
    }

    const P1: &str = r#"[
        {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","protect","thunderbolt"]},
        {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","thunderbolt"]},
        {"species":"rattata","level":50,"ability":"runaway","item":"leftovers","nature":"hardy","moves":["tackle"]}
    ]"#;
    const P2: &str = r#"[
        {"species":"bidoof","level":50,"ability":"unaware","item":"choicescarf","nature":"hardy","moves":["tackle","stoneedge"]},
        {"species":"bibarel","level":50,"ability":"unaware","item":"sitrusberry","nature":"hardy","moves":["tackle","aquajet"]}
    ]"#;

    #[test]
    fn four_attacks_match_flat() {
        let b = battle(Format::Doubles, P1, P2);
        let p1 = [mv(0, 0, SideRef::P2, 0), mv(1, 0, SideRef::P2, 1)];
        let p2 = [mv(0, 1, SideRef::P1, 0), mv(1, 0, SideRef::P1, 1)];
        let rep = assert_exact_and_engaged(&b, &p1, &p2);
        assert_eq!((rep.bail, rep.groups), (None, 4));
    }

    /// A faster actor can KO a slower one before it moves (the slower group's
    /// draws then go unconsumed): still exact.
    #[test]
    fn faint_before_acting_matches_flat() {
        let mut b = battle(Format::Doubles, P1, P2);
        for i in 0..2 {
            let m = &mut b.p2.team[i];
            m.current_hp = (m.stats.hp / 6).max(1);
        }
        b.rehydrate_caches();
        let p1 = [mv(0, 0, SideRef::P2, 0), mv(1, 0, SideRef::P2, 1)];
        let p2 = [mv(0, 0, SideRef::P1, 0), mv(1, 0, SideRef::P1, 1)];
        assert_exact_and_engaged(&b, &p1, &p2);
    }

    /// Protect, a switch, and a secondary on a target that already acted.
    #[test]
    fn protect_switch_and_secondary_match_flat() {
        let b = battle(Format::Doubles, P1, P2);
        let protect = Choice::Move { actor_slot: 0, move_slot: 1, target: None };
        // Sentret (slowest) Thunderbolts Bidoof after Bidoof has moved.
        let p1 = [protect, mv(1, 1, SideRef::P2, 0)];
        let p2 = [mv(0, 0, SideRef::P1, 1), mv(1, 1, SideRef::P1, 0)];
        assert_exact_and_engaged(&b, &p1, &p2);
        let p1 = [Choice::Switch { actor_slot: 0, team_index: 2 }, mv(1, 1, SideRef::P2, 0)];
        assert_exact_and_engaged(&b, &p1, &p2);
    }

    /// The gate is load-bearing: on coupled cells (Life Orb + Leaf Storm
    /// into Berserk, the census regression) the ungated tensor drops mass,
    /// and the gated path refuses them and returns the default frontier.
    #[test]
    fn coupled_cell_is_refused() {
        let p1 = r#"[{"species":"venusaur","level":50,"ability":"chlorophyll","item":"lifeorb","nature":"modest","evs":{"spa":252,"spe":252},"moves":["leafstorm"]}]"#;
        let p2 = r#"[{"species":"drampa","level":50,"ability":"berserk","item":"choicescarf","nature":"modest","evs":{"hp":252},"moves":["dragonpulse"]}]"#;
        let c1 = [mv(0, 0, SideRef::P2, 0)];
        let c2 = [mv(0, 0, SideRef::P1, 0)];
        let mut coupled = 0;
        for v_pct in (40..=100).step_by(6) {
            for d_pct in (55..=100).step_by(9) {
                let mut b = battle(Format::Singles, p1, p2);
                let (i, j) = (b.p1.active[0] as usize, b.p2.active[0] as usize);
                b.p1.team[i].current_hp = (b.p1.team[i].stats.hp as u32 * v_pct / 100) as u16;
                b.p2.team[j].current_hp = (b.p2.team[j].stats.hp as u32 * d_pct / 100) as u16;
                b.rehydrate_caches();
                let reference = flat(&b, &c1, &c2, 0xC0DE);
                if let (Ok(ug), _) = tensor_enumerate_ungated(&b, &c1, &c2, 0xC0DE, LOSSLESS) {
                    if l1(&ug, &reference) > 1e-6 {
                        coupled += 1;
                    }
                }
                let (f, rep) = enumerate_outcomes_factored_report(&b, &c1, &c2, 0xC0DE, LOSSLESS);
                assert!(rep.bail.is_some(), "coupled cell must not be factored: {rep:?}");
                let default = crate::enumerate_outcomes_with(&b, &c1, &c2, 0xC0DE, LOSSLESS);
                assert!(l1(&f, &default) < 1e-12);
            }
        }
        assert!(coupled > 0, "fixture must contain coupled cells");
    }

    /// A KO that ends the battle skips the end-of-turn residuals the classes
    /// were merged after (Leftovers here): those product cells are replayed
    /// member by member, and the frontier stays exact.
    #[test]
    fn battle_ending_cells_match_flat() {
        let p1 = r#"[{"species":"furret","level":50,"ability":"runaway","item":"leftovers","nature":"hardy","moves":["tackle"]}]"#;
        let p2 = r#"[{"species":"bidoof","level":50,"ability":"unaware","item":"leftovers","nature":"hardy","moves":["tackle"]}]"#;
        let c1 = [mv(0, 0, SideRef::P2, 0)];
        let c2 = [mv(0, 0, SideRef::P1, 0)];
        let mut expanded = 0;
        for p1_pct in (10..=60).step_by(5) {
            for p2_pct in (10..=60).step_by(5) {
                let mut b = battle(Format::Singles, p1, p2);
                let (i, j) = (b.p1.active[0] as usize, b.p2.active[0] as usize);
                b.p1.team[i].current_hp = (b.p1.team[i].stats.hp as u32 * p1_pct / 100).max(1) as u16;
                b.p2.team[j].current_hp = (b.p2.team[j].stats.hp as u32 * p2_pct / 100).max(1) as u16;
                b.rehydrate_caches();
                let reference = flat(&b, &c1, &c2, 0xC0DE);
                let (f, rep) = enumerate_outcomes_factored_report(&b, &c1, &c2, 0xC0DE, LOSSLESS);
                let d = l1(&f, &reference);
                assert!(d < 1e-9, "L1 {d} at {p1_pct}%/{p2_pct}%: {rep:?}");
                expanded += rep.expanded_cells;
            }
        }
        assert!(expanded > 0, "fixture must reach battle-ending cells");
    }
}
