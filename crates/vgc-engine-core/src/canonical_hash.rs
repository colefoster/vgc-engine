//! Canonical state-projection hash for transposition-table keys.
//!
//! The endgame-solver / outcome-frontier layer needs to dedup states across
//! enumeration combos. Hashing raw serde bytes of a `Battle` would be wrong:
//!
//! - The RNG state is not game state — two states that differ only in their
//!   PRNG should collapse to one TT entry.
//! - Transient per-step bookkeeping (`pending_queue_reorder`,
//!   `pursuit_intercepting`, `pursuit_consumed`, `ally_switch_pending`) is
//!   always cleared between `step()` calls; it must not be a hash input.
//! - Bench ordering is observable in the raw struct (`team: Vec<Pokemon>` +
//!   `active: [u8; 2]`) but is not game-significant. Two battles whose
//!   bench mons are the same multiset but in different team-vec order are
//!   the same game state for TT purposes.
//!
//! This module ships [`Battle::canonical_hash`] — a deterministic `u64`
//! derived from a [`CanonicalBattleView`] that:
//!
//! 1. Pulls the active mons out positionally (slot 0 then slot 1 per side).
//!    Active position matters (it's where lead-vs-back decisions resolve).
//! 2. Sorts the bench mons by a canonical key tuple so permutations collide.
//! 3. Omits the RNG and the per-step transient queues entirely.
//!
//! The projection is defined by the serde views below
//! ([`Battle::canonical_hash_reference`] serializes them into a hasher).
//! [`Battle::canonical_hash`] runs once per enumerated outcome, on the
//! solver's hot path, so it walks the same fields by hand into fixed-layout
//! blocks instead (about 5x cheaper; see `docs/solver/fast-keys.md`). The two
//! give different values but the same equivalence classes; the `key-audit`
//! feature checks that on every call.
//!
//! See `plans/endgame_solver_campaign.md` § M2 for the projection spec.

use serde::ser::{SerializeStruct, Serializer};
use serde::Serialize;
use std::hash::Hasher;

use crate::battle::{Battle, BattleConfig, FutureEffect, WishEffect};
use crate::hash_ser::{fold_mul, K1, K2};
use crate::pokemon::{Pokemon, Volatile, VolatileKind, VolatileSet};
use crate::side::{Side, SideConditions, SideRef};

// `FinalStats`, `StatSpread`, `Status` are reached through `&Pokemon`
// field access in the manual `Serialize` impl below — no direct
// imports needed.
use crate::terrain::Terrain;
use crate::weather::Weather;

/// Canonical projection of one Pokémon (the flag: the format has Endless Battle
/// Clause, so staleness counts) — every field that the engine
/// genuinely consults from this state onward. Notable OMISSIONS (all
/// proven safe in PR-J by the cited reset sites):
///
/// - `last_attacker`, `last_attacker_category`, `last_damage_taken`,
///   `last_phys_attacker`, `last_phys_damage`, `last_spec_attacker`,
///   `last_spec_damage`: all cleared at the top of every `step()` in
///   `Battle::start_turn` (`battle.rs:1543-1549`) and again on
///   `on_switch_in` (`battle.rs:2205-2211`). Only ever read WITHIN the
///   step that set them (Counter / Mirror Coat / Metal Burst /
///   Stamina / Anger Point / Berserk), so any value carried into a TT
///   lookup point is dead-on-arrival — the next step wipes it before
///   any consumer can see it.
/// - `can_mega_evolve` and `move_locks` are already `#[serde(skip)]`
///   on `Pokemon` (derived caches of `item_id` / `species_id` and the
///   volatile bitset respectively), so they're inert here too.
struct CanonicalPokemonView<'a>(&'a Pokemon, bool);

/// PR-K1 — universal coarse 8-bucket HP hash projection.
///
/// Maps `(current_hp, max_hp)` to a bucket index whose boundaries are
/// the union of every `if hp <op> threshold` site in the engine. Two
/// HP values in the same bucket take the same branch at those sites, for
/// Pokemon that don't carry continuous-HP-fraction moves. **A deliberate
/// approximation all the same:** the next hit is taken from the exact HP, so
/// 55 % and 95 %, one bucket, can part at a KO. The solver gives both the
/// value of whichever it met first, which costs accuracy.
///
/// See `docs/design/threshold-aware-canonical-hash.md` §3 for the
/// soundness analysis and §1 catalog of consult sites.
///
/// **Boundaries (integer-safe predicates, identical to engine code):**
///
/// | Bucket | Predicate                              | Range          |
/// |--------|----------------------------------------|----------------|
/// | 0      | `hp == 0`                              | KO             |
/// | 1      | `0 < hp && 4*hp <= max`                | `(0, 1/4]`     |
/// | 2      | `4*hp > max && 3*hp <= max`            | `(1/4, 1/3]`   |
/// | 3      | `3*hp > max && 100*hp <= 33*max`       | `(1/3, 33%]`   |
/// | 4      | `100*hp > 33*max && 2*hp <= max`       | `(33%, 1/2]`   |
/// | 5      | `2*hp > max && hp < max`               | `(1/2, max)`   |
/// | 6      | (reserved — unused in coarse form)     |                |
/// | 7      | `hp == max`                            | full HP        |
///
/// Bucket 6 is reserved for a future Multiscale-half refinement that
/// could split (1/2, max) — kept unused so the index space matches the
/// 8-slot inventory in the design doc §3.
///
/// FIXME(gluttony): when Gluttony lands, the B8/B9 pinch-berry
/// boundaries shift from 1/4 to 1/2 for Gluttony holders. Bucket 1's
/// justification then needs an item-conditional refinement. Tracked
/// in design doc §6 risk R6.
fn hp_bucket_coarse(current_hp: u16, max_hp: u16) -> u8 {
    if current_hp == 0 { return 0; }
    if current_hp == max_hp { return 7; }
    let hp = current_hp as u32;
    let max = max_hp as u32;
    if 4 * hp <= max { return 1; }            // (0, 1/4]
    if 3 * hp <= max { return 2; }            // (1/4, 1/3]
    if 100 * hp <= 33 * max { return 3; }     // (1/3, 33%]
    if 2 * hp <= max { return 4; }            // (33%, 1/2]
    5                                          // (1/2, max)
}

/// PR-K2 — Pokemon whose user-side BP / damage scales with `current_hp`
/// as a *monotone* function of HP fraction. Bucketing by the engine's
/// own `floor(150 * hp / max)` formula collapses HP values that produce
/// identical downstream BP / fixed-damage, preserving solver semantics.
///
/// - Eruption / Water Spout / Dragon Energy: `BP = max(1, floor(150 * hp / max))`
///   (see `damage.rs:898-910`).
/// - Final Gambit: damage = `attacker.current_hp` — every distinct HP
///   value is a distinct damage value, but `floor(150 * hp / max)` is
///   monotone non-decreasing in hp so HP values that share a quotient
///   also share the resulting state's downstream branching equivalence
///   class (the resulting defender HP collapses by the same hp_bucket
///   rule on the other side).
///
/// See `docs/design/threshold-aware-canonical-hash.md` §4 Strategy A.
const SCALING_HP_USER_MOVES: &[u16] = &[
    crate::data::move_id::ERUPTION,
    crate::data::move_id::WATERSPOUT,
    crate::data::move_id::DRAGONENERGY,
    crate::data::move_id::FINALGAMBIT,
];

/// PR-K2 — Pokemon whose move resolution reads `current_hp` (own or
/// target) in a way that is NOT monotone in hp fraction (Endeavor sets
/// defender.hp = attacker.hp; Pain Split averages; Super Fang/Ruination
/// deal `target.hp / 2` fixed damage where parity matters). Bucketing
/// would silently merge states with distinct post-resolution HP.
///
/// See `docs/design/threshold-aware-canonical-hash.md` §4 Strategy A.
const EXACT_HP_USER_MOVES: &[u16] = &[
    crate::data::move_id::ENDEAVOR,
    crate::data::move_id::PAINSPLIT,
    crate::data::move_id::SUPERFANG,
    crate::data::move_id::RUINATION,
];

#[inline]
fn has_any_move(mon: &Pokemon, moves: &[u16]) -> bool {
    for m in mon.moves.iter() {
        if moves.contains(m) {
            return true;
        }
    }
    false
}

/// PR-K2 — per-Pokemon classification. Pokemon carrying continuous-HP
/// moves (§1.C in `docs/design/threshold-aware-canonical-hash.md`) get
/// either an exact HP hash or a `floor(150 * hp / max)` scaling bucket,
/// per move family. Pokemon without any such move use PR-K1's universal
/// 8-bucket coarse projection.
///
/// Returns `u32` (was `u8` in PR-K1) so it can accommodate exact HP
/// values up to `u16::MAX`. The 8 PR-K1 indices (0..=7) are still used
/// for the coarse path; scaling holders emit values in `[0, 150]`;
/// exact holders emit values in `[0, 65535]`. The three subdomains
/// overlap numerically, but the path taken is a deterministic function
/// of `mon.moves`, so two states whose moveset is identical and whose
/// HP is in the same bucket / scaling class / exact value collide
/// correctly. States with different movesets are already distinguished
/// by the serialized `moves` field on the same Pokemon view.
fn hp_bucket(mon: &Pokemon) -> u32 {
    hp_bucket_at(mon, mon.current_hp)
}

/// The `hp_bucket` value `mon` would have at a HYPOTHETICAL `current_hp`,
/// using the same per-move classification as [`hp_bucket`]. Used by
/// `compute_damage_segments` in `battle.rs` to partition the 16 damage
/// rolls by the defender's post-hit canonical bucket (one representative
/// roll per contiguous bucket-segment) — the hp_bucket-segment collapse
/// that supersedes the lossy `ko_split` survivor pinning. `pub(crate)` —
/// engine-only.
pub(crate) fn hp_bucket_at(mon: &Pokemon, hp: u16) -> u32 {
    if has_any_move(mon, EXACT_HP_USER_MOVES) {
        return hp as u32;
    }
    if has_any_move(mon, SCALING_HP_USER_MOVES) {
        let max = (mon.stats.hp as u32).max(1);
        return (150u32 * hp as u32) / max;
    }
    hp_bucket_coarse(hp, mon.stats.hp) as u32
}

