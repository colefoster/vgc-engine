//! Internal chance-frontier API.
//!
//! Exposes [`Battle::step_chance`] — given a joint joint action, returns
//! the full set of possible next-states with their prior probabilities,
//! deduped by canonical hash. This is the SAME frontier
//! `vgc_solver::enumerate_outcomes` produces; the difference is the API
//! lives inside engine-core so engine consumers can ask for the
//! probability distribution of `step()` directly without having to wire
//! up `Rng::Recording` + `Rng::OracleKeyed` themselves.
//!
//! ## v1 implementation — record/replay wrapper
//!
//! This first milestone is a thin wrapper around the existing
//! record-then-enumerate machinery from PR-3/PR-4:
//!
//! 1. Clone the battle, swap its RNG for `Rng::Recording`, `step()` once.
//!    The recorder logs every visited draw site.
//! 2. For each combo in the cross-product of recorded sites, replay
//!    through `Rng::OracleKeyed` with that combo's substituted events.
//! 3. Dedup by `Battle::canonical_hash`, sum prior probabilities.
//! 4. If any replay surfaced misses (counter-factual sites the recorder
//!    didn't see), fold them in and re-enumerate. Converges in a few
//!    iterations.
//!
//! Performance is identical to `vgc_solver::enumerate_outcomes` — same
//! per-step cost, same `UniformPercent` scale issue. The value of this
//! milestone is the API shape, not the speed.
//!
//! ## Future milestones — native branching
//!
//! See `docs/chance-frontier-migration.md` for the full migration plan.
//! Headline:
//!
//! - **Damage rolls** (16 outcomes): refactor the damage-application
//!   call site in `battle.rs` to fork on the roll value, recurse into
//!   the rest of `step()` 16 times. Requires Battle to be cheap to
//!   clone — either a copy-on-write wrapper (Rc<...>) or a mutate-and-
//!   undo journal. Damage rolls are first because they're isolated and
//!   the 16-way fan-out is small.
//!
//! - **Crit** (24 / 8 / 2 outcomes): same pattern, smaller fan-out per
//!   site.
//!
//! - **Accuracy / Secondary** (100 outcomes each): biggest win on
//!   speed. Collapses naturally to {hit, miss} after canonical-hash
//!   dedup, so the eventual native version short-circuits 98 of the
//!   100 branches.
//!
//! - **Range / Tiebreak**: lowest priority. Range fan-out is move-
//!   specific (multi-hit count, status duration). Tiebreak is 2^64 and
//!   needs special handling (binary branch at real speed ties only).
//!
//! Across all sites the migration is bounded by the engine-core
//! refactor cost, not by external dependencies — so it can land
//! incrementally without breaking solver callers.

use std::collections::HashMap;

use crate::battle::Battle;
use crate::choice::Choice;
use crate::rng::{DrawSpace, KeyedTable, RecordedDraw, Rng, RngEvent, RngKey};

/// One realized outcome on the frontier. Mirrors
/// `vgc_solver::Outcome` — same shape, lives in engine-core so the
/// `chance` API can return it without a solver dep.
#[derive(Debug, Clone)]
pub struct ChanceOutcome {
    /// Canonical hash of the resulting next-state.
    pub hash: u64,
    /// The resulting Battle after `step()` along this outcome's path.
    pub battle: Battle,
    /// Prior probability of reaching this outcome under uniform RNG
    /// across the recorded chance sites. Sums to 1 across all entries
    /// in [`ChanceFrontier::outcomes`] modulo floating-point rounding.
    pub prob: f64,
}

/// Output of [`Battle::step_chance`]. Carries diagnostic counters too —
/// these are useful for telling whether the lazy re-record loop
/// converged cleanly (zero unmatched draws) or hit the iteration cap.
#[derive(Debug, Clone)]
pub struct ChanceFrontier {
    pub outcomes: Vec<ChanceOutcome>,
    /// Raw cross-product combo count before dedup.
    pub raw_combos: usize,
    /// Sum of `Rng::unmatched_draws` across all replay combos in the
    /// final pass. `0` means every site was enumerated; non-zero means
    /// the iteration cap was hit and some priors are Splitmix-fallback
    /// approximations.
    pub unmatched_total: u32,
    /// Lazy re-record loop iterations consumed.
    pub lazy_iterations: u32,
}

/// Iteration cap on the lazy re-record loop. Bounded by the total
/// number of distinct draw sites a single `step()` can possibly query;
/// 16 is far above any real game state.
pub const MAX_LAZY_ITERATIONS: u32 = 16;

impl Battle {
    /// Enumerate the full outcome frontier of one step. Same semantics
    /// as `vgc_solver::enumerate_outcomes` — see the module docs for the
    /// v1 implementation and the planned native-branching migration.
    ///
    /// `record_seed` controls which single path the Recording RNG walks
    /// in the discovery pass; it does not affect the enumerated
    /// frontier (every site's full outcome list is taken from the
    /// `DrawSpace` regardless of which value the recorder picked).
    #[cfg(feature = "chance")]
    pub fn step_chance(
        &self,
        p1_choices: &[Choice],
        p2_choices: &[Choice],
        record_seed: u64,
    ) -> ChanceFrontier {
        enumerate_outcomes_impl(self, p1_choices, p2_choices, record_seed)
    }

