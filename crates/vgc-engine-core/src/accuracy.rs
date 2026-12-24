//! Effective-accuracy computation, extracted from
//! `Battle::resolve_move_with_pending`.
//!
//! Phase A / first helper of the `resolve_move_with_pending` state-machine
//! refactor (see `docs/resolve-move-restructure-plan.md`). This is a pure
//! read-only computation: given an attacker / defender / move snapshot it
//! returns the final accuracy threshold (against which the caller draws a
//! 1..=100 percent roll). It deliberately does NOT touch RNG and does NOT
//! mutate `Battle` — the caller owns the PRNG draw, the Micle-latch clear,
//! and the Blunder Policy consumption on miss.
//!
//! Behavior is byte-identical to the inline computation it replaces.

use crate::battle::{is_targeting_move, Battle};
use crate::data;
use crate::pokemon::Pokemon;
use crate::side::SideRef;

/// Result of the pre-roll accuracy computation.
///
/// `threshold == None` means "skip the accuracy block entirely" — either the
/// move is sure-hit (base accuracy resolved to 255 after weather / No Guard /
/// Pursuit interception) or the hit will be blocked by Protect / Wide Guard /
/// Quick Guard / Mat Block below. In both cases PS makes no `randomChance`
/// call, so the caller must NOT consume an RNG draw.
///
/// `threshold == Some(eff_acc)` means "draw `percent_1_100()` and miss if
/// `roll > eff_acc`." The value is the final post-modifier accuracy; it can
/// legitimately exceed 100 (Gravity, Wide Lens stacking, …) — the original
/// inline code did not clamp, so neither do we.
///
/// `consumed_micle` is true iff Micle Berry's accuracy boost was applied;
/// the caller must clear `attacker.micle_next_move` to mirror PS's
/// one-shot volatile. This piggybacks on the `Some` branch only — when
/// `threshold == None` the original code never reaches the Micle read.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AccuracyComputation {
    pub threshold: Option<u32>,
    pub consumed_micle: bool,
}

/// Compute the effective accuracy threshold for one (attacker, move, target)
/// hit. See `AccuracyComputation` for the return shape. Read-only on
/// `Battle`; the caller drives the RNG and the post-roll bookkeeping.
///
/// Inputs are passed explicitly (rather than re-derived) to match the inline
/// site exactly — `attacker` / `defender` are cloned snapshots taken at the
/// top of the per-target loop, `attacker_ability_id` and `attacker_item_id`
/// are the pre-move-effects values, `no_guard_pair` and `damaging` are
/// already computed by the caller, and `pending_kind` carries the
/// scheduled-action map used by Zoom Lens.
#[allow(clippy::too_many_arguments)]
pub(crate) fn effective_accuracy(
    battle: &Battle,
    attacker: &Pokemon,
    defender: &Pokemon,
    m: &data::MoveDef,
    move_id: u16,
    actor_side: SideRef,
    actor_slot: u8,
    tside: SideRef,
    tslot: u8,
    attacker_ability_id: u16,
    attacker_item_id: u16,
    no_guard_pair: bool,
    damaging: bool,
    pending_kind: &[[u8; 2]; 2],
) -> AccuracyComputation {
    effective_accuracy_at(
        battle, attacker, defender, m, move_id, actor_side, actor_slot, tside, tslot,
        attacker_ability_id, attacker_item_id, no_guard_pair, damaging, pending_kind, false,
    )
}