impl<'a> Serialize for CanonicalPokemonView<'a> {
    fn serialize<S: Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        let p = self.0;
        // Field count below MUST equal the number of `serialize_field`
        // calls — serde checks this in debug builds.
        let mimic = (p.mimic.slot != 255) as usize;
        let mut s = ser.serialize_struct("Pokemon", 61 + mimic)?;
        s.serialize_field("species_id", &p.species_id)?;
        // The forme a non-permanent change returns to (`forme_origin_key`).
        // A legacy core Minior that still knows its colour hashes like a
        // fresh one.
        s.serialize_field("forme_origin", &forme_origin_key(p))?;
        s.serialize_field("level", &p.level)?;
        s.serialize_field("gender", &(p.gender as u8))?;
        s.serialize_field("moves", &p.moves)?;
        s.serialize_field("pp", &p.pp)?;
        s.serialize_field("max_pp_override", &p.max_pp_override)?;
        s.serialize_field("ability_id", &p.ability_id)?;
        s.serialize_field("ability_override", &p.ability_override)?;
        s.serialize_field("item_id", &p.item_id)?;
        s.serialize_field("consumed_item", &p.consumed_item)?;
        s.serialize_field("stats", &p.stats)?;
        // PR-K1 — hash the coarse 8-bucket HP projection, NOT exact HP.
        // The 8 buckets are unions of the open intervals between every
        // engine-consulted HP threshold (Sturdy / Sash / Multiscale /
        // Sitrus / Oran / Berserk / Anger Shell / Belly Drum / Fillet
        // Away / Custap / pinch berries / Defeatist / Overgrow-family /
        // Substitute cost / Clangorous Soul / KO). Two HP values in
        // the same bucket take the same branch at every such site, but
        // not the same further hits: everything between half and full is
        // one bucket. A deliberate approximation, at a cost in accuracy
        // (`hp_bucket_coarse`). Worse for Pokemon carrying
        // continuous-HP moves (Eruption / Water Spout / Dragon Energy /
        // Endeavor / Pain Split / Super Fang / Ruination / Final
        // Gambit) — PR-K2 fixes via per-Pokemon classification.
        // See `hp_bucket` and `docs/design/threshold-aware-canonical-hash.md`.
        // PR-K2 — per-Pokemon classification: Eruption/WaterSpout/
        // DragonEnergy/FinalGambit users hash with `floor(150 * hp / max)`;
        // Endeavor/PainSplit/SuperFang/Ruination users hash EXACT hp;
        // everyone else uses PR-K1's 8-bucket coarse projection. The
        // emitted field type widens to u32 to cover the exact-HP path.
        s.serialize_field("hp_bucket", &hp_bucket(p))?;
        s.serialize_field("ivs", &p.ivs)?;
        s.serialize_field("evs", &p.evs)?;
        s.serialize_field("nature_id", &p.nature_id)?;
        s.serialize_field("status", &(p.status as u8))?;
        // Sleep Clause Mod counts only sleep a foe caused.
        s.serialize_field("slept_by_ally", &(p.status == crate::pokemon::Status::Sleep && p.slept_by_ally))?;
        s.serialize_field("stale", &if self.1 { p.stale } else { 0 })?;
        s.serialize_field("ignore_ability_move", &p.ignore_ability_move)?;
        s.serialize_field("boosts", &p.boosts)?;
        s.serialize_field("fainted", &p.fainted)?;
        s.serialize_field("turns_active", &p.turns_active)?;
        s.serialize_field("move_actions", &p.move_actions)?;
        // Transform / Imposter: the state restored on switch-out.
        s.serialize_field("transform_base", &p.transform_base)?;
        // PR-J — last_attacker / last_attacker_category /
        // last_damage_taken / last_phys_* / last_spec_* OMITTED:
        // wiped at top of every `step()` by `Battle::start_turn`
        // (`battle.rs:1543-1549`) and on `on_switch_in`
        // (`battle.rs:2205-2211`). Only ever read WITHIN the step
        // that set them (Counter / Mirror Coat / Metal Burst /
        // Stamina / Anger Point / Berserk), so any carryover
        // across a TT lookup boundary is dead-on-arrival.
        s.serialize_field("last_used_move_slot", &p.last_used_move_slot)?;
        s.serialize_field("last_used_move_target", &p.last_used_move_target)?;
        s.serialize_field("boosted_stat", &p.boosted_stat)?;
        s.serialize_field("booster_locked", &p.booster_locked)?;
        // PR-K3 — wrap the volatile registry to collapse the Substitute
        // payload (sub_hp) from the full u16 to a `{0, 1}` presence flag.
        // A deliberate approximation, at a cost in accuracy: the Substitute's
        // HP lasts from turn to turn, and whether the next hit breaks one at 50
        // or at 80 can differ. The key only says that it is there.
        s.serialize_field("volatiles", &CanonicalVolatileSetView(&p.volatiles))?;
        s.serialize_field("semi_invuln", &p.semi_invuln)?;
        s.serialize_field("charging_turns", &p.charging_turns)?;
        s.serialize_field("charging_move_slot", &p.charging_move_slot)?;
        s.serialize_field("must_recharge", &p.must_recharge)?;
        s.serialize_field("lockin_turns", &p.lockin_turns)?;
        s.serialize_field("lockin_move_slot", &p.lockin_move_slot)?;
        s.serialize_field("lockin_true", &p.lockin_true)?;
        s.serialize_field("lost_focus", &p.lost_focus)?;
        s.serialize_field("metronome_count", &p.metronome_count)?;
        s.serialize_field("metronome_move", &p.metronome_move)?;
        s.serialize_field("tera_type", &p.tera_type)?;
        s.serialize_field("terastallized", &p.terastallized)?;
        s.serialize_field("stellar_boosted_types", &p.stellar_boosted_types)?;
        s.serialize_field("crit_stage_volatile", &p.crit_stage_volatile)?;
        s.serialize_field("ability_suppressed", &p.ability_suppressed)?;
        s.serialize_field("item_suppressed", &p.item_suppressed)?;
        s.serialize_field("slow_start_active_turns", &p.slow_start_active_turns)?;
        s.serialize_field("truant_loafing", &p.truant_loafing)?;
        s.serialize_field("trace_stopped", &p.trace_stopped)?;
        s.serialize_field("embodied", &p.embodied)?;
        s.serialize_field("times_attacked", &p.times_attacked)?;
        s.serialize_field("type_override", &p.type_override)?;
        s.serialize_field("protean_used", &p.protean_used)?;
        s.serialize_field("disguise_busted", &p.disguise_busted)?;
        s.serialize_field("syrup_triggered", &p.syrup_triggered)?;
        s.serialize_field("micle_next_move", &p.micle_next_move)?;
        s.serialize_field("micle_turns", &if p.micle_next_move { p.micle_turns } else { 0 })?;
        s.serialize_field("unburden_active", &p.unburden_active)?;
        s.serialize_field("gluttony_off", &p.gluttony_off)?;
        s.serialize_field("gem_lit", &p.gem_lit)?;
        s.serialize_field("happiness", &p.happiness)?;
        s.serialize_field("stats_at_50", &p.stats_at_50)?;
        s.serialize_field("mega_stone_gained", &p.mega_stone_gained)?;
        s.serialize_field("set_ability_id", &p.set_ability_id)?;
        s.serialize_field("ate_berry", &p.ate_berry)?;
        s.serialize_field("borrowed_slot", &p.borrowed_slot)?;
        s.serialize_field("once_boosts", &p.once_boosts)?;
        s.serialize_field("commanding", &p.commanding)?;
        s.serialize_field("commanded", &p.commanded)?;
        s.serialize_field("cud_chew_berry", &p.cud_chew_berry)?;
        s.serialize_field("cud_chew_counter", &p.cud_chew_counter)?;
        s.serialize_field("supreme_overlord_fallen", &p.supreme_overlord_fallen)?;
        s.serialize_field("move_last_turn_result", &(p.move_last_turn_result as u8))?;
        s.serialize_field("moves_used", &p.moves_used)?;
        // Mimic's own slot, only while it holds a copied move.
        if mimic == 1 {
            s.serialize_field("mimic", &p.mimic)?;
        }
        s.end()
    }
}

/// PR-K3 — canonical projection of the `VolatileSet`. Emits the raw
/// `items` / `len` / `present` triple (same shape as the derived
/// `Serialize` PR-J keyed on) but normalizes the **Substitute** payload
/// from the raw sub_hp (u16, up to ~max_hp/4 distinct values) to a
/// single presence bit. Every other volatile's payload is emitted
/// verbatim — `Sleep` (remaining turns), `Confusion` (remaining turns),
/// `ToxicCounter` (1..=15), `Encore` / `Disable` / `Taunt` / `HealBlock`
/// / `MagnetRise` / `ThroatChop` / `AllySwitch` / `PartialTrap` / `Stall`
/// (all `payload`-encoded turns or slot info) all remain EXACT.
///
/// **Substitute is a deliberate approximation.** Its HP lasts across turns, and
/// the next hit may break one at 50 HP and not one at 80: two such states share
/// a key, and the solver gives both the value of whichever it met first. Fewer
/// nodes, at a cost in accuracy (design doc §8.1).
///
/// **Why the other counter payloads are NOT collapsed:** Sleep /
/// Confusion / Toxic / Encore / Disable / Taunt / HealBlock / MagnetRise
/// / ThroatChop residual countdowns each gate a future-state cliff (the
/// volatile clears at `turns_remaining == 0`). Collapsing `{turns=1,
/// turns=3}` to "active" would merge states whose downstream evolution
/// genuinely differs — different cliff turn → different Nash value. Per
/// design doc §2 + conservative bias from the PR-K3 brief, keep exact.
struct CanonicalVolatileSetView<'a>(&'a VolatileSet);

impl<'a> Serialize for CanonicalVolatileSetView<'a> {
    fn serialize<S: Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        let vs = self.0;
        // Copy the items array and patch any Substitute payload to 1.
        // Volatile is `Copy`, so this is a stack memcpy.
        let mut items: [Volatile; 8] = vs.items;
        for v in items.iter_mut().take(vs.len as usize) {
            // The hurtThisTurn HP only matters to Emergency Exit within the turn;
            // like HP itself it must not split the hash.
            if v.kind == VolatileKind::DamagedThisTurn {
                v.payload = 0;
            }
            if v.kind == VolatileKind::Substitute && v.payload > 0 {
                v.payload = 1;
            }
        }
        let mut s = ser.serialize_struct("VolatileSet", 3)?;
        s.serialize_field("items", &items)?;
        s.serialize_field("len", &vs.len)?;
        s.serialize_field("present", &vs.present)?;
        s.end()
    }
}

/// Newtype wrapper around `&SideConditions` whose `Serialize` impl
/// emits the persistent fields only. Notable OMISSIONS (all cleared
/// at end of step in `Battle::end_of_turn`, `battle.rs:1828-1835`,
/// so they're always `false` at any non-mid-step TT lookup site):
///
/// - `wide_guard_this_turn`, `quick_guard_this_turn`,
///   `mat_block_this_turn`, `crafty_shield_this_turn`,
///   `round_used_this_turn`.
struct CanonicalSideConditionsView<'a>(&'a SideConditions);

impl<'a> Serialize for CanonicalSideConditionsView<'a> {
    fn serialize<S: Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        let c = self.0;
        let mut s = ser.serialize_struct("SideConditions", 17)?;
        s.serialize_field("tailwind_turns", &c.tailwind_turns)?;
        s.serialize_field("reflect_turns", &c.reflect_turns)?;
        s.serialize_field("light_screen_turns", &c.light_screen_turns)?;
        s.serialize_field("aurora_veil_turns", &c.aurora_veil_turns)?;
        s.serialize_field("safeguard_turns", &c.safeguard_turns)?;
        s.serialize_field("mist_turns", &c.mist_turns)?;
        s.serialize_field("stealth_rock", &c.stealth_rock)?;
        s.serialize_field("toxic_spikes_layers", &c.toxic_spikes_layers)?;
        s.serialize_field("spikes_layers", &c.spikes_layers)?;
        s.serialize_field("sticky_web", &c.sticky_web)?;
        s.serialize_field("tera_used", &c.tera_used)?;
        s.serialize_field("mega_used", &c.mega_used)?;
        s.serialize_field("fire_pledge_turns", &c.fire_pledge_turns)?;
        s.serialize_field("grass_pledge_turns", &c.grass_pledge_turns)?;
        s.serialize_field("water_pledge_turns", &c.water_pledge_turns)?;
        s.serialize_field("revived_faints", &c.revived_faints)?;
        s.serialize_field("hazard_order", &ranks(c.hazard_order))?;
        // PR-J — *_this_turn fields intentionally omitted.
        s.end()
    }
}

/// Canonical projection of one side: the active slots positionally,
/// the bench sorted by a canonical key, and the side-wide conditions.
/// `active_0` / `active_1` are `None` when `Side::active[i] == 255` (the
/// "no replacement available" sentinel).
#[derive(Serialize)]
struct CanonicalSideView<'a> {
    active_0: Option<CanonicalPokemonView<'a>>,
    active_1: Option<CanonicalPokemonView<'a>>,
    bench: Vec<CanonicalPokemonView<'a>>,
    conditions: CanonicalSideConditionsView<'a>,
}

/// Canonical projection of the whole battle. Excludes RNG state and every
/// transient per-step field by construction (they aren't even named here).
#[derive(Serialize)]
struct CanonicalBattleView<'a> {
    decision_phases: bool,
    // Rules a battle keeps from start to end.
    sleep_clause_mod: bool,
    endless: crate::endless::EndlessClause,
    // The clause's loser goes by each side's order, where its sets can cycle a Berry.
    cycling_order: [[u8; 6]; 2],
    config: &'a BattleConfig,
    p1: CanonicalSideView<'a>,
    p2: CanonicalSideView<'a>,
    weather: &'a Weather,
    weather_turns: u8,
    // Skipped while 255 (no strong weather) so every older hash is unchanged.
    #[serde(skip_serializing_if = "is_no_primal")]
    primal_weather_src: u8,
    terrain: &'a Terrain,
    terrain_turns: u8,
    trick_room_turns: u8,
    gravity_turns: u8,
    magic_room_turns: u8,
    wonder_room_turns: u8,
    // Skipped while 0 so every Fairy-Lock-free hash is unchanged.
    #[serde(skip_serializing_if = "crate::battle::is_zero_u8")]
    fairy_lock_turns: u8,
    fainted_since: u8,
    champions: bool,
    champions_mb: bool,
    last_move_any: u16,
    seats: [Seat; 4],
    #[serde(skip_serializing_if = "no_echoed_voice")]
    echoed_voice: crate::battle::EchoedVoice,
    #[serde(skip_serializing_if = "no_lunar_dance")]
    lunar_dance: [[bool; 2]; 2],
    // A Healing Wish still waiting, and which wishes a Swap has reached.
    healing_wish: [[bool; 2]; 2],
    wish_swapped: u16,
    // The opt-in ally-target action space: a transposition table must not
    // mix nodes expanded with and without it. Skipped while off so every
    // existing hash is unchanged.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    ally_targets: bool,
    future_pending: &'a [[Option<FutureEffect>; 2]; 2],
    wish_pending: &'a [[Option<WishEffect>; 2]; 2],
    turn: u32,
    ended: &'a Option<Option<SideRef>>,
}

/// Retaliate reads whether an ally fainted last turn: bit 0 and 1 for the sides with a
/// faint the next turn start will count, 0 where nobody in the battle can use the move.
fn fainted_since(b: &Battle) -> u8 {
    let sides = [&b.p1, &b.p2];
    let news = |i: usize| ((sides[i].total_fainted() > b.fainted_seen[i]) as u8) << i;
    let bits = news(0) | news(1);
    let possible = || {
        sides.iter().any(|s| {
            s.team.iter().any(|m| m.moves.iter().any(|&x| matches!(x, crate::data::move_id::RETALIATE | crate::data::move_id::METRONOME)))
        })
    };
    if bits != 0 && possible() { bits } else { 0 }
}

/// Places in an order, counted from 1: the stamps' distances say nothing. 0 for those without
/// a stamp, and for all where fewer than two have one.
fn ranks(stamps: [u8; 4]) -> [u8; 4] {
    if stamps.iter().filter(|&&x| x != 0).count() < 2 {
        return [0; 4];
    }
    stamps.map(|x| if x == 0 { 0 } else { 1 + stamps.iter().filter(|&&y| y != 0 && y < x).count() as u8 })
}