    /// Native chance branching — confusion self-hit damage (PR-E1 spike).
    ///
    /// Given an `actor_side`/`actor_slot` pair that would, in a real
    /// `step()`, hit itself in confusion this turn, fan out the 16
    /// possible damage-roll buckets directly: clone the Battle once per
    /// bucket, apply the corresponding HP delta to the actor, and return
    /// `(Battle, prob=1/16)` for each. No RNG is drawn; no `step()` is
    /// invoked.
    ///
    /// **This is a spike — it is not integrated into `step()`.** The
    /// real path inside `check_pre_move_status` still draws one bucket
    /// and continues. Full integration requires continuation-passing for
    /// the rest of `step()` after the draw site, which is the load-
    /// bearing piece of the chance-frontier migration (see
    /// `docs/chance-frontier-migration.md` "PR-11 investigation" + the
    /// Phase C state-machine refactor `docs/per-target-context-design.md`).
    /// Tracks toward PR-E2 (per-hit primary damage-roll branching) once
    /// the `apply_single_hit` sub-phases extract.
    ///
    /// The shared damage formula lives in
    /// `crate::damage::confusion_self_hit_damage_for_bucket` so the
    /// spike and the in-step path cannot drift.
    ///
    /// Returns an empty vec if the actor slot is empty (no live mon to
    /// apply damage to).
    #[cfg(feature = "chance")]
    pub fn branch_confusion_self_hit(
        &self,
        actor_side: crate::side::SideRef,
        actor_slot: u8,
    ) -> Vec<(Battle, f64)> {
        let (level, atk_base, atk_boost, def_base, def_boost) = match self
            .side(actor_side)
            .active_mon(actor_slot as usize)
        {
            Some(m) => (
                m.level as u32,
                m.stats.atk as u32,
                m.boosts[0],
                m.stats.def as u32,
                m.boosts[1],
            ),
            None => return Vec::new(),
        };
        let mut out = Vec::with_capacity(16);
        for bucket in 0u8..16 {
            let dmg = crate::damage::confusion_self_hit_damage_for_bucket(
                level, atk_base, atk_boost, def_base, def_boost, bucket,
            );
            let mut branch = self.clone();
            if let Some(m) = branch
                .side_mut(actor_side)
                .active_mon_mut(actor_slot as usize)
            {
                m.current_hp = m.current_hp.saturating_sub(dmg);
                if m.current_hp == 0 {
                    m.fainted = true;
                }
            }
            out.push((branch, 1.0 / 16.0));
        }
        out
    }
}

/// Internal enumerator. Mirrors `vgc_solver::enumerate_outcomes` exactly
/// — duplicated so engine-core doesn't depend on the solver crate. The
/// solver's version stays for callers that want only the solver dep.
///
/// (The duplication will collapse once the native-branching migration
/// removes this v1 wrapper; until then it's a small price for clean
/// crate boundaries.)
#[cfg(feature = "chance")]
fn enumerate_outcomes_impl(
    base: &Battle,
    p1_choices: &[Choice],
    p2_choices: &[Choice],
    record_seed: u64,
) -> ChanceFrontier {
    let mut rec = base.clone();
    rec.set_rng(Rng::recording(record_seed));
    let _ = rec.step(p1_choices, p2_choices);
    let initial_log = rec
        .rng_mut()
        .take_recording_log()
        .expect("Rng::Recording carries a log");

    let mut per_site: Vec<(RngKey, Vec<(RngEvent, u32, u32)>, DrawSpace, RngEvent)> = initial_log
        .into_iter()
        .map(|d| (d.key, expand(d.space, d.drawn), d.space, d.drawn))
        .collect();

    if per_site.is_empty() {
        let h = rec.canonical_hash();
        return ChanceFrontier {
            outcomes: vec![ChanceOutcome { hash: h, battle: rec, prob: 1.0 }],
            raw_combos: 1,
            unmatched_total: 0,
            lazy_iterations: 0,
        };
    }

    let mut lazy_iterations = 0u32;
    loop {
        let pass = enumerate_pass(base, p1_choices, p2_choices, record_seed, &per_site);
        let new_sites = discover_new_sites(&pass.combo_miss_logs);
        if new_sites.is_empty() || lazy_iterations >= MAX_LAZY_ITERATIONS {
            let mut outcomes: Vec<ChanceOutcome> = pass.dedup.into_values().collect();
            outcomes.sort_by_key(|o| o.hash);
            return ChanceFrontier {
                outcomes,
                raw_combos: pass.raw_combos,
                unmatched_total: pass.unmatched_total,
                lazy_iterations,
            };
        }
        per_site.extend(new_sites);
        lazy_iterations += 1;
    }
}

#[cfg(feature = "chance")]
fn expand(space: DrawSpace, drawn: RngEvent) -> Vec<(RngEvent, u32, u32)> {
    match space {
        DrawSpace::UniformRange(n) => (0..n).map(|v| (RngEvent::Range(v), 1u32, n)).collect(),
        // Engine-side: PR-D's exact 2-bucket collapse when `ko_split` is
        // known; otherwise full 16-bucket. PR-C's lossy 3-bucket lives
        // solver-side only — engine-side never lies about probability
        // mass.
        // Bit-exact hp_bucket-segment collapse via the shared helper (SINGLE
        // source of truth with the solver's `expand`). `segments` supersedes
        // the old lossy `ko_split` survivor pinning that dropped states.
        DrawSpace::UniformDamage { ko_split: _, segments } => {
            crate::rng::expand_uniform_damage(segments, false)
        }
        DrawSpace::UniformPercent { threshold } => match threshold {
            None => (1..=100u8).map(|v| (RngEvent::PercentRoll(v), 1u32, 100)).collect(),
            Some(0) => vec![(RngEvent::PercentRoll(100), 100, 100)],
            Some(t) if t >= 100 => vec![(RngEvent::PercentRoll(1), 100, 100)],
            Some(t) => vec![
                (RngEvent::PercentRoll(1), t as u32, 100),
                (RngEvent::PercentRoll(t + 1), (100 - t) as u32, 100),
            ],
        },
        DrawSpace::Crit { num, denom } => vec![
            (RngEvent::Crit(true), num, denom),
            (RngEvent::Crit(false), denom - num, denom),
        ],
        DrawSpace::Tiebreak { speeds_tied } => {
            if speeds_tied {
                // A real speed tie is resolved by a single Fisher-Yates
                // `tiebreak_shuffle` draw per adjacent tied pair (PS
                // `prng.shuffle`), reduced `v % span` to a swap index. For
                // the dominant 2-way tie (span = 2) the swap decision is
                // `v & 1`, so binary-enumerate both orderings by flipping the
                // LOW BIT — guaranteeing `drawn`/`alt` land on opposite swap
                // outcomes. A ≥3-way step is `TieShuffle` (below).
                let alt = match drawn {
                    RngEvent::Tiebreak(v) => RngEvent::Tiebreak(v ^ 1),
                    other => other,
                };
                vec![(drawn, 1, 2), (alt, 1, 2)]
            } else {
                vec![(drawn, 1, 1)]
            }
        }
        DrawSpace::TieShuffle { span } => {
            (0..span as u64).map(|r| (RngEvent::Tiebreak(r), 1, span as u32)).collect()
        }
        DrawSpace::RangeGate { pass, fail, num, den } => {
            vec![(RngEvent::Range(pass), num, den), (RngEvent::Range(fail), den - num, den)]
        }
    }
}