/// [`effective_accuracy`], or with `later_hit` the check hitStepMoveHitLoop makes
/// before hits 2+ of a `multiaccuracy` move (Triple Axel, Triple Kick, Population
/// Bomb), which is not the same arithmetic.
#[allow(clippy::too_many_arguments)]
pub(crate) fn effective_accuracy_at(
    battle: &Battle,
    attacker: &Pokemon,
    defender: &Pokemon,
    m: &data::MoveDef,
    move_id: u16,
    actor_side: SideRef,
    actor_slot: u8,
    tside: SideRef,
    tslot: u8,
    attacker_ability_id: u16,
    attacker_item_id: u16,
    no_guard_pair: bool,
    damaging: bool,
    pending_kind: &[[u8; 2]; 2],
    later_hit: bool,
) -> AccuracyComputation {
    // Weather-modified base accuracy. See the inline call site for the PS
    // citations — the wiring is preserved verbatim.
    let weather_for_acc =
        battle.effective_weather_for(tside, tslot);
    let base_acc: u8 = match move_id {
        // Mega Sol: a move of its holder sees sun (sim/pokemon.ts effectiveWeather).
        data::move_id::HURRICANE | data::move_id::THUNDER if attacker_ability_id == data::ability_id::MEGASOL => 50,
        data::move_id::HURRICANE | data::move_id::THUNDER => match weather_for_acc {
            crate::weather::Weather::Rain => 255,
            crate::weather::Weather::Sun => 50,
            _ => m.accuracy,
        },
        data::move_id::BLIZZARD => match battle.effective_weather() {
            crate::weather::Weather::Snow => 255,
            _ => m.accuracy,
        },
        data::move_id::BLEAKWINDSTORM | data::move_id::SANDSEARSTORM | data::move_id::WILDBOLTSTORM
            if battle.storm_sure_hit => 255,
        data::move_id::PURSUIT if battle.pursuit_intercepting => 255,
        _ => m.accuracy,
    };
    // No Guard: collapse to sure-hit (no draw). A Glaive Rush user's
    // volatile does the same for moves aimed at it (onAccuracy returns
    // true, data/moves.ts glaiverush).
    let glaive_rush = defender.volatiles.has(crate::pokemon::VolatileKind::GlaiveRush)
        || (defender.volatiles.has(crate::pokemon::VolatileKind::Minimize)
            && crate::pokemon::hits_minimized(move_id)); // minimize onAccuracy, data/moves.ts:11935
    let base_acc = if no_guard_pair || glaive_rush { 255 } else { base_acc };

    // Protect-family pre-roll suppression. Mirrors the conditions checked a
    // few lines below in the caller (Wide / Quick / Mat Guard + single-
    // target Protect, with the Piercing Drill / Unseen Fist exemption).
    // A move without the `protect` flag (Feint, Phantom Force) passes all of
    // them.
    let protect_blocked = m.blocked_by_protect && ((battle.side(tside).conditions.wide_guard_this_turn
        && matches!(m.target, 5 | 6 | 11))
        || (battle.side(tside).conditions.quick_guard_this_turn
            && crate::order::effective_move_priority(battle, attacker, move_id, m.priority as i32, m.category) > 0)
        || (battle.side(tside).conditions.mat_block_this_turn
            && damaging
            && is_targeting_move(m.target))
        || (defender.is_protected_this_turn()
            && is_targeting_move(m.target)
            && !(damaging
                && matches!(
                    attacker_ability_id,
                    data::ability_id::PIERCINGDRILL | data::ability_id::UNSEENFIST
                )
                && crate::damage::move_makes_contact(m, attacker))));

    if base_acc == 255 || protect_blocked {
        return AccuracyComputation { threshold: None, consumed_micle: attacker.micle_next_move & !protect_blocked & !later_hit };
    }
    // data/moves.ts lockon condition onSourceAccuracy.
    if attacker.volatiles.get(crate::pokemon::VolatileKind::LockOn)
        .is_some_and(|v| battle.lock_on_target_is(v.payload, tside, tslot))
    {
        return AccuracyComputation { threshold: None, consumed_micle: attacker.micle_next_move && !later_hit };
    }

    let attacker_breaks_mold = matches!(
        attacker.effective_ability_id(),
        data::ability_id::MOLDBREAKER
            | data::ability_id::TERAVOLT
            | data::ability_id::TURBOBLAZE
    ) || (m.category == 2 && attacker.effective_ability_id() == data::ability_id::MYCELIUMMIGHT);
    let def_ability = if attacker_breaks_mold { u16::MAX } else { defender.effective_ability_id() };
    let atk_ability = attacker.effective_ability_id();
    // runEvent('ModifyAccuracy'): the handlers chain one modifier, by priority, and
    // it applies once (sim/battle.ts chainModify, sim/battle-actions.ts
    // hitStepAccuracy). Wonder Skin (priority 10) replaces the base; then Gravity
    // (0); then the abilities (-1); then the items (-2).
    let mut acc: u32 = if def_ability == data::ability_id::WONDERSKIN && m.category == 2 { 50 } else { base_acc as u32 };
    let mut chain: u32 = 4096;
    let mut mult = |next: u32| chain = (chain * next + 2048) >> 12;
    if battle.gravity_turns > 0 {
        mult(6840);
    }
    if atk_ability == data::ability_id::COMPOUNDEYES {
        mult(5325);
    }
    if atk_ability == data::ability_id::HUSTLE && m.category == 0 {
        mult(3277);
    }
    match (def_ability, battle.effective_weather()) {
        (data::ability_id::SANDVEIL, crate::weather::Weather::Sand) | (data::ability_id::SNOWCLOAK, crate::weather::Weather::Snow) => mult(3277),
        _ => {}
    }
    // data/abilities.ts tangledfeet onModifyAccuracy.
    if def_ability == data::ability_id::TANGLEDFEET && defender.volatiles.has(crate::pokemon::VolatileKind::Confusion) {
        mult(2048);
    }
    // Victory Star, the user's or its partner's (data/abilities.ts victorystar onAnyModifyAccuracy).
    for sl in 0..battle.format().active_count() {
        if battle.side(actor_side).active_mon(sl).is_some_and(|x| x.is_alive() && x.effective_ability_id() == data::ability_id::VICTORYSTAR) {
            mult(4506);
        }
    }
    if matches!(defender.effective_item_id(), data::item_id::BRIGHTPOWDER | data::item_id::LAXINCENSE) {
        mult(3686);
    }
    if attacker_item_id == data::item_id::WIDELENS {
        mult(4505);
    }
    // Zoom Lens: `!this.queue.willMove(target)`.
    if attacker_item_id == data::item_id::ZOOMLENS {
        let tk = pending_kind[tside as usize][(tslot as usize).min(1)];
        if tk != 1 && tk != 2 {
            mult(4915);
        }
    }
    if chain != 4096 && !later_hit {
        acc = ((acc * chain) + 2047) / 4096;
    }
    // ModifyBoost, then the stages. Unaware zeroes the other side's stage
    // (data/abilities.ts unaware onAnyModifyBoost); Keen Eye, Illuminate and the
    // `ignoreEvasion` moves skip the evasion stage (data/abilities.ts keeneye,
    // illuminate onModifyMove; data/moves.ts darkestlariat et al.).
    let acc_stage = if def_ability == data::ability_id::UNAWARE { 0 } else { attacker.boosts[5] as i32 };
    let eva_stage = if crate::damage::ignores_defensive_boosts(move_id)
        || atk_ability == data::ability_id::UNAWARE
        // A future move lands without a ModifyMove event (data/conditions.ts futuremove onEnd).
        || (matches!(atk_ability, data::ability_id::KEENEYE | data::ability_id::ILLUMINATE | data::ability_id::MINDSEYE)
            && !matches!(move_id, data::move_id::FUTURESIGHT | data::move_id::DOOMDESIRE))
    {
        0
    } else {
        defender.boosts[6] as i32
    };
    if later_hit {
        // data/mods/champions/scripts.ts hitStepMoveHitLoop (as sim/battle-actions.ts):
        // the stages come first, as float factors, the accuracy stage and then the
        // evasion stage; runEvent('ModifyAccuracy') follows, and runEvent only applies
        // its chained modifier to a whole number (sim/battle.ts runEvent:
        // `relayVar === Math.abs(Math.floor(relayVar))`), so 90 at -1 is 67.5 whatever
        // Sand Veil or Bright Powder say. `random(100) < accuracy` then hits.
        const TABLE: [f64; 7] = [1.0, 4.0 / 3.0, 5.0 / 3.0, 2.0, 7.0 / 3.0, 8.0 / 3.0, 3.0];
        let mut a = acc as f64;
        let s = acc_stage.clamp(-6, 6);
        if s > 0 {
            a *= TABLE[s as usize];
        } else {
            a /= TABLE[(-s) as usize];
        }
        let e = eva_stage.clamp(-6, 6);
        if e > 0 {
            a /= TABLE[e as usize];
        } else if e < 0 {
            a *= TABLE[(-e) as usize];
        }
        if a == a.floor() {
            a = (((a as u32 * chain) + 2047) / 4096) as f64;
        }
        // The caller's roll is `random(100) + 1`.
        return AccuracyComputation { threshold: Some(a.ceil().min(100.0) as u32), consumed_micle: false };
    }
    let boost = (acc_stage.clamp(-6, 6) - eva_stage).clamp(-6, 6);
    if boost > 0 {
        acc = acc * (3 + boost as u32) / 3;
    } else if boost < 0 {
        acc = acc * 3 / (3 + (-boost) as u32);
    }
    // runEvent('Accuracy'): Micle Berry's volatile (data/items.ts micleberry
    // onSourceAccuracy); the caller clears the latch iff `consumed_micle`.
    let micle_active = battle
        .side(actor_side)
        .active_mon(actor_slot as usize)
        .is_some_and(|a| a.micle_next_move);
    let mut consumed_micle = false;
    if micle_active {
        acc = ((acc * 4915) + 2047) / 4096;
        consumed_micle = true;
    }
    let eff_acc = acc.min(100);

    AccuracyComputation { threshold: Some(eff_acc), consumed_micle }
}