/// The battle's last move, where somebody can use Copycat, or Metronome to call it.
fn last_move_any(b: &Battle) -> u16 {
    if in_battle(b, &[crate::data::move_id::COPYCAT]) { b.last_move_any } else { u16::MAX }
}

/// Whether anybody has one of these moves, or Metronome, which can call them. On either side: what one mon has,
/// Copycat, Mimic and Transform give another.
fn in_battle(b: &Battle, moves: &[u16]) -> bool {
    let has = |x: u16| x == crate::data::move_id::METRONOME || moves.contains(&x);
    [&b.p1, &b.p2].iter().any(|s| s.team.iter().any(|m| m.moves.iter().any(|&x| has(x)) || has(m.borrowed_slot.0)))
}

/// What a mon keeps only while it holds a seat, so that one back on the bench is the same mon whatever it
/// did, and what it owes to other mons, by nothing that names a place in the team.
#[derive(Clone, Copy, Default, PartialEq, Serialize)]
struct Seat {
    /// `ability_order` as a place among the seats, where two hold an ability whose ties it decides, or draw moves in.
    ability_order: u8,
    /// 1 for an Illusion that is up, on which Transform fails; 2 for one of an Ogerpon or a Terapagos, which
    /// ends as its holder Terastallizes.
    illusion: u8,
    /// The Tatsugiri in its mouth, as Order Up asks: its species + 1, then 0x8000 if it is up and on the field.
    commanded_by: u16,
    last_move_id: u16,
    /// Conversion 2's reading: a called or copied move, else `last_move_id`.
    last_called_move: u16,
    foe_boosts_pending: [i8; 7],
    foe_boosts_herb: bool,
    ripen_weaken: bool,
    defense_curl: bool,
    added_type: u8,
    /// In doubles, the foes that have hit it, on any turn, where somebody can use Metal Burst or Comeuppance: the move's aim, so
    /// whose Pressure it pays (data/moves.ts metalburst onModifyTarget). By place in the team.
    foe_hits: [u8; 4],
}

fn seats(b: &Battle) -> [Seat; 4] {
    use crate::data::ability_id as A;
    let mut out = [Seat::default(); 4];
    let mut stamps = [None; 4];
    let aims = two_a_side(b) && in_battle(b, &[crate::data::move_id::METALBURST, crate::data::move_id::COMEUPPANCE]);
    for (i, (s, slot)) in [(&b.p1, 0), (&b.p1, 1), (&b.p2, 0), (&b.p2, 1)].into_iter().enumerate() {
        let Some(m) = s.active_mon(slot) else { continue };
        if matches!(crate::ability::current_ability(m), A::LIGHTNINGROD | A::STORMDRAIN | A::DANCER) || m.redirecting_this_turn() {
            stamps[i] = Some(m.ability_order);
        }
        out[i] = Seat {
            ability_order: 0,
            illusion: s.team.get(m.illusion as usize).map_or(0, |d| 1 + matches!(d.species().num, 1017 | 1024) as u8),
            commanded_by: 0,
            last_move_id: m.last_move_id,
            last_called_move: if m.last_called_move != u16::MAX { m.last_called_move } else { m.last_move_id },
            foe_boosts_pending: m.foe_boosts_pending,
            foe_boosts_herb: m.foe_boosts_herb,
            ripen_weaken: m.ripen_weaken,
            defense_curl: m.defense_curl,
            added_type: m.added_type,
            foe_hits: if aims { m.foe_hits } else { [0; 4] },
        };
        if m.commanded {
            if let Some(t) = s.team.get(m.commanded_by as usize) {
                let up = t.is_alive() && s.active.contains(&m.commanded_by);
                out[i].commanded_by = t.transform_base.as_ref().map_or(t.species_id, |t| t.species_id) + 1 | (up as u16) << 15;
            }
        }
    }
    if stamps.iter().flatten().count() > 1 {
        for (seat, stamp) in out.iter_mut().zip(stamps) {
            seat.ability_order = stamp.map_or(0, |x| 1 + stamps.iter().flatten().filter(|&&y| y < x).count() as u8);
        }
    }
    out
}

/// A side's order, where something reads it: a Berry's cycle, Illusion's pick, Beat Up's hits.
fn cycling_order(b: &Battle) -> [[u8; 6]; 2] {
    let beat_up = in_battle(b, &[crate::data::move_id::BEATUP]);
    let reads = |s: &Side| beat_up || s.team.iter().any(|m| m.ability_id == crate::data::ability_id::ILLUSION);
    let order = |i: usize, s: &Side| if b.endless.berry[i] != 0 && b.endless.cycle[i] != 0 || reads(s) { s.ps_order } else { [0; 6] };
    [order(0, &b.p1), order(1, &b.p2)]
}

fn no_echoed_voice(v: &crate::battle::EchoedVoice) -> bool {
    *v == crate::battle::EchoedVoice::default()
}

fn no_lunar_dance(v: &[[bool; 2]; 2]) -> bool {
    *v == [[false; 2]; 2]
}

/// Sort key for canonical bench ordering. Tuple covers identity and
/// in-game-significant runtime state so two distinct bench mons can't
/// collide, while genuinely interchangeable duplicates do.
fn bench_sort_key(p: &Pokemon) -> (u16, u16, u16, u8, u16, u8, u8, u8, u16) {
    (
        p.species_id,
        p.item_id,
        p.ability_id,
        p.status as u8,
        p.current_hp,
        p.level,
        p.gender as u8,
        // Fainted bench mons sort to the end relative to live ones — they
        // matter for game state (faint count, terminal check) but should
        // group together for stable ordering.
        u8::from(p.fainted),
        // Hashed below; as a key too, so two benched mons that differ only
        // in the forme they return to sort the same either way.
        forme_origin_key(p),
    )
}

/// The forme a non-permanent forme change returns to, where it differs
/// between otherwise-equal states: Shields Down's Minior core colour,
/// Hunger Switch's Morpeko set forme (a direct Morpeko-Hangry set switches
/// back in Hangry), and Gulp Missile's Cramorant set forme (a direct
/// Gulping set switches back in Gulping). u16::MAX for none, a legacy
/// unknown origin or a transformed mon, and for every other species. Adding
/// the Cramorant arm changed the absolute hash of every state holding a
/// non-transformed Cramorant forme with a recorded Cramorant set species;
/// other states hash as before.
fn forme_origin_key(p: &Pokemon) -> u16 {
    if p.species_id == crate::data::species_id::MINIORMETEOR || crate::pokemon::is_minior_core(p.species_id) {
        p.minior_core_species().unwrap_or(u16::MAX)
    } else if crate::pokemon::is_morpeko(p.species_id) {
        p.morpeko_origin().unwrap_or(u16::MAX)
    } else if crate::pokemon::is_cramorant(p.species_id) && p.transform_base.is_none() {
        // A transformed mon (a Cramorant set included) reverts its Transform
        // instead, so it has no Gulp origin.
        p.cramorant_origin().unwrap_or(u16::MAX)
    } else {
        u16::MAX
    }
}

fn canonical_side<'a>(side: &'a Side, endless: bool) -> CanonicalSideView<'a> {
    let a0 = side.active[0];
    let a1 = side.active[1];
    let active_0 = (a0 != 255).then(|| CanonicalPokemonView(&side.team[a0 as usize], endless));
    let active_1 = (a1 != 255).then(|| CanonicalPokemonView(&side.team[a1 as usize], endless));
    let mut bench: Vec<&Pokemon> = side
        .team
        .iter()
        .enumerate()
        .filter(|(i, _)| *i as u8 != a0 && *i as u8 != a1)
        .map(|(_, p)| p)
        .collect();
    bench.sort_by_key(|p| bench_sort_key(p));
    let bench_views: Vec<CanonicalPokemonView<'a>> =
        bench.into_iter().map(|p| CanonicalPokemonView(p, endless)).collect();
    CanonicalSideView {
        active_0,
        active_1,
        bench: bench_views,
        conditions: CanonicalSideConditionsView(&side.conditions),
    }
}

impl Battle {
    /// Deterministic `u64` hash of the canonical game-state projection.
    ///
    /// Equal hashes are STRONG evidence the two states are TT-equivalent
    /// (subject to the std `DefaultHasher` collision floor); unequal
    /// hashes are a definitive "not the same node" answer. Two battles
    /// with different `Rng` state, different `pending_queue_reorder`,
    /// different `pursuit_*` bookkeeping, or different bench *order*
    /// (same multiset) hash to the SAME value. Two battles with a
    /// different active mon at slot 0, different turn, different active
    /// HP, etc. hash to DIFFERENT values.
    ///
    /// Suitable as the key type of the solver-side transposition table.
    /// Computed by a hand-written walk over the same projection
    /// ([`Battle::canonical_hash_reference`] is the serde version it must
    /// agree with: equal here iff equal there). No allocation.
    pub fn canonical_hash(&self) -> u64 {
        let h = fast_key(self);
        #[cfg(feature = "key-audit")]
        key_audit::check(h, self.canonical_hash_reference());
        h
    }

    /// The canonical projection serialized through serde into a hasher: the
    /// reference definition of the TT key. [`Battle::canonical_hash`] must
    /// induce exactly the same equivalence classes (its values differ). Kept
    /// for the equivalence tests and the `key-audit` feature; several times
    /// slower. Process-local: field names hash by address.
    #[doc(hidden)]
    pub fn canonical_hash_reference(&self) -> u64 {
        let view = CanonicalBattleView {
            decision_phases: self.decision_phases,
            sleep_clause_mod: self.sleep_clause_mod,
            endless: self.endless,
            cycling_order: cycling_order(self),
            ally_targets: self.ally_targets,
            config: &self.config,
            p1: canonical_side(&self.p1, self.endless.on),
            p2: canonical_side(&self.p2, self.endless.on),
            weather: &self.weather,
            weather_turns: self.weather_turns,
            primal_weather_src: self.primal_weather_src,
            terrain: &self.terrain,
            terrain_turns: self.terrain_turns,
            trick_room_turns: self.trick_room_turns,
            gravity_turns: self.gravity_turns,
            magic_room_turns: self.magic_room_turns,
            wonder_room_turns: self.wonder_room_turns,
            fairy_lock_turns: self.fairy_lock_turns,
            fainted_since: fainted_since(self),
            champions: self.champions,
            champions_mb: self.champions_mb,
            last_move_any: last_move_any(self),
            seats: seats(self),
            echoed_voice: self.echoed_voice,
            lunar_dance: self.lunar_dance,
            healing_wish: self.healing_wish,
            wish_swapped: self.wish_swapped,
            future_pending: &self.future_pending,
            wish_pending: &self.wish_pending,
            turn: self.turn,
            ended: &self.ended,
        };
        let mut h = crate::hash_ser::FoldHasher::new();
        view.serialize(&mut crate::hash_ser::HashSer(&mut h))
            .expect("canonical projection serializes by construction");
        h.finish()
    }
}

// ---- Fast key -------------------------------------------------------------

fn two_a_side(b: &Battle) -> bool {
    b.format().active_count() > 1
}
//
// The same projection as the serde views above, written field by field into
// fixed-layout byte blocks and absorbed by a 4-lane folded-multiply hash.
// Every block has a fixed size and every variable part (an empty active slot,
// the bench length, an `Option`) is preceded by a tag or count, so the byte
// stream decodes back to the projected values: two states give the same
// stream iff they agree on every projected value, i.e. iff the serde
// projection agrees. Adding a field to a view means adding it to both walks;
// `fast_key_classifies_every_serialized_field` fails until a new serialized
// `Pokemon` / `SideConditions` / `Battle` field is classified.

/// Bytes one Pokémon writes (see `key_mon`), rounded up to whole 32-byte rows.
const MON_BLOCK: usize = 224;
const SIDE_BLOCK: usize = 32;
const BATTLE_BLOCK: usize = 224;

struct Cursor<'a> {
    b: &'a mut [u8],
    p: usize,
}

impl Cursor<'_> {
    #[inline(always)]
    fn u8(&mut self, v: u8) {
        self.b[self.p] = v;
        self.p += 1;
    }
    #[inline(always)]
    fn bool(&mut self, v: bool) {
        self.u8(v as u8);
    }
    #[inline(always)]
    fn bytes<const N: usize>(&mut self, v: [u8; N]) {
        self.b[self.p..self.p + N].copy_from_slice(&v);
        self.p += N;
    }
    #[inline(always)]
    fn u16(&mut self, v: u16) {
        self.bytes(v.to_le_bytes());
    }
    #[inline(always)]
    fn u32(&mut self, v: u32) {
        self.bytes(v.to_le_bytes());
    }
    #[inline(always)]
    fn u64(&mut self, v: u64) {
        self.bytes(v.to_le_bytes());
    }
}

/// Four independent folded-multiply chains over 32-byte rows (one word per
/// lane), so the multiplies overlap instead of forming one serial chain.
struct Lanes([u64; 4]);

impl Lanes {
    fn new() -> Self {
        Lanes([K2, K2 ^ 0x9e37_79b9_7f4a_7c15, K2 ^ 0x6a09_e667_f3bc_c908, K2 ^ 0xbb67_ae85_84ca_a73b])
    }