#[cfg(feature = "chance")]
struct PassResult {
    dedup: HashMap<u64, ChanceOutcome>,
    raw_combos: usize,
    unmatched_total: u32,
    combo_miss_logs: Vec<Vec<RecordedDraw>>,
}

#[cfg(feature = "chance")]
fn enumerate_pass(
    base: &Battle,
    p1_choices: &[Choice],
    p2_choices: &[Choice],
    record_seed: u64,
    per_site: &[(RngKey, Vec<(RngEvent, u32, u32)>, DrawSpace, RngEvent)],
) -> PassResult {
    let mut idx = vec![0usize; per_site.len()];
    let mut dedup: HashMap<u64, ChanceOutcome> = HashMap::new();
    let mut raw_combos = 0usize;
    let mut unmatched_total = 0u32;
    let mut combo_miss_logs: Vec<Vec<RecordedDraw>> = Vec::new();

    loop {
        let mut table = KeyedTable::with_capacity_and_hasher(per_site.len(), Default::default());
        let mut prob = 1.0f64;
        for (slot, (key, outcomes, _, _)) in per_site.iter().enumerate() {
            let (event, num, denom) = outcomes[idx[slot]];
            table.entry(*key).or_default().push_back(event);
            prob *= num as f64 / denom as f64;
        }

        let mut combo = base.clone();
        combo.set_rng(Rng::oracle_keyed_table(table, record_seed));
        let _ = combo.step(p1_choices, p2_choices);
        if let Some(u) = combo.rng().unmatched_draws() {
            unmatched_total += u;
        }
        let miss_log = combo.rng_mut().take_miss_log().unwrap_or_default();
        if !miss_log.is_empty() {
            combo_miss_logs.push(miss_log);
        }
        let h = combo.canonical_hash();
        raw_combos += 1;

        dedup
            .entry(h)
            .and_modify(|e| e.prob += prob)
            .or_insert(ChanceOutcome { hash: h, battle: combo, prob });

        let mut k = 0;
        loop {
            if k == idx.len() {
                return PassResult { dedup, raw_combos, unmatched_total, combo_miss_logs };
            }
            idx[k] += 1;
            if idx[k] < per_site[k].1.len() {
                break;
            }
            idx[k] = 0;
            k += 1;
        }
    }
}

#[cfg(feature = "chance")]
fn discover_new_sites(
    combo_miss_logs: &[Vec<RecordedDraw>],
) -> Vec<(RngKey, Vec<(RngEvent, u32, u32)>, DrawSpace, RngEvent)> {
    let mut max_per_key: HashMap<RngKey, (usize, DrawSpace, RngEvent)> = HashMap::new();
    for log in combo_miss_logs {
        let mut local_counts: HashMap<RngKey, usize> = HashMap::new();
        for entry in log {
            let c = local_counts.entry(entry.key).or_insert(0);
            *c += 1;
            let cur = *c;
            max_per_key
                .entry(entry.key)
                .and_modify(|e| {
                    if cur > e.0 {
                        e.0 = cur;
                    }
                })
                .or_insert((cur, entry.space, entry.drawn));
        }
    }
    let mut entries: Vec<(RngKey, usize, DrawSpace, RngEvent)> = max_per_key
        .into_iter()
        .map(|(k, (n, s, d))| (k, n, s, d))
        .collect();
    entries.sort_by_key(|e| (e.0.turn, e.0.actor, e.0.target, e.0.move_id));
    let mut out = Vec::new();
    for (key, count, space, drawn) in entries {
        for _ in 0..count {
            out.push((key, expand(space, drawn), space, drawn));
        }
    }
    out
}

#[cfg(all(test, feature = "chance"))]
mod tests {
    use super::*;
    use crate::battle::BattleConfig;
    use crate::choice::{Choice, Target};
    use crate::format::Format;
    use crate::side::SideRef;
    use crate::team::TeamBuilder;