    #[inline]
    fn absorb(&mut self, block: &[u8]) {
        debug_assert_eq!(block.len() % 32, 0);
        let [mut a, mut b, mut c, mut d] = self.0;
        let w = |r: &[u8], i: usize| u64::from_le_bytes(r[i..i + 8].try_into().unwrap());
        for r in block.chunks_exact(32) {
            a = fold_mul(a ^ w(r, 0), K1);
            b = fold_mul(b ^ w(r, 8), K1);
            c = fold_mul(c ^ w(r, 16), K1);
            d = fold_mul(d ^ w(r, 24), K1);
        }
        self.0 = [a, b, c, d];
    }

    fn finish(self) -> u64 {
        let [a, b, c, d] = self.0;
        let mut h = fold_mul(a, K1);
        h = fold_mul(h ^ b, K1);
        h = fold_mul(h ^ c, K1);
        h = fold_mul(h ^ d, K1);
        fold_mul(h, K2 ^ 0x9e37_79b9_7f4a_7c15)
    }
}

/// `CanonicalPokemonView` as a fixed-layout block. Field order and widths
/// are free; what matters is that every field of the serde view is here.
fn key_mon(l: &mut Lanes, p: &Pokemon, endless: bool) {
    let mut buf = [0u8; MON_BLOCK];
    let mut w = Cursor { b: &mut buf, p: 0 };
    w.u16(p.species_id);
    w.u16(forme_origin_key(p));
    w.u8(p.level);
    w.u8(p.gender as u8);
    for m in p.moves {
        w.u16(m);
    }
    w.bytes(p.pp);
    w.bytes(p.max_pp_override);
    w.u16(p.ability_id);
    w.u16(p.ability_override);
    w.u16(p.item_id);
    w.u16(p.consumed_item);
    key_stats(&mut w, &p.stats);
    w.u32(hp_bucket(p));
    key_spread(&mut w, &p.ivs);
    key_spread(&mut w, &p.evs);
    w.u8(p.nature_id);
    w.u8(p.status as u8);
    w.bool(p.status == crate::pokemon::Status::Sleep && p.slept_by_ally);
    w.u8(if endless { p.stale } else { 0 });
    w.bool(p.ignore_ability_move);
    w.bytes(p.boosts.map(|b| b as u8));
    w.bool(p.fainted);
    w.u8(p.turns_active);
    w.u8(p.move_actions);
    match &p.transform_base {
        None => {
            w.u8(0);
            w.p += 28;
        }
        Some(t) => {
            let crate::pokemon::TransformBase { species_id, ability_id, stats, moves, pp } = t;
            w.u8(1);
            w.u16(*species_id);
            w.u16(*ability_id);
            key_stats(&mut w, stats);
            for m in moves {
                w.u16(*m);
            }
            w.bytes(*pp);
        }
    }
    w.u8(p.last_used_move_slot);
    w.u8(p.last_used_move_target);
    w.u8(p.boosted_stat);
    w.bool(p.booster_locked);
    // CanonicalVolatileSetView: all 8 slots (the tail past `len` included),
    // with the in-store Substitute / DamagedThisTurn payloads normalized.
    let vs = &p.volatiles;
    for (i, v) in vs.items.iter().enumerate() {
        let Volatile { kind, turns_remaining, mut payload } = *v;
        if i < vs.len as usize {
            if kind == VolatileKind::DamagedThisTurn {
                payload = 0;
            }
            if kind == VolatileKind::Substitute && payload > 0 {
                payload = 1;
            }
        }
        w.u8(kind as u8);
        w.u8(turns_remaining);
        w.u32(payload);
    }
    w.u8(vs.len);
    w.u64(vs.present);
    w.u8(p.semi_invuln);
    w.u8(p.charging_turns);
    w.u8(p.charging_move_slot);
    w.bool(p.must_recharge);
    w.u8(p.lockin_turns);
    w.u8(p.lockin_move_slot);
    w.u8(p.lockin_true);
    w.bool(p.lost_focus);
    w.u8(p.metronome_count);
    w.u16(p.metronome_move);
    w.u8(p.tera_type);
    w.bool(p.terastallized);
    w.u32(p.stellar_boosted_types);
    w.u8(p.crit_stage_volatile);
    w.bool(p.ability_suppressed);
    w.bool(p.item_suppressed);
    w.u8(p.slow_start_active_turns);
    w.bool(p.truant_loafing);
    w.bool(p.trace_stopped);
    w.bool(p.embodied);
    w.u8(p.times_attacked);
    w.bytes(p.type_override);
    w.bool(p.protean_used);
    w.bool(p.disguise_busted);
    w.bool(p.syrup_triggered);
    w.bool(p.micle_next_move);
    if p.micle_next_move {
        w.u8(p.micle_turns);
    }
    w.bool(p.unburden_active);
    w.bool(p.gluttony_off);
    w.bool(p.gem_lit);
    w.u8(p.happiness);
    w.bool(p.stats_at_50);
    w.bool(p.mega_stone_gained);
    w.u16(p.set_ability_id);
    w.bool(p.ate_berry);
    w.u16(p.borrowed_slot.0);
    w.u8(p.borrowed_slot.1);
    w.u8(p.once_boosts);
    w.bool(p.commanding);
    w.bool(p.commanded);
    w.u16(p.cud_chew_berry);
    w.u8(p.cud_chew_counter);
    w.u8(p.supreme_overlord_fallen);
    w.u8(p.move_last_turn_result as u8);
    w.u8(p.moves_used);
    if p.mimic.slot != 255 {
        w.u8(p.mimic.slot + 1);
        w.u8(p.mimic.pp);
        w.u8(p.mimic.max_pp);
        w.u8(p.mimic.target);
    }
    debug_assert!(w.p <= MON_BLOCK);
    l.absorb(&buf);
}

#[inline(always)]
fn key_stats(w: &mut Cursor, s: &crate::pokemon::FinalStats) {
    let crate::pokemon::FinalStats { hp, atk, def, spa, spd, spe } = *s;
    for v in [hp, atk, def, spa, spd, spe] {
        w.u16(v);
    }
}

#[inline(always)]
fn key_spread(w: &mut Cursor, s: &crate::pokemon::StatSpread) {
    let crate::pokemon::StatSpread { hp, atk, def, spa, spd, spe } = *s;
    w.bytes([hp, atk, def, spa, spd, spe]);
}

/// `CanonicalSideView`: a header (which active slots are filled, the bench
/// length, the persistent side conditions), then the active mons, then the
/// bench in `bench_sort_key` order (stable: ties keep team order).
fn key_side(l: &mut Lanes, side: &Side, endless: bool) {
    let (a0, a1) = (side.active[0], side.active[1]);
    let c = &side.conditions;
    let mut buf = [0u8; SIDE_BLOCK];
    let mut w = Cursor { b: &mut buf, p: 0 };
    let n_bench = side.team.iter().enumerate().filter(|(i, _)| *i as u8 != a0 && *i as u8 != a1).count();
    w.bool(a0 != 255);
    w.bool(a1 != 255);
    w.u32(n_bench as u32);
    w.u8(c.tailwind_turns);
    w.u8(c.reflect_turns);
    w.u8(c.light_screen_turns);
    w.u8(c.aurora_veil_turns);
    w.u8(c.safeguard_turns);
    w.u8(c.mist_turns);
    w.bool(c.stealth_rock);
    w.u8(c.toxic_spikes_layers);
    w.u8(c.spikes_layers);
    w.bool(c.sticky_web);
    w.bool(c.tera_used);
    w.bool(c.mega_used);
    w.u8(c.fire_pledge_turns);
    w.u8(c.grass_pledge_turns);
    w.u8(c.water_pledge_turns);
    w.u8(c.revived_faints);
    w.bytes(ranks(c.hazard_order));
    l.absorb(&buf);
    if a0 != 255 {
        key_mon(l, &side.team[a0 as usize], endless);
    }
    if a1 != 255 {
        key_mon(l, &side.team[a1 as usize], endless);
    }
    // Stable insertion sort of the bench by `bench_sort_key` — the order
    // `sort_by_key` gives — without allocating for any real team size.
    type Key = (u16, u16, u16, u8, u16, u8, u8, u8, u16);
    const STACK: usize = 16;
    let mut stack: [(Key, usize); STACK] = [(Default::default(), 0); STACK];
    let mut heap: Vec<(Key, usize)> = Vec::new();
    let bench: &mut [(Key, usize)] = if n_bench <= STACK { &mut stack[..n_bench] } else {
        heap.resize(n_bench, (Default::default(), 0));
        &mut heap[..]
    };
    let mut n = 0;
    for (i, p) in side.team.iter().enumerate() {
        if i as u8 == a0 || i as u8 == a1 {
            continue;
        }
        let k = (bench_sort_key(p), i);
        let mut j = n;
        while j > 0 && bench[j - 1].0 > k.0 {
            bench[j] = bench[j - 1];
            j -= 1;
        }
        bench[j] = k;
        n += 1;
    }
    for &(_, i) in bench.iter() {
        key_mon(l, &side.team[i], endless);
    }
}

fn fast_key(b: &Battle) -> u64 {
    let mut l = Lanes::new();
    let mut buf = [0u8; BATTLE_BLOCK];
    let mut w = Cursor { b: &mut buf, p: 0 };
    w.bool(b.decision_phases);
    w.bool(b.ally_targets);
    w.bool(b.sleep_clause_mod);
    let crate::endless::EndlessClause { on, berry, cycle } = b.endless;
    w.bool(on);
    w.bytes(berry);
    w.bytes(cycle);
    for order in cycling_order(b) {
        w.bytes(order);
    }
    let BattleConfig { format, seed } = &b.config;
    w.u8(*format as u8);
    w.u64(*seed);
    w.u8(b.weather as u8);
    w.u8(b.weather_turns);
    w.u8(b.primal_weather_src);
    w.u8(fainted_since(b));
    w.bool(b.champions);
    w.bool(b.champions_mb);
    w.u16(last_move_any(b));
    for s in seats(b) {
        w.u8(s.ability_order);
        w.u8(s.illusion);
        w.u16(s.commanded_by);
        w.u16(s.last_move_id);
        w.u16(s.last_called_move);
        w.bytes(s.foe_boosts_pending.map(|x| x as u8));
        w.bool(s.foe_boosts_herb);
        w.bool(s.ripen_weaken);
        w.bool(s.defense_curl);
        w.u8(s.added_type);
        w.bytes(s.foe_hits);
    }
    w.u8(b.terrain as u8);
    w.u8(b.terrain_turns);
    w.u8(b.trick_room_turns);
    w.u8(b.gravity_turns);
    w.u8(b.magic_room_turns);
    w.u8(b.wonder_room_turns);
    w.u8(b.fairy_lock_turns);
    w.u8(b.echoed_voice.turns);
    w.u8(b.echoed_voice.multiplier);
    for x in b.lunar_dance.iter().chain(&b.healing_wish).flatten() {
        w.bool(*x);
    }
    w.u16(b.wish_swapped);
    for f in b.future_pending.iter().flatten() {
        match f {
            None => {
                w.u8(0);
                w.p += 5;
            }
            Some(FutureEffect { turns, source_side, source_team_idx, move_id }) => {
                w.u8(1);
                w.u8(*turns);
                w.u8(*source_side);
                w.u8(*source_team_idx);
                w.u16(*move_id);
            }
        }
    }
    for x in b.wish_pending.iter().flatten() {
        match x {
            None => {
                w.u8(0);
                w.p += 3;
            }
            Some(WishEffect { turns, heal }) => {
                w.u8(1);
                w.u8(*turns);
                w.u16(*heal);
            }
        }
    }
    w.u32(b.turn);
    w.u8(match b.ended {
        None => 0,
        Some(None) => 1,
        Some(Some(SideRef::P1)) => 2,
        Some(Some(SideRef::P2)) => 3,
    });
    debug_assert!(w.p <= BATTLE_BLOCK);
    l.absorb(&buf);
    key_side(&mut l, &b.p1, b.endless.on);
    key_side(&mut l, &b.p2, b.endless.on);
    l.finish()
}

/// `key-audit` feature: every [`Battle::canonical_hash`] call also computes
/// the serde reference and checks, over every state hashed on this thread,
/// that fast keys and reference keys are in one-to-one correspondence (the
/// same equivalence classes). Panics on the first split or merge.
#[cfg(feature = "key-audit")]
pub mod key_audit {
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Maps {
        fast_to_ref: HashMap<u64, u64>,
        ref_to_fast: HashMap<u64, u64>,
        checked: u64,
    }

    thread_local! {
        static MAPS: RefCell<Maps> = RefCell::new(Maps::default());
    }

    pub(crate) fn check(fast: u64, reference: u64) {
        MAPS.with(|m| {
            let mut m = m.borrow_mut();
            m.checked += 1;
            let r = *m.fast_to_ref.entry(fast).or_insert(reference);
            assert_eq!(r, reference, "canonical_hash merges two reference classes (fast key {fast:#x})");
            let f = *m.ref_to_fast.entry(reference).or_insert(fast);
            assert_eq!(f, fast, "canonical_hash splits one reference class (reference key {reference:#x})");
        });
    }