    const P1: &str = r#"[
        {"species":"garchomp","level":50,"ability":"roughskin","item":"lifeorb","nature":"adamant","moves":["earthquake","dragonclaw","aerialace","ironhead"]},
        {"species":"pelipper","level":50,"ability":"drizzle","item":"focussash","nature":"modest","moves":["hurricane","weatherball","tailwind","airslash"]}
    ]"#;
    const P2: &str = r#"[
        {"species":"pikachu","level":50,"ability":"static","item":"focussash","nature":"hardy","moves":["thunderbolt","quickattack","grassknot","feint"]},
        {"species":"fluttermane","level":50,"ability":"protosynthesis","item":"choicespecs","nature":"timid","moves":["moonblast","shadowball","dazzlinggleam","mysticalfire"]}
    ]"#;

    fn fixture() -> Battle {
        let p1 = TeamBuilder::from_json(P1).unwrap();
        let p2 = TeamBuilder::from_json(P2).unwrap();
        Battle::new(BattleConfig { format: Format::Singles, seed: 1 }, p1, p2)
    }

    fn switch(team_index: u8) -> Choice {
        Choice::Switch { actor_slot: 0, team_index }
    }

    fn _move_choice(slot: u8) -> Choice {
        Choice::Move {
            actor_slot: 0,
            move_slot: slot,
            target: Some(Target { side: SideRef::P2, slot: 0 }),
        }
    }

    #[test]
    fn step_chance_switch_frontier_sums_to_one() {
        let b = fixture();
        let frontier = b.step_chance(&[switch(1)], &[switch(1)], 42);
        let total: f64 = frontier.outcomes.iter().map(|o| o.prob).sum();
        assert!((total - 1.0).abs() < 1e-9, "Σ prob = {total}");
        assert_eq!(frontier.unmatched_total, 0);
    }

    #[test]
    fn step_chance_base_battle_not_mutated() {
        let b = fixture();
        let h_before = b.canonical_hash();
        let _ = b.step_chance(&[switch(1)], &[switch(1)], 1);
        assert_eq!(b.canonical_hash(), h_before);
    }

    #[test]
    fn step_chance_outcomes_carry_canonical_hashes() {
        let b = fixture();
        let frontier = b.step_chance(&[switch(1)], &[switch(1)], 5);
        for o in &frontier.outcomes {
            assert_eq!(o.hash, o.battle.canonical_hash());
        }
    }

    #[test]
    fn branch_confusion_self_hit_fans_out_16() {
        let b = fixture();
        let frontier = b.branch_confusion_self_hit(SideRef::P1, 0);
        assert_eq!(frontier.len(), 16, "16 damage-roll buckets");
        let total: f64 = frontier.iter().map(|(_, p)| *p).sum();
        assert!((total - 1.0).abs() < 1e-9, "Σ prob = {total}");
        // Each branch is a real Battle; the actor's HP must have
        // decreased by some positive amount in every branch (min-1
        // floor in the formula guarantees non-zero damage on a live
        // mon at full HP).
        let orig_hp = b
            .side(SideRef::P1)
            .active_mon(0)
            .map(|m| m.current_hp)
            .unwrap();
        for (branch, _) in &frontier {
            let new_hp = branch
                .side(SideRef::P1)
                .active_mon(0)
                .map(|m| m.current_hp)
                .unwrap();
            assert!(new_hp < orig_hp, "branch HP {new_hp} must drop from {orig_hp}");
        }
        // Bucket b is the (85 + b)% roll, as for every damage roll: bucket 0
        // deals the least damage, bucket 15 the most. So HP is
        // non-increasing across the buckets.
        for w in frontier.windows(2) {
            let hp_a = w[0].0.side(SideRef::P1).active_mon(0).unwrap().current_hp;
            let hp_b = w[1].0.side(SideRef::P1).active_mon(0).unwrap().current_hp;
            assert!(hp_a >= hp_b, "bucket HP {} < next bucket HP {}", hp_a, hp_b);
        }
    }

    #[test]
    fn branch_confusion_self_hit_does_not_mutate_base() {
        let b = fixture();
        let h_before = b.canonical_hash();
        let _ = b.branch_confusion_self_hit(SideRef::P1, 0);
        assert_eq!(b.canonical_hash(), h_before);
    }

    #[test]
    fn branch_confusion_self_hit_empty_slot_returns_empty() {
        let b = fixture();
        // P1 slot 1 in a Singles fixture has no active mon.
        let frontier = b.branch_confusion_self_hit(SideRef::P1, 1);
        assert!(frontier.is_empty());
    }

    /// Spike-only parity (docs/pr-e2-status.md "Spike-only parity test"):
    /// for every one of the 16 buckets, `branch_confusion_self_hit`'s
    /// actor HP / faint result must equal a real `step()` pinned to that
    /// bucket via OraclePartial (`PercentRoll(1)` → self-hit gate,
    /// `DamageRoll(bucket)` → the PR-F2 `ConfusionSelfHit` yield).
    ///
    /// Asserts only the weaker HP/faint application contract. Turn
    /// counter, RNG state, and the confusion countdown legitimately
    /// differ between the spike (no step) and the real path, so no
    /// canonical-hash comparison. This is NOT full frontier parity.
    #[test]
    fn branch_confusion_self_hit_matches_pinned_step_all_buckets() {
        use crate::pokemon::{Volatile, VolatileKind};
        use crate::rng::RngEvent;

        // Quiet fixture: no items, no weather/terrain/hazards, opponent
        // Passes, so the only mover is the confused P1 actor (no
        // speed-tie draw ahead of the confusion gate) and nothing else
        // touches HP this turn.
        const QUIET: &str = r#"[
            {"species":"snorlax","level":50,"ability":"thickfat","item":"","nature":"adamant","moves":["bodyslam","rest","sleeptalk","crunch"]}
        ]"#;

        // `hp`: None keeps full HP. Base RNG is OraclePartial pinned to
        // `bucket`; the spike draws no RNG, so the same base serves both.
        fn base(bucket: u8, hp: Option<u16>, atk_boost: i8, def_boost: i8) -> Battle {
            let rng = Rng::oracle_partial(
                vec![RngEvent::PercentRoll(1), RngEvent::DamageRoll(bucket)],
                0,
            );
            let mut b = Battle::with_rng(
                BattleConfig { format: Format::Singles, seed: 0 },
                rng,
                TeamBuilder::from_json(QUIET).unwrap(),
                TeamBuilder::from_json(QUIET).unwrap(),
            );
            let m = b.side_mut(SideRef::P1).active_mon_mut(0).unwrap();
            // Confusion / boosts / current_hp are not ResidualIndex-tracked.
            let _ = m.volatiles.add(Volatile {
                kind: VolatileKind::Confusion,
                turns_remaining: 0,
                payload: 4,
            });
            m.boosts[0] = atk_boost;
            m.boosts[1] = def_boost;
            if let Some(hp) = hp {
                m.current_hp = hp;
            }
            b
        }

        fn actor(b: &Battle) -> &crate::pokemon::Pokemon {
            b.side(SideRef::P1).active_mon(0).unwrap()
        }

        /// Runs all 16 buckets for one configuration; returns the
        /// (hp, fainted) the two paths agreed on, per bucket.
        fn check(label: &str, hp: Option<u16>, atk_boost: i8, def_boost: i8) -> [(u16, bool); 16] {
            let mut agreed = [(0u16, false); 16];
            for bucket in 0u8..16 {
                let b = base(bucket, hp, atk_boost, def_boost);
                let h_before = b.canonical_hash();
                let hp_before = actor(&b).current_hp;
                let opp_hp_before = b.side(SideRef::P2).active_mon(0).unwrap().current_hp;

                let spike = b.branch_confusion_self_hit(SideRef::P1, 0);
                assert_eq!(spike.len(), 16, "{label}");
                let (sb, p) = &spike[bucket as usize];
                assert!((p - 1.0 / 16.0).abs() < 1e-12, "{label} b{bucket}: prob {p}");

                let mut real = b.clone();
                real.step(
                    &[Choice::Move {
                        actor_slot: 0,
                        move_slot: 0,
                        target: Some(Target { side: SideRef::P2, slot: 0 }),
                    }],
                    &[Choice::Pass { actor_slot: 0 }],
                );
                assert_eq!(b.canonical_hash(), h_before, "{label} b{bucket}: base mutated");

                // The real step must have consumed exactly the two pinned
                // events — otherwise it did not take the pinned bucket.
                assert_eq!(
                    real.oracle_pops(),
                    Some((2, 2)),
                    "{label} b{bucket}: pinned gate + damage roll not both consumed"
                );
                let (ra, sa) = (actor(&real), actor(sb));
                assert!(ra.current_hp < hp_before, "{label} b{bucket}: real path took no self-hit");

                // The parity contract.
                assert_eq!(sa.current_hp, ra.current_hp, "{label} b{bucket}: HP mismatch");
                assert_eq!(sa.fainted, ra.fainted, "{label} b{bucket}: faint mismatch");
                assert_eq!(ra.fainted, ra.current_hp == 0, "{label} b{bucket}: real faint flag");

                // Unrelated state the spike must leave alone (where the
                // real path also leaves it alone).
                for (path, bt, m) in [("spike", sb, sa), ("real", &real, ra)] {
                    assert_eq!(m.boosts[0], atk_boost, "{label} b{bucket} {path}: atk stage");
                    assert_eq!(m.boosts[1], def_boost, "{label} b{bucket} {path}: def stage");
                    assert_eq!(
                        bt.side(SideRef::P2).active_mon(0).unwrap().current_hp,
                        opp_hp_before,
                        "{label} b{bucket} {path}: opponent HP touched"
                    );
                }
                // The spike applies damage only: no turn advance, no
                // confusion tick (the real path ticks 4 → 3).
                assert_eq!(sb.turn(), b.turn(), "{label} b{bucket}: spike advanced turn");
                assert_eq!(sa.volatiles.get(VolatileKind::Confusion).unwrap().payload, 4);
                assert_eq!(ra.volatiles.get(VolatileKind::Confusion).unwrap().payload, 3);

                agreed[bucket as usize] = (ra.current_hp, ra.fainted);
            }
            agreed
        }

        let full = check("full", None, 0, 0);
        let max_hp = actor(&base(0, None, 0, 0)).current_hp;
        assert!(full.iter().all(|&(_, f)| !f), "full HP must survive a self-hit");
        // Distinct rolls really are distinct outcomes here (else the
        // per-bucket comparison would be vacuous).
        assert!(full[0].0 > full[15].0, "bucket 0 must deal less than bucket 15");

        // Near-KO: HP = the max-roll damage, so bucket 15 lands exactly
        // on 0 while bucket 0 leaves the actor standing. Derived from the
        // full-HP run, not a copy of the formula.
        let max_dmg = max_hp - full[15].0;
        let near = check("near-ko", Some(max_dmg), 0, 0);
        assert!(near[15].1 && near[15].0 == 0, "bucket 15 must KO at hp={max_dmg}");
        assert!(!near[0].1, "bucket 0 must not KO at hp={max_dmg}");

        // Saturation: 1 HP — every bucket overkills and clamps to 0.
        let one = check("one-hp", Some(1), 0, 0);
        assert!(one.iter().all(|&(hp, f)| hp == 0 && f), "1 HP must faint on every bucket");

        // Nonzero Atk/Def stages feed the formula on both paths.
        let up = check("atk+2/def-1", None, 2, -1);
        let down = check("atk-1/def+3", None, -1, 3);
        assert!(up[15].0 < full[15].0, "+Atk/-Def must raise self-hit damage");
        assert!(down[15].0 > full[15].0, "-Atk/+Def must lower self-hit damage");
    }

    /// Bulldoze into Weak Armor + White Herb: every frontier branch (each
    /// a keyed replay of `step()`) holds the herb until the move ends, so
    /// Def is restored and Spe ends +1 (data/items.ts:7699-7701), and
    /// every state a plain seeded `step()` reaches is on the frontier.
    #[test]
    fn step_chance_white_herb_waits_for_the_whole_move_on_every_branch() {
        let p1 = TeamBuilder::from_json(r#"[
            {"species":"snorlax","level":50,"ability":"thickfat","nature":"hardy","moves":["bulldoze","rest","protect","crunch"]}
        ]"#).unwrap();
        let p2 = TeamBuilder::from_json(r#"[
            {"species":"armarouge","level":50,"ability":"weakarmor","item":"whiteherb","nature":"careful","moves":["protect","armorcannon","trickroom","psyshock"]}
        ]"#).unwrap();
        let b = Battle::new(BattleConfig { format: Format::Singles, seed: 0 }, p1, p2);
        let p1c = [Choice::Move { actor_slot: 0, move_slot: 0, target: None }];
        let p2c = [Choice::Pass { actor_slot: 0 }];
        let frontier = b.step_chance(&p1c, &p2c, 3);
        assert_eq!(frontier.unmatched_total, 0);
        let total: f64 = frontier.outcomes.iter().map(|o| o.prob).sum();
        assert!((total - 1.0).abs() < 1e-9, "Σ prob = {total}");
        assert!(frontier.outcomes.len() > 1, "damage rolls must give distinct states");
        let full = b.side(SideRef::P2).active_mon(0).unwrap().stats.hp;
        for o in &frontier.outcomes {
            let m = o.battle.side(SideRef::P2).active_mon(0).unwrap();
            assert!(m.current_hp < full, "Bulldoze hit");
            assert_eq!((m.boosts[1], m.boosts[4]), (0, 1), "p={}: herb after the move", o.prob);
            assert_eq!(m.item_id, u16::MAX, "p={}: herb used", o.prob);
        }
        let hashes: std::collections::HashSet<u64> = frontier.outcomes.iter().map(|o| o.hash).collect();
        for seed in 0..16u64 {
            let mut s = b.clone();
            s.set_rng(Rng::Splitmix(seed));
            s.step(&p1c, &p2c);
            assert!(hashes.contains(&s.canonical_hash()), "seed {seed}: sampled state not on the frontier");
        }
    }

    /// Tera before moves (sim/battle-queue.ts:188, :230-235): the slower
    /// Tera Steel Snorlax takes the faster Ice Shard as a Steel type on
    /// every branch, and every branch spent the side's permit.
    ///
    /// The canonical hash keeps HP only as coarse threshold buckets
    /// (canonical_hash.rs `hp_bucket_coarse`), so frontier branches are
    /// distinct only where damage crosses a bucket. Snorlax starts at
    /// `max/2 + resisted max roll`: the resisted roll range then straddles
    /// the 1/2 boundary, while a neutral (un-Tera'd) hit stays below it.
    /// The roll range is measured on a pinned already-Tera'd hit, not
    /// assumed.
    #[test]
    fn step_chance_tera_applies_before_a_faster_hit_on_every_branch() {
        use crate::rng::RngEvent;
        let p1 = || TeamBuilder::from_json(r#"[
            {"species":"snorlax","gender":"M","level":50,"ability":"immunity","nature":"relaxed","moves":["splash","bodyslam","rest","protect"],"evs":{"hp":4},"teratype":"steel"}
        ]"#).unwrap();
        let p2 = || TeamBuilder::from_json(r#"[
            {"species":"weavile","gender":"M","level":50,"ability":"pressure","nature":"jolly","moves":["iceshard","fakeout","protect","nightslash"],"evs":{"atk":252,"hp":4}}
        ]"#).unwrap();
        let hit = [Choice::Move { actor_slot: 0, move_slot: 0, target: Some(Target { side: SideRef::P1, slot: 0 }) }];
        let tera = [Choice::Terastallize { actor_slot: 0, move_slot: 0, target: None }];
        let plain = [Choice::Move { actor_slot: 0, move_slot: 0, target: None }];
        // `pre_tera`: already Terastallized before the turn. `hp`: start HP.
        let build = |rng: Rng, pre_tera: bool, hp: Option<u16>| {
            let mut b = Battle::with_rng(BattleConfig { format: Format::Singles, seed: 0 }, rng, p1(), p2());
            let m = b.side_mut(SideRef::P1).active_mon_mut(0).unwrap();
            m.terastallized = pre_tera; // AUDIT-OK: fixture, no residual field
            if let Some(hp) = hp {
                m.current_hp = hp;
            }
            b.side_mut(SideRef::P1).conditions.tera_used = pre_tera;
            b
        };
        // Resisted damage at the min (0) and max (15) roll, no crit.
        let pinned_damage = |roll: u8| {
            let rng = Rng::oracle_partial(vec![RngEvent::PercentRoll(1), RngEvent::Crit(false), RngEvent::DamageRoll(roll)], 0);
            let mut b = build(rng, true, None);
            let full = b.side(SideRef::P1).active_mon(0).unwrap().stats.hp;
            b.step(&plain, &hit);
            full - b.side(SideRef::P1).active_mon(0).unwrap().current_hp
        };
        let (dmin, dmax) = (pinned_damage(0), pinned_damage(15));
        assert!(0 < dmin && dmin < dmax, "resisted roll range {dmin}..{dmax}");
        let full = build(Rng::Splitmix(0), false, None).side(SideRef::P1).active_mon(0).unwrap().stats.hp;
        let start = full / 2 + dmax; // max roll lands on max/2 (bucket 4); min roll above it (bucket 5)

        // P(Snorlax still above half HP) over the frontier.
        let above_half = |f: &ChanceFrontier| -> f64 {
            f.outcomes.iter().filter(|o| {
                let m = o.battle.side(SideRef::P1).active_mon(0).unwrap();
                2 * m.current_hp > m.stats.hp
            }).map(|o| o.prob).sum()
        };
        let teraed = build(Rng::Splitmix(0), false, Some(start)).step_chance(&tera, &hit, 2);
        let already = build(Rng::Splitmix(0), true, Some(start)).step_chance(&plain, &hit, 2);
        let normal = build(Rng::Splitmix(0), false, Some(start)).step_chance(&plain, &hit, 2);
        for f in [&teraed, &already, &normal] {
            assert_eq!(f.unmatched_total, 0);
            let total: f64 = f.outcomes.iter().map(|o| o.prob).sum();
            assert!((total - 1.0).abs() < 1e-9, "Σ prob = {total}");
        }
        assert!(teraed.outcomes.len() > 1, "resisted rolls straddle 1/2: distinct states");
        for o in &teraed.outcomes {
            let s = o.battle.side(SideRef::P1);
            assert!(s.active_mon(0).unwrap().terastallized && s.conditions.tera_used, "p={}", o.prob);
        }
        let (pt, pa, pn) = (above_half(&teraed), above_half(&already), above_half(&normal));
        assert!(0.0 < pt && pt < 1.0, "some resisted rolls stay above half: {pt}");
        assert!((pt - pa).abs() < 1e-9, "Tera'd this turn {pt} vs already Tera'd {pa}");
        assert_eq!(pn, 0.0, "a neutral hit never leaves Snorlax above half");
    }

    /// Tera ends at faint (PS a5df8274 sim/battle.ts:2568 `delete
    /// pokemon.terastallized`) on every frontier branch: Snorlax Teras to
    /// Steel and takes a faster Ice Shard from `dmax` HP, so the max roll
    /// KOs it and the min roll doesn't. Fainted branches have lost Tera and
    /// their Steel typing; surviving branches keep both; every branch spent
    /// the permit.
    #[test]
    fn step_chance_tera_faint_clears_tera_only_on_fainted_branches() {
        use crate::rng::RngEvent;
        let p1 = || TeamBuilder::from_json(r#"[
            {"species":"snorlax","gender":"M","level":50,"ability":"immunity","nature":"relaxed","moves":["splash","bodyslam","rest","protect"],"evs":{"hp":4},"teratype":"steel"},
            {"species":"audino","gender":"F","level":50,"ability":"klutz","nature":"hardy","moves":["splash","glare","yawn","healpulse"]}
        ]"#).unwrap();
        let p2 = || TeamBuilder::from_json(r#"[
            {"species":"weavile","gender":"M","level":50,"ability":"pressure","nature":"jolly","moves":["iceshard","fakeout","protect","nightslash"],"evs":{"atk":252,"hp":4}}
        ]"#).unwrap();
        let hit = [Choice::Move { actor_slot: 0, move_slot: 0, target: Some(Target { side: SideRef::P1, slot: 0 }) }];
        let tera = [Choice::Terastallize { actor_slot: 0, move_slot: 0, target: None }];
        let build = |rng: Rng, hp: Option<u16>| {
            let mut b = Battle::with_rng(BattleConfig { format: Format::Singles, seed: 0 }, rng, p1(), p2());
            if let Some(hp) = hp {
                b.side_mut(SideRef::P1).active_mon_mut(0).unwrap().current_hp = hp;
            }
            b
        };
        let pinned_damage = |roll: u8| {
            let rng = Rng::oracle_partial(vec![RngEvent::PercentRoll(1), RngEvent::Crit(false), RngEvent::DamageRoll(roll)], 0);
            let mut b = build(rng, None);
            let full = b.side(SideRef::P1).team[0].stats.hp;
            b.step(&tera, &hit);
            full - b.side(SideRef::P1).team[0].current_hp
        };
        let (dmin, dmax) = (pinned_damage(0), pinned_damage(15));
        assert!(0 < dmin && dmin < dmax, "resisted roll range {dmin}..{dmax}");

        let f = build(Rng::Splitmix(0), Some(dmax)).step_chance(&tera, &hit, 2);
        assert_eq!(f.unmatched_total, 0);
        let total: f64 = f.outcomes.iter().map(|o| o.prob).sum();
        assert!((total - 1.0).abs() < 1e-9, "Σ prob = {total}");
        let (mut fainted, mut alive) = (0.0, 0.0);
        for o in &f.outcomes {
            let s = o.battle.side(SideRef::P1);
            let m = &s.team[0];
            assert!(s.conditions.tera_used, "permit spent, p={}", o.prob);
            if m.fainted {
                fainted += o.prob;
                assert!(!m.terastallized, "fainted branch lost Tera, p={}", o.prob);
                assert_eq!(m.effective_types(), (m.species().types, m.species().num_types), "fainted: Normal again");
            } else {
                alive += o.prob;
                assert!(m.terastallized, "surviving branch keeps Tera, p={}", o.prob);
                assert_eq!(m.effective_types(), ([m.tera_type, 0], 1), "alive: Steel");
            }
        }
        assert!(fainted > 0.0 && alive > 0.0, "both reachable: fainted {fainted}, alive {alive}");
    }

    /// Shields Down at residual order 29 (data/abilities.ts:4253-4265):
    /// each frontier branch ends as Minior-Meteor iff its HP is above half,
    /// else as its own core colour (`pokemon.set.species`). Minior starts at
    /// `half + max roll` of a measured Brick Break, so the roll range
    /// straddles half and both formes are reachable, with probabilities
    /// summing to 1.
    #[test]
    fn step_chance_shields_down_forme_follows_hp_on_every_branch() {
        use crate::rng::RngEvent;
        let p1 = || TeamBuilder::from_json(r#"[
            {"species":"minioryellow","level":50,"ability":"shieldsdown","nature":"hardy","moves":["splash","rockslide","protect","acrobatics"],"evs":{"hp":4}}
        ]"#).unwrap();
        let p2 = || TeamBuilder::from_json(r#"[
            {"species":"snorlax","gender":"M","level":50,"ability":"immunity","nature":"adamant","moves":["brickbreak","splash","rest","protect"],"evs":{"atk":252,"hp":4}}
        ]"#).unwrap();
        let splash = [Choice::Move { actor_slot: 0, move_slot: 0, target: None }];
        let hit = [Choice::Move { actor_slot: 0, move_slot: 0, target: Some(Target { side: SideRef::P1, slot: 0 }) }];
        let build = |rng: Rng, hp: Option<u16>| {
            let mut b = Battle::with_rng(BattleConfig { format: Format::Singles, seed: 0 }, rng, p1(), p2());
            if let Some(hp) = hp {
                b.side_mut(SideRef::P1).active_mon_mut(0).unwrap().current_hp = hp;
            }
            b
        };
        let slug = |b: &Battle| crate::data::SPECIES[b.side(SideRef::P1).active_mon(0).unwrap().species_id as usize].slug;
        let pinned_damage = |roll: u8| {
            let rng = Rng::oracle_partial(vec![RngEvent::PercentRoll(1), RngEvent::Crit(false), RngEvent::DamageRoll(roll)], 0);
            let mut b = build(rng, None);
            let full = b.side(SideRef::P1).active_mon(0).unwrap().stats.hp;
            b.step(&splash, &hit);
            full - b.side(SideRef::P1).active_mon(0).unwrap().current_hp
        };
        let (dmin, dmax) = (pinned_damage(0), pinned_damage(15));
        assert!(0 < dmin && dmin < dmax, "roll range {dmin}..{dmax}");
        let base = build(Rng::Splitmix(0), None);
        let half = base.side(SideRef::P1).active_mon(0).unwrap().stats.hp / 2;
        assert_eq!(slug(&base), "miniormeteor", "full-HP lead starts as Meteor");
        let f = build(Rng::Splitmix(0), Some(half + dmax)).step_chance(&splash, &hit, 4);
        assert_eq!(f.unmatched_total, 0);
        let total: f64 = f.outcomes.iter().map(|o| o.prob).sum();
        assert!((total - 1.0).abs() < 1e-9, "Σ prob = {total}");
        let (mut meteor, mut core) = (0.0, 0.0);
        for o in &f.outcomes {
            let m = o.battle.side(SideRef::P1).active_mon(0).unwrap();
            let s = slug(&o.battle);
            if m.current_hp > half {
                assert_eq!(s, "miniormeteor", "hp {} > {half}: p={}", m.current_hp, o.prob);
                meteor += o.prob;
            } else {
                assert_eq!(s, "minioryellow", "hp {} <= {half}: own colour, p={}", m.current_hp, o.prob);
                core += o.prob;
            }
        }
        assert!(meteor > 0.0 && core > 0.0, "both formes reachable: meteor {meteor}, core {core}");
    }

    /// Hunger Switch + Aura Wheel (data/abilities.ts:1896-1907,
    /// data/moves.ts:775-810): a Hangry Morpeko's Aura Wheel is Dark, so it
    /// hits a Ground-type Excadrill on every branch (an Electric one would be
    /// immune), the 100% self +1 Spe lands on every branch, and residual
    /// order 29 turns it back to Full Belly on every branch.
    #[test]
    fn step_chance_hangry_aura_wheel_is_dark_and_toggles_on_every_branch() {
        let p1 = TeamBuilder::from_json(r#"[
            {"species":"morpeko","gender":"M","level":50,"ability":"hungerswitch","nature":"hardy","moves":["aurawheel","splash","protect","rest"]}
        ]"#).unwrap();
        let p2 = TeamBuilder::from_json(r#"[
            {"species":"excadrill","gender":"M","level":50,"ability":"sandrush","nature":"hardy","moves":["splash"],"evs":{"hp":252,"def":252}}
        ]"#).unwrap();
        let mut b = Battle::new(BattleConfig { format: Format::Singles, seed: 0 }, p1, p2);
        let hangry = crate::data::SPECIES.iter().position(|s| s.slug == "morpekohangry").unwrap() as u16;
        b.set_forme(SideRef::P1, 0, hangry, true);
        let wheel = [Choice::Move { actor_slot: 0, move_slot: 0, target: Some(Target { side: SideRef::P2, slot: 0 }) }];
        let splash = [Choice::Move { actor_slot: 0, move_slot: 0, target: None }];
        let f = b.step_chance(&wheel, &splash, 6);
        assert_eq!(f.unmatched_total, 0);
        let total: f64 = f.outcomes.iter().map(|o| o.prob).sum();
        assert!((total - 1.0).abs() < 1e-9, "Σ prob = {total}");
        for o in &f.outcomes {
            let (m, t) = (o.battle.side(SideRef::P1).active_mon(0).unwrap(), o.battle.side(SideRef::P2).active_mon(0).unwrap());
            assert!(t.current_hp < t.stats.hp, "Dark Aura Wheel hits Ground: p={}", o.prob);
            assert_eq!(m.boosts[4], 1, "self +1 Spe: p={}", o.prob);
            assert_eq!(crate::data::SPECIES[m.species_id as usize].slug, "morpeko", "toggled back: p={}", o.prob);
        }
    }

    /// Parity test: step_chance must produce the same frontier the
    /// solver's enumerate_outcomes does. This is the load-bearing
    /// contract — when native branching lands in a future PR, this
    /// test still has to pass.
    ///
    /// Gated to release because both paths run the full record/replay
    /// machinery; in debug profile this is slow.
    #[test]
    #[ignore]
    fn step_chance_matches_solver_enumerate_release_only() {
        // Skipped here; integration test in vgc-solver covers the
        // parity claim (the solver IS the reference implementation in
        // v1). Future native-branching PR adds a tighter parity test
        // that doesn't depend on the solver crate.
    }
}