    /// `(calls checked, distinct classes)` on this thread.
    pub fn stats() -> (u64, usize) {
        MAPS.with(|m| {
            let m = m.borrow();
            (m.checked, m.fast_to_ref.len())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::BattleConfig;
    use crate::format::Format;
    use crate::team::TeamBuilder;

    // Doubles teams with 4 mons per side, so each side has 2 active + 2
    // bench — enough to exercise both the positional active slot and the
    // bench-order normalization.
    const P1: &str = r#"[
        {"species":"garchomp","level":50,"ability":"roughskin","item":"lifeorb","nature":"adamant","moves":["earthquake","dragonclaw","aerialace","ironhead"],"evs":{"hp":4,"atk":252,"spe":252}},
        {"species":"pelipper","level":50,"ability":"drizzle","item":"focussash","nature":"modest","moves":["hurricane","weatherball","tailwind","airslash"]},
        {"species":"incineroar","level":50,"ability":"intimidate","item":"safetygoggles","nature":"adamant","moves":["fakeout","knockoff","flareblitz","partingshot"]},
        {"species":"amoonguss","level":50,"ability":"regenerator","item":"sitrusberry","nature":"calm","moves":["spore","ragepowder","sludgebomb","pollenpuff"]}
    ]"#;
    const P2: &str = r#"[
        {"species":"pikachu","level":50,"ability":"static","item":"focussash","nature":"hardy","moves":["thunderbolt","quickattack","grassknot","feint"]},
        {"species":"fluttermane","level":50,"ability":"protosynthesis","item":"choicespecs","nature":"timid","moves":["moonblast","shadowball","dazzlinggleam","mysticalfire"]},
        {"species":"rotomwash","level":50,"ability":"levitate","item":"sitrusberry","nature":"bold","moves":["hydropump","thunderbolt","willowisp","protect"]}
    ]"#;

    fn fixture() -> Battle {
        let p1 = TeamBuilder::from_json(P1).unwrap();
        let p2 = TeamBuilder::from_json(P2).unwrap();
        Battle::new(BattleConfig { format: Format::Doubles, seed: 42 }, p1, p2)
    }

    /// Saved and loaded again, by JSON and by bincode, the battle is the same node.
    fn assert_survives_a_reload(b: &Battle) {
        let json = serde_json::to_value(b).unwrap();
        let mut j: Battle = serde_json::from_value(json.clone()).unwrap();
        let mut c: Battle = bincode::deserialize(&bincode::serialize(b).unwrap()).unwrap();
        for x in [&mut j, &mut c] {
            x.rehydrate_caches();
            assert_eq!(json, serde_json::to_value(&*x).unwrap());
            assert_eq!(x.canonical_hash(), b.canonical_hash());
            assert_eq!(x.canonical_hash_reference(), b.canonical_hash_reference());
        }
    }

    /// Each rule and mon state of Sleep Clause Mod, Endless Battle Clause and `ignoreAbility`
    /// moves makes its own node, in both walks, and outlives a save.
    #[test]
    fn clause_state_splits_the_hash_and_survives_a_reload() {
        use crate::endless::{EXTERNAL, INTERNAL, ITEM_GAINED, VOLATILE};
        type Set = fn(&mut Battle);
        let on: Set = |b| {
            b.sleep_clause_mod = true;
            b.endless.on = true;
            b.p1.team[0].status = crate::pokemon::Status::Sleep;
        };
        let states: [(&str, Set); 18] = [
            ("sleep clause", |b| b.sleep_clause_mod = false),
            ("endless clause", |b| b.endless.on = false),
            ("berry sets", |b| b.endless.berry[0] = 1),
            ("cycling sets", |b| b.endless.cycle[1] = 2),
            ("berry and cycling sets", |b| (b.endless.berry[0], b.endless.cycle[0]) = (1, 2)),
            ("berry and cycling sets, another order", |b| {
                (b.endless.berry[0], b.endless.cycle[0]) = (1, 2);
                b.p1.ps_order.swap(2, 3);
            }),
            ("slept by an ally", |b| b.p1.team[0].slept_by_ally = true),
            ("internal", |b| b.p1.team[0].stale = INTERNAL),
            ("external", |b| b.p1.team[0].stale = EXTERNAL),
            ("volatile", |b| b.p1.team[0].stale = VOLATILE),
            ("item gained", |b| b.p1.team[0].stale = ITEM_GAINED),
            ("benched, external", |b| b.p1.team[2].stale = EXTERNAL),
            ("ignores abilities", |b| b.p1.team[0].ignore_ability_move = true),
            ("gem lit", |b| b.p1.team[0].gem_lit = true),
            ("healing wish", |b| b.healing_wish[0][1] = true),
            ("healing wish after a swap", |b| (b.healing_wish[0][1], b.wish_swapped) = (true, 2)),
            ("gluttony off", |b| b.p1.team[0].gluttony_off = true),
            ("none", |_| ()),
        ];
        let mut seen: Vec<(&str, u64, u64)> = Vec::new();
        for (name, set) in states {
            let mut b = fixture();
            on(&mut b);
            set(&mut b);
            assert_survives_a_reload(&b);
            let (h, r) = (b.canonical_hash(), b.canonical_hash_reference());
            for (other, h2, r2) in &seen {
                assert!(h != *h2 && r != *r2, "{name} and {other} merge");
            }
            seen.push((name, h, r));
        }
        // Without the clause staleness does nothing, so it splits nothing.
        let (a, mut b) = (fixture(), fixture());
        b.p1.team[0].stale = EXTERNAL;
        assert_eq!(a.canonical_hash(), b.canonical_hash());
        assert_eq!(a.canonical_hash_reference(), b.canonical_hash_reference());
    }

    /// Each field that lasts past a step and changes play: two battles apart in it alone play
    /// on differently under some dice, so they must be two nodes, in both walks.
    #[test]
    fn states_that_play_on_differently_have_different_keys() {
        use crate::choice::{Choice, Target};
        use crate::data::{ability_id as A, move_id as M, species_id as S};
        type Set = fn(&mut Battle);
        let mon = |species: &str, ability: &str, item: &str, mv: &str| format!(
            r#"{{"species":"{species}","level":50,"ability":"{ability}","item":"{item}","nature":"hardy","moves":["{mv}","splash","tackle","protect"]}}"#
        );
        let go = |a: u8| Choice::Move { actor_slot: a, move_slot: 0, target: Some(Target { side: SideRef::P2, slot: 0 }) };
        let foe = |a: u8| Choice::Move { actor_slot: a, move_slot: 0, target: Some(Target { side: SideRef::P1, slot: 0 }) };
        let switch = Choice::Switch { actor_slot: 0, team_index: 1 };
        // What shows of a battle: the mons, the hazards and what may be chosen next.
        let look = |b: &Battle| {
            let mons: Vec<_> = [&b.p1, &b.p2].into_iter().flat_map(|s| &s.team).map(|m| {
                (m.current_hp, m.status as u8, m.boosts, m.item_id, m.species_id, m.ability_id, (m.effective_types(), m.added_type), m.moves, m.pp)
            }).collect();
            let layers = (b.p1.conditions.toxic_spikes_layers, b.p2.conditions.toxic_spikes_layers);
            (mons, layers, b.legal_choices(SideRef::P1, 0), b.legal_choices(SideRef::P2, 0))
        };
        // (name, format, P1's mon, P2's mon, P1 switches, both states, the second state)
        type Case<'a> = (&'a str, Format, [&'a str; 4], [&'a str; 4], bool, Set, Set);
        let tera = Choice::Terastallize { actor_slot: 0, move_slot: 1, target: None };
        let (one, two) = (Format::Singles, Format::Doubles);
        let snorlax = ["snorlax", "thickfat", "", "splash"];
        let cases: Vec<Case> = vec![
            ("happiness", one, ["snorlax", "thickfat", "", "return"], snorlax, false, |_| (), |b| b.p1.team[0].happiness = 0),
            ("stats_at_50", one, ["aegislash", "stancechange", "", "tackle"], snorlax, false, |b| b.p1.team[0].level = 100, |b| b.p1.team[0].stats_at_50 = true),
            ("mega_stone_gained", one, ["charizard", "blaze", "charizarditex", "tackle"], snorlax, false, |_| (), |b| b.p1.team[0].mega_stone_gained = true),
            ("set_ability_id", one, ["charizard", "blaze", "", "splash"], ["snorlax", "thickfat", "", "tackle"], false,
                |b| (b.p1.team[0].current_hp, b.p1.team[0].species_id) = (1, S::CHARIZARDMEGAX), |b| b.p1.team[0].set_ability_id = A::IMMUNITY),
            ("last_move_id", one, ["snorlax", "thickfat", "", "tackle"], ["whimsicott", "prankster", "", "encore"], false,
                |b| b.p1.team[0].last_used_move_slot = 0, |b| b.p1.team[0].last_move_id = M::TACKLE),
            ("last_called_move", one, ["porygon2", "analytic", "", "conversion2"], snorlax, false,
                |b| b.p2.team[0].last_move_id = M::TACKLE, |b| b.p2.team[0].last_called_move = M::FLAMETHROWER),
            ("foe_boosts_pending", one, ["espathra", "opportunist", "", "splash"], snorlax, false,
                |b| (b.p1.team[0].foe_boosts_order, b.p1.team[0].foe_boosts_pending[0]) = (1, 1), |b| b.p1.team[0].foe_boosts_pending[0] = 2),
            ("foe_boosts_herb", one, ["snorlax", "thickfat", "mirrorherb", "splash"], snorlax, false,
                |b| (b.p1.team[0].foe_boosts_order, b.p1.team[0].foe_boosts_pending[0]) = (1, 1), |b| b.p1.team[0].foe_boosts_herb = true),
            ("ate_berry", one, ["snorlax", "thickfat", "", "belch"], snorlax, false, |_| (), |b| b.p1.team[0].ate_berry = true),
            ("ripen_weaken", one, ["appletun", "ripen", "", "splash"], ["snorlax", "thickfat", "", "tackle"], false, |_| (), |b| b.p1.team[0].ripen_weaken = true),
            ("defense_curl", one, ["snorlax", "thickfat", "", "rollout"], snorlax, false, |_| (), |b| b.p1.team[0].defense_curl = true),
            ("added_type", one, snorlax, ["snorlax", "thickfat", "", "brickbreak"], false, |_| (), |b| b.p1.team[0].added_type = 13),
            ("borrowed_slot", one, snorlax, snorlax, false, |b| b.p1.team[0].moves[3] = M::OUTRAGE, |b| b.p1.team[0].borrowed_slot = (M::PROTECT, 5)),
            ("once_boosts", one, ["zacian", "intrepidsword", "", "splash"], snorlax, true, |_| (), |b| b.p1.team[1].once_boosts = 1),
            ("gem_lit", one, ["snorlax", "thickfat", "", "tackle"], snorlax, false, |_| (), |b| b.p1.team[0].gem_lit = true),
            ("gluttony_off", one, ["snorlax", "gluttony", "liechiberry", "splash"], snorlax, false,
                |b| b.p1.team[0].current_hp = b.p1.team[0].stats.hp / 2, |b| b.p1.team[0].gluttony_off = true),
            ("champions", one, ["snorlax", "thickfat", "", "tackle"], snorlax, false,
                |b| b.p1.team[0].status = crate::pokemon::Status::Paralysis, |b| b.champions = true),
            ("champions_mb", one, ["snorlax", "thickfat", "", "rockslide"], ["snorlax", "thickfat", "", "tackle"], false,
                |b| b.champions = true, |b| b.champions_mb = true),
            ("last_move_any", one, ["snorlax", "thickfat", "", "copycat"], snorlax, false, |_| (), |b| b.last_move_any = M::TACKLE),
            ("ability_order", two, ["snorlax", "thickfat", "", "thunderbolt"], ["marowak", "lightningrod", "", "splash"], false,
                |b| (b.p2.team[0].ability_order, b.p2.team[1].ability_order) = (1, 2), |b| b.p2.team[0].ability_order = 3),
            ("illusion", one, ["ditto", "limber", "", "transform"], ["zoroark", "illusion", "", "splash"], false,
                |b| b.p2.team[0].illusion = 255, |b| b.p2.team[0].illusion = 1),
            ("illusion of an Ogerpon, Terastallizing", one, ["zoroark", "illusion", "", "splash"], ["ditto", "limber", "", "transform"], false,
                |b| (b.p1.team[1].species_id, b.p1.team[0].illusion) = (S::OGERPON, 2), |b| b.p1.team[0].illusion = 1),
            ("foe_hits", two, ["snorlax", "thickfat", "", "metalburst"], snorlax, false, |b| {
                b.p2.team[1].ability_id = A::PRESSURE;
                (b.p1.team[0].foe_hit_slot, b.p1.team[0].foe_hits) = (1, [1, 0, 0, 0]);
            }, |b| (b.p1.team[0].foe_hit_slot, b.p1.team[0].foe_hits) = (2, [4, 0, 0, 0])),
            ("commanded_by", two, ["dondozo", "unaware", "", "orderup"], snorlax, false, |b| {
                (b.p1.team[1].species_id, b.p1.team[2].species_id) = (S::TATSUGIRI, S::TATSUGIRISTRETCHY);
                (b.p1.team[0].commanded, b.p1.team[0].commanded_by) = (true, 1);
            }, |b| b.p1.team[0].commanded_by = 2),
            ("revived_faints", one, ["houndstone", "sandrush", "", "lastrespects"], ["vaporeon", "waterabsorb", "", "splash"], false, |_| (), |b| b.p1.conditions.revived_faints = 1),
            ("hazard_order", one, ["arbok", "shedskin", "", "splash"], snorlax, true, |b| {
                b.p1.team[1].current_hp = 1;
                let c = &mut b.p1.conditions;
                (c.stealth_rock, c.toxic_spikes_layers, c.hazard_order) = (true, 1, [1, 0, 2, 0]);
            }, |b| b.p1.conditions.hazard_order = [2, 0, 1, 0]),
            ("ps_order", one, ["snorlax", "thickfat", "", "beatup"], ["mudsdale", "stamina", "", "splash"], false,
                |b| b.p1.team[1].set_species_id = S::KARTANA, |b| b.p1.ps_order.swap(1, 2)),
            ("healing_wish", one, snorlax, snorlax, true, |b| b.p1.team[1].current_hp = 1, |b| b.healing_wish[0][0] = true),
            ("wish_swapped", one, snorlax, snorlax, true, |b| (b.p1.team[1].current_hp, b.healing_wish[0][0]) = (1, true), |b| b.wish_swapped = 1),
        ];
        let mut bad = Vec::new();
        for (name, format, a, b, switches, base, change) in cases {
            let team = |[sp, ab, it, mv]: [&str; 4]| TeamBuilder::from_json(&format!("[{}]", vec![mon(sp, ab, it, mv); 4].join(","))).unwrap();
            let doubles = format == Format::Doubles;
            let mut apart = false;
            for seed in 0..60 {
                let mut x = Battle::new(BattleConfig { format, seed }, team(a), team(b));
                base(&mut x);
                let mut y = x.clone();
                change(&mut y);
                x.rehydrate_caches();
                y.rehydrate_caches();
                if x.canonical_hash() == y.canonical_hash() || x.canonical_hash_reference() == y.canonical_hash_reference() {
                    bad.push(format!("{name}: one key"));
                    break;
                }
                assert_survives_a_reload(&y);
                for b in [&mut x, &mut y] {
                    let mut p1 = vec![if switches { switch } else if name.ends_with("Terastallizing") { tera } else { go(0) }];
                    let mut p2 = vec![foe(0)];
                    if doubles {
                        p1.push(Choice::Move { actor_slot: 1, move_slot: 1, target: None });
                        p2.push(Choice::Move { actor_slot: 1, move_slot: 1, target: None });
                    }
                    b.step(&p1, &p2);
                }
                apart |= look(&x) != look(&y);
                if apart {
                    break;
                }
            }
            if !apart {
                bad.push(format!("{name}: plays on alike"));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    // Serialized but not in the key, with why two nodes that differ only there play on alike.
    // The solver hashes between steps, and a step runs its turn to the end or to the request
    // for replacements: what a turn, an action or a hit keeps for itself is spent by then. (A
    // battle stopped at a mid-turn request keeps its queue in the cursor, outside `Battle`, so
    // no key of the battle alone names that node.) The solver also draws from no stream of
    // Showdown's, and prints nothing.
    const NOT_KEYED_POKEMON: &[&str] = &[
        // The set's own, the same all battle; `forme_origin` has the one that shows in play.
        "set_species_id",
        // Reset as a turn begins, before anything reads them.
        "stats_raised_this_turn", "stats_lowered_this_turn", "last_foe_damage", "hurt_this_turn",
        "last_attacker", "last_attacker_category", "last_damage_taken", "last_phys_attacker", "last_phys_damage", "last_spec_attacker", "last_spec_damage", "counter_armed",
        // The same but for a battle's first turn, when `consumed_item` tells.
        "used_item_this_turn",
        // The slot of `foe_hits`' last entry.
        "foe_hit_slot",
        // Moved to `move_last_turn_result` as a turn ends; replacements read neither.
        "move_this_turn_result",
        // Written by each use of the one move that reads them.
        "ssa_contact", "pledge_type",
        // Only the order the copied boosts are printed in.
        "foe_boosts_order",
        // Only whether Unnerve announces itself again; whether Berries may be eaten doesn't ask it.
        "unnerved",
        // Only the `typechange` lines at the end of a turn.
        "type_unseen", "apparent_tera",
        // Only whether Natural Cure's line and count message are printed.
        "show_cure",
        // Only the request's `maybeTrapped`: what a player is told, not what they may choose.
        "type_unknown", "hit_by",
        // Only Showdown's draws: a locked move's drawn aim, a recharge's place among the residual's ties.
        "ps_resolve_pick", "recharge_after",
    ];
    const NOT_KEYED_BATTLE: &[&str] = &[
        // One hit's, move's or action's own.
        "zero_hit_this_move", "eject_cancel_self_switch", "move_sub_absorbed", "sub_recoil_done", "disguise_hit_this_move",
        "status_sure_hit", "status_acc_boost", "status_acc_pair", "status_pending_kind", "called_ran", "status_hit_failed",
        "last_hit_crit", "charge_end_after_yield", "boost_changes", "curse_called_at_self", "pursuit_intercepting", "pending_queue_reorder",
        "hp_before_action", "copy_volatiles_next_switch", "shed_tail_next_switch", "ally_switch_pending", "late_rises", "gift_due", "unhit_due",
        // Spent by the Update or the switches that end the action.
        "fling_pending", "force_switch_flags", "eject_pack_due", "ability_restamped", "hazards_pending", "run_switch_waiting", "tera_shifted",
        // Reset as a turn begins, or rebuilt from its choices.
        "ps_damaged_by", "last_success_move", "round_chain", "pledge_chain", "chain_ignores", "turn_keys", "commit_frac",
        "queued_move_slot", "curse_self_queued", "pursuit_consumed", "replaced_mid_turn", "mid_turn_picks_used", "track_orig",
        "dance_lock", "recharge_queued",
        // A Revival Blessing used last in a turn, until that turn's residual is over.
        "revive_waits", "revive_waiting",
        // Set for every downed mon in a seat by the time replacements are asked for.
        "gas_ended",
        // Worked out as a turn begins from the faints since, which `fainted_since` has.
        "fainted_last_turn",
        // Whether the teams' moves and abilities let it matter: caches of what is keyed.
        "retaliate_possible", "receiver_possible",
        // A cache of the actives' status.
        "residual_index",
        // Copycat's own use moves `last_move_any` here first.
        "last_move_before",
        // The last stamp given out: the next is later than all, whatever it was.
        "effect_order",
        // The request's hint of a possible trap, for a whole battle.
        "ps_no_maybe_trap",
        // The dice.
        "rng",
        // Only Showdown's draws and what they are drawn for.
        "wonder_room_ran", "ps_status_sub_null", "ps_field_seen", "ps_loop_hits", "ps_lock_lent", "ps_scripted_pick", "ps_original_idx",
        "ps_fainted_transform_moves", "ps_suppressor_copy_down", "ps_speed_cache", "ps_status_missed", "ps_action_live",
        "ps_hit_dead", "ps_update_gone", "ps_twoturn_release", "ps_charge_volatile", "ps_charge_after", "ps_recharge_changed", "ps_status_fnt",
        "ps_move_used", "ps_commit_moves", "ps_commit_megas", "ps_commit_teras", "ps_drawn_aim",
    ];
    const NOT_KEYED_CONDITIONS: &[&str] = &[
        // Reset as a turn ends.
        "crafty_shield_this_turn", "mat_block_this_turn", "quick_guard_this_turn", "wide_guard_this_turn", "round_used_this_turn",
        // Only the order Showdown shuffles tied residual handlers from.
        "res_order", "pledge_order",
        // Set for every mon that has gone down by the time replacements are asked for; a switch-in clears it.
        "faint_handled",
    ];
    const NOT_KEYED_SIDE: &[&str] = &[
        // In `config`.
        "format",
    ];

    /// Every serialized field of `Pokemon`, `Side`, `SideConditions` and `Battle` is keyed
    /// or named here. A new field fails this test until it is one or the other.
    #[test]
    fn fast_key_classifies_every_serialized_field() {
        const SOURCE: &str = include_str!("canonical_hash.rs");
        let views = &SOURCE[SOURCE.find("struct CanonicalPokemonView").unwrap()..SOURCE.find("// ---- Fast key").unwrap()];
        // The code alone: a comment that names a field doesn't key it.
        let views: String = views.lines().map(|l| l.split("//").next().unwrap()).collect::<Vec<_>>().join("\n");
        let keyed = |k: &str| {
            views.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == k)
        };
        let json = serde_json::to_value(fixture()).unwrap();
        let (side, mon) = (&json["p1"], &json["p1"]["team"][0]);
        for (what, v, not_keyed) in [
            ("Pokemon", mon, NOT_KEYED_POKEMON),
            ("Side", side, NOT_KEYED_SIDE),
            ("SideConditions", &side["conditions"], NOT_KEYED_CONDITIONS),
            ("Battle", &json, NOT_KEYED_BATTLE),
        ] {
            for k in v.as_object().unwrap().keys() {
                assert!(keyed(k) != not_keyed.contains(&k.as_str()), "{what}::{k}: key it, or list it as not keyed");
            }
        }
    }

    #[test]
    fn deterministic_across_calls() {
        let b = fixture();
        assert_eq!(b.canonical_hash(), b.canonical_hash());
    }

    #[test]
    fn equal_battles_collide() {
        let a = fixture();
        let b = fixture();
        assert_eq!(a.canonical_hash(), b.canonical_hash());
    }

    #[test]
    fn bench_permutation_does_not_change_hash() {
        // Active mons at slots 0/1 stay positional; the bench order
        // (team-vec layout of the non-active mons) is normalized out.
        let mut a = fixture();
        let h_orig = a.canonical_hash();

        // Find two bench indices on p1 — i.e. indices not equal to
        // active[0] or active[1] — and swap them in `team`. Then patch
        // `active` to keep pointing at the same Pokémon identities.
        let a0 = a.p1.active[0];
        let a1 = a.p1.active[1];
        let bench_idxs: Vec<usize> = (0..a.p1.team.len())
            .filter(|i| *i as u8 != a0 && *i as u8 != a1)
            .collect();
        assert!(
            bench_idxs.len() >= 2,
            "fixture needs ≥2 bench mons per side"
        );
        let (i, j) = (bench_idxs[0], bench_idxs[1]);
        a.p1.team.swap(i, j);
        // active indices unchanged because we only swapped bench slots.

        let h_swapped = a.canonical_hash();
        assert_eq!(h_orig, h_swapped, "bench permutation must collapse");
    }

    #[test]
    fn ally_targets_flag_splits_the_hash() {
        // Different action spaces must not share a TT node; off is the
        // pre-flag projection (the field is skipped while false).
        let a = fixture();
        let mut b = fixture();
        b.ally_targets = true;
        assert_ne!(a.canonical_hash(), b.canonical_hash());
        b.ally_targets = false;
        assert_eq!(a.canonical_hash(), b.canonical_hash());
    }

    #[test]
    fn rng_state_excluded() {
        let a = fixture();
        let mut b = fixture();
        // Advance b's RNG far from a's.
        for _ in 0..100 {
            let _ = b.rng.next_u64();
        }
        assert_eq!(a.canonical_hash(), b.canonical_hash());
    }

    #[test]
    fn transient_per_step_fields_excluded() {
        let a = fixture();
        let mut b = fixture();
        // Poke every transient field that lives outside the game-state
        // projection. None of these should perturb the hash.
        b.pending_queue_reorder = Some((SideRef::P1, 0, true));
        b.pursuit_intercepting = true;
        b.pursuit_consumed = [[true, false], [false, true]];
        b.ally_switch_pending = Some(SideRef::P2);
        assert_eq!(a.canonical_hash(), b.canonical_hash());
    }

    #[test]
    fn active_hp_change_diverges() {
        // Cross-bucket HP change MUST diverge: full HP (bucket 7) vs
        // some lower bucket. Pick a drop large enough to leave the
        // bucket (50% / bucket 4 by construction — 1 HP is bucket 5
        // which would also diverge, but 50% is the load-bearing
        // boundary that exercises Sitrus/Defeatist/Belly Drum etc.).
        let a = fixture();
        let mut b = fixture();
        let a0 = b.p1.active[0] as usize;
        let max = b.p1.team[a0].stats.hp;
        b.p1.team[a0].current_hp = max / 2;
        assert_ne!(a.canonical_hash(), b.canonical_hash());
    }

    // ----- PR-K1 — hp_bucket tests -----

    #[test]
    fn hp_bucket_at_zero() {
        assert_eq!(hp_bucket_coarse(0, 100), 0);
        assert_eq!(hp_bucket_coarse(0, 1), 0);
        assert_eq!(hp_bucket_coarse(0, 65535), 0);
    }

    #[test]
    fn hp_bucket_at_one() {
        // hp == 1: just above KO. Engine-relevant for Sturdy / Focus
        // Sash post-trigger and for Substitute-cost gating. With
        // max=100, 4*1=4 <= 100 → bucket 1 (the <=1/4 bucket). The
        // "Sturdy/Sash post-trigger boundary" the prompt cites is
        // captured implicitly: hp==1 lives strictly inside bucket 1,
        // never colliding with bucket 0 (KO) or bucket 7 (full).
        assert_eq!(hp_bucket_coarse(1, 100), 1);
        // At max=1, hp==1 IS full HP — bucket 7.
        assert_eq!(hp_bucket_coarse(1, 1), 7);
    }

    #[test]
    fn hp_bucket_at_each_boundary() {
        // max=100 has clean integer boundaries for every predicate.
        // We assert at the high end of every bucket and the low end
        // of the next, exercising the <= vs < discipline from §3.

        // Bucket 0 — hp == 0.
        assert_eq!(hp_bucket_coarse(0, 100), 0);

        // Bucket 1 — (0, 1/4] → hp in 1..=25.
        assert_eq!(hp_bucket_coarse(1, 100), 1);
        assert_eq!(hp_bucket_coarse(25, 100), 1);   // 4*25=100 <= 100 → bucket 1
        // Boundary: hp=26 → 4*26=104 > 100 → leaves bucket 1.
        assert_ne!(hp_bucket_coarse(26, 100), 1);

        // Bucket 2 — (1/4, 1/3] → hp in 26..=33.
        assert_eq!(hp_bucket_coarse(26, 100), 2);
        assert_eq!(hp_bucket_coarse(33, 100), 2);   // 3*33=99 <= 100 → bucket 2
        // Boundary: hp=34 → 3*34=102 > 100 → leaves bucket 2.
        assert_ne!(hp_bucket_coarse(34, 100), 2);

        // Bucket 3 — (1/3, 33/100]. Mathematically degenerate on
        // integers: `100*hp <= 33*max` implies `hp <= 33*max/100 <
        // max/3`, so the window between bucket 2's close
        // (`3*hp <= max`) and bucket 3's close (`100*hp <= 33*max`)
        // is empty for every integer max. The bucket index is
        // reserved for predicate-chain symmetry with the Clangorous
        // Soul 33/100 gate; in practice any hp satisfying `3*hp > max`
        // also satisfies `100*hp > 33*max` and falls straight through
        // to the bucket-4 check. Asserting "no integer hp lands in
        // bucket 3" is the right invariant.
        for max in [1u16, 50, 100, 200, 300, 500, 1000, 65535] {
            for hp in 0..=max {
                assert_ne!(
                    hp_bucket_coarse(hp, max), 3,
                    "bucket 3 must be unreachable (max={max}, hp={hp})"
                );
            }
        }

        // Bucket 4 — (33%, 1/2] → at max=100, hp in 34..=50.
        assert_eq!(hp_bucket_coarse(34, 100), 4);
        assert_eq!(hp_bucket_coarse(50, 100), 4);   // 2*50=100 <= 100 → bucket 4
        // Boundary: hp=51 → 2*51=102 > 100 → leaves bucket 4.
        assert_ne!(hp_bucket_coarse(51, 100), 4);

        // Bucket 5 — (1/2, max) → at max=100, hp in 51..=99.
        assert_eq!(hp_bucket_coarse(51, 100), 5);
        assert_eq!(hp_bucket_coarse(99, 100), 5);

        // Bucket 7 — hp == max.
        assert_eq!(hp_bucket_coarse(100, 100), 7);
    }

    #[test]
    fn hp_bucket_max_hp_full() {
        assert_eq!(hp_bucket_coarse(100, 100), 7);
        assert_eq!(hp_bucket_coarse(1, 1), 7);
        assert_eq!(hp_bucket_coarse(65535, 65535), 7);
    }

    #[test]
    fn hp_bucket_off_by_one() {
        // Boundary at 1/2: 50/100 → bucket 4 (Sitrus eats — `<=`),
        // 49/100 → bucket 4 (still ≤50%), 51/100 → bucket 5 (>50%).
        assert_eq!(hp_bucket_coarse(50, 100), 4);
        assert_eq!(hp_bucket_coarse(49, 100), 4);
        assert_eq!(hp_bucket_coarse(51, 100), 5);
    }

    #[test]
    fn hash_collapses_for_same_bucket() {
        // Two battles differing only in defender HP within the same
        // bucket must hash equal — the load-bearing PR-K1 invariant.
        // Pick the wide (1/2, max) band on Garchomp's max_hp.
        let mut a = fixture();
        let mut b = fixture();
        let a0 = a.p1.active[0] as usize;
        let max = a.p1.team[a0].stats.hp;
        // Both inside bucket 5: (1/2, max). max=183 for L50 adamant
        // Garchomp; pick HP=130 and HP=160 — both > max/2, both < max.
        a.p1.team[a0].current_hp = max - 50;
        b.p1.team[a0].current_hp = max - 20;
        assert_eq!(hp_bucket_coarse(max - 50, max), 5);
        assert_eq!(hp_bucket_coarse(max - 20, max), 5);
        assert_eq!(
            a.canonical_hash(),
            b.canonical_hash(),
            "HP differences within bucket 5 must collapse in the hash"
        );
    }

    #[test]
    fn hash_distinguishes_across_buckets() {
        // Two battles whose defender HP is in different buckets must
        // hash differently. Pick bucket 5 (>50%) vs bucket 4 (≤50%).
        let mut a = fixture();
        let mut b = fixture();
        let a0 = a.p1.active[0] as usize;
        let max = a.p1.team[a0].stats.hp;
        a.p1.team[a0].current_hp = max - 1;    // bucket 5
        b.p1.team[a0].current_hp = max / 2;    // bucket 4
        assert_eq!(hp_bucket_coarse(max - 1, max), 5);
        assert_eq!(hp_bucket_coarse(max / 2, max), 4);
        assert_ne!(
            a.canonical_hash(),
            b.canonical_hash(),
            "cross-bucket HP changes must diverge in the hash"
        );
    }

    #[test]
    fn different_active_lead_diverges() {
        let a = fixture();
        let mut b = fixture();
        // Swap the two ACTIVE slots — active position is game-significant
        // (lead vs back at slot 0 vs 1), so the hash MUST diverge.
        b.p1.active.swap(0, 1);
        assert_ne!(a.canonical_hash(), b.canonical_hash());
    }

    #[test]
    fn different_turn_diverges() {
        let a = fixture();
        let mut b = fixture();
        b.turn = a.turn + 1;
        assert_ne!(a.canonical_hash(), b.canonical_hash());
    }

    #[test]
    fn weather_change_diverges() {
        // Fixture starts with weather=Rain (Pelipper's Drizzle fires in
        // Battle::new). Set Snow to force a divergence.
        let a = fixture();
        let mut b = fixture();
        b.set_weather(crate::weather::Weather::Snow);
        b.weather_turns = 5;
        assert_ne!(a.canonical_hash(), b.canonical_hash());
    }

    #[test]
    fn last_attacker_carryover_collapses() {
        // PR-J — `last_attacker` / `last_damage_taken` / `last_phys_*` /
        // `last_spec_*` / `last_attacker_category` are wiped at the
        // top of every `step()` in `Battle::start_turn`
        // (`battle.rs:1543-1549`). Two states differing only in those
        // fields step IDENTICALLY from here on, so the TT MUST collapse
        // them. Asserts the field-by-field equality this PR set out to
        // produce.
        let a = fixture();
        let mut b = fixture();
        let a0 = b.p1.active[0] as usize;
        let m = &mut b.p1.team[a0];
        m.last_attacker = (1, 0);
        m.last_attacker_category = 0;
        m.last_damage_taken = 42;
        m.last_phys_attacker = (1, 0);
        m.last_phys_damage = 42;
        m.last_spec_attacker = (1, 1);
        m.last_spec_damage = 7;
        assert_eq!(a.canonical_hash(), b.canonical_hash());
    }

    #[test]
    fn this_turn_side_guard_flags_collapse() {
        // PR-J — `wide_guard_this_turn` / `quick_guard_this_turn` /
        // `mat_block_this_turn` / `crafty_shield_this_turn` /
        // `round_used_this_turn` are cleared at end-of-turn
        // (`battle.rs:1828-1835`), so they're always `false` at the
        // TT lookup site of any non-mid-step node. Two states
        // differing only in those flags step IDENTICALLY from here on.
        let a = fixture();
        let mut b = fixture();
        b.p1.conditions.wide_guard_this_turn = true;
        b.p1.conditions.quick_guard_this_turn = true;
        b.p2.conditions.mat_block_this_turn = true;
        b.p2.conditions.crafty_shield_this_turn = true;
        b.p1.conditions.round_used_this_turn = true;
        assert_eq!(a.canonical_hash(), b.canonical_hash());
    }

    #[test]
    fn empty_active_slot_hashes() {
        // active[1] == 255 (no replacement available) is a valid terminal
        // state — must hash deterministically and differ from a populated
        // slot.
        let a = fixture();
        let mut b = fixture();
        b.p1.active[1] = 255;
        let h_b = b.canonical_hash();
        // Same mutation twice → same hash.
        let mut c = fixture();
        c.p1.active[1] = 255;
        assert_eq!(h_b, c.canonical_hash());
        // And differs from the populated baseline.
        assert_ne!(a.canonical_hash(), h_b);
    }

    // ----- PR-K2 — per-Pokemon continuous-HP classification -----

    /// Build a minimal `Pokemon` for unit-testing `hp_bucket`. We only
    /// need `current_hp`, `stats.hp`, and `moves`; everything else can
    /// stay at the team-builder defaults from the fixture above.
    fn make_mon_with_moves(moves: [u16; 4], cur: u16, max: u16) -> Pokemon {
        let mut b = fixture();
        let a0 = b.p1.active[0] as usize;
        let p = &mut b.p1.team[a0];
        p.moves = moves;
        p.stats.hp = max;
        p.current_hp = cur;
        b.p1.team.remove(a0)
    }

    #[test]
    fn hp_bucket_unchanged_for_normal_movesets() {
        // No continuous-HP move → bucket equals PR-K1 coarse value
        // (as u32). Pick a representative HP in bucket 5.
        use crate::data::move_id::{EARTHQUAKE, DRAGONCLAW, AERIALACE, IRONHEAD};
        let mon = make_mon_with_moves(
            [EARTHQUAKE, DRAGONCLAW, AERIALACE, IRONHEAD],
            120,
            150,
        );
        assert_eq!(hp_bucket(&mon), hp_bucket_coarse(120, 150) as u32);
        assert_eq!(hp_bucket(&mon), 5);
    }

    #[test]
    fn hp_bucket_scales_for_eruption_user() {
        // Eruption user: bucket = floor(150 * hp / max). HP 100/100
        // gives 150; HP 99/100 gives 148 — distinct values, so two
        // states whose HP differ by 1 within bucket-5 still diverge.
        use crate::data::move_id::{ERUPTION, EARTHQUAKE, ROCKSLIDE, PROTECT};
        let full = make_mon_with_moves([ERUPTION, EARTHQUAKE, ROCKSLIDE, PROTECT], 100, 100);
        let one_less = make_mon_with_moves([ERUPTION, EARTHQUAKE, ROCKSLIDE, PROTECT], 99, 100);
        assert_eq!(hp_bucket(&full), 150);
        assert_eq!(hp_bucket(&one_less), 148);
        assert_ne!(hp_bucket(&full), hp_bucket(&one_less));
    }

    #[test]
    fn hp_bucket_exact_for_endeavor_user() {
        // Endeavor user: every distinct current_hp maps to a distinct
        // bucket. HP 73/100 vs 76/100 must NOT collide (they would
        // collide under PR-K1's coarse bucket 5).
        use crate::data::move_id::{ENDEAVOR, QUICKATTACK, PROTECT, REVERSAL};
        let lo = make_mon_with_moves([ENDEAVOR, QUICKATTACK, PROTECT, REVERSAL], 73, 100);
        let hi = make_mon_with_moves([ENDEAVOR, QUICKATTACK, PROTECT, REVERSAL], 76, 100);
        assert_eq!(hp_bucket(&lo), 73);
        assert_eq!(hp_bucket(&hi), 76);
        assert_ne!(hp_bucket(&lo), hp_bucket(&hi));
    }

    #[test]
    fn hp_bucket_scaling_collapses_within_band() {
        // Eruption user with max_hp = 300: floor(150 * 150 / 300) = 75
        // and floor(150 * 151 / 300) = 75 too. So HP 150 and 151 collapse
        // to the same scaling bucket — confirming the dedup behavior.
        use crate::data::move_id::{ERUPTION, EARTHQUAKE, ROCKSLIDE, PROTECT};
        let a = make_mon_with_moves([ERUPTION, EARTHQUAKE, ROCKSLIDE, PROTECT], 150, 300);
        let b = make_mon_with_moves([ERUPTION, EARTHQUAKE, ROCKSLIDE, PROTECT], 151, 300);
        assert_eq!(hp_bucket(&a), 75);
        assert_eq!(hp_bucket(&b), 75);
        assert_eq!(hp_bucket(&a), hp_bucket(&b));
    }

    #[test]
    fn eruption_user_hash_diverges_for_in_bucket_hp_delta() {
        // End-to-end: two battles whose Pokemon-1 has Eruption + 1 HP
        // delta inside PR-K1's bucket 5 must produce different
        // canonical hashes — i.e. the per-Pokemon classification is
        // engaged at the serialize site.
        use crate::data::move_id::{ERUPTION, EARTHQUAKE, ROCKSLIDE, PROTECT};
        let mut a = fixture();
        let mut b = fixture();
        let a0 = a.p1.active[0] as usize;
        a.p1.team[a0].moves = [ERUPTION, EARTHQUAKE, ROCKSLIDE, PROTECT];
        b.p1.team[a0].moves = [ERUPTION, EARTHQUAKE, ROCKSLIDE, PROTECT];
        let max = a.p1.team[a0].stats.hp;
        // Pick HP values whose `floor(150 * hp / max)` differs by at
        // least 1. With max ≈ 183 (Garchomp), one HP unit is worth
        // ~0.82 scaling units, so a delta of 2 reliably crosses a
        // floor boundary (149 vs 147 in the example).
        let hp_a = max - 1;
        let hp_b = max - 3;
        let scale_a = (150u32 * hp_a as u32) / max as u32;
        let scale_b = (150u32 * hp_b as u32) / max as u32;
        assert_ne!(scale_a, scale_b, "fixture should pick HPs in distinct scaling buckets");
        a.p1.team[a0].current_hp = hp_a;
        b.p1.team[a0].current_hp = hp_b;
        // Both still in PR-K1's bucket 5 (>1/2, <max), but the
        // scaling formula gives distinct values.
        assert_eq!(hp_bucket_coarse(hp_a, max), 5);
        assert_eq!(hp_bucket_coarse(hp_b, max), 5);
        assert_ne!(
            a.canonical_hash(),
            b.canonical_hash(),
            "Eruption user with 1 HP delta inside bucket 5 must diverge",
        );
    }

    #[test]
    fn non_continuous_user_hash_collapses_within_bucket() {
        // The approximation of `hp_bucket_coarse`: a Pokemon WITHOUT a
        // continuous-HP move keeps PR-K1's collapse behavior — two
        // in-bucket HP values still hash equal.
        use crate::data::move_id::{EARTHQUAKE, DRAGONCLAW, AERIALACE, IRONHEAD};
        let mut a = fixture();
        let mut b = fixture();
        let a0 = a.p1.active[0] as usize;
        a.p1.team[a0].moves = [EARTHQUAKE, DRAGONCLAW, AERIALACE, IRONHEAD];
        b.p1.team[a0].moves = [EARTHQUAKE, DRAGONCLAW, AERIALACE, IRONHEAD];
        let max = a.p1.team[a0].stats.hp;
        a.p1.team[a0].current_hp = max - 5;
        b.p1.team[a0].current_hp = max - 6;
        assert_eq!(a.canonical_hash(), b.canonical_hash());
    }

    // ----- PR-K3 — substitute-HP collapse + counter-exact preservation -----

    #[test]
    fn sub_hp_collapses_to_active_or_not() {
        // Two states identical except for the EXACT sub_hp payload —
        // both above 0 (i.e. "sub is up"). They can play on differently,
        // but the projection deliberately keeps a single presence bit
        // (§8.1, an approximation), so the two states must hash equal.
        let mut a = fixture();
        let mut b = fixture();
        let a0 = a.p1.active[0] as usize;
        a.p1.team[a0].volatiles.add(Volatile {
            kind: VolatileKind::Substitute,
            turns_remaining: 0,
            payload: 50,
        });
        b.p1.team[a0].volatiles.add(Volatile {
            kind: VolatileKind::Substitute,
            turns_remaining: 0,
            payload: 80,
        });
        assert_eq!(
            a.canonical_hash(),
            b.canonical_hash(),
            "sub_hp=50 vs sub_hp=80 must collapse to the same canonical hash"
        );
    }

    #[test]
    fn sub_hp_zero_vs_active_diverges() {
        // sub absent (payload = 0) vs sub present (payload > 0) — these
        // remain distinct. The `add()` path won't insert a payload=0
        // Substitute (no caller does that) so we test absent-vs-present
        // by leaving `a` with no Substitute volatile and adding one to
        // `b`.
        let a = fixture();
        let mut b = fixture();
        let a0 = b.p1.active[0] as usize;
        b.p1.team[a0].volatiles.add(Volatile {
            kind: VolatileKind::Substitute,
            turns_remaining: 0,
            payload: 50,
        });
        assert_ne!(
            a.canonical_hash(),
            b.canonical_hash(),
            "absent sub vs active sub must NOT collapse"
        );
    }

    #[test]
    fn metronome_can_call_beat_up_so_the_teams_order_is_keyed() {
        use crate::data::move_id::{METRONOME, SPLASH};
        let mut a = fixture();
        for m in a.p1.team.iter_mut().chain(a.p2.team.iter_mut()) {
            m.moves = [SPLASH, u16::MAX, u16::MAX, u16::MAX];
        }
        let swapped = |a: &Battle| {
            let mut b = a.clone();
            b.p1.ps_order.swap(2, 3);
            b
        };
        assert_eq!(a.canonical_hash(), swapped(&a).canonical_hash(), "nothing reads the order here");
        a.p1.team[0].moves[0] = METRONOME;
        assert_ne!(a.canonical_hash(), swapped(&a).canonical_hash(), "Metronome can call Beat Up");
        assert_ne!(a.canonical_hash_reference(), swapped(&a).canonical_hash_reference());
    }

    #[test]
    fn sleep_counter_kept_exact() {
        // Sleep duration encodes the cliff turn — different remaining
        // turns → different downstream Nash value. Must NOT collapse.
        let mut a = fixture();
        let mut b = fixture();
        let a0 = a.p1.active[0] as usize;
        a.p1.team[a0].set_sleep_turns(1);
        b.p1.team[a0].set_sleep_turns(2);
        assert_ne!(
            a.canonical_hash(),
            b.canonical_hash(),
            "sleep counter 1 vs 2 must remain distinct"
        );
    }

    // ----- fast key vs serde reference -----

    /// Random legal play from `b` for up to `turns` turns, returning every
    /// state reached (the start included).
    fn random_states(mut b: Battle, seed: u64, turns: usize) -> Vec<Battle> {
        let mut picker = crate::rng::Rng::new(seed);
        let mut out = vec![b.clone()];
        for _ in 0..turns {
            if b.is_terminal() {
                break;
            }
            let pick = |b: &Battle, side: SideRef, picker: &mut crate::rng::Rng| -> Vec<crate::Choice> {
                let mut used = [false; 6];
                (0..b.config.format.active_count() as u8)
                    .map(|slot| {
                        let lc: Vec<_> = b
                            .legal_choices(side, slot)
                            .into_iter()
                            .filter(|c| !matches!(c, crate::Choice::Switch { team_index, .. } if used[*team_index as usize]))
                            .collect();
                        if lc.is_empty() {
                            return crate::Choice::Pass { actor_slot: slot };
                        }
                        let c = lc[picker.range(lc.len() as u32) as usize];
                        if let crate::Choice::Switch { team_index, .. } = c {
                            used[team_index as usize] = true;
                        }
                        c
                    })
                    .collect()
            };
            let p1 = pick(&b, SideRef::P1, &mut picker);
            let p2 = pick(&b, SideRef::P2, &mut picker);
            let _ = b.step(&p1, &p2);
            out.push(b.clone());
        }
        out
    }

    /// Fast and reference keys partition `states` identically.
    fn assert_same_classes(states: &[Battle]) -> usize {
        use std::collections::HashMap;
        let mut f2r: HashMap<u64, u64> = HashMap::new();
        let mut r2f: HashMap<u64, u64> = HashMap::new();
        for s in states {
            let (f, r) = (s.canonical_hash(), s.canonical_hash_reference());
            assert_eq!(*f2r.entry(f).or_insert(r), r, "fast key merges two reference classes");
            assert_eq!(*r2f.entry(r).or_insert(f), f, "fast key splits a reference class");
        }
        f2r.len()
    }

    #[test]
    fn fast_key_matches_reference_classes_on_random_play() {
        let mut states = Vec::new();
        for seed in 0..80u64 {
            let mut b = fixture();
            b.set_rng(crate::rng::Rng::new(seed));
            for s in random_states(b, seed, 30) {
                // Variants the projection must merge or split, hashed too.
                let mut v = s.clone();
                v.p1.team.swap(2, 3);
                for a in v.p1.active.iter_mut() {
                    if *a == 2 || *a == 3 {
                        *a = 5 - *a;
                    }
                }
                states.push(v);
                let mut v = s.clone();
                if let Some(m) = v.p2.team.iter_mut().find(|m| m.current_hp > 1) {
                    m.current_hp -= 1;
                }
                states.push(v);
                states.push(s);
            }
        }
        let classes = assert_same_classes(&states);
        assert!(classes > 500, "sample too small: {classes} classes");
    }

    /// Perturb every serialized leaf of a state's JSON in turn; fast and
    /// reference keys must agree on whether the change matters. Catches a
    /// field added to (or dropped from) one walk but not the other, in any
    /// nested type.
    #[test]
    fn fast_key_agrees_with_reference_on_every_serialized_leaf() {
        use serde_json::Value;
        fn leaves(v: &Value, path: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
            match v {
                Value::Object(m) => {
                    for (k, x) in m {
                        path.push(k.clone());
                        leaves(x, path, out);
                        path.pop();
                    }
                }
                Value::Array(a) => {
                    for (i, x) in a.iter().enumerate() {
                        path.push(i.to_string());
                        leaves(x, path, out);
                        path.pop();
                    }
                }
                _ => out.push(path.clone()),
            }
        }
        fn at<'a>(v: &'a mut Value, path: &[String]) -> &'a mut Value {
            path.iter().fold(v, |v, k| match v {
                Value::Object(m) => m.get_mut(k).unwrap(),
                Value::Array(a) => &mut a[k.parse::<usize>().unwrap()],
                _ => unreachable!(),
            })
        }
        const VARIANTS: &[&str] = &[
            "None", "Rain", "Sun", "Snow", "Electric", "Grassy", "Sleep", "Burn", "Toxic", "Male", "Female",
            "Genderless", "Taunt", "Confusion", "Substitute", "Encore", "Protect", "Failed", "Succeeded", "Skipped",
            "singles", "doubles", "P1", "P2",
        ];
        let mut bases = random_states(fixture(), 7, 4);
        let mut b = fixture();
        let a0 = b.p1.active[0] as usize;
        b.p1.team[a0].volatiles.add(Volatile { kind: VolatileKind::Substitute, turns_remaining: 0, payload: 40 });
        b.p1.team[a0].transform_base = Some(crate::pokemon::TransformBase {
            species_id: 1,
            ability_id: 2,
            stats: Default::default(),
            moves: [1, 2, 3, 4],
            pp: [1, 2, 3, 4],
        });
        b.future_pending[0][1] = Some(FutureEffect { turns: 2, source_side: 1, source_team_idx: 0, move_id: 1 });
        b.wish_pending[1][0] = Some(WishEffect { turns: 1, heal: 50 });
        bases.push(b);
        let mut tried = 0;
        for base in &bases {
            let json = serde_json::to_value(base).unwrap();
            let (bf, br) = (base.canonical_hash(), base.canonical_hash_reference());
            let mut paths = Vec::new();
            leaves(&json, &mut Vec::new(), &mut paths);
            for path in &paths {
                if path.first().map(String::as_str) == Some("rng") {
                    continue;
                }
                let orig = at(&mut json.clone(), path).clone();
                let mut cands: Vec<Value> = match &orig {
                    Value::Bool(x) => vec![Value::Bool(!x)],
                    Value::Number(n) => {
                        let x = n.as_f64().unwrap();
                        [x + 1.0, x - 1.0, 0.0].iter().filter(|&&y| y != x && y >= -6.0).map(|&y| serde_json::json!(y as i64)).collect()
                    }
                    Value::String(_) => VARIANTS.iter().map(|s| Value::String(s.to_string())).collect(),
                    Value::Null => vec![],
                    _ => vec![],
                };
                cands.retain(|c| *c != orig);
                for c in cands {
                    let mut j = json.clone();
                    *at(&mut j, path) = c;
                    let Ok(mut m) = serde_json::from_value::<Battle>(j) else { continue };
                    // An active index past the team panics in both walks.
                    if [&m.p1, &m.p2].iter().any(|s| s.active.iter().any(|&a| a != 255 && a as usize >= s.team.len())) {
                        continue;
                    }
                    m.rehydrate_caches();
                    tried += 1;
                    let (mf, mr) = (m.canonical_hash(), m.canonical_hash_reference());
                    assert_eq!(mf == bf, mr == br, "fast and reference keys disagree on leaf {}", path.join("."));
                }
            }
        }
        assert!(tried > 5_000, "too few perturbations tried: {tried}");
    }

    #[test]
    fn tailwind_turns_kept_exact() {
        // Side-condition Tailwind decrements at EOT (battle.rs:1814-1824).
        // The cliff turn — when speed-boost vanishes — is Nash-load-bearing
        // for switch / Protect / fast-mode scoring. Must NOT collapse.
        let mut a = fixture();
        let mut b = fixture();
        a.p1.conditions.tailwind_turns = 1;
        b.p1.conditions.tailwind_turns = 3;
        assert_ne!(
            a.canonical_hash(),
            b.canonical_hash(),
            "tailwind_turns 1 vs 3 must remain distinct"
        );
    }
}

fn is_no_primal(v: &u8) -> bool {
    *v == 255
}
