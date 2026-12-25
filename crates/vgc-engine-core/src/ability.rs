//! Ability dispatch.
//!
//! Phase 2 currently covers Intimidate (top-1 corpus ability). Each PR
//! adds more arms to `on_switch_in` (and to the corresponding event
//! hooks: on_modify_atk, on_residual, on_take_item, ...).
//!
//! Sources cited at each call: PS `data/abilities.ts` + Bulbapedia.

use crate::battle::Battle;
use crate::side::SideRef;
use vgc_engine_data as data;

/// Returns true if the mon has Magic Guard. Magic Guard's PS handler is
/// an `onDamage` that returns `false` for any `effect.effectType !== 'Move'`
/// — so it blocks every indirect-damage source: status DOT (brn/psn/tox),
/// weather damage (sand/hail), held-item recoil (Life Orb), entry hazards
/// (when those land), Leech Seed drain, Curse, Nightmare, etc. Move-dealt
/// damage (including recoil categorised as a Move effect like Brave Bird)
/// still goes through. PS: `data/abilities.ts:2420-2430`.
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Magic_Guard_(Ability)>.
/// PS `randomChance(num, den)` rolled by `holder`'s ability, keyed by the
/// holder (docs/conformance-key-contract.md, `RngDecision::Ability`).
fn proc_chance(
    battle: &Battle,
    rng: &mut crate::rng::Rng,
    holder: (SideRef, u8),
    ability: u16,
    num: u32,
    den: u32,
) -> bool {
    rng.ability_chance(battle.turn() + 1, holder_ref(holder), ability, num, den)
}

/// trace onUpdate (data/abilities.ts trace): copy a random adjacent foe's
/// traceable ability. Its onStart runs it once, and every later Update while
/// the holder still has Trace tries again (a foe that switches in).
pub(crate) fn trace_update(battle: &mut Battle, side: SideRef, slot: u8) {
    let opp = side.opposing();
    let n = battle.format().active_count() as u8;
    let mut cands = [u16::MAX; 2];
    let mut cand_slots = [0u8; 2];
    let mut n_cands = 0usize;
    for s in 0..n {
        let candidate = match battle.side(opp).active_mon(s as usize) {
            Some(m) if m.is_alive() => current_ability(m),
            _ => continue,
        };
        if candidate == u16::MAX || candidate == data::ability_id::NOABILITY || is_untraceable_ability(candidate) { continue; }
        // A foe's Ability Shield doesn't stop Trace copying from it:
        // the shield has no onCopyAbility (data/items.ts:2-17), and
        // Trace's filter is only noTrace / noability
        // (data/abilities.ts:5136-5145).
        if n_cands < cands.len() {
            cands[n_cands] = candidate;
            cand_slots[n_cands] = s;
            n_cands += 1;
        }
    }
    // `this.sample(possibleTargets)`: one draw even for a lone
    // candidate (PS sample -> random(n)).
    let found = match n_cands {
        0 => None,
        _ => {
            #[cfg(feature = "ps-rng")]
            let pick = if battle.rng_mut().is_ps() {
                battle.rng_mut().ps_random_range("sample", 0, n_cands as u32) as usize
            } else {
                trace_pick(battle, side, slot, n_cands)
            };
            #[cfg(not(feature = "ps-rng"))]
            let pick = trace_pick(battle, side, slot, n_cands);
            Some((cands[pick.min(n_cands - 1)], cand_slots[pick.min(n_cands - 1)]))
        }
    };
    // setAbility refuses a cantsuppress ability with no notrace flag (Gulp Missile): Trace
    // goes on seeking at every Update (sim/pokemon.ts setAbility, data/abilities.ts trace).
    if let Some((new_id, src)) = found.filter(|f| f.0 != data::ability_id::GULPMISSILE) {
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.ability_override = new_id;
            m.sync_ability();
            m.protean_used = false;
        }
        battle.stamp_ability_order(side, slot);
        // trace onUpdate (data/abilities.ts:5135-5160).
        if battle.plog() {
            // The sampled foe, also when both foes share the ability.
            let of = battle.p_ident(opp, src);
            // setAbility's `-ability|<new>|<old>|[from] ...|[of] ...`
            // (sim/pokemon.ts:1930-1936).
            pmon!(battle, "-ability", side, slot, "|{}|Trace|[from] ability: Trace|[of] {of}", crate::battle_protocol::ability_name(new_id));
        }
        // PS Trace calls `pokemon.setAbility(ability, target)`, which
        // runs the copied ability's onStart (sim/pokemon.ts:1943). The
        // local `ability_id` is still TRACE, so run it afresh; Trace is
        // never a candidate, so this can't recurse into Trace.
        on_start(battle, side, slot);
    }
}

/// Trace's `sample(possibleTargets)` (PS data/abilities.ts:5143), keyed by
/// holder and ability so the keyed oracle can hand it PS's pick.
fn trace_pick(battle: &mut Battle, side: SideRef, slot: u8, n: usize) -> usize {
    let turn = battle.turn() + 1;
    battle.rng_mut().ability_random(turn, holder_ref((side, slot)), data::ability_id::TRACE, n as u32) as usize
}

/// The mon's current ability, suppression aside (PS `pokemon.ability`): a
/// mid-battle setAbility lives in `ability_override` and is dropped on
/// switch-out, restoring the base (sim/pokemon.ts clearVolatile).
pub(crate) fn current_ability(m: &crate::pokemon::Pokemon) -> u16 {
    if m.ability_override != u16::MAX { m.ability_override } else { m.ability_id }
}

fn holder_ref((side, slot): (SideRef, u8)) -> crate::rng::SlotRef {
    (match side { SideRef::P1 => 0u8, SideRef::P2 => 2 }) + slot
}

pub(crate) fn has_magic_guard(mon: &crate::pokemon::Pokemon) -> bool {
    mon.effective_ability_id() == data::ability_id::MAGICGUARD
}

/// Rock Head — PS `data/abilities.ts:rockhead` `onDamage`:
/// `if (effect.id === 'recoil') return null;` Blocks move-recoil
/// damage outright. Does NOT block Life Orb recoil (item, not the
/// move's `recoil` field), Struggle, or self-inflicted moves like
/// Steel Beam (`mindBlownRecoil`). Aggron / Rampardos / Tyrantrum
/// users. Bulbapedia:
/// <https://bulbapedia.bulbagarden.net/wiki/Rock_Head_(Ability)>.
pub(crate) fn has_rock_head(mon: &crate::pokemon::Pokemon) -> bool {
    mon.effective_ability_id() == data::ability_id::ROCKHEAD
}

/// Ability Shield — PS `data/items.ts:abilityshield` (a5df8274,
/// data/items.ts:2-17) protects the HOLDER's own ability: its
/// `onSetAbility` returns null when something would change the holder's
/// ability (a Trace user's own Trace, Mummy / Lingering Aroma, Skill Swap,
/// Worry Seed, ...). It has no `onCopyAbility`, so Trace may still copy
/// FROM a shielded foe. Stays equipped (NOT consumed).
///
/// Read at every ability-change site for the mon whose ability would
/// change — the Trace user, Mummy/Lingering Aroma's attacker, both sides
/// of Wandering Spirit's swap, and Imposter's caster.
///
/// Magic Room switches it off for all of these (sim/pokemon.ts ignoringItem); Klutz doesn't.
///
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Ability_Shield>.
pub(crate) fn has_ability_shield(mon: &crate::pokemon::Pokemon) -> bool {
    mon.effective_item_id() == data::item_id::ABILITYSHIELD
}

/// Returns true if `mon` cannot have its stats lowered by an OPPOSING
/// source (move secondary, Parting Shot, Strength Sap, Intimidate, etc).
/// Ally-cast drops (rare — e.g. Helping Hand doesn't drop) are unaffected.
///
/// Coverage:
///   - Clear Body / White Smoke / Full Metal Body — PS `onTryBoost`
///     (cancels any boost obj with a negative entry from a foe).
///   - Clear Amulet — PS `data/items.ts:clearamulet` `onTryBoost` (same
///     gate as Clear Body, but via held item).
///
/// PS routes single-stat-specific blockers (Hyper Cutter for Atk, Big
/// Pecks for Def, Keen Eye for Acc, Mirror Armor for redirect-on-drop)
/// separately — those aren't covered here. Caller is responsible for
/// confirming the source is an opponent (PS: `target.isAlly(source)`
/// check). Mold Breaker bypasses the ability arm; Clear Amulet is NOT
/// breakable. Bulbapedia:
/// <https://bulbapedia.bulbagarden.net/wiki/Clear_Amulet>.
pub(crate) fn blocks_opposing_stat_drop(mon: &crate::pokemon::Pokemon) -> bool {
    let ab = mon.effective_ability_id();
    if matches!(
        ab,
        data::ability_id::CLEARBODY
            | data::ability_id::WHITESMOKE
            | data::ability_id::FULLMETALBODY
    ) {
        return true;
    }
    // Contrary turns the drop into a boost first (onChangeBoost).
    mon.effective_item_id() == data::item_id::CLEARAMULET && ab != data::ability_id::CONTRARY
}

/// `flags.breakable` (data/abilities.ts, Showdown fffbaec2), Gen 9 and Champions.
const BREAKABLE: [u64; 16] = {
    use data::ability_id as a;
    crate::item::id_mask([
        a::ARMORTAIL, a::AROMAVEIL, a::AURABREAK, a::BATTLEARMOR, a::BIGPECKS, a::BULLETPROOF, a::CLEARBODY, a::CONTRARY,
        a::DAMP, a::DAZZLING, a::DISGUISE, a::DRYSKIN, a::EARTHEATER, a::EELEVATE, a::FILTER, a::FLASHFIRE,
        a::FLOWERGIFT, a::FLOWERVEIL, a::FLUFFY, a::FRIENDGUARD, a::FURCOAT, a::GOODASGOLD, a::GRASSPELT, a::GUARDDOG,
        a::HEATPROOF, a::HEAVYMETAL, a::HYPERCUTTER, a::ICEFACE, a::ICESCALES, a::ILLUMINATE, a::IMMUNITY, a::INNERFOCUS,
        a::INSOMNIA, a::KEENEYE, a::LEAFGUARD, a::LEVITATE, a::LIGHTMETAL, a::LIGHTNINGROD, a::LIMBER, a::MAGICBOUNCE,
        a::MAGMAARMOR, a::MARVELSCALE, a::MINDSEYE, a::MIRRORARMOR, a::MOTORDRIVE, a::MULTISCALE, a::OBLIVIOUS, a::OVERCOAT,
        a::OWNTEMPO, a::PASTELVEIL, a::PUNKROCK, a::PURIFYINGSALT, a::QUEENLYMAJESTY, a::SANDVEIL, a::SAPSIPPER, a::SHELLARMOR,
        a::SHIELDDUST, a::SIMPLE, a::SNOWCLOAK, a::SOLIDROCK, a::SOUNDPROOF, a::STICKYHOLD, a::STORMDRAIN, a::STURDY,
        a::SUCTIONCUPS, a::SWEETVEIL, a::TANGLEDFEET, a::TELEPATHY, a::TERASHELL, a::THERMALEXCHANGE, a::THICKFAT, a::UNAWARE,
        a::VITALSPIRIT, a::VOLTABSORB, a::WATERABSORB, a::WATERBUBBLE, a::WATERVEIL, a::WELLBAKEDBODY, a::WHITESMOKE, a::WINDRIDER,
        a::WONDERGUARD, a::WONDERSKIN, a::AURAGUARD,
    ])
};

/// Mold Breaker and its kin get past this ability.
#[inline]
pub(crate) fn is_breakable(ability: u16) -> bool {
    crate::item::in_mask(&BREAKABLE, ability)
}

/// Per-stat extension of `blocks_opposing_stat_drop`. Covers the
/// "all stats blocked" abilities (Clear Body family + Clear Amulet)
/// AND the single-stat-specific gates:
///
///   - Hyper Cutter:  blocks Atk drops only.  PS data/abilities.ts:hypercutter.
///   - Big Pecks:     blocks Def drops only.  PS data/abilities.ts:bigpecks.
///   - Keen Eye:      blocks Acc drops only.  PS data/abilities.ts:keeneye.
///
/// `stat_idx` is the engine boost-array index: 0=Atk, 1=Def, 2=SpA,
/// 3=SpD, 4=Spe, 5=Acc, 6=Eva. Bulbapedia:
/// <https://bulbapedia.bulbagarden.net/wiki/Big_Pecks_(Ability)>,
/// <https://bulbapedia.bulbagarden.net/wiki/Keen_Eye_(Ability)>.
/// A move's stat drop: Clear Body, White Smoke, Hyper Cutter, Big Pecks, Keen
/// Eye and Illuminate are breakable (`flags: {breakable: 1}`, data/abilities.ts),
/// Full Metal Body and Clear Amulet aren't.
pub(crate) fn blocks_move_stat_drop(
    mon: &crate::pokemon::Pokemon,
    breaks_mold: bool,
    stat_idx: u8,
) -> bool {
    if breaks_mold {
        return mon.boosts[stat_idx as usize] > -6
            && (mon.effective_ability_id() == data::ability_id::FULLMETALBODY
                || mon.effective_item_id() == data::item_id::CLEARAMULET);
    }
    blocks_opposing_stat_drop_for(mon, stat_idx)
}

pub(crate) fn blocks_opposing_stat_drop_for(
    mon: &crate::pokemon::Pokemon,
    stat_idx: u8,
) -> bool {
    // TryBoost sees the capped change (sim/battle.ts boost, getCappedBoost): a
    // stat at -6 has no drop left to veto.
    if mon.boosts[stat_idx as usize] <= -6 {
        return false;
    }
    if blocks_opposing_stat_drop(mon) {
        return true;
    }
    let ab = mon.effective_ability_id();
    match (ab, stat_idx) {
        (data::ability_id::HYPERCUTTER, 0) => true, // Atk
        (data::ability_id::BIGPECKS, 1) => true,    // Def
        (data::ability_id::KEENEYE | data::ability_id::ILLUMINATE | data::ability_id::MINDSEYE, 5) => true, // Acc
        _ => false,
    }
}

/// Returns true if the target's ability blocks Intimidate.
///
/// PS data/abilities.ts: each blocker has an onTryBoost / onTryHit hook
/// that vetoes the atk drop. Gen 9 list:
fn blocks_intimidate(ability_id: u16) -> bool {
    matches!(
        ability_id,
        data::ability_id::CLEARBODY
            | data::ability_id::FULLMETALBODY
            | data::ability_id::HYPERCUTTER
            | data::ability_id::WHITESMOKE
            | data::ability_id::INNERFOCUS
            | data::ability_id::OWNTEMPO
            | data::ability_id::OBLIVIOUS
            | data::ability_id::SCRAPPY
            | data::ability_id::GUARDDOG // gen 9 Okidogi/Mabosstiff — blocks the Intimidate
                        // Atk drop; the +1 Atk counter-boost is applied at the Intimidate site.
    )
}

/// PS `onAfterEachBoost` for the just-dropped mon. Triggers Defiant
/// (+2 Atk) and Competitive (+2 SpA) when an opposing source lowers
/// any stat. Caller is responsible for the cross-side / hit-actually-
/// dropped-something invariant; we simply read the target's ability
/// and apply the rebound boost.
///
/// PS: `data/abilities.ts:{defiant,competitive}` — both gate on
/// `!source || target.isAlly(source)` (caller handles), then
/// `any(boost[i] < 0)` (caller is invoked only after a successful drop),
/// then `this.boost({atk: 2}, target, target, null, false, true)` /
/// `{spa: 2}`. The `isSecondary=true` flag at the end means the rebound
/// itself does NOT re-trigger Defiant/Competitive — important so a
/// Defiant mon doesn't loop on its own +2 Atk. We mirror that by not
/// recursing here.
pub(crate) fn react_to_opposing_stat_drop(
    battle: &mut Battle,
    target_side: SideRef,
    target_slot: u8,
) {
    let ability_id = match battle.side(target_side).active_mon(target_slot as usize) {
        Some(m) if m.is_alive() => m.effective_ability_id(),
        _ => return,
    };
    let stat_index: usize = match ability_id {
        data::ability_id::DEFIANT => 0,      // Atk
        data::ability_id::COMPETITIVE => 2,  // SpA
        _ => return,
    };
    // Defiant / Competitive rebound is a self-boost (PS source = target).
    battle.p_boost_fx(crate::protocol::BoostFx::AbilitySelf(ability_id));
    battle.apply_boosts(target_side, target_slot, &[(stat_index as u8, 2)], target_side, target_slot);
}

pub(crate) fn best_unboosted_stat_index(mon: &crate::pokemon::Pokemon) -> u8 {
    // getBestStat(true, true): stages don't count (data/abilities.ts beastboost, eelevate).
    let s = &mon.stats;
    let mut best = (0u8, s.atk);
    for (i, v) in [(1u8, s.def), (2, s.spa), (3, s.spd), (4, s.spe)] {
        if v > best.1 {
            best = (i, v);
        }
    }
    best.0
}

/// Index (0=atk, 1=def, 2=spa, 3=spd, 4=spe) of the mon's highest stage-
/// boosted stat. PS `Pokemon.getBestStat(false, true)` from
/// sim/pokemon.ts: stat stages ARE applied (unboosted=false), but
/// Modify* events (Choice Band, Paralysis, Assault Vest, etc.) are
/// skipped (unmodified=true). HP excluded.
///
/// Tie-break: PS visits stats in order atk, def, spa, spd, spe and
/// uses strict `>`, so the EARLIER stat wins a tie.
pub(crate) fn best_stat_index(mon: &crate::pokemon::Pokemon) -> u8 {
    let s = &mon.stats;
    // Apply the stat-stage multiplier per PS apply_boost equivalent.
    // crate::damage::apply_boost matches the gen-5+ stage table.
    let bs = |raw: u16, stage: i8| -> u32 {
        crate::damage::apply_boost(raw as u32, stage)
    };
    let candidates = [
        (0u8, bs(s.atk, mon.boosts[0])),
        (1u8, bs(s.def, mon.boosts[1])),
        (2u8, bs(s.spa, mon.boosts[2])),
        (3u8, bs(s.spd, mon.boosts[3])),
        (4u8, bs(s.spe, mon.boosts[4])),
    ];
    let mut best_idx = 0u8;
    let mut best_val = candidates[0].1;
    for &(i, v) in &candidates[1..] {
        if v > best_val {
            best_idx = i;
            best_val = v;
        }
    }
    best_idx
}

/// Re-evaluate paradox-booster ability state for one slot. Activates the
/// volatile (sets `boosted_stat`) when the trigger condition holds and
/// deactivates it when the trigger is gone. Called from `on_switch_in`
/// and from a battle-state hook whenever weather / terrain changes.
///
/// Currently handles `protosynthesis` (trigger: Sun weather). Quark
/// Drive (Electric Terrain) lands once terrain state is in.
#[inline]
pub fn refresh_paradox_booster(battle: &mut Battle, side: SideRef, slot: u8) {
    // Both are `notransform`: a Transformed copy never runs them
    // (sim/pokemon.ts ignoringAbility).
    if battle.side(side).active_mon(slot as usize).is_some_and(|m| {
        matches!(m.ability_id, data::ability_id::PROTOSYNTHESIS | data::ability_id::QUARKDRIVE) && m.transform_base.is_none()
    }) {
        refresh_paradox_booster_inner(battle, side, slot);
    }
}

fn refresh_paradox_booster_inner(battle: &mut Battle, side: SideRef, slot: u8) {
    let (ability_id, currently_active, locked) = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => {
            (m.ability_id, m.boosted_stat != 255, m.booster_locked)
        }
        _ => return,
    };
    let trigger = match ability_id {
        // isWeather('sunnyday'): Desolate Land doesn't count (data/abilities.ts).
        data::ability_id::PROTOSYNTHESIS => matches!(battle.effective_weather(), crate::weather::Weather::Sun) && battle.primal_weather_ability() != Some(data::ability_id::DESOLATELAND),
        data::ability_id::QUARKDRIVE => matches!(battle.terrain, crate::terrain::Terrain::Electric),
        _ => return,
    };
    if trigger == currently_active
        // Another ability (Entrainment, Mummy) or a suppressed one runs no
        // onWeatherChange / onTerrainChange (data/abilities.ts protosynthesis).
        || battle.side(side).active_mon(slot as usize).is_some_and(|m| m.effective_ability_id() != m.ability_id)
    {
        return;
    }
    if trigger && !currently_active {
        let new_idx = match battle.side(side).active_mon(slot as usize) {
            Some(m) => best_stat_index(m),
            None => return,
        };
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.boosted_stat = new_idx;
        }
        battle.p_paradox_start(side, slot, ability_id, new_idx, false);
    } else if !trigger && currently_active && !locked {
        if battle.plog() {
            let name = crate::battle_protocol::ability_name(ability_id);
            pmon!(battle, "-end", side, slot, "|{name}");
        }
        // PS: a Booster-Energy-activated volatile persists when the
        // natural trigger leaves; weather/terrain-activated volatiles
        // deactivate. See `data/conditions.ts:protosynthesis onEnd`
        // gating on the volatile's `fromBooster` source.
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.boosted_stat = 255;
        }
    }
}

/// Try to activate the paradox booster via Booster Energy. Called from
/// `on_switch_in` AFTER `refresh_paradox_booster` has run — if the natural
/// trigger already activated the volatile, the item is preserved.
///
/// PS: `data/items.ts:622-642`. `onUpdate` fires when the holder is paradox
/// AND the natural trigger isn't present AND `pokemon.useItem()` succeeds;
/// the volatile added this way is locked-on. `onTakeItem` returns false
/// for Paradox holders — only the holder itself can consume Booster
/// Energy, so Knock Off / Trick / Bug Bite can't strip it (deferred until
/// those land).
pub(crate) fn try_activate_booster_energy(battle: &mut Battle, side: SideRef, slot: u8) {
    let (ability_id, item_id, already_active, is_alive) =
        match battle.side(side).active_mon(slot as usize).filter(|m| m.transform_base.is_none() && m.effective_ability_id() == m.ability_id) {
            Some(m) => (
                m.ability_id,
                m.item_id,
                m.boosted_stat != 255,
                m.is_alive(),
            ),
            None => return,
        };
    if !is_alive || item_id != data::item_id::BOOSTERENERGY {
        return;
    }
    let trigger_active = match ability_id {
        data::ability_id::PROTOSYNTHESIS => matches!(battle.effective_weather(), crate::weather::Weather::Sun) && battle.primal_weather_ability() != Some(data::ability_id::DESOLATELAND),
        data::ability_id::QUARKDRIVE => matches!(battle.terrain, crate::terrain::Terrain::Electric),
        _ => return,
    };
    if trigger_active {
        // PS gates on `!isWeather('sunnyday')` / `!isTerrain('electricterrain')`.
        return;
    }
    let new_idx = match battle.side(side).active_mon(slot as usize) {
        Some(m) => best_stat_index(m),
        None => return,
    };
    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        // A second one is used up for nothing: the volatile is there.
        if !already_active {
            m.boosted_stat = new_idx;
            m.booster_locked = true;
        }
        m.consume_item(); // useItem() — consumed (Recycle-recoverable).
    }
    pmon!(battle, "-enditem", side, slot, "|Booster Energy");
    on_item_consumed(battle, side, slot);
    if !already_active {
        battle.p_paradox_start(side, slot, ability_id, new_idx, true);
    }
}

/// Abilities PS flags `notrace` (data/abilities.ts, `flags: { notrace: 1 }`;
/// no Champions override in data/mods/champions/abilities.ts). Trace's
/// `onUpdate` drops a foe holding one from `possibleTargets` before its
/// `sample` (data/abilities.ts:5138-5143), so it changes both the pick and
/// the draw's span. Bulbapedia:
/// <https://bulbapedia.bulbagarden.net/wiki/Trace_(Ability)>.
#[cfg(feature = "ps-rng")]
pub(crate) fn traceable(ability_id: u16) -> bool {
    ability_id != u16::MAX && ability_id != data::ability_id::NOABILITY && !is_untraceable_ability(ability_id)
}

fn is_untraceable_ability(ability_id: u16) -> bool {
    matches!(
        ability_id,
        data::ability_id::ASONEGLASTRIER
            | data::ability_id::ASONESPECTRIER
            | data::ability_id::BATTLEBOND
            | data::ability_id::COMATOSE
            | data::ability_id::COMMANDER
            | data::ability_id::DISGUISE
            | data::ability_id::EMBODYASPECTCORNERSTONE
            | data::ability_id::EMBODYASPECTHEARTHFLAME
            | data::ability_id::EMBODYASPECTTEAL
            | data::ability_id::EMBODYASPECTWELLSPRING
            | data::ability_id::FLOWERGIFT
            | data::ability_id::FORECAST
            | data::ability_id::HUNGERSWITCH
            | data::ability_id::ICEFACE
            | data::ability_id::ILLUSION
            | data::ability_id::IMPOSTER
            | data::ability_id::MULTITYPE
            | data::ability_id::NEUTRALIZINGGAS
            | data::ability_id::POISONPUPPETEER
            | data::ability_id::POWERCONSTRUCT
            | data::ability_id::POWEROFALCHEMY
            | data::ability_id::PROTOSYNTHESIS
            | data::ability_id::QUARKDRIVE
            | data::ability_id::RECEIVER
            | data::ability_id::RKSSYSTEM
            | data::ability_id::SCHOOLING
            | data::ability_id::SHIELDSDOWN
            | data::ability_id::STANCECHANGE
            | data::ability_id::TERAFORMZERO
            | data::ability_id::TERASHELL
            | data::ability_id::TERASHIFT
            | data::ability_id::TRACE
            | data::ability_id::ZENMODE
            | data::ability_id::ZEROTOHERO
    )
}

/// Abilities PS flags `cantsuppress` — they cannot be turned off by
/// Neutralizing Gas (or Gastro Acid). These are form-locking / identity
/// abilities whose loss would corrupt the mon's state. PS list lives as
/// the `flags: { ..., cantsuppress: 1 }` declarations in
/// `data/abilities.ts`; `sim/pokemon.ts:Pokemon#ignoringAbility` early-
/// returns `false` for any of them (line 869). Neutralizing Gas itself is
/// on the list — a holder never suppresses its own ability, nor a second
/// NG holder's. Bulbapedia:
/// <https://bulbapedia.bulbagarden.net/wiki/Neutralizing_Gas_(Ability)>.
pub(crate) fn is_unsuppressable_ability(ability_id: u16) -> bool {
    matches!(
        ability_id,
        data::ability_id::ASONEGLASTRIER
            | data::ability_id::ASONESPECTRIER
            | data::ability_id::BATTLEBOND
            | data::ability_id::COMATOSE
            | data::ability_id::DISGUISE
            | data::ability_id::GULPMISSILE
            | data::ability_id::ICEFACE
            | data::ability_id::MULTITYPE
            | data::ability_id::NEUTRALIZINGGAS
            | data::ability_id::POWERCONSTRUCT
            | data::ability_id::RKSSYSTEM
            | data::ability_id::SCHOOLING
            | data::ability_id::SHIELDSDOWN
            | data::ability_id::STANCECHANGE
            | data::ability_id::TERASHIFT
            | data::ability_id::ZENMODE
            | data::ability_id::ZEROTOHERO
    )
}

/// Re-evaluate Neutralizing Gas suppression across the whole field.
///
/// Neutralizing Gas (Galarian Weezing signature, PS `data/abilities.ts:
/// neutralizinggas`) suppresses EVERY other active Pokémon's ability while
/// a holder is on the field. PS implements this in
/// `sim/pokemon.ts:Pokemon#ignoringAbility` (line 864): a mon ignores its
/// own ability whenever some active mon has `ability === 'neutralizinggas'`
/// (and isn't itself Gastro-Acid'd / transformed / ending). We model it by
/// setting each affected mon's `ability_suppressed` flag — the same flag
/// Gastro Acid uses — so the existing `effective_ability_id()` consumers
/// (damage calc, switch-in dispatch, redirection, …) transparently see no
/// ability.
///
/// Exemptions, matching PS `ignoringAbility`:
///   - The NG holder(s) keep their ability (NG is `cantsuppress`).
///   - `cantsuppress`-flagged abilities are immune (`is_unsuppressable_ability`).
///   - Ability Shield holders are immune (PS `-block` branch in
///     `neutralizinggas.onSwitchIn` and `hasItem('Ability Shield')` in
///     `ignoringAbility`).
///
/// Called on every switch-in (after the incoming mon is placed) — the
/// roster change that brings an NG holder onto, or a fresh mon into, the
/// field. When the last holder leaves, `ng_active` is false and every flag
/// clears, restoring abilities. Alloc-free: a fixed 2×N scan.
///
/// NOTE: this reuses the single `ability_suppressed` bool, which is
/// currently written only here (Gastro Acid the move is not yet
/// implemented). When Gastro Acid lands, the two suppression sources must
/// be tracked independently so lifting NG doesn't also lift a Gastro Acid.
pub(crate) fn recompute_neutralizing_gas(battle: &mut Battle) {
    recompute_neutralizing_gas_without(battle, None);
}

/// A mon whose Neutralizing Gas is live: PS `ignoringAbility` skips a holder
/// under Gastro Acid or Transformed (sim/pokemon.ts:888-893).
fn neutralizing_gas_holder(m: &crate::pokemon::Pokemon) -> bool {
    let ab = if m.ability_override != u16::MAX { m.ability_override } else { m.ability_id };
    m.is_alive()
        && ab == data::ability_id::NEUTRALIZINGGAS
        && !m.volatiles.has(crate::pokemon::VolatileKind::GastroAcid)
        && m.transform_base.is_none()
}

/// A Neutralizing Gas holder is down and no other gas is up: its End is due.
#[cold]
#[inline(never)]
pub(crate) fn gas_down(battle: &Battle) -> bool {
    let down = |m: &crate::pokemon::Pokemon| {
        !m.is_alive()
            && current_ability(m) == data::ability_id::NEUTRALIZINGGAS
            && !m.volatiles.has(crate::pokemon::VolatileKind::GastroAcid)
            && m.transform_base.is_none()
    };
    (battle.p1.any_active(down) || battle.p2.any_active(down))
        && !battle.p1.any_active(neutralizing_gas_holder)
        && !battle.p2.any_active(neutralizing_gas_holder)
}

/// Whether `m`, entering the field, has its (suppressible) ability stopped by an
/// active Neutralizing Gas, before the switch-in recompute marks it
/// (sim/pokemon.ts ignoringAbility). `lead` is the slot a lead takes at the start
/// of the battle: Showdown places the leads one by one (sim/battle.ts runAction
/// 'start'), so only those before it are on the field.
pub(crate) fn gas_suppresses(battle: &Battle, m: &crate::pokemon::Pokemon, lead: Option<(SideRef, u8)>) -> bool {
    !has_ability_shield(m)
        && [SideRef::P1, SideRef::P2].into_iter().any(|s| {
            (0..battle.format().active_count() as u8)
                .take_while(|&slot| lead != Some((s, slot)))
                .filter(|_| lead.is_none_or(|(ls, _)| s as u8 <= ls as u8))
                .any(|slot| battle.side(s).active_mon(slot as usize).is_some_and(neutralizing_gas_holder))
        })
}

/// [`recompute_neutralizing_gas`] with `ending`'s gas already gone (its
/// `abilityState.ending`, set by the ability's End).
#[inline(always)]
fn recompute_neutralizing_gas_without(battle: &mut Battle, ending: Option<(SideRef, u8)>) {
    // Without a gas holder, a suppressed ability or Gastro Acid on the field,
    // every flag is already false.
    let due = |m: &crate::pokemon::Pokemon| {
        m.ability_suppressed
            | m.volatiles.has(crate::pokemon::VolatileKind::GastroAcid)
            | (m.ability_id == data::ability_id::NEUTRALIZINGGAS)
            | (m.ability_override == data::ability_id::NEUTRALIZINGGAS)
    };
    if battle.side(SideRef::P1).any_active(due) || battle.side(SideRef::P2).any_active(due) {
        recompute_neutralizing_gas_cold(battle, ending);
    }
}

#[inline(never)]
fn recompute_neutralizing_gas_cold(battle: &mut Battle, ending: Option<(SideRef, u8)>) {
    let n = battle.format().active_count() as u8;
    let ng_active = [SideRef::P1, SideRef::P2].into_iter().any(|s| {
        (0..n).any(|slot| {
            ending != Some((s, slot))
                && battle.side(s).active_mon(slot as usize).is_some_and(neutralizing_gas_holder)
        })
    });
    for s in [SideRef::P1, SideRef::P2] {
        for slot in 0..n {
            let suppress = match battle.side(s).active_mon(slot as usize) {
                Some(m) if m.is_alive() => {
                    ng_active
                        && !is_unsuppressable_ability(current_ability(m))
                        && !has_ability_shield(m)
                }
                _ => false,
            };
            if let Some(m) = battle.side_mut(s).active_mon_mut(slot as usize) {
                // Gastro Acid suppresses on its own, whatever the gas does
                // (data/moves.ts gastroacid; sim/pokemon.ts ignoringAbility).
                let suppressed = suppress || m.volatiles.has(crate::pokemon::VolatileKind::GastroAcid);
                // Usually unchanged: skip the write and the cache refresh.
                if m.ability_suppressed != suppressed {
                    m.ability_suppressed = suppressed;
                    m.sync_ability();
                }
            }
        }
    }
}

/// Neutralizing Gas's End (data/abilities.ts neutralizinggas onEnd), run as
/// its holder leaves, loses the ability or takes Gastro Acid: with no other
/// live holder, `-end`, then every other active's ability restarts in Speed
/// order (cantsuppress abilities and Ability Shield holders skipped). A
/// holder whose gas already ended (Gastro Acid) only prints the line again.
/// With `faint` (faintMessages, sim/battle.ts) the lines go right behind the
/// holder's `|faint|`, ahead of the next mon's.
pub(crate) fn neutralizing_gas_end(battle: &mut Battle, side: SideRef, slot: u8, faint: bool) {
    if !faint {
        neutralizing_gas_end_inner(battle, side, slot, false);
        return;
    }
    // A count from before the gas came ends with the faint as ever.
    let mut counting = 0u8;
    for (s, sl) in [(SideRef::P1, 0), (SideRef::P1, 1), (SideRef::P2, 0), (SideRef::P2, 1)] {
        if battle.side(s).active_mon(sl as usize).is_some_and(|m| match current_ability(m) {
            data::ability_id::SLOWSTART => m.slow_start_active_turns > 0,
            data::ability_id::SUPREMEOVERLORD => m.supreme_overlord_fallen != 0 && m.supreme_overlord_fallen != u8::MAX,
            _ => false,
        }) || battle.p_faint_to_print(s, sl)
        {
            counting |= 1 << (s as u8 * 2 + sl);
        }
    }
    let mark = battle.p_faint_event_mark();
    let queued = neutralizing_gas_end_inner(battle, side, slot, true) & !counting;
    battle.p_faint_event_place(mark, side, slot);
    // What started on a mon behind the holder in the faint queue ends behind its own `|faint|`.
    for (s, sl) in [(SideRef::P1, 0), (SideRef::P1, 1), (SideRef::P2, 0), (SideRef::P2, 1)] {
        if queued & (1 << (s as u8 * 2 + sl)) != 0
            && battle.side(s).active_mon(sl as usize).is_some_and(|m| matches!(current_ability(m), data::ability_id::SLOWSTART | data::ability_id::SUPREMEOVERLORD))
        {
            let mark = battle.p_faint_event_mark();
            // Still active in its End, so named with its position.
            let own = 1u16.checked_shl(s as u32 * 8 + battle.side(s).active[sl as usize] as u32).unwrap_or(0);
            let logged = battle.protocol.log_mut().map_or(0, |l| {
                let logged = l.fainted_logged & own;
                l.fainted_logged &= !own;
                logged
            });
            battle.p_ability_end_lines(s, sl, true);
            if let Some(l) = battle.protocol.log_mut() {
                l.fainted_logged |= logged;
            }
            battle.p_faint_event_place(mark, s, sl);
        }
    }
    // The abilities it gave back cure at the Update after the faints.
    if !battle.p1.is_defeated() && !battle.p2.is_defeated() {
        let (order, k) = battle.update_event_order();
        for &(s, sl) in &order[..k] {
            crate::item::on_update_cures(battle, s, sl);
        }
    }
}

/// Returns the mons at 0 HP whose abilities it started, as bits.
fn neutralizing_gas_end_inner(battle: &mut Battle, side: SideRef, slot: u8, faint: bool) -> u8 {
    let Some(src) = battle.side(side).active_mon(slot as usize) else { return 0 };
    if src.transform_base.is_some() {
        return 0;
    }
    let ended = src.volatiles.has(crate::pokemon::VolatileKind::GastroAcid);
    let n = battle.format().active_count() as u8;
    for s in [SideRef::P1, SideRef::P2] {
        for sl in 0..n {
            // One behind it in the faint queue isn't `fainted` yet, and its gas goes on till then.
            let queued = |m: &crate::pokemon::Pokemon| {
                faint && !m.is_alive() && current_ability(m) == data::ability_id::NEUTRALIZINGGAS
                    && m.transform_base.is_none() && !m.volatiles.has(crate::pokemon::VolatileKind::GastroAcid)
                    && battle.faints_after((side, slot), (s, sl))
            };
            if (s, sl) != (side, slot) && battle.side(s).active_mon(sl as usize).is_some_and(|m| neutralizing_gas_holder(m) || queued(m)) {
                return 0;
            }
        }
    }
    if faint {
        battle.p_gas_end_line(side, slot);
    } else {
        pmon!(battle, "-end", side, slot, "|ability: Neutralizing Gas");
    }
    if ended {
        return 0;
    }
    recompute_neutralizing_gas_without(battle, Some((side, slot)));
    battle.sync_weather_terrain_cache();
    // A fainting holder isn't `fainted` before its End: getAllActive has it.
    // Nor are the ones behind it in the faint queue: their abilities start too.
    let bit = |s: SideRef, sl: u8| 1u8 << (s as u8 * 2 + sl.min(1));
    let mut queued = 0u8;
    if faint {
        for s in [SideRef::P1, SideRef::P2] {
            for sl in 0..n {
                if (s, sl) != (side, slot)
                    && battle.side(s).active_mon(sl as usize).is_some_and(|m| !m.is_alive())
                    && battle.faints_after((side, slot), (s, sl))
                {
                    queued |= bit(s, sl);
                }
            }
        }
    }
    battle.faints_to_come = queued;
    battle.gas_faints = if faint { queued | bit(side, slot) } else { 0 };
    let (order, k) = battle.alive_speed_order_with(if faint { queued | bit(side, slot) } else { 0 });
    for &(s, sl) in &order[..k] {
        if (s, sl) == (side, slot) {
            continue;
        }
        let Some(m) = battle.side(s).active_mon(sl as usize) else { continue };
        let ab = if m.ability_override != u16::MAX { m.ability_override } else { m.ability_id };
        if is_unsuppressable_ability(ab) || has_ability_shield(m) {
            continue;
        }
        if !m.is_alive() {
            if queued & bit(s, sl) != 0 {
                start_at_zero_hp(battle, s, sl);
            }
            continue;
        }
        // boost() does nothing once no foe is left (sim/battle.ts boost).
        use data::ability_id as A;
        let foes = s.opposing();
        if matches!(ab, A::INTREPIDSWORD | A::DAUNTLESSSHIELD | A::DOWNLOAD | A::SPECIALORDER | A::WINDRIDER
            | A::EMBODYASPECTTEAL | A::EMBODYASPECTWELLSPRING | A::EMBODYASPECTHEARTHFLAME | A::EMBODYASPECTCORNERSTONE)
            && queued >> (foes as u8 * 2) & 3 == 0
            && battle.side(foes).is_defeated()
        {
            continue;
        }
        // unnerve onStart returns once it has announced (abilityState.unnerved).
        if unnerves(m.effective_ability_id()) && m.unnerved {
            continue;
        }
        on_start(battle, s, sl);
        if ab == A::GLUTTONY {
            if let Some(m) = battle.side_mut(s).active_mon_mut(sl as usize) {
                m.gluttony_off = true;
            }
        }
    }
    battle.faints_to_come = 0;
    battle.gas_faints = 0;
    queued
}

/// onStart of a mon at 0 HP that faintMessages hasn't marked `fainted` yet
/// (sim/battle.ts faintMessages): Pressure's line, Frisk, even Intimidate's drops.
#[cold]
#[inline(never)]
fn start_at_zero_hp(battle: &mut Battle, side: SideRef, slot: u8) {
    let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) else { return };
    // boost() and setAbility() need HP (sim/battle.ts boost, sim/pokemon.ts setAbility). Trace has sampled by then.
    use data::ability_id as A;
    match current_ability(m) {
        A::TRACE => {
            #[cfg(feature = "ps-rng")]
            if !m.trace_stopped && !has_ability_shield(m) {
                let foes = battle.side(side.opposing());
                let n = (0..battle.format().active_count())
                    .filter(|&s| foes.active_mon(s).is_some_and(|f| f.is_alive() && traceable(current_ability(f))))
                    .count() as u32;
                if n > 0 && battle.rng_mut().is_ps() {
                    let _ = battle.rng_mut().ps_random_range("sample", 0, n);
                }
            }
            return;
        }
        A::INTREPIDSWORD => return m.once_boosts |= 1,
        A::DAUNTLESSSHIELD => return m.once_boosts |= 2,
        // unnerve onStart returns once it has announced (abilityState.unnerved).
        id if unnerves(id) && m.unnerved => return,
        A::EMBODYASPECTTEAL | A::EMBODYASPECTWELLSPRING | A::EMBODYASPECTHEARTHFLAME | A::EMBODYASPECTCORNERSTONE
        // addVolatile and removeVolatile need HP too.
        | A::DOWNLOAD | A::SPECIALORDER | A::WINDRIDER | A::PROTOSYNTHESIS | A::QUARKDRIVE => return,
        _ => {}
    }
    let was = (m.current_hp, m.fainted, m.ability_suppressed);
    (m.current_hp, m.fainted, m.ability_suppressed) = (1, false, false);
    m.sync_ability();
    if let Some(l) = battle.protocol.log_mut() {
        l.start_at_zero = Some((side as u8, slot));
    }
    on_start(battle, side, slot);
    if let Some(l) = battle.protocol.log_mut() {
        l.start_at_zero = None;
    }
    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        (m.current_hp, m.fainted, m.ability_suppressed) = was;
        m.sync_ability();
    }
}

/// A Micle Berry, status Orb or Sticky Barb gained in the residual does nothing in it:
/// fieldEvent collected the handlers before (sim/battle.ts fieldEvent, data/items.ts
/// micleberry, toxicorb onResidual).
fn note_fresh_item(battle: &mut Battle, side: SideRef, slot: u8, item: u16) {
    use data::item_id as X;
    if matches!(item, X::MICLEBERRY | X::TOXICORB | X::FLAMEORB | X::STICKYBARB) {
        battle.item_fresh |= 1 << (side as u8 * 2 + slot.min(1));
    }
}

/// checkMoveMakesContact with `announcePads`: Rough Skin, Iron Barbs, Gooey,
/// Tangling Hair and Aftermath name themselves and the Protective Pads that
/// stopped them (sim/battle.ts checkMoveMakesContact; data/abilities.ts gooey).
/// <https://bulbapedia.bulbagarden.net/wiki/Protective_Pads>.
#[cold]
#[inline(never)]
pub(crate) fn announce_pads(battle: &mut Battle, move_id: u16, user: (SideRef, u8), holder: (SideRef, u8)) {
    let pads = battle.side(user.0).active_mon(user.1 as usize).is_some_and(|a| {
        a.effective_item_id() == data::item_id::PROTECTIVEPADS && a.effective_ability_id() != data::ability_id::LONGREACH
    });
    if !pads || !data::MOVES[move_id as usize].makes_contact {
        return;
    }
    let Some(ab) = battle.side(holder.0).active_mon(holder.1 as usize).map(|m| m.effective_ability_id()) else { return };
    pmon!(battle, "-activate", holder.0, holder.1, "|ability: {}", crate::battle_protocol::ability_name(ab));
    pmon!(battle, "-activate", user.0, user.1, "|item: Protective Pads");
}

/// Run all on-switch-in ability hooks for a single newly-active Pokémon.
///
/// Called from Battle::new (for initial sendouts) and from
/// apply_switches (for mid-battle switches).
/// Fire Intimidate's `onStart` from `(side, slot)`: lower every alive adjacent
/// opposing active's Atk by 1, running the full reaction chain (Adrenaline Orb,
/// Guard Dog, Clear Amulet, White Herb, Eject Pack, Defiant / Competitive,
/// Rattled). Shared by the switch-in dispatch below AND by a mid-battle ability
/// gain — PS `setAbility` (Skill Swap / Role Play) runs the gained ability's
/// onStart, so a freshly-acquired Intimidate triggers immediately.
pub(crate) fn fire_intimidate(battle: &mut Battle, side: SideRef, slot: u8) {
    // Lower atk of every alive adjacent opposing active by 1 stage, unless
    // their ability blocks the drop. After each successful drop, run the
    // target's `onAfterEachBoost` — Defiant (+2 Atk) / Competitive (+2 SpA)
    // react to any stat drop caused by an opposing source. PS gates on
    // `!target.isAlly(source) && any(boost[i] < 0)`; Intimidate's user is
    // `side` and its target is on `opp`, so the cross-side check is automatic.
    let opp = side.opposing();
    let n = battle.format().active_count() as u8;
    let mut announced = false;
    let herbs_wait = std::mem::replace(&mut battle.herbs_wait, true);
    for s in 0..n {
        let target_ability = match battle.side(opp).active_mon(s as usize) {
            Some(m) if m.is_alive() => battle.unbroken_ability(opp, s),
            _ => continue,
        };
        // `-ability|Intimidate|boost` once, before the first adjacent foe
        // (data/abilities.ts:2195-2203).
        if !std::mem::replace(&mut announced, true) {
            pmon!(battle, "-ability", side, slot, "|Intimidate|boost");
        }
        // A target behind a Substitute is immune (PS data/abilities.ts:2201
        // `if (target.volatiles['substitute']) this.add('-immune', target)`):
        // `boost` is never called, so no Atk drop and no onTryBoost /
        // onAfterBoost reaction (Guard Dog, Adrenaline Orb, Rattled).
        if battle.side(opp).active_mon(s as usize).is_some_and(|m| m.substitute_hp() > 0) {
            pmon!(battle, "-immune", opp, s);
            continue;
        }
        // Adrenaline Orb — PS `data/items.ts:adrenalineorb` fires on
        // `onAfterBoost` for Intimidate even if the Atk drop was blocked
        // (Hyper Cutter / Clear Body / Clear Amulet ...). +1 Spe, consumed.
        // Gated on the holder being alive and Spe < +6.
        let adrenaline = battle.side(opp).active_mon(s as usize)
            .map(|m| m.is_alive()
                // A suppressed item (Klutz, Magic Room, Embargo) runs no handler.
                && m.effective_item_id() == data::item_id::ADRENALINEORB
                && m.boosts[4] < 6)
            .unwrap_or(false);
        // A drop no ability or item deleted, on an Attack it can't move (-6, +6 with
        // Contrary), leaves `boost.atk` at 0: the orb stays (data/items.ts adrenalineorb).
        let floored = battle.side(opp).active_mon(s as usize).is_some_and(|m| {
            m.boosts[0] == if target_ability == data::ability_id::CONTRARY { 6 } else { -6 }
        });
        // Adrenaline Orb's onAfterBoost runs after the drop (or its
        // veto) and the AfterEachBoost reactions (sim/battle.ts:2076-2083);
        // its Spe boost touches nothing the drop reads.
        let adrenaline_orb = |battle: &mut Battle| {
            if adrenaline && battle.side(opp).active_mon(s as usize).is_some_and(|m| m.boosts[4] < 6) {
                if let Some(t) = battle.side_mut(opp).active_mon_mut(s as usize) {
                    t.consume_item();
                }
                pmon!(battle, "-enditem", opp, s, "|Adrenaline Orb");
                battle.p_boost_fx(crate::protocol::BoostFx::Item(data::item_id::ADRENALINEORB));
                battle.apply_boosts(opp, s, &[(4, 1)], opp, s);
                // useItem's AfterUseItem: Unburden, Symbiosis (sim/pokemon.ts).
                on_item_consumed(battle, opp, s);
            }
        };
        // Clear Amulet (held item) also vetoes Intimidate's atk drop
        // (PS `data/items.ts:clearamulet` onTryBoost, priority 1: only Guard Dog's 2 comes first).
        let amulet = battle.side(opp).active_mon(s as usize)
            .map(|m| m.effective_item_id() == data::item_id::CLEARAMULET)
            .unwrap_or(false);
        if amulet && !floored && !matches!(target_ability, data::ability_id::CONTRARY | data::ability_id::GUARDDOG) {
            if battle.plog() {
                let of = battle.p_ident(opp, s);
                pmon!(battle, "-fail", opp, s, "|unboost|[from] item: Clear Amulet|[of] {of}");
            }
            adrenaline_orb(battle);
            continue;
        }
        // An ally's Flower Veil and the target's own ability both answer TryBoost, the
        // faster holder first; Guard Dog has a priority (sim/battle.ts runEvent).
        if blocks_intimidate(target_ability) && !floored && target_ability != data::ability_id::GUARDDOG && n > 1 {
            let h = s ^ 1;
            let grass = battle.side(opp).active_mon(s as usize).is_some_and(|m| {
                let (t, k) = m.effective_types();
                t[..k as usize].contains(&4) || m.added_type == 4
            });
            let veil = battle.side(opp).active_mon(h as usize).is_some_and(|m| m.is_alive() && m.effective_ability_id() == data::ability_id::FLOWERVEIL) && !battle.suppressed(opp, h);
            let (veil_spe, own_spe) = (battle.handler_speed(opp, h), battle.handler_speed(opp, s));
            let first = veil_spe > own_spe;
            #[cfg(feature = "ps-rng")]
            let first = first || (veil && veil_spe == own_spe && battle.rng_mut().is_ps() && battle.rng_mut().ps_random_range("shuffle", 0, 2) == 1);
            if grass && veil && first {
                if battle.plog() {
                    let of = battle.p_ident(opp, h);
                    pmon!(battle, "-block", opp, s, "|ability: Flower Veil|[of] {of}");
                }
                adrenaline_orb(battle);
                continue;
            }
        }
        // Every veto tests the capped `boost.atk`: 0 at the floor (sim/battle.ts boost).
        if blocks_intimidate(target_ability) && !floored {
            // Guard Dog (PS `data/abilities.ts:guarddog` onTryBoost) vetoes the
            // Atk drop AND grants the holder +1 Atk.
            if target_ability == data::ability_id::GUARDDOG {
                battle.p_boost_fx(crate::protocol::BoostFx::AbilitySelf(data::ability_id::GUARDDOG));
                battle.apply_boosts(opp, s, &[(0, 1)], opp, s);
            } else if battle.plog() {
                battle.p_unboost_fail(opp, s, target_ability, 0);
            }
            adrenaline_orb(battle);
            continue;
        }
        // Intimidate's Atk drop — source is the Intimidate user.
        let before = battle.side(opp).active_mon(s as usize).map_or([0; 7], |t| t.boosts);
        battle.p_boost_fx(crate::protocol::BoostFx::AbilitySecondary(data::ability_id::INTIMIDATE));
        battle.apply_boosts(opp, s, &[(0, -1)], side, slot);
        // A Mist or an ally's Flower Veil deletes `boost.atk`.
        let dropped = battle.side(opp).active_mon(s as usize).is_some_and(|t| t.boosts[0] != before[0]);
        // Defiant / Competitive, Eject Pack; White Herb waits for the
        // Update after the whole ability (data/items.ts whiteherb onUpdate).
        battle.after_drop_no_herb(opp, s, before, true);
        // Rattled — PS `data/abilities.ts:rattled` onAfterBoost grants +1 Spe
        // on an Intimidate target (stacks with the drop).
        // Both answer AfterBoost, the ability ahead of the item (sim/battle.ts resolvePriority).
        if target_ability == data::ability_id::RATTLED && dropped {
            battle.p_boost_fx(crate::protocol::BoostFx::Ability(data::ability_id::RATTLED));
            battle.apply_boosts(opp, s, &[(4, 1)], opp, s);
        }
        if !floored {
            adrenaline_orb(battle);
        }
    }
    battle.herbs_wait = herbs_wait;
    white_herbs_after_ability(battle, opp);
    white_herbs_after_ability(battle, side);
}

/// White Herb's onAnySwitchIn for the foes of the ability that just lowered them,
/// fastest first (data/items.ts whiteherb; sim/battle.ts fieldEvent's sort).
fn white_herbs_after_ability(battle: &mut Battle, side: SideRef) {
    let holds = |b: &Battle, s: u8| b.side(side).active_mon(s as usize).is_some_and(|m| m.item_id == data::item_id::WHITEHERB);
    let n = battle.format().active_count() as u8;
    let second_first = n > 1 && holds(battle, 0) && holds(battle, 1) && battle.handler_speed(side, 1) > battle.handler_speed(side, 0);
    for i in 0..n {
        let s = if second_first { 1 - i } else { i };
        if holds(battle, s) {
            crate::item::try_consume_white_herb(battle, side, s);
        }
    }
}

/// Unnerve, and As One's Unnerve half (data/abilities.ts asoneglastrier,
/// asonespectrier `onFoeTryEatItem`).
#[inline]
pub(crate) fn unnerves(ability_id: u16) -> bool {
    matches!(
        ability_id,
        data::ability_id::UNNERVE | data::ability_id::ASONEGLASTRIER | data::ability_id::ASONESPECTRIER
    )
}

/// An ability's `onSwitchInPriority` (data/abilities.ts; the same in the
/// Champions mod): the SwitchIn handler order before Speed. 0 for the rest.
pub fn switch_in_priority(ability_id: u16) -> i8 {
    use data::ability_id as a;
    match ability_id {
        a::NEUTRALIZINGGAS | a::TERASHIFT => 2,
        a::ASONEGLASTRIER | a::ASONESPECTRIER | a::KLUTZ | a::UNNERVE => 1,
        a::MIMICRY | a::SCHOOLING | a::SHIELDSDOWN => -1,
        a::COSTAR | a::FLOWERGIFT | a::FORECAST | a::HOSPITALITY | a::ICEFACE | a::PROTOSYNTHESIS | a::QUARKDRIVE => -2,
        _ => 0,
    }
}

pub fn on_switch_in(battle: &mut Battle, side: SideRef, slot: u8) {
    #[cfg(feature = "ps-rng")]
    battle.ps_tera_shift_speed(side, slot);
    // Unnerve (onSwitchInPriority 1) runs ahead of the hazards (priority 0):
    // sim/battle.ts fieldEvent's sort, data/abilities.ts unnerve.
    recompute_neutralizing_gas(battle);
    // Neutralizing Gas (onSwitchInPriority 2) comes ahead of both.
    let gas = battle.side(side).active_mon(slot as usize)
        .is_some_and(|m| m.is_alive() && m.effective_ability_id() == data::ability_id::NEUTRALIZINGGAS);
    if gas {
        neutralizing_gas_start(battle, side, slot);
    }
    battle.p_pre_announce_once(side, slot);
    // The mon's runSwitch: its held hazard lines come first.
    if let Some(l) = battle.protocol.log_mut() {
        l.release_held(Some((side as u8, slot)));
    }
    battle.run_pending_hazards(side, slot);
    // Neutralizing Gas: re-evaluate field-wide ability suppression BEFORE
    // dispatching this mon's switch-in ability. If an NG holder is already
    // out, the incoming mon is now suppressed and its on-switch-in effect
    // (Intimidate, weather, terrain, …) must not fire; if THIS mon is the
    // NG holder, every other active mon becomes suppressed going forward.
    // Reading `effective_ability_id()` below makes the dispatch honor the
    // flag for free.
    recompute_neutralizing_gas(battle);
    // A mon its entry hazards knocked out runs no SwitchIn handlers of its
    // own (fieldEvent skips a holder at 0 HP, sim/battle.ts fieldEvent;
    // runSwitch, sim/battle-actions.ts:175-192).
    if battle.side(side).active_mon(slot as usize).is_some_and(|m| m.current_hp == 0) {
        return;
    }
    // A lead's Tera Shift (a switch's ran before its hazards, in do_switch).
    battle.tera_shift(side, slot);
    // Air Balloon's onStart sits at priority 0, ahead of the -1 and -2 abilities.
    let late = battle.side(side).active_mon(slot as usize).is_some_and(|m| switch_in_priority(m.effective_ability_id()) < 0);
    if late {
        battle.p_air_balloon_late(side, slot);
    }
    // cloudnine / airlock print in onSwitchIn, then call onStart: a Trace, Skill
    // Swap or Role Play acquisition runs onStart alone (data/abilities.ts).
    if battle.plog() {
        let ab = battle.side(side).active_mon(slot as usize).map_or(u16::MAX, |m| m.effective_ability_id());
        if matches!(ab, data::ability_id::CLOUDNINE | data::ability_id::AIRLOCK) {
            pmon!(battle, "-ability", side, slot, "|{}", crate::battle_protocol::ability_name(ab));
        }
    }
    // The terrain seeds and Room Service (onSwitchInPriority -1) run ahead
    // of a -2 ability's onStart: Hospitality, Protosynthesis, Quark Drive
    // (sim/battle.ts fieldEvent's sort; data/items.ts electricseed, roomservice).
    if battle.side(side).active_mon(slot as usize).is_some_and(|m| switch_in_priority(m.effective_ability_id()) < -1) {
        crate::item::try_consume_terrain_seed(battle, side, slot);
        crate::item::try_consume_room_service(battle, side, slot);
    }
    let outer = std::mem::replace(&mut battle.in_switch_in_start, true);
    run_start(battle, side, slot);
    battle.in_switch_in_start = outer;
    // zerotohero: onSwitchIn arms its onStart's message for a Hero
    // (data/abilities.ts zerotohero).
    if battle.plog() && battle.side(side).active_mon(slot as usize).is_some_and(|m| {
        m.effective_ability_id() == data::ability_id::ZEROTOHERO && m.species_id == data::species_id::PALAFINHERO
    }) {
        let bit = 1u16 << (side as u16 * 8 + battle.side(side).active[slot as usize] as u16);
        if battle.protocol.log_mut().is_some_and(|l| l.hero_shown & bit == 0 && { l.hero_shown |= bit; true }) {
            pmon!(battle, "-activate", side, slot, "|ability: Zero to Hero");
        }
    }
    if !late {
        // A batch defers a positive-priority holder's balloon (batch_balloons_before).
        battle.p_air_balloon_late(side, slot);
    }
}

/// neutralizinggas onSwitchIn (data/abilities.ts): announced ahead of the holder's own
/// hazards. Each active's Ability Shield blocks it, an Illusion ends, and so do the strong
/// weathers' abilities (the weather clears unless another unsuppressed holder keeps it).
/// <https://bulbapedia.bulbagarden.net/wiki/Neutralizing_Gas_(Ability)>
#[cold]
#[inline(never)]
fn neutralizing_gas_start(battle: &mut Battle, side: SideRef, slot: u8) {
    battle.p_ability_announce(side, slot, data::ability_id::NEUTRALIZINGGAS);
    let n = battle.format().active_count() as u8;
    for s in [SideRef::P1, SideRef::P2] {
        for sl in 0..n {
            let Some(m) = battle.side(s).active_mon(sl as usize).filter(|m| m.is_alive()) else { continue };
            if has_ability_shield(m) {
                pmon!(battle, "-block", s, sl, "|item: Ability Shield");
                continue;
            }
            if m.commanding {
                continue;
            }
            battle.p_illusion_break(s, sl);
            battle.primal_weather_end(s, sl);
        }
    }
}

/// The ability's `onStart`, which PS also runs when a move hands a mon a
/// new ability (`Pokemon.setAbility`, sim/pokemon.ts:1943). Unlike a switch-in's, the active move never
/// suppresses it, not even one that a switch-in's own start sets off (sim/battle.ts singleEvent).
pub(crate) fn on_start(battle: &mut Battle, side: SideRef, slot: u8) {
    let outer = std::mem::take(&mut battle.in_switch_in_start);
    run_start(battle, side, slot);
    battle.in_switch_in_start = outer;
}

fn run_start(battle: &mut Battle, side: SideRef, slot: u8) {
    let ability_id = match battle.side(side).active_mon(slot as usize) {
        Some(m) => m.effective_ability_id(),
        None => return,
    };
    // Announce-only onStart handlers (data/abilities.ts: Mold Breaker,
    // Pressure, Unnerve, the Ruin quartet, auras, ...).
    if unnerves(ability_id) {
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.unnerved = true;
        }
    }
    if ability_id != data::ability_id::NEUTRALIZINGGAS {
        battle.p_ability_announce(side, slot, ability_id);
    }
    // Supreme Overlord onStart (data/abilities.ts:4731-4737) latches the
    // fallen count; the base-power boost reads it, not the live count.
    if ability_id == data::ability_id::SUPREMEOVERLORD {
        // side.totalFainted counts a faint at faintMessages: a holder that this
        // hit knocked out (Wandering Spirit) is not one of its own fallen yet.
        let pending_self = battle.side(side).active_mon(slot as usize).is_some_and(|m| m.fainted) as u8;
        // A partner still in the faint queue isn't in totalFainted yet (sim/battle.ts faintMessages).
        let partner = battle.faints_to_come >> (side as u8 * 2 + (slot.min(1) ^ 1)) & 1;
        let fallen = battle.side(side).total_fainted().saturating_sub(pending_self + partner).min(5);
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.supreme_overlord_fallen = fallen;
        }
        if fallen > 0 {
            pmon!(battle, "-activate", side, slot, "|ability: Supreme Overlord");
            pmon!(battle, "-start", side, slot, "|fallen{fallen}|[silent]");
        }
    }
    #[cfg(feature = "ps-rng")]
    battle.ps_weather_suppressor_ties(ability_id);
    // cloudnine onStart's eachEvent('WeatherChange') reaches Forecast (data/abilities.ts).
    if matches!(ability_id, data::ability_id::CLOUDNINE | data::ability_id::AIRLOCK) {
        battle.sync_weather_terrain_cache();
        battle.refresh_forecast_formes();
    }
    // mimicry onStart is its onTerrainChange: with no terrain, a holder that got it by
    // Skill Swap returns to its species' types (data/abilities.ts mimicry).
    if ability_id == data::ability_id::MIMICRY {
        battle.apply_mimicry(side, slot);
    }
    // Forecast — a Castform switching into existing weather adopts the
    // matching forme immediately (PS data/abilities.ts:forecast onStart /
    // onUpdate). Cheap no-op for every non-Forecast active.
    if ability_id == data::ability_id::FORECAST {
        battle.refresh_forecast_formes();
    }
    // flowergift onStart runs its onWeatherChange (data/abilities.ts).
    if ability_id == data::ability_id::FLOWERGIFT {
        if !battle.start_suppressed(side, slot) {
            battle.refresh_flower_gift(side, slot);
        }
    }
    // iceface onStart: snow already up (data/abilities.ts iceface; breakable).
    if ability_id == data::ability_id::ICEFACE {
        if !battle.start_suppressed(side, slot) {
            battle.refresh_ice_face(side, slot);
        }
    }
    // Shields Down onStart (data/abilities.ts:4240-4252). Its
    // `onSwitchInPriority: -1` puts it after every priority-0 ability in a
    // batched SwitchIn, which runs it after the batch instead.
    if ability_id == data::ability_id::SHIELDSDOWN && !battle.in_switch_in_batch() {
        battle.shields_down_update(side, slot);
    }
    // Weather-setting abilities. Gen 9: 5-turn duration; weather rocks
    // (Damp/Heat/Smooth/Icy Rock) extend to 8 when the setter holds the
    // matching rock.
    let new_weather = match ability_id {
        data::ability_id::DRIZZLE => Some(crate::weather::Weather::Rain),
        data::ability_id::DROUGHT | data::ability_id::ORICHALCUMPULSE => Some(crate::weather::Weather::Sun),
        data::ability_id::SANDSTREAM => Some(crate::weather::Weather::Sand),
        data::ability_id::SNOWWARNING => Some(crate::weather::Weather::Snow),
        _ => None,
    };
    // Desolate Land / Primordial Sea / Delta Stream onStart.
    if matches!(ability_id, data::ability_id::DESOLATELAND | data::ability_id::PRIMORDIALSEA | data::ability_id::DELTASTREAM) {
        battle.primal_weather_start(side, slot, ability_id);
    }
    // A strong weather's onAnySetWeather veto (sim/field.ts setWeather:
    // `-ability|<holder>|<ability>|[from] <weather>|[fail]`).
    let new_weather = match (new_weather, battle.primal_blocks_weather()) {
        (Some(_), Some(id)) => {
            pmon!(battle, "-ability", side, slot, "|{}|[from] {id}|[fail]", crate::battle_protocol::ability_name(ability_id));
            None
        }
        (w, _) => w,
    };
    if let Some(w) = new_weather {
        // orichalcumpulse onStart with the sun already up (data/abilities.ts).
        if ability_id == data::ability_id::ORICHALCUMPULSE && battle.weather == w && battle.effective_weather() == w {
            pmon!(battle, "-activate", side, slot, "|ability: Orichalcum Pulse");
        }
        // Replace the current weather.
        if battle.weather != w {
            battle.weather = w;
            // The weather's onFieldStart (data/conditions.ts:498-503 et al.).
            if battle.plog() {
                let of = battle.p_ident(side, slot);
                let name = crate::battle_protocol::ability_name(ability_id);
                battle.p_push(format!("|-weather|{}|[from] ability: {name}|[of] {of}", crate::battle_protocol::weather_id(w)));
            }
            // PR-LC1: weather field changed — refresh cache.
            battle.sync_weather_terrain_cache();
            // Weather rocks — PS `data/items.ts:{damp,heat,smooth,icy}rock`
            // `onModifyDuration(duration, source, effect)` returns 8 when
            // `effect.id` matches `raindance`/`sunnyday`/`sandstorm`/`snowscape`.
            // Same shape for ability-set weather (PS routes both move and
            // ability through `field.setWeather`).
            // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Damp_Rock>
            //             etc.
            let item_id = battle
                .side(side)
                .active_mon(slot as usize)
                .map(|m| m.effective_item_id())
                .unwrap_or(u16::MAX);
            let extended = matches!(
                (w, item_id),
                (crate::weather::Weather::Rain, data::item_id::DAMPROCK)
                | (crate::weather::Weather::Sun, data::item_id::HEATROCK)
                | (crate::weather::Weather::Sand, data::item_id::SMOOTHROCK)
                | (crate::weather::Weather::Snow, data::item_id::ICYROCK)
            );
            battle.weather_turns = if extended { 8 } else { 5 };
            // Receiver's, taken during the residual: the countdown starts next turn.
            battle.weather_set_in_residual = battle.in_residual;
            // A weather-setting ability (Drought / Drizzle / Sand Stream /
            // Snow Warning) flips Forecast Castforms on either side.
            battle.refresh_forecast_formes();
            // setWeather has run WeatherChange (Protosynthesis) by now (data/abilities.ts
            // orichalcumpulse onStart).
            if ability_id == data::ability_id::ORICHALCUMPULSE && battle.plog() {
                pmon!(battle, "-activate", side, slot, "|Orichalcum Pulse|[source]");
            }
        }
    }

    // Terrain-setting abilities (gen 7+). Same 5-turn default duration;
    // Terrain Extender holds → 8 deferred.
    // Terrain-setting abilities. PS data/abilities.ts entries:
    //   electricsurge: Electric Terrain (gen 7+, 5-turn default)
    //   hadronengine:  Electric Terrain (Iron Crown / Iron Boulder)
    //   psychicsurge:  Psychic Terrain (Indeedee, Tatsugiri)
    //   grassysurge:   Grassy Terrain (Rillaboom)
    //   mistysurge:    Misty Terrain (Tapu Fini)
    // All share the standard onStart `this.field.setTerrain(...)` shape;
    // duration follows the held-item extender via on_switch_in_item.
    let new_terrain = match ability_id {
        data::ability_id::ELECTRICSURGE | data::ability_id::HADRONENGINE => Some(crate::terrain::Terrain::Electric),
        data::ability_id::PSYCHICSURGE => Some(crate::terrain::Terrain::Psychic),
        data::ability_id::GRASSYSURGE => Some(crate::terrain::Terrain::Grassy),
        data::ability_id::MISTYSURGE => Some(crate::terrain::Terrain::Misty),
        _ => None,
    };
    if let Some(t) = new_terrain {
        if battle.terrain == t && ability_id == data::ability_id::HADRONENGINE {
            pmon!(battle, "-activate", side, slot, "|ability: Hadron Engine");
        }
        if battle.terrain != t {
            battle.terrain = t;
            // The terrain's onFieldStart (data/moves.ts electricterrain et al.).
            if battle.plog() {
                let of = battle.p_ident(side, slot);
                let name = crate::battle_protocol::ability_name(ability_id);
                battle.p_push(format!("|-fieldstart|{}|[from] ability: {name}|[of] {of}", crate::battle_protocol::terrain_name(t)));
            }
            // PR-LC1: terrain field changed — refresh cache.
            battle.sync_weather_terrain_cache();
            // Terrain Extender — PS `data/items.ts:terrainextender`
            //   onModifyDuration(duration, source, effect) {
            //     if (effect && [...terrains].includes(effect.id)) return 8;
            //   }
            // Reads the SETTER's held item (not the field-owner's), through
            // hasItem: Klutz and Magic Room ignore it.
            let item_id = battle
                .side(side)
                .active_mon(slot as usize)
                .map(|m| m.effective_item_id())
                .unwrap_or(u16::MAX);
            battle.terrain_turns = if item_id == data::item_id::TERRAINEXTENDER { 8 } else { 5 };
            battle.terrain_set_in_residual = battle.in_residual;
            // PS `onTerrainChange` dispatch for terrain seeds — fires on
            // BOTH actives (any side) when the field's terrain changes.
            let (order, k) = battle.actives_by_speed();
            for &(s, slot_idx) in &order[..k] {
                crate::item::try_consume_terrain_seed(battle, s, slot_idx);
            }
        }
    }

    // Hospitality (Sinistcha signature): on switch-in, heal each
    // adjacent ally for 1/4 of THEIR max HP. PS handler:
    // `onStart { for (const ally of pokemon.adjacentAllies())
    //   this.heal(ally.baseMaxhp / 4, ally, pokemon); }`
    // In singles there are no adjacent allies → no-op. In doubles the
    // only adjacent ally is the partner slot. Capped at the ally's max
    // HP (PS `heal()` clamps). No effect if the ally is fainted.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Hospitality_(Ability)>.
    // Curious Medicine — PS data/abilities.ts:772 onStart: every adjacent
    // ally's stat stages are cleared.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Curious_Medicine_(Ability)>.
    // Screen Cleaner — data/abilities.ts screencleaner onStart: both sides lose
    // Reflect, Light Screen and Aurora Veil, each screen in turn, own side first.
    if ability_id == data::ability_id::SCREENCLEANER {
        let conds = [battle.side(side).conditions, battle.side(side.opposing()).conditions];
        let sides = [side, side.opposing()];
        let mut activated = false;
        for screen in 0..3 {
            for (c, sd) in conds.iter().zip(sides) {
                let (on, label) = match screen {
                    0 => (c.reflect_turns > 0, "Reflect"),
                    1 => (c.light_screen_turns > 0, "move: Light Screen"),
                    _ => (c.aurora_veil_turns > 0, "move: Aurora Veil"),
                };
                if on {
                    if !activated {
                        activated = true;
                        pmon!(battle, "-activate", side, slot, "|ability: Screen Cleaner");
                    }
                    if battle.plog() {
                        let id = battle.p_side_ident(sd);
                        battle.p_push(format!("|-sideend|{id}|{label}"));
                    }
                }
            }
        }
        for sd in sides {
            let c = &mut battle.side_mut(sd).conditions;
            c.reflect_turns = 0;
            c.light_screen_turns = 0;
            c.aurora_veil_turns = 0;
        }
    }
    if ability_id == data::ability_id::CURIOUSMEDICINE && battle.format().active_count() > 1 {
        let mut cleared = false;
        if let Some(ally) = battle.side_mut(side).active_mon_mut((slot ^ 1) as usize) {
            if ally.is_alive() {
                ally.boosts = [0; 7];
                cleared = true;
            }
        }
        if cleared && battle.plog() {
            let of = battle.p_ident(side, slot);
            pmon!(battle, "-clearboost", side, slot ^ 1, "|[from] ability: Curious Medicine|[of] {of}");
        }
    }
    if ability_id == data::ability_id::HOSPITALITY && battle.format().active_count() > 1 {
        let partner_slot = if slot == 0 { 1 } else { 0 };
        let mut healed = false;
        if let Some(ally) = battle.side_mut(side).active_mon_mut(partner_slot as usize) {
            if ally.is_alive() && ally.current_hp < ally.stats.hp && !ally.is_heal_blocked() {
                let heal = (ally.stats.hp / 4).max(1);
                ally.current_hp = ally.current_hp.saturating_add(heal).min(ally.stats.hp);
                healed = true;
            }
        }
        if healed && battle.plog() {
            let of = battle.p_ident(side, slot);
            battle.p_heal(side, partner_slot, &format!("|[from] ability: Hospitality|[of] {of}"));
        }
    }

    // Costar (Flamigo signature): on switch-in, copy the ally's entire
    // stat-stage array onto the holder. PS `data/abilities.ts:688`:
    //   onStart(pokemon) {
    //     const ally = pokemon.allies()[0];
    //     if (!ally) return;
    //     for (i in ally.boosts) pokemon.boosts[i] = ally.boosts[i];
    //     // (+ copies dragoncheer/focusenergy/gmaxchistrike/laserfocus
    //     //  crit volatiles — deferred; the boost copy is the core effect)
    //   }
    // Absolute copy (not additive) of all seven stages [atk, def, spa,
    // spd, spe, acc, eva]. Doubles-only — singles has no ally. No-op if the
    // ally has fainted (PS `allies()` excludes fainted mons). The crit-
    // volatile copy (Focus Energy etc.) is deferred. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Costar_(Ability)>.
    if ability_id == data::ability_id::COSTAR && battle.format().active_count() > 1 {
        let partner_slot = if slot == 0 { 1 } else { 0 };
        use crate::pokemon::VolatileKind as V;
        let ally = battle
            .side(side)
            .active_mon(partner_slot as usize)
            .filter(|m| m.is_alive())
            .map(|m| (m.boosts, m.crit_stage_volatile, [V::DragonCheer, V::FocusEnergy, V::LaserFocus].map(|k| m.volatiles.get(k).copied())));
        if let Some((boosts, crit, crit_vols)) = ally {
            // costar onStart also swaps in the ally's crit volatiles (Dragon Cheer,
            // Focus Energy, Laser Focus), each `[silent]`, like Psych Up
            // (data/abilities.ts costar).
            let mut had_laser = false;
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                m.boosts = boosts;
                m.crit_stage_volatile = crit;
                had_laser = m.volatiles.has(V::LaserFocus);
                m.volatiles.remove(V::DragonCheer);
                m.volatiles.remove(V::FocusEnergy);
                m.volatiles.remove(V::LaserFocus);
                for v in crit_vols.into_iter().flatten() {
                    let _ = m.volatiles.add(v);
                }
            }
            if had_laser {
                pmon!(battle, "-end", side, slot, "|move: Laser Focus|[silent]");
            }
            for (v, name) in crit_vols.iter().zip(["Dragon Cheer", "Focus Energy", "Laser Focus"]) {
                if v.is_some() {
                    pmon!(battle, "-start", side, slot, "|move: {name}|[silent]");
                }
            }
            if battle.plog() {
                let ally = battle.p_ident(side, partner_slot);
                pmon!(battle, "-copyboost", side, slot, "|{ally}|[from] ability: Costar");
            }
        }
    }

    // Intrepid Sword / Dauntless Shield onStart (data/abilities.ts): +1 Attack
    // / Defense, once per battle (`pokemon.swordBoost` / `shieldBoost`).
    if matches!(ability_id, data::ability_id::INTREPIDSWORD | data::ability_id::DAUNTLESSSHIELD) {
        let bit = if ability_id == data::ability_id::INTREPIDSWORD { 1u8 } else { 2 };
        let fresh = battle.side_mut(side).active_mon_mut(slot as usize).is_some_and(|m| {
            let fresh = m.once_boosts & bit == 0;
            m.once_boosts |= bit;
            fresh
        });
        if fresh {
            let stat = if bit == 1 { 0u8 } else { 1 };
            battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
            battle.apply_boosts(side, slot, &[(stat, 1)], side, slot);
        }
    }

    // Special Order (Mega Tatsugiri) onStart: +1 Special Attack, every time
    // (Showdown a3f2e8ad3, data/abilities.ts specialorder).
    if ability_id == data::ability_id::SPECIALORDER {
        battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
        battle.apply_boosts(side, slot, &[(2, 1)], side, slot);
    }

    // Embody Aspect (Ogerpon Tera forms): on switch-in while
    // Terastallized, raise one stat by +1. PS handler in
    // `data/abilities.ts:embodyaspect{teal/wellspring/hearthflame/cornerstone}`:
    //   if (baseSpecies == 'Ogerpon-<Mask>-Tera' && pokemon.terastallized &&
    //       !effectState.embodied) { this.boost({ stat: 1 }); }
    // PS gates additionally on `effectState.embodied` to avoid stacking
    // across multiple `onStart` fires within a single battle; our
    // switch-in path only fires `on_switch_in` on real switches, and
    // the Tera-form species slugs (`ogerponXteratera`) only exist
    // post-Terastallize, so the gate is sufficient in practice.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Embody_Aspect_(Ability)>.
    let embody_stat = match ability_id {
        data::ability_id::EMBODYASPECTTEAL => Some((4u8, data::species_id::OGERPONTEALTERA)),
        data::ability_id::EMBODYASPECTWELLSPRING => Some((3, data::species_id::OGERPONWELLSPRINGTERA)),
        data::ability_id::EMBODYASPECTHEARTHFLAME => Some((0, data::species_id::OGERPONHEARTHFLAMETERA)),
        data::ability_id::EMBODYASPECTCORNERSTONE => Some((1, data::species_id::OGERPONCORNERSTONETERA)),
        _ => None,
    };
    if let Some((stat_idx, expected_id)) = embody_stat {
        let do_boost = battle.side(side).active_mon(slot as usize).is_some_and(|m| {
            m.is_alive() && m.terastallized && m.species_id == expected_id && !m.embodied
        });
        if do_boost {
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                m.embodied = true;
            }
            // Self-boost (+1). `.min(6)` historically; identical to the
            // clamp here since a freshly-switched-in stage is never < -7.
            battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
            battle.apply_boosts(side, slot, &[(stat_idx, 1)], side, slot);
        }
    }

    // Trace — PS `data/abilities.ts:trace`:
    //   onStart(pokemon) {
    //     // Pick a random *adjacent* foe whose ability is not in
    //     // the un-traceable list and copy it.
    //   }
    // PS samples uniformly from the valid adjacent foes (`onUpdate`:
    // `this.sample(possibleTargets)`); valid = alive with a non-empty,
    // traceable ability (`is_untraceable_ability`: PS `notrace`).
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Trace_(Ability)>.
    // Forewarn only announces a move, but its `this.sample(warnMoves)` draws
    // (data/abilities.ts forewarn onStart): the foes' moves with the highest
    // warning power (OHKO 150; Counter / Metal Burst / Mirror Coat 120; a
    // 1 or 0 BP damaging move 80; status 0), one draw even for a lone move.
    // forewarn onStart's `-activate` (data/abilities.ts:1504-1527). The
    // engine draws no sample for a tie, so it shows the first candidate.
    // Anticipation — PS data/abilities.ts:174-190 onStart: announced when a
    // foe has a damaging move the holder isn't immune to and is weak to,
    // or an OHKO move. No other effect.
    if ability_id == data::ability_id::ANTICIPATION && battle.plog() {
        let moves = battle.moves();
        let holder = battle.side(side).active_mon(slot as usize).cloned();
        let shudder = holder.is_some_and(|h| {
            (0..battle.format().active_count()).any(|s| {
                battle.side(side.opposing()).active_mon(s).filter(|m| m.is_alive()).is_some_and(|foe| {
                    // Its own moveSlots, not the move a called lock lent it.
                    foe.own_moves().iter().filter(|&&id| id != u16::MAX).any(|&mid| {
                        let mv = &moves[mid as usize];
                        let ohko = matches!(mid, data::move_id::FISSURE | data::move_id::HORNDRILL | data::move_id::GUILLOTINE | data::move_id::SHEERCOLD);
                        if ohko {
                            return true;
                        }
                        if mv.category == 2 {
                            return false;
                        }
                        // getImmunity && getEffectiveness > 0 on the holder's types
                        // (TYPE_CHART codes: 1 = 2x, 2 = 0.5x, 3 = 0x).
                        let (types, n) = h.effective_types();
                        let mut score = 0i32;
                        let mut immune = false;
                        for &t in &types[..n as usize] {
                            match data::TYPE_CHART[t as usize][mv.type_ as usize] {
                                1 => score += 1,
                                2 => score -= 1,
                                3 => immune = true,
                                _ => {}
                            }
                        }
                        !immune && score > 0
                    })
                })
            })
        });
        if shudder {
            pmon!(battle, "-ability", side, slot, "|Anticipation");
        }
    }
    if ability_id == data::ability_id::FOREWARN {
        let mut best = 1u16;
        // The tied warn moves (at most 8 foe moves), in PS's foe / slot order.
        let mut cands = [(0u16, 0u8); 8];
        let mut n = 0usize;
        for s in 0..battle.format().active_count() as u8 {
            let Some(foe) = battle.side(side.opposing()).active_mon(s as usize).filter(|m| m.is_alive()) else { continue };
            for &mid in foe.own_moves().iter().filter(|&&id| id != u16::MAX) {
                // The format's own table: Champions changes base powers (Slash is 80).
                let mv = &battle.moves()[mid as usize];
                let mut bp = mv.base_power;
                if matches!(mid, data::move_id::FISSURE | data::move_id::HORNDRILL | data::move_id::GUILLOTINE | data::move_id::SHEERCOLD) {
                    bp = 150;
                }
                if matches!(mid, data::move_id::COUNTER | data::move_id::METALBURST | data::move_id::MIRRORCOAT) {
                    bp = 120;
                }
                if bp == 1 || (bp == 0 && mv.category != 2) {
                    bp = 80;
                }
                if bp > best {
                    best = bp;
                    n = 0;
                }
                if bp == best && n < cands.len() {
                    cands[n] = (mid, s);
                    n += 1;
                }
            }
        }
        if n > 0 {
            // `this.sample(warnMoves)`: PS's PRNG picks among ties; without
            // it the first is shown.
            #[allow(unused_mut)]
            let mut idx = 0usize;
            #[cfg(feature = "ps-rng")]
            if battle.rng_mut().is_ps() {
                idx = battle.rng_mut().ps_random_range("sample", 0, n as u32) as usize;
            }
            let (mid, s) = cands[idx.min(n - 1)];
            if battle.plog() {
                let of = battle.p_ident(side.opposing(), s);
                pmon!(battle, "-activate", side, slot, "|ability: Forewarn|{}|[of] {of}", crate::battle_protocol::move_name(mid));
            }
        }
    }
    if ability_id == data::ability_id::TRACE {
        // Ability Shield on the Trace user blocks the change to its own
        // ability — PS `onSetAbility` (data/items.ts:2-17) returns null for
        // the holder, and setAbility runs SetAbility on the Trace user
        // (sim/pokemon.ts:1915-1931).
        let user_shielded = battle
            .side(side)
            .active_mon(slot as usize)
            .is_some_and(has_ability_shield);
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.trace_stopped = user_shielded;
        }
        if !user_shielded {
            trace_update(battle, side, slot);
        } else {
            // trace onStart (data/abilities.ts).
            pmon!(battle, "-block", side, slot, "|item: Ability Shield");
        }
    }

    // Imposter — PS `data/abilities.ts:imposter`:
    //   onSwitchIn(pokemon) {
    //     this.effectState.switchIn = true;
    //   }
    //   onStart(pokemon) {
    //     if (!this.effectState.switchIn) return;
    //     this.effectState.switchIn = false;
    //     const target = pokemon.side.foe.active[...index resolution...];
    //     if (!target || target.fainted || target.illusion ...) return;
    //     pokemon.transformInto(target, this.dex.abilities.get('imposter'));
    //   }
    // Ditto signature. Scope-limited per PR plan: we copy species + the
    // five non-HP stats + the ability slug. Moveset / PP / forme
    // bookkeeping / boosts / types are NOT cloned here — moves are still
    // the original Ditto's set, boosts stay at 0 (PS copies them but we
    // skip for now), and types are derived from the cloned species_id so
    // they update for free. HP and max HP are preserved per PS Transform.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Imposter_(Ability)>.
    // Imposter is an onSwitchIn handler; transformInto fails on a target
    // behind a Substitute or already Transformed, or for a Transformed user
    // (sim/pokemon.ts transformInto).
    if ability_id == data::ability_id::IMPOSTER && battle.in_switch_in_start {
        // Imposter transforms into the foe in the DIAGONAL mirror slot on
        // switch-in — PS data/abilities.ts:2111:
        //   const target = pokemon.side.foe.active[
        //     pokemon.side.foe.active.length - 1 - pokemon.position];
        // In singles (active.length 1) the mirror is the only foe; in
        // doubles, p2a (pos 0) targets p1b, p2b (pos 1) targets p1a. The
        // shared Transform primitive copies species + ability + the five
        // non-HP battle stats, preserving Ditto's HP.
        let opp = side.opposing();
        let n = battle.format().active_count() as u8;
        let opp_slot = n - 1 - slot;
        let blocked = battle.side(opp).active_mon(opp_slot as usize).is_some_and(|t| t.substitute_hp() > 0 || t.transform_base.is_some())
            || battle.side(side).active_mon(slot as usize).is_some_and(|u| u.transform_base.is_some());
        if !blocked {
            battle.transform_into(side, slot, opp, opp_slot, true);
        }
    }

    // Slow Start — PS `data/abilities.ts:4266` `onStart` adds the
    // `slowstart` volatile, lifetime 5 turns. We model the volatile
    // as a turn counter on the mon. While > 0, damage.rs halves Atk
    // and the Spe lookup (battle.rs order calc) halves Spe.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Slow_Start_(Ability)>.
    if ability_id == data::ability_id::SLOWSTART {
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.slow_start_active_turns = 5;
        }
        pmon!(battle, "-start", side, slot, "|ability: Slow Start");
    }

    // Truant — PS `data/abilities.ts:5138` `onStart` adds the truant
    // volatile with `effectState.loafing = false`. We initialise the
    // flag to false (uses move turn 1) and flip in the before-move
    // path. Reset on switch-out alongside the rest of per-mon state.
    // truant onStart (data/abilities.ts): a mon already out this turn that
    // has acted (moveThisTurnResult set; Mega Evolution counts) loafs next.
    if ability_id == data::ability_id::TRUANT {
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.truant_loafing = !m.switched_in_this_turn() && m.move_this_turn_result != crate::pokemon::MoveResult::None;
        }
    }

    // Pastel Veil — PS `data/abilities.ts:3144`:
    //   onStart(pokemon) { for (const ally of pokemon.alliesAndSelf())
    //     if (['psn','tox'].includes(ally.status)) ally.cureStatus(); }
    //   onUpdate(pokemon) { /* same, holder only */ }
    //   onAnySwitchIn() { /* re-runs onStart whenever any mon switches in */ }
    // Net effect on switch-in: the holder and every ally on its side have
    // any existing poison / bad-poison cured. The set-status immunity aura
    // (psn/tox can't be applied to the holder or its allies) lives in
    // `Battle::try_set_status`. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Pastel_Veil_(Ability)>.
    if ability_id == data::ability_id::PASTELVEIL && !battle.start_suppressed(side, slot) {
        for s in 0..battle.format().active_count() as u8 {
            if battle.side(side).active_mon(s as usize).is_some_and(|m| {
                m.is_alive() && matches!(m.status, crate::pokemon::Status::Poison | crate::pokemon::Status::Toxic)
            }) {
                pmon!(battle, "-activate", side, slot, "|ability: Pastel Veil");
                crate::item::cure_status_with_line(battle, side, s);
            }
        }
    }

    // Wind Rider — PS `data/abilities.ts:windrider` `onStart`:
    //   if (pokemon.side.sideConditions['tailwind']) this.boost({atk: 1}, ...)
    // On switch-in, if the holder's own side already has Tailwind up, it
    // gains +1 Atk. (The on-hit wind-move absorb and the
    // onAllySideConditionStart trigger when Tailwind is set live are
    // handled elsewhere; this covers the switch-into-active-Tailwind case.)
    // Brambleghast signature. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Wind_Rider_(Ability)>.
    if ability_id == data::ability_id::WINDRIDER
        && !battle.start_suppressed(side, slot)
        && battle.side(side).conditions.tailwind_turns > 0
    {
        battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
        battle.apply_boosts(side, slot, &[(0, 1)], side, slot);
    }

    // Download (data/abilities.ts download onStart): the foes' Def and SpD
    // with their stages but no other modifier (getStat(stat, false, true));
    // under Wonder Room each raw stat takes the other one's stage
    // (sim/pokemon.ts getStat). SpA +1 if Def is the weaker side, else Atk.
    if ability_id == data::ability_id::DOWNLOAD {
        let wr = battle.wonder_room_turns > 0;
        let (mut def, mut spd) = (0u32, 0u32);
        for s in 0..battle.format().active_count() {
            if let Some(f) = battle.side(side.opposing()).active_mon(s).filter(|f| f.is_alive()) {
                let (bd, bs) = if wr { (f.boosts[3], f.boosts[1]) } else { (f.boosts[1], f.boosts[3]) };
                def += crate::damage::apply_boost(f.stats.def as u32, bd);
                spd += crate::damage::apply_boost(f.stats.spd as u32, bs);
            }
        }
        let stat = if def != 0 && def >= spd { Some(2u8) } else if spd != 0 { Some(0u8) } else { None };
        if let Some(stat) = stat {
            battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
            battle.apply_boosts(side, slot, &[(stat, 1)], side, slot);
        }
    }

    // Supersweet Syrup (Dipplin / Hydrapple) — PS `data/abilities.ts:4704`
    // `onStart`:
    //   if (pokemon.syrupTriggered) return;
    //   pokemon.syrupTriggered = true;
    //   for (const target of pokemon.adjacentFoes()) {
    //     if (target.volatiles['substitute']) this.add('-immune', target);
    //     else this.boost({ evasion: -1 }, target, pokemon, null, true);
    //   }
    // The FIRST time the holder switches in (once per battle, latched on
    // the persistent `syrup_triggered` flag), every adjacent foe loses one
    // evasion stage (boost index 6). A foe hiding behind a Substitute is
    // immune. In singles `adjacentFoes()` is the single opposing active; in
    // doubles it is both. The latch is NOT cleared on switch-out, so
    // re-entering the holder does nothing. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Supersweet_Syrup_(Ability)>.
    if ability_id == data::ability_id::SUPERSWEETSYRUP {
        let already = battle
            .side(side)
            .active_mon(slot as usize)
            .is_some_and(|m| m.syrup_triggered);
        if !already {
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                m.syrup_triggered = true;
            }
            pmon!(battle, "-ability", side, slot, "|Supersweet Syrup");
            let opp = side.opposing();
            let n = battle.format().active_count() as u8;
            // White Herb's onAnySwitchIn waits for the whole ability (data/items.ts whiteherb).
            let deferred = std::mem::replace(&mut battle.defer_white_herb, true);
            for s in 0..n {
                let alive = battle.side(opp).active_mon(s as usize).is_some_and(|t| t.is_alive());
                let drop = battle.side(opp).active_mon(s as usize).is_some_and(|t| {
                    t.is_alive() && t.substitute_hp() == 0
                });
                if alive && !drop {
                    pmon!(battle, "-immune", opp, s);
                }
                // The veto prints its `-fail|unboost` in the target's turn of the loop
                // (data/abilities.ts clearbody onTryBoost: the effect is the ability,
                // not a move with secondaries).
                let vetoed = drop
                    && battle.stat_drop_blocked(opp, s, 6);
                if vetoed {
                    battle.p_drop_blocked(opp, s, &[6]);
                } else if drop {
                    battle.p_boost_fx(crate::protocol::BoostFx::AbilitySecondary(ability_id));
                    // A plain `this.boost` from an opposing source: Clear
                    // Body / White Smoke / Full Metal Body / Clear Amulet veto
                    // it (onTryBoost), and a drop that lands runs Defiant /
                    // Competitive, Eject Pack and White Herb.
                    battle.apply_foe_stat_drop(opp, s, &[6], -1, side, slot);
                }
            }
            battle.defer_white_herb = deferred;
            white_herbs_after_ability(battle, opp);
        }
    }

    if ability_id == data::ability_id::INTIMIDATE {
        fire_intimidate(battle, side, slot);
    }
    // Future PRs add more arms: drizzle/drought/sandstream/snowwarning
    // (weather), electricsurge/grassysurge/etc. (terrain), trace,
    // intrepidsword, dauntlessshield, ...

    // Re-evaluate paradox boosters AFTER weather-setting abilities
    // resolve — Drought + Protosynthesis on the same switch-in must
    // activate, not miss the weather-change edge.
    refresh_paradox_booster(battle, side, slot);
    // Booster Energy fires AFTER the natural trigger check, mirroring PS's
    // `onSwitchInPriority: -2` ordering. If Sun/E-Terrain already activated
    // the volatile above, the item is preserved.
    try_activate_booster_energy(battle, side, slot);
    // Commander (Tatsugiri): re-evaluate the pairing on this side whenever
    // either half enters. PS routes this through `onAnySwitchIn` /`onStart`
    // → `onUpdate`; we check the whole side so the trigger is independent of
    // which slot just switched in (the `commanding` / `commanded` guards
    // make it idempotent).
    if !battle.defer_commander {
        battle.commander_update(side);
    }
}

/// Defender ability `onSwitchOut` — runs on the leaving mon BEFORE the
/// active slot is replaced. Regenerator heals 1/3 of max HP (PS:
/// `pokemon.heal(pokemon.baseMaxhp / 3)` in `data/abilities.ts`).
/// Fainted mons don't switch (PS gates earlier in the action queue),
/// so no liveness check needed beyond the standard active-slot
/// resolution. Bulbapedia:
/// <https://bulbapedia.bulbagarden.net/wiki/Regenerator_(Ability)>.
pub fn on_switch_out(battle: &mut Battle, side: SideRef, slot: u8) {
    let ability_id = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => m.effective_ability_id(),
        _ => return,
    };
    // The ability's End on switch-out (sim/battle-actions.ts:103).
    battle.p_ability_end_lines(side, slot, false);
    // Then its umbrella's End, which starts the Protosynthesis just ended over.
    if battle.side(side).active_mon(slot as usize).is_some_and(|m| m.item_id == data::item_id::UTILITYUMBRELLA) {
        if ability_id == data::ability_id::PROTOSYNTHESIS {
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                m.boosted_stat = 255;
                m.booster_locked = false;
            }
        }
        battle.umbrella_weather_change(side, slot);
    }
    if ability_id == data::ability_id::REGENERATOR {
        let mut healed = false;
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            let heal = (m.stats.hp / 3).max(1);
            healed = m.current_hp < m.stats.hp;
            m.current_hp = m.current_hp.saturating_add(heal).min(m.stats.hp);
        }
        // regenerator onSwitchOut: Champions logs a silent heal
        // (data/mods/champions/abilities.ts:63-69); gen 9's
        // `pokemon.heal` writes nothing (data/abilities.ts regenerator).
        if healed && battle.champions {
            battle.p_heal(side, slot, "|[from] ability: Regenerator|[silent]");
        }
    }
    // Natural Cure — PS `data/abilities.ts:naturalcure`:
    //   onCheckShow / onSwitchOut(pokemon) { pokemon.setStatus(''); }
    // Clears any persistent status on switch-out. Blissey / Stantler /
    // Celebi signature. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Natural_Cure_(Ability)>.
    if ability_id == data::ability_id::NATURALCURE {
        // onSwitchOut's line (data/mods/champions/abilities.ts naturalcure).
        if battle.plog() {
            let st = battle.side(side).active_mon(slot as usize).map_or(crate::pokemon::Status::None, |m| m.status);
            let told = battle.side(side).active_mon(slot as usize).is_some_and(|m| m.show_cure != 2);
            if st != crate::pokemon::Status::None && told {
                pmon!(battle, "-curestatus", side, slot, "|{}|[from] ability: Natural Cure|[silent]", crate::battle_protocol::status_id(st));
            }
        }
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            if m.status != crate::pokemon::Status::None {
                m.show_cure = if m.show_cure == 2 { 0 } else { 1 };
            }
            m.status = crate::pokemon::Status::None;
        }
        // PR-EOT3: status cleared on the leaving mon. The subsequent
        // `do_switch` slot swap will resync from the incoming mon, but
        // sync here too so the index is consistent at every step.
        battle.sync_status_dot_bit(side, slot);
    }
    // Zero to Hero — PS `data/abilities.ts:zerotohero` onSwitchOut:
    //   if (pokemon.baseSpecies.baseSpecies !== 'Palafin') return;
    //   if (pokemon.species.forme !== 'Hero')
    //     pokemon.formeChange('Palafin-Hero', this.effect, true);
    // Palafin (Zero) PERMANENTLY becomes Palafin-Hero the instant it
    // switches out — keeping the Hero forme (and its 70→160 Attack jump)
    // for the rest of the battle. The PS onSwitchIn handler only prints
    // an `-activate` message, so the entire mechanic lives here.
    // `recompute_stats=true` updates the five battle stats from the new
    // base stats. The on_switch_out alive-guard above means a FAINTED
    // Palafin never transforms, matching PS (faint ≠ switch out).
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Zero_to_Hero_(Ability)>.
    if ability_id == data::ability_id::ZEROTOHERO {
        let is_zero = battle
            .side(side)
            .active_mon(slot as usize)
            .is_some_and(|m| m.species_id == data::species_id::PALAFIN);
        if is_zero {
            battle.set_forme(side, slot, data::species_id::PALAFINHERO, true);
            // formeChange(..., isPermanent): `detailschange` (data/abilities.ts zerotohero).
            battle.p_permanent_forme(side, slot, data::species_id::PALAFINHERO);
            let bit = 1u16 << (side as u16 * 8 + battle.side(side).active[slot as usize] as u16);
            if let Some(l) = battle.protocol.log_mut() {
                l.hero_shown &= !bit;
            }
        }
    }
    // Stance Change reverts on switch-out — PS `formeChange` for Aegislash
    // is non-permanent, so `clearVolatile` on switch-out restores the base
    // Aegislash (Shield) forme. A mon that left in Blade forme is back to
    // Shield on the bench and when it returns. (Zero to Hero, just below,
    // is the opposite — that one is permanent.)
    if ability_id == data::ability_id::STANCECHANGE {
        let is_blade = battle
            .side(side)
            .active_mon(slot as usize)
            .is_some_and(|m| m.species_id == data::species_id::AEGISLASHBLADE);
        if is_blade {
            battle.set_forme(side, slot, data::species_id::AEGISLASH, true);
        }
    }
    // Slow Start + Truant per-mon counters reset on switch-out.
    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        m.slow_start_active_turns = 0;
        m.truant_loafing = false;
    }
}

/// Run end-of-turn ability residual hooks for one active slot.
///
/// PS `data/abilities.ts` `onResidual` (e.g. speedboost order 28). Called
/// from `Battle::resolve_end_of_turn` after item residuals, status DOT,
/// and weather damage — the relative order matches PS (item order ≈ 5,
/// status ≈ 9, speedboost = 28).
/// Status-curing ability residuals — PS onResidualOrder 5 (Healer
/// subOrder 3, Hydration / Shed Skin subOrder 4): after Grassy Terrain's
/// heal, before Leftovers and the status damage (brn / psn order 10).
pub fn on_residual_cures(battle: &mut Battle, side: SideRef, slot: u8, rng: &mut crate::rng::Rng) {
    let ability_id = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => m.effective_ability_id(),
        _ => return,
    };
    // Shed Skin — PS `data/abilities.ts:shedskin`:
    //   onResidualOrder: 5, onResidualSubOrder: 4,
    //   onResidual(pokemon) {
    //     if (pokemon.hp && pokemon.status && this.randomChance(33, 100))
    //       pokemon.cureStatus();
    //   }
    // 33% chance per turn to cure persistent status. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Shed_Skin_(Ability)>.
    if ability_id == data::ability_id::SHEDSKIN {
        let statused = battle
            .side(side)
            .active_mon(slot as usize)
            .map(|m| !matches!(m.status, crate::pokemon::Status::None))
            .unwrap_or(false);
        if statused {
            if proc_chance(battle, rng, (side, slot), ability_id, 33, 100) {
                if let Some(st) = battle.side(side).active_mon(slot as usize).map(|m| crate::battle_protocol::status_id(m.status)) {
                    pmon!(battle, "-activate", side, slot, "|ability: Shed Skin");
                    pmon!(battle, "-curestatus", side, slot, "|{st}|[msg]");
                    battle.nightmare_end_on_cure(side, slot);
                }
                if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                    m.status = crate::pokemon::Status::None;
                }
                // PR-EOT3: Shed Skin may have just cleared a DOT.
                battle.sync_status_dot_bit(side, slot);
            }
        }
    }

    // Hydration — PS `data/abilities.ts:hydration`:
    //   onResidualOrder: 5, onResidualSubOrder: 4,
    //   onResidual(pokemon) {
    //     if (pokemon.hp && pokemon.status &&
    //         ['raindance','primordialsea'].includes(this.field.effectiveWeather()))
    //       pokemon.cureStatus();
    //   }
    // Cures any persistent status at end-of-turn under Rain. Vaporeon /
    // Manaphy / Goodra signature. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Hydration_(Ability)>.
    if ability_id == data::ability_id::HYDRATION && matches!(battle.effective_weather_for(side, slot), crate::weather::Weather::Rain) {
        if let Some(st) = battle.side(side).active_mon(slot as usize).filter(|m| m.status != crate::pokemon::Status::None).map(|m| crate::battle_protocol::status_id(m.status)) {
            pmon!(battle, "-activate", side, slot, "|ability: Hydration");
            pmon!(battle, "-curestatus", side, slot, "|{st}|[msg]");
            battle.nightmare_end_on_cure(side, slot);
        }
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            if !matches!(m.status, crate::pokemon::Status::None) {
                m.status = crate::pokemon::Status::None;
            }
        }
        // PR-EOT3: Hydration may have cleared a DOT.
        battle.sync_status_dot_bit(side, slot);
    }

    // Healer — PS `data/abilities.ts:1772`:
    //   onResidualOrder: 5, onResidualSubOrder: 4,
    //   onResidual(pokemon) {
    //     if (pokemon.side.active.length === 1) return;
    //     for (const allyActive of pokemon.adjacentAllies()) {
    //       if (allyActive.status && this.randomChance(3, 10)) {
    //         allyActive.cureStatus();
    //       }
    //     }
    //   }
    // Doubles-only — 30% chance per turn to cure each adjacent ally's
    // major status. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Healer_(Ability)>.
    if ability_id == data::ability_id::HEALER && battle.format().active_count() > 1 {
        let n = battle.format().active_count() as u8;
        for s in 0..n {
            if s == slot { continue; }
            let ally_statused = battle.side(side).active_mon(s as usize)
                .map(|m| m.is_alive() && !matches!(m.status, crate::pokemon::Status::None))
                .unwrap_or(false);
            if !ally_statused { continue; }
            // Gen 9: 30% (PS data/abilities.ts healer `randomChance(3, 10)`);
            // Champions buffs it to 50% (data/mods/champions/abilities.ts
            // healer `randomChance(1, 2)`).
            let (num, den) = if battle.champions { (1, 2) } else { (3, 10) };
            if proc_chance(battle, rng, (side, slot), ability_id, num, den) {
                pmon!(battle, "-activate", side, slot, "|ability: Healer");
                if let Some(st) = battle.side(side).active_mon(s as usize).map(|m| crate::battle_protocol::status_id(m.status)) {
                    pmon!(battle, "-curestatus", side, s, "|{st}|[msg]");
                    battle.nightmare_end_on_cure(side, s);
                }
                if let Some(ally) = battle.side_mut(side).active_mon_mut(s as usize) {
                    ally.status = crate::pokemon::Status::None;
                }
                // PR-EOT3: Healer may have cleared a DOT on the ally slot.
                battle.sync_status_dot_bit(side, s);
            }
        }
    }

}

pub fn on_residual(battle: &mut Battle, side: SideRef, slot: u8, rng: &mut crate::rng::Rng) {
    // Dispatch on the EFFECTIVE ability so residual hooks (Speed Boost, Shed
    // Skin, Moody, Cud Chew, …) follow Skill Swap / Trace / Gastro Acid: a mon
    // that swapped Speed Boost away must not still gain +1 Spe at end of turn,
    // and a Gastro-Acid'd residual ability is suppressed. effective_ability_id()
    // returns the override (or u16::MAX when suppressed), else the base id.
    let (ability_id, switched_in_this_turn) = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => (m.effective_ability_id(), m.switched_in_this_turn()),
        // A holder whose Perish Song count just ran out is not `fainted` yet:
        // fieldEvent still runs its handler (sim/battle.ts). Of these only
        // Moody and Harvest draw before their HP checks; boost() does nothing
        // at 0 HP (sim/battle.ts boost).
        Some(m) if battle.res_runs_downed(side, slot) => {
            let a = m.effective_ability_id();
            if a == data::ability_id::HARVEST {
                let sunny = matches!(battle.effective_weather(), crate::weather::Weather::Sun);
                if !sunny {
                    let _ = proc_chance(battle, rng, (side, slot), a, 1, 2);
                }
            } else if a == data::ability_id::MOODY {
                let boosts = m.boosts;
                let plus_n = (0..5).filter(|&i| boosts[i] < 6).count() as u32;
                let mut chosen = 5usize;
                if plus_n > 0 {
                    let r = rng.ability_random(battle.turn() + 1, holder_ref((side, slot)), a, plus_n) as usize;
                    chosen = (0..5).filter(|&i| boosts[i] < 6).nth(r).unwrap_or(5);
                }
                let minus_n = (0..5).filter(|&i| boosts[i] > -6 && i != chosen).count() as u32;
                if minus_n > 0 {
                    let _ = rng.ability_random(battle.turn() + 1, holder_ref((side, slot)), a, minus_n);
                }
            } else if a == data::ability_id::SLOWSTART && m.slow_start_active_turns == 1 && !m.switched_in_this_turn() {
                if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                    m.slow_start_active_turns = 0;
                }
                pmon!(battle, "-end", side, slot, "|Slow Start");
            }
            return;
        }
        _ => return,
    };

    // Bad Dreams — data/abilities.ts baddreams onResidual (order 28, sub 2):
    // each foe asleep or with Comatose loses baseMaxhp / 8, through the Damage
    // event (Magic Guard blocks it).
    if ability_id == data::ability_id::BADDREAMS {
        let foe = side.opposing();
        for fs in 0..battle.format().active_count() as u8 {
            let (chip, magic_guard) = match battle.side(foe).active_mon(fs as usize) {
                Some(m)
                    if m.is_alive()
                        && (m.status == crate::pokemon::Status::Sleep || m.effective_ability_id() == data::ability_id::COMATOSE) =>
                {
                    ((m.stats.hp / 8).max(1), has_magic_guard(m))
                }
                _ => continue,
            };
            battle.ps_damage_event_with(rng, (foe, fs));
            if magic_guard {
                // magicguard onDamage names the ability it stops (data/abilities.ts).
                pmon!(battle, "-activate", side, slot, "|ability: Bad Dreams");
                continue;
            }
            if let Some(m) = battle.side_mut(foe).active_mon_mut(fs as usize) {
                m.current_hp = m.current_hp.saturating_sub(chip);
                if m.current_hp == 0 {
                    m.fainted = true;
                }
            }
            // The battle's rng is lent to this call.
            battle.note_fx_damage_with(rng, foe, fs);
            if battle.plog() {
                let of = battle.p_ident(side, slot);
                battle.p_damage(foe, fs, &format!("|[from] ability: Bad Dreams|[of] {of}"));
            }
        }
        return;
    }

    // Pickup — PS data/abilities.ts:3262-3279 (onResidualOrder 28, sub 2):
    // with no item, take the lastItem of a random adjacent active mon that
    // used its item this turn (`this.sample`, one draw even for a single
    // candidate) and clear that mon's lastItem. Doubles/singles: every
    // other active mon is adjacent (sim/pokemon.ts:741-743).
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Pickup_(Ability)>.
    if ability_id == data::ability_id::PICKUP
        && battle.side(side).active_mon(slot as usize).is_some_and(|m| m.item_id == u16::MAX)
    {
        let n = battle.format().active_count() as u8;
        let mut cands = [(SideRef::P1, 0u8); 4];
        let mut k = 0usize;
        for s in [SideRef::P1, SideRef::P2] {
            for sl in 0..n {
                if (s, sl) == (side, slot) {
                    continue;
                }
                if battle.side(s).active_mon(sl as usize).is_some_and(|m| {
                    m.is_alive() && m.used_item_this_turn && m.consumed_item != u16::MAX
                }) {
                    cands[k] = (s, sl);
                    k += 1;
                }
            }
        }
        if k > 0 {
            let pick = (rng.ability_random(battle.turn() + 1, holder_ref((side, slot)), ability_id, k as u32) as usize).min(k - 1);
            let (ts, tsl) = cands[pick];
            let item = battle.side(ts).active_mon(tsl as usize).map_or(u16::MAX, |m| m.consumed_item);
            if let Some(m) = battle.side_mut(ts).active_mon_mut(tsl as usize) {
                m.consumed_item = u16::MAX;
            }
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                m.item_id = item;
                m.stale |= crate::endless::ITEM_GAINED;
                m.sync_item();
                m.sync_can_mega_evolve();
            }
            // pickup onResidual's message, then setItem runs the item's Start
            // (data/items.ts airballoon / whiteherb onStart).
            battle.p_item_line("-item", side, slot, item, "|[from] ability: Pickup");
            note_fresh_item(battle, side, slot, item);
            crate::item::item_start(battle, side, slot);
        }
    }

    // Cud Chew (Farigiraf signature) — PS `data/abilities.ts:732`:
    //   onResidualOrder: 28, onResidualSubOrder: 2,
    //   onResidual(pokemon) {
    //     if (!effectState.berry || !pokemon.hp) return;
    //     if (--effectState.counter <= 0) {
    //       const item = effectState.berry;
    //       this.singleEvent('Eat', item, ...); this.runEvent('EatItem', ...);
    //       delete effectState.berry; delete effectState.counter;
    //     }
    //   }
    // A Berry eaten by the holder is re-eaten ONE more time at the end of
    // the turn AFTER the one it was eaten on. The counter is set to 2 on
    // eat (item.rs); here we decrement each end-of-turn and re-apply the
    // Berry's onEat effect when it reaches 0. The re-eat ignores the HP
    // gate (PS calls the Berry's `onEat` directly), and the item itself is
    // already gone. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Cud_Chew_(Ability)>.
    if ability_id == data::ability_id::CUDCHEW {
        let pending = battle
            .side(side)
            .active_mon(slot as usize)
            .map(|m| (m.cud_chew_berry, m.cud_chew_counter));
        if let Some((berry, counter)) = pending {
            if berry != u16::MAX && counter > 0 {
                let next = counter - 1;
                if next == 0 {
                    // cudchew onResidual: `-activate`, then the berry's `[eat]`.
                    pmon!(battle, "-activate", side, slot, "|ability: Cud Chew");
                    battle.p_item_line("-enditem", side, slot, berry, "|[eat]");
                    crate::item::cud_chew_reeat(battle, side, slot, berry, rng);
                    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                        m.ate_berry |= crate::item::berry_has_on_eat(berry);
                        m.cud_chew_berry = u16::MAX;
                        m.cud_chew_counter = 0;
                    }
                } else if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                    m.cud_chew_counter = next;
                }
            }
        }
    }

    // Slow Start counter — decrement at end of turn while > 0.
    // PS keeps a turn counter on the slowstart volatile; we mirror
    // the same lifetime here.
    // slowstart onResidual (data/abilities.ts): `if (pokemon.activeTurns &&
    // counter)`, and `-end|Slow Start` when the counter runs out.
    if ability_id == data::ability_id::SLOWSTART && !switched_in_this_turn {
        let ended = battle.side_mut(side).active_mon_mut(slot as usize).is_some_and(|m| {
            if m.slow_start_active_turns > 0 {
                m.slow_start_active_turns -= 1;
                m.slow_start_active_turns == 0
            } else {
                false
            }
        });
        if ended {
            pmon!(battle, "-end", side, slot, "|Slow Start");
        }
    }

    // Harvest — PS data/abilities.ts:1800 onResidual: in sun (no roll) or
    // on randomChance(1, 2), an itemless holder regains its last-used berry.
    if ability_id == data::ability_id::HARVEST {
        // field.isWeather reads effectiveWeather: Cloud Nine / Air Lock hide the sun.
        let sunny = matches!(battle.effective_weather(), crate::weather::Weather::Sun);
        if sunny || proc_chance(battle, rng, (side, slot), ability_id, 1, 2) {
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                let last = m.consumed_item;
                if m.is_alive() && m.item_id == u16::MAX && last != u16::MAX && data::ITEMS[last as usize].is_berry {
                    m.item_id = last;
                    m.stale |= crate::endless::ITEM_GAINED;
                    m.sync_item();
                    m.consumed_item = u16::MAX;
                    m.sync_can_mega_evolve();
                    battle.p_item_line("-item", side, slot, last, "|[from] ability: Harvest");
                    note_fresh_item(battle, side, slot, last);
                }
            }
        }
    }

    // Speed Boost: +1 Spe at end of turn, except on the turn the mon
    // was switched in mid-battle. PS guards with `if (pokemon.activeTurns)`
    // — activeTurns is incremented at turn-start in nextTurn(), so it's
    // truthy for any mon already on the field at turn-start (including
    // turn-1 starters) and 0 for mons brought in via this turn's switch
    // action. Our `switched_in_this_turn` flag is that exact bit.
    if ability_id == data::ability_id::SPEEDBOOST && !switched_in_this_turn {
        battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
        // Self-boost (+1 Spe) at end of turn.
        battle.apply_boosts_lent(rng, false, side, slot, &[(4, 1)], side, slot);
    }

    // Moody — PS `data/abilities.ts:2656` (onResidualOrder 28, sub-order 2):
    //   let stats = [];
    //   for (statPlus in pokemon.boosts) {
    //     if (statPlus === 'accuracy' || statPlus === 'evasion') continue;
    //     if (pokemon.boosts[statPlus] < 6) stats.push(statPlus);
    //   }
    //   randomStat = stats.length ? this.sample(stats) : undefined;
    //   if (randomStat) boost[randomStat] = 2;
    //   stats = [];
    //   for (statMinus in pokemon.boosts) {
    //     if (statMinus === 'accuracy' || statMinus === 'evasion') continue;
    //     if (pokemon.boosts[statMinus] > -6 && statMinus !== randomStat) stats.push(statMinus);
    //   }
    //   randomStat = stats.length ? this.sample(stats) : undefined;
    //   if (randomStat) boost[randomStat] = -1;
    //   this.boost(boost, pokemon, pokemon);
    //
    // gen-8+ excludes accuracy/evasion: only the five combat stats
    // (atk=0, def=1, spa=2, spd=3, spe=4) are eligible. PS iterates
    // `pokemon.boosts` in object order atk→def→spa→spd→spe, so the
    // candidate lists are built in that index order; `this.sample(arr)`
    // == `arr[this.random(arr.length)]`, one PRNG draw per sample. We
    // mirror the exact draw order: pick the +2 stat first (consuming
    // one `range`), then the -1 stat from the remainder (one more
    // `range`). The picks go through `ability_random` so the keyed oracle
    // matches them to PS's ability-handler draws (holder + ability). Both
    // boosts are applied together via the apply_boosts
    // choke point. Octillery / Bidoof / Glalie line.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Moody_(Ability)>.
    if ability_id == data::ability_id::MOODY {
        let boosts = match battle.side(side).active_mon(slot as usize) {
            Some(m) if m.is_alive() => m.boosts,
            _ => return,
        };
        // +2 candidate stats: combat stats with stage < 6, in index order.
        let mut plus: [u8; 5] = [0; 5];
        let mut plus_n = 0usize;
        for i in 0u8..5 {
            if boosts[i as usize] < 6 {
                plus[plus_n] = i;
                plus_n += 1;
            }
        }
        let chosen_plus = if plus_n > 0 {
            Some(plus[rng.ability_random(battle.turn() + 1, holder_ref((side, slot)), ability_id, plus_n as u32) as usize])
        } else {
            None
        };
        // -1 candidate stats: combat stats with stage > -6, excluding the
        // just-chosen +2 stat, in index order.
        let mut minus: [u8; 5] = [0; 5];
        let mut minus_n = 0usize;
        for i in 0u8..5 {
            if boosts[i as usize] > -6 && Some(i) != chosen_plus {
                minus[minus_n] = i;
                minus_n += 1;
            }
        }
        let chosen_minus = if minus_n > 0 {
            Some(minus[rng.ability_random(battle.turn() + 1, holder_ref((side, slot)), ability_id, minus_n as u32) as usize])
        } else {
            None
        };
        // Apply both in one call (PS `this.boost(boost, ...)`). Self-boost.
        let mut deltas: [(u8, i8); 2] = [(0, 0); 2];
        let mut dn = 0;
        if let Some(p) = chosen_plus {
            deltas[dn] = (p, 2);
            dn += 1;
        }
        if let Some(mn) = chosen_minus {
            deltas[dn] = (mn, -1);
            dn += 1;
        }
        if dn > 0 {
            battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
            battle.apply_boosts_lent(rng, false, side, slot, &deltas[..dn], side, slot);
        }
    }

}

/// Ability `onWeather` handlers — PS runs them inside the weather's
/// eachEvent('Weather') (data/conditions.ts sunnyday / raindance
/// onFieldResidual), before the other residuals such as Grassy Terrain.
pub fn on_weather(battle: &mut Battle, side: SideRef, slot: u8) {
    let ability_id = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => m.effective_ability_id(),
        _ => return,
    };
    // Solar Power — PS `data/abilities.ts:solarpower`:
    //   onWeather(target, source, effect) {
    //     if (effect.id === 'sunnyday' || effect.id === 'desolateland')
    //       this.damage(target.baseMaxhp / 8, target, target);
    //   }
    // 1/8 max HP chip at end of turn while Sun is up. Routed through PS
    // `damage()` → Magic Guard's `onDamage` returns false → MG blocks it.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Solar_Power_(Ability)>.
    if ability_id == data::ability_id::SOLARPOWER && matches!(battle.effective_weather_for(side, slot), crate::weather::Weather::Sun) {
        battle.ps_damage_event((side, slot));
        let mg = battle
            .side(side)
            .active_mon(slot as usize)
            .map(has_magic_guard)
            .unwrap_or(false);
        if !mg {
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                let chip = (m.stats.hp / 8).max(1);
                m.current_hp = m.current_hp.saturating_sub(chip);
                if m.current_hp == 0 {
                    m.fainted = true;
                }
            }
            // damage(..., target, target): `[from] ability|[of]` self.
            if battle.plog() {
                let of = battle.p_ident(side, slot);
                battle.p_damage(side, slot, &format!("|[from] ability: Solar Power|[of] {of}"));
            } else {
                battle.note_fx_damage(side, slot);
            }
        }
    }

    // Dry Skin — PS data/abilities.ts:dryskin onWeather:
    //   if (effect.id === 'raindance' || effect.id === 'primordialsea')
    //     this.heal(target.baseMaxhp / 8);
    //   if (effect.id === 'sunnyday' || effect.id === 'desolateland')
    //     this.damage(target.baseMaxhp / 8, target, target);
    // 1/8 max HP heal under Rain, 1/8 chip under Sun. The Sun chip is
    // routed through PS `damage()` → Magic Guard blocks it. The heal
    // is unblockable (Magic Guard only affects damage). Toxicroak /
    // Croagunk / Parasect.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Dry_Skin_(Ability)>.
    // `effectiveWeather`: a Utility Umbrella keeps both off.
    if ability_id == data::ability_id::DRYSKIN {
        match battle.effective_weather_for(side, slot) {
            crate::weather::Weather::Rain => {
                let mut healed = false;
                if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize).filter(|m| !m.is_heal_blocked()) {
                    let heal = (m.stats.hp / 8).max(1);
                    healed = m.current_hp < m.stats.hp;
                    m.current_hp = m.current_hp.saturating_add(heal).min(m.stats.hp);
                }
                if healed {
                    battle.p_heal(side, slot, "|[from] ability: Dry Skin");
                }
            }
            crate::weather::Weather::Sun => {
                battle.ps_damage_event((side, slot));
                let mg = battle
                    .side(side)
                    .active_mon(slot as usize)
                    .map(has_magic_guard)
                    .unwrap_or(false);
                if !mg {
                    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                        let chip = (m.stats.hp / 8).max(1);
                        m.current_hp = m.current_hp.saturating_sub(chip);
                        if m.current_hp == 0 {
                            m.fainted = true;
                        }
                    }
                    if battle.plog() {
                        let of = battle.p_ident(side, slot);
                        battle.p_damage(side, slot, &format!("|[from] ability: Dry Skin|[of] {of}"));
                    } else {
                        battle.note_fx_damage(side, slot);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Magician's steal (data/abilities.ts magician onAfterMoveSecondarySelf). It runs
/// after the move's faints, and takeItem works on a KO'd target.
pub(crate) fn magician_steal(
    battle: &mut Battle,
    target_side: SideRef,
    target_slot: u8,
    move_id: u16,
    attacker_side: SideRef,
    attacker_slot: u8,
) -> bool {
    if move_id != data::move_id::FLING {
        // `source.volatiles['gem']` (data/abilities.ts magician): a holder that
        // spent its Normal Gem on this move (the volatile lasts the turn) takes
        // nothing.
        let attacker_itemless = battle
            .side(attacker_side)
            .active_mon(attacker_slot as usize)
            .is_some_and(|a| {
                a.item_id == u16::MAX && !(a.used_item_this_turn && a.consumed_item == data::item_id::NORMALGEM)
            });
        let held = attacker_itemless && !battle.sticky_hold_blocks(target_side, target_slot);
        let stealable = if held { battle.item_for((target_side, target_slot), (attacker_side, attacker_slot)) } else { None };
        if attacker_itemless {
            if let Some(item) = stealable {
                if let Some(tm) =
                    battle.side_mut(target_side).active_mon_mut(target_slot as usize)
                {
                    tm.item_id = u16::MAX;
                    tm.sync_item();
                    tm.sync_can_mega_evolve();
                    // takeItem's TakeItem event: unburden onTakeItem
                    // (sim/pokemon.ts takeItem, data/abilities.ts unburden).
                    if tm.is_alive() && tm.effective_ability_id() == data::ability_id::UNBURDEN {
                        tm.unburden_active = true;
                    }
                }
                battle.umbrella_end(target_side, target_slot, item);
                if let Some(am) =
                    battle.side_mut(attacker_side).active_mon_mut(attacker_slot as usize)
                {
                    am.gain_item(item);
                }
                // setItem's Start comes before the line: a terrain seed in its
                // terrain is used at once (data/items.ts grassyseed et al. onStart).
                crate::item::item_start(battle, attacker_side, attacker_slot);
                crate::item::white_herb_after_move_now(battle, attacker_side, attacker_slot);
                // magician onAfterMoveSecondarySelf's line (data/abilities.ts).
                if battle.plog() {
                    let of = battle.p_ident(target_side, target_slot);
                    // A KO'd target is named without a position by then.
                    let of = battle.p_current_ident(&of);
                    battle.p_item_line("-item", attacker_side, attacker_slot, item, &format!("|[from] ability: Magician|[of] {of}"));
                }
                return true;
            }
        }
    }
    false
}

/// Defender ability `onDamagingHit` — runs after a damaging move has
/// connected with the target and dealt > 0 HP of damage. PS
/// `sim/battle-actions.ts:1142` fires `runEvent('DamagingHit', ...)`
/// only on targets that actually took numeric damage.
///
/// Caller is responsible for the gate: target must be alive after
/// damage and the hit must not have been absorbed by a Substitute
/// (PS treats sub-absorbed hits as not reaching the holder, so
/// Stamina / Rough Skin / Iron Barbs etc. don't fire).
/// `move.type` as DamagingHit reads it, after ModifyType (Weather Ball, Electrify, -ate).
/// Color Change — PS data/abilities.ts colorchange `onAfterMoveSecondary`:
/// after the move's hits, a surviving holder without the move's type becomes
/// that type (`setType` fails while Terastallized) and prints
/// `-start|typechange|<type>|[from] ability: Color Change`. Kecleon (Reg M-D).
pub(crate) fn color_change(battle: &mut Battle, target_side: SideRef, target_slot: u8, attacker_side: SideRef, attacker_slot: u8, move_id: u16) {
    if battle.side(target_side).active_mon(target_slot as usize).is_some_and(|m| m.effective_ability_id() == data::ability_id::COLORCHANGE) {
        let move_type = hit_move_type(battle, attacker_side, attacker_slot, move_id);
        color_change_to(battle, target_side, target_slot, move_id, move_type);
    }
}

/// [`color_change`] for a known move type (a future move's).
pub(crate) fn color_change_to(battle: &mut Battle, target_side: SideRef, target_slot: u8, move_id: u16, move_type: u8) {
    let Some(m) = battle.side(target_side).active_mon(target_slot as usize) else { return };
    if !m.is_alive() || m.effective_ability_id() != data::ability_id::COLORCHANGE || battle.moves()[move_id as usize].category == 2 {
        return;
    }
    if move_type == u8::MAX {
        return;
    }
    let (types, num) = m.effective_types();
    let has = (0..num as usize).any(|i| types[i] == move_type) || (!m.terastallized && m.added_type == move_type);
    if has || !m.can_set_type() {
        return;
    }
    if let Some(m) = battle.side_mut(target_side).active_mon_mut(target_slot as usize) {
        m.set_type_override(move_type, None);
    }
    pmon!(battle, "-start", target_side, target_slot, "|typechange|{}|[from] ability: Color Change", crate::battle_protocol::type_name(move_type));
}

pub(crate) fn hit_move_type(battle: &Battle, attacker_side: SideRef, attacker_slot: u8, move_id: u16) -> u8 {
    match battle.side(attacker_side).active_mon(attacker_slot as usize) {
        Some(a) => crate::damage::move_type_in_ctx(a, move_id, &crate::damage::DamageContext {
            weather: battle.effective_weather_for(attacker_side, attacker_slot),
            terrain: battle.terrain,
            champions: battle.champions,
            ..crate::damage::DamageContext::default()
        }),
        None => data::MOVES[move_id as usize].type_,
    }
}

pub fn on_damaging_hit(
    battle: &mut Battle,
    target_side: SideRef,
    target_slot: u8,
    move_id: u16,
    attacker_side: SideRef,
    attacker_slot: u8,
    rng: &mut crate::rng::Rng,
    crit: bool,
) {
    // runEvent collects the handlers first: Mummy overwriting the attacker's ability
    // doesn't stop its Poison Touch from running (sim/battle.ts runEvent).
    let attacker_ability_id = battle
        .side(attacker_side)
        .active_mon(attacker_slot as usize)
        .map(|a| a.effective_ability_id())
        .unwrap_or(u16::MAX);
    on_damaging_hit_parts(battle, target_side, target_slot, move_id, attacker_side, attacker_slot, rng, crit, true, attacker_ability_id);
}

/// Whether [`on_damaging_hit_parts`] has anything to run for a target whose
/// ability is `target_ability` (u16::MAX when only the attacker's part runs)
/// and an attacker whose ability is `attacker_ability`. Every statement there
/// with an effect is gated on one of these ids, so for any other pair the
/// call is a no-op and the caller can skip it.
#[inline(always)]
pub(crate) fn damaging_hit_has_handler(target_ability: u16, attacker_ability: u16) -> bool {
    use data::ability_id as a;
    matches!(attacker_ability, a::POISONTOUCH | a::TOXICCHAIN)
        || matches!(
            target_ability,
            a::COTTONDOWN | a::SANDSPIT | a::WEAKARMOR | a::TOXICDEBRIS | a::WINDPOWER
                | a::ELECTROMORPHOSIS | a::STAMINA | a::BERSERK | a::JUSTIFIED | a::GOOEY | a::TANGLINGHAIR
                | a::SEEDSOWER | a::THERMALEXCHANGE | a::STEAMENGINE | a::WATERCOMPACTION | a::RATTLED | a::ANGERSHELL | a::GULPMISSILE
                | a::ROUGHSKIN | a::IRONBARBS | a::STATIC | a::FLAMEBODY | a::POISONPOINT | a::SPICYSPRAY
                | a::CUTECHARM | a::CURSEDBODY | a::EFFECTSPORE | a::MUMMY | a::LINGERINGAROMA | a::WANDERINGSPIRIT
        )
}

/// The target's own DamagingHit abilities (`target_part`) and the attacker's
/// onSourceDamagingHit ones (Poison Touch, Toxic Chain; `attacker_ability_id`,
/// read when the event collected its handlers, u16::MAX for none).
#[allow(clippy::too_many_arguments)]
pub(crate) fn on_damaging_hit_parts(
    battle: &mut Battle,
    target_side: SideRef,
    target_slot: u8,
    move_id: u16,
    attacker_side: SideRef,
    attacker_slot: u8,
    rng: &mut crate::rng::Rng,
    _crit: bool,
    target_part: bool,
    attacker_ability_id: u16,
) {
    // Read ability slug + alive flag; the hook fires on a KO hit too
    // (PS contact-status abilities like Static still paralyze the
    // attacker even if the target faints). Per-arm gates below decide
    // whether the target being alive is required.
    // The current ability (Skill Swap / Simple Beam / Entrainment / Gastro
    // Acid apply): PS runEvent('DamagingHit') calls pokemon.getAbility().
    let (ability_id, target_alive) = match battle.side(target_side).active_mon(target_slot as usize) {
        Some(m) => (if target_part { m.effective_ability_id() } else { u16::MAX }, m.is_alive()),
        None => return,
    };
    // Gooey / Seed Sower / Thermal Exchange below re-read the target's ability,
    // which nothing before them changes unless `ability_id` has a handler.
    if !damaging_hit_has_handler(ability_id, attacker_ability_id) {
        return;
    }
    // Cotton Down — PS `data/abilities.ts:715` `onDamagingHit`:
    //   this.boost({spe: -1}, source, target, null, false, true);
    //   for (const pokemon of this.getAllActive()) {
    //     if (pokemon !== target) this.boost({spe: -1}, pokemon, target);
    //   }
    // On a hit received, lower the Spe of every other active mon by 1.
    // Eiscue / Whimsicott signature. Carries no breakable flag — Mold
    // Breaker does NOT bypass. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Cotton_Down_(Ability)>.
    // A holder the hit knocked out still runs it (getAllActive skips only the
    // fainted, and it isn't yet).
    if ability_id == data::ability_id::COTTONDOWN {
        let n = battle.format().active_count() as u8;
        let mut announced = false;
        for sd in [SideRef::P1, SideRef::P2] {
            for s in 0..n {
                if sd == target_side && s == target_slot { continue; }
                let alive = battle.side(sd).active_mon(s as usize)
                    .is_some_and(|m| m.is_alive());
                if !alive { continue; }
                // cottondown onDamagingHit: `-ability` once, then each boost, which
                // Clear Body and its kin veto for the holder's ally too: they only
                // pass a mon's own drops (data/abilities.ts clearbody onTryBoost).
                let cross_side = sd != target_side;
                if !std::mem::replace(&mut announced, true) {
                    pmon!(battle, "-ability", target_side, target_slot, "|Cotton Down");
                }
                if battle.stat_drop_blocked(sd, s, 4) {
                    battle.p_drop_blocked(sd, s, &[4]);
                    #[cfg(feature = "ps-rng")]
                    {
                        std::mem::swap(battle.rng_mut(), rng);
                        battle.ps_try_boost_ties((sd, s));
                        battle.ps_after_boost((sd, s));
                        std::mem::swap(battle.rng_mut(), rng);
                    }
                    continue;
                }
                battle.p_boost_fx(crate::protocol::BoostFx::AbilitySecondary(ability_id));
                // Cotton Down lowers Spe of every other active; source is
                // the Cotton Down holder that was hit.
                let before = battle.side(sd).active_mon(s as usize).map_or([0; 7], |m| m.boosts);
                battle.apply_boosts_lent(rng, true, sd, s, &[(4, -1)], target_side, target_slot);
                std::mem::swap(battle.rng_mut(), rng);
                battle.after_drop(sd, s, before, cross_side);
                std::mem::swap(battle.rng_mut(), rng);
            }
        }
    }

    // Sand Spit — PS `data/abilities.ts:sandspit` `onDamagingHit`:
    //   this.field.setWeather('sandstorm');
    // Whenever the holder is struck by a damaging move it sets Sandstorm
    // (5 turns, 8 with Smooth Rock) — NOT on switch-in (where it was wrongly
    // grouped with Sand Stream before). Fires regardless of contact/crit, and
    // on a KO hit too (onDamagingHit runs before the faint is processed). The
    // `!= Sand` guard mirrors PS `setWeather` returning false when the same
    // weather is already up (no duration refresh). Sandaconda's signature.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Sand_Spit_(Ability)>.
    let sand_spit_blocked = ability_id == data::ability_id::SANDSPIT && battle.weather != crate::weather::Weather::Sand && {
        match battle.primal_blocks_weather() {
            Some(id) => {
                pmon!(battle, "-ability", target_side, target_slot, "|Sand Spit|[from] {id}|[fail]");
                true
            }
            None => false,
        }
    };
    if ability_id == data::ability_id::SANDSPIT
        && battle.weather != crate::weather::Weather::Sand
        && !sand_spit_blocked
    {
        battle.weather = crate::weather::Weather::Sand;
        // PR-LC1: weather field changed — refresh cache.
        battle.sync_weather_terrain_cache();
        if battle.plog() {
            let of = battle.p_ident(target_side, target_slot);
            battle.p_push(format!("|-weather|Sandstorm|[from] ability: Sand Spit|[of] {of}"));
        }
        let holds_smooth_rock = battle
            .side(target_side)
            .active_mon(target_slot as usize)
            .map(|m| m.effective_item_id() == data::item_id::SMOOTHROCK)
            .unwrap_or(false);
        battle.weather_turns = if holds_smooth_rock { 8 } else { 5 };
        // A Future Sight hit in the residual: the countdown starts next turn.
        battle.weather_set_in_residual = battle.in_residual;
        // setWeather's eachEvent('WeatherChange') sorts ahead of the formes it changes.
        #[cfg(feature = "ps-rng")]
        {
            std::mem::swap(&mut battle.rng, rng);
            battle.ps_weather_set_in_hit();
            std::mem::swap(&mut battle.rng, rng);
        }
        battle.refresh_forecast_formes();
    }

    // Weak Armor — PS `data/abilities.ts:weakarmor` `onDamagingHit`:
    //   if (move.category === 'Physical') this.boost({ def: -1, spe: 2 }, target, target);
    // On taking a PHYSICAL hit the holder self-applies -1 Def / +2 Spe.
    // Self-inflicted, so Clear Body / Defiant don't interact; White Herb
    // restores the Def drop (the real Polteageist @ White Herb set). Gated on
    // the holder surviving (a fainted mon can't be boosted). Empty flags —
    // Mold Breaker does NOT bypass. Move category Physical = 0. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Weak_Armor_(Ability)>.
    if ability_id == data::ability_id::WEAKARMOR
        && target_alive
        && battle.hit_category(attacker_side, attacker_slot, move_id) == 0
    {
        battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
        battle.apply_boosts_lent(rng, true, target_side, target_slot, &[(1, -1), (4, 2)], target_side, target_slot);
        crate::item::try_consume_white_herb(battle, target_side, target_slot);
    }

    // Toxic Debris — PS `data/abilities.ts:5061` `onDamagingHit`:
    //   const side = source.isAlly(target) ? source.side.foe : source.side;
    //   const toxicSpikes = side.sideConditions['toxicspikes'];
    //   if (move.category === 'Physical' && (!toxicSpikes || toxicSpikes.layers < 2)) {
    //     side.addSideCondition('toxicspikes', target);
    //   }
    // On taking a PHYSICAL hit, lay one layer of Toxic Spikes on the
    // attacker's side (capped at 2 layers — same cap as the move). Fires
    // even on a KO hit (PS has no `!target.hp` gate) and regardless of
    // contact. `move.category` Physical = 0. Glimmora signature.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Toxic_Debris_(Ability)>.
    if ability_id == data::ability_id::TOXICDEBRIS && battle.hit_category(attacker_side, attacker_slot, move_id) == 0 {
        // The attacker's side, or its foes' side when an ally hit the holder.
        let side = if attacker_side == target_side { attacker_side.opposing() } else { attacker_side };
        // toxicdebris onDamagingHit (data/abilities.ts toxicdebris).
        if battle.side(side).conditions.toxic_spikes_layers < 2 && battle.plog() {
            pmon!(battle, "-activate", target_side, target_slot, "|ability: Toxic Debris");
            let s = battle.p_side_ident(side);
            battle.p_push(format!("|-sidestart|{s}|move: Toxic Spikes"));
        }
        battle.side_mut(side).conditions.note_hazard(2);
        let layers = &mut battle.side_mut(side).conditions.toxic_spikes_layers;
        if *layers < 2 {
            *layers += 1;
        }
    }

    // Wind Power — PS `data/abilities.ts:5466` `onDamagingHit`:
    //   if (move.flags['wind']) { target.addVolatile('charge'); }
    // On taking a wind-flagged hit, set the Charge volatile — which
    // doubles the BP of the holder's next Electric move (PR-312). The
    // `onSideConditionStart` Tailwind trigger is `Battle::tailwind_started`.
    // Empty `flags: {}` — Mold Breaker does NOT bypass. Gated on the
    // holder surviving (a fainted mon can't carry a volatile).
    // Wattrel / Kilowattrel signature. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Wind_Power_(Ability)>.
    if ability_id == data::ability_id::WINDPOWER && target_alive && data::MOVES[move_id as usize].is_wind {
        pmon!(battle, "-start", target_side, target_slot, "|Charge|{}|[from] ability: Wind Power", crate::battle_protocol::move_name(move_id));
        if let Some(m) = battle.side_mut(target_side).active_mon_mut(target_slot as usize) {
            m.set_charged(true);
        }
    }

    // Electromorphosis — PS `data/abilities.ts:1180` `onDamagingHit`:
    //   target.addVolatile('charge');
    // Identical effect to Wind Power, but triggers on ANY damaging hit
    // rather than only wind-flagged moves — `on_damaging_hit` is itself
    // only invoked for damaging contact, so no move-type gate is needed.
    // Sets the Charge volatile, which doubles the BP of the holder's next
    // Electric move (consumed in `damage.rs`). Empty `flags: {}` — Mold
    // Breaker does NOT bypass. Gated on the holder surviving (a fainted
    // mon can't carry a volatile). Bellibolt / Tadbulb signature.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Electromorphosis_(Ability)>.
    if ability_id == data::ability_id::ELECTROMORPHOSIS && target_alive {
        // onDamagingHitOrder: 1 (data/abilities.ts electromorphosis).
        battle.p_sub(1);
        pmon!(battle, "-start", target_side, target_slot, "|Charge|{}|[from] ability: Electromorphosis", crate::battle_protocol::move_name(move_id));
        if let Some(m) = battle.side_mut(target_side).active_mon_mut(target_slot as usize) {
            m.set_charged(true);
        }
        battle.p_sub(3);
    }

    // Stamina (Mudsdale signature, common gen-9 spread): +1 Def per hit
    // taken. PS `data/abilities.ts:stamina` — `onDamagingHit` calls
    // `this.boost({def: 1})` unconditionally. Not in PS's `breakable`
    // list, so Mold Breaker does NOT bypass it (verified empty `flags: {}`
    // on the handler). Skipped on a KO hit — a fainted mon can't carry
    // a stat boost. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Stamina_(Ability)>.
    if ability_id == data::ability_id::STAMINA && target_alive {
        battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
        // Self-boost (+1 Def) on hit.
        battle.apply_boosts_lent(rng, true, target_side, target_slot, &[(1, 1)], target_side, target_slot);
    }
    // Anger Point — PS `data/abilities.ts:angerpoint`:
    //   onHit(target, source, move) {
    //     if (!target.hp) return;
    //     if (move && move.effectType === 'Move' && target.getMoveHitData(move).crit) {
    //       this.boost({atk: 12}, target, target);  // = max stage (+6)
    //     }
    //   }
    // On any crit hit that doesn't KO, the target's Atk maxes to +6.
    // Substitute-absorbed hits don't reach the holder (caller gates on
    // `!hit_sub`). Status moves can't crit. Primeape / Mankey / Tauros.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Anger_Point_(Ability)>.
    // Berserk — PS `data/abilities.ts:berserk`:
    //   onDamage(damage, target, source, effect) {
    //     if (effect.effectType !== 'Move') return;
    //     if (!damage || !target.hp) return;
    //     if (target.hp <= target.maxhp / 2 && target.hp + damage > target.maxhp / 2) {
    //       this.boost({spa: 1}, target, target);
    //     }
    //   }
    // +1 SpA when a damaging move drops the holder THROUGH 50% (started
    // above ½ HP, ends at ≤½). One-shot per crossing — if already below
    // 50%, doesn't re-fire. KO hits don't trigger (`!target.hp` gate).
    // PS `last_damage_taken` is the damage just applied, so pre-HP =
    // current + last_damage_taken. Drampa / Kommo-o signature.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Berserk_(Ability)>.
    // onAfterMoveSecondary: skipped for a move Sheer Force boosted (sim/battle-actions.ts:922),
    // but not in Champions' copy of the loop (data/mods/champions/scripts.ts:575).
    let sheer_force = !battle.champions && crate::damage::move_is_sheer_force_boosted(&data::MOVES[move_id as usize])
        && battle.side(attacker_side).active_mon(attacker_slot as usize).is_some_and(crate::damage::attacker_has_sheer_force);
    if ability_id == data::ability_id::BERSERK && target_alive && !sheer_force && !battle.multihit_now {
        berserk_after_move_secondary(battle, target_side, target_slot);
    }
    // Justified — PS `data/abilities.ts:justified`:
    //   onDamagingHit(damage, target, source, move) {
    //     if (move.type === 'Dark') this.boost({atk: 1});
    //   }
    // +1 Atk on incoming Dark move. Lucario / Arcanine / Gallade etc.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Justified_(Ability)>.
    if ability_id == data::ability_id::JUSTIFIED && target_alive {
        let move_type = hit_move_type(battle, attacker_side, attacker_slot, move_id);
        if move_type == 15 {
            battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
            // Justified self-boost (+1 Atk) on incoming Dark move.
            battle.apply_boosts_lent(rng, true, target_side, target_slot, &[(0, 1)], target_side, target_slot);
        }
    }
    // Gooey / Tangling Hair — PS data/abilities.ts:1642 gooey (tanglinghair is
    // the same handler) onDamagingHit: on contact,
    // `this.boost({spe: -1}, source, target, null, true)`, a foe-sourced drop
    // on the attacker. Fires on a KO hit too.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Gooey_(Ability)>.
    if target_part
        && battle
        .side(target_side)
        .active_mon(target_slot as usize)
        .is_some_and(|m| matches!(m.effective_ability_id(), data::ability_id::GOOEY | data::ability_id::TANGLINGHAIR))
    {
        let contact = battle
            .side(attacker_side)
            .active_mon(attacker_slot as usize)
            .is_some_and(|a| crate::damage::move_makes_contact(&data::MOVES[move_id as usize], a));
        if contact {
            // gooey / tanglinghair: `-ability`, then a secondary boost.
            if let Some(ab) = battle.side(target_side).active_mon(target_slot as usize).map(|m| m.effective_ability_id()) {
                pmon!(battle, "-ability", target_side, target_slot, "|{}", crate::battle_protocol::ability_name(ab));
                battle.p_boost_fx(crate::protocol::BoostFx::AbilitySecondary(ab));
            }
            // Clear Body and co print their block: the effect is an ability, with
            // no `secondaries` (data/abilities.ts clearbody onTryBoost).
            battle.p_drop_blocked(attacker_side, attacker_slot, &[4]);
            battle.with_rng_installed(rng, |b| b.apply_foe_stat_drop(attacker_side, attacker_slot, &[4], -1, target_side, target_slot));
        } else if battle.plog() {
            announce_pads(battle, move_id, (attacker_side, attacker_slot), (target_side, target_slot));
        }
    }
    // Seed Sower — PS data/abilities.ts:4119 seedsower onDamagingHit:
    // this.field.setTerrain('grassyterrain'), set by the holder (Terrain
    // Extender), a KO hit included.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Seed_Sower_(Ability)>.
    if target_part
        && battle
        .side(target_side)
        .active_mon(target_slot as usize)
        .is_some_and(|m| m.effective_ability_id() == data::ability_id::SEEDSOWER)
    {
        battle.set_field_terrain(crate::terrain::Terrain::Grassy, target_side, target_slot, Some(data::ability_id::SEEDSOWER));
    }
    // Thermal Exchange — PS data/abilities.ts:4990 thermalexchange
    // onDamagingHit: `if (move.type === 'Fire') this.boost({atk: 1})`, on
    // the move's type after type changes (Weather Ball in sun).
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Thermal_Exchange_(Ability)>.
    // `flags: { breakable: 1 }`: a Mold Breaker attacker suppresses it.
    if target_part
        && target_alive
        && !battle.suppressed(target_side, target_slot)
        && battle
            .side(target_side)
            .active_mon(target_slot as usize)
            .is_some_and(|m| m.effective_ability_id() == data::ability_id::THERMALEXCHANGE)
    {
        let move_type = match battle.side(attacker_side).active_mon(attacker_slot as usize) {
            Some(a) => crate::damage::move_type_in_ctx(a, move_id, &crate::damage::DamageContext {
                weather: battle.effective_weather(),
                terrain: battle.terrain,
                champions: battle.champions,
                ..crate::damage::DamageContext::default()
            }),
            None => data::MOVES[move_id as usize].type_,
        };
        if move_type == 1 {
            battle.p_boost_fx(crate::protocol::BoostFx::Ability(data::ability_id::THERMALEXCHANGE));
            battle.apply_boosts_lent(rng, true, target_side, target_slot, &[(0, 1)], target_side, target_slot);
        }
    }
    // Steam Engine — PS `data/abilities.ts:steamengine`:
    //   onDamagingHit(damage, target, source, move) {
    //     if (['Water','Fire'].includes(move.type)) this.boost({spe: 6});
    //   }
    // Sets Spe straight to +6 (clamped) on any incoming Water or Fire
    // move. Skipped on a KO hit — fainted mons can't carry stages.
    // Iron Treads / Coalossal signature. Type codes: 1=Fire, 2=Water.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Steam_Engine_(Ability)>.
    if ability_id == data::ability_id::STEAMENGINE && target_alive {
        let move_type = hit_move_type(battle, attacker_side, attacker_slot, move_id);
        if move_type == 1 || move_type == 2 {
            battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
            // Steam Engine self-boost — PS `boost({spe: 6})` (additive +6).
            battle.apply_boosts_lent(rng, true, target_side, target_slot, &[(4, 6)], target_side, target_slot);
        }
    }
    // Water Compaction (Mega Heatran in Reg M-D) — PS data/abilities.ts
    // watercompaction onDamagingHit: `if (move.type === 'Water') this.boost({def: 2})`.
    // Not breakable (`flags: {}`). Skipped on a KO hit like Steam Engine.
    if ability_id == data::ability_id::WATERCOMPACTION && target_alive {
        if hit_move_type(battle, attacker_side, attacker_slot, move_id) == 2 {
            battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
            battle.apply_boosts_lent(rng, true, target_side, target_slot, &[(1, 2)], target_side, target_slot);
        }
    }
    // Rattled — PS `data/abilities.ts:rattled`:
    //   onDamagingHit(damage, target, source, move) {
    //     if (['Bug','Ghost','Dark'].includes(move.type)) this.boost({spe: 1});
    //   }
    //   onAfterBoost(boost, target, source, effect) {
    //     if (effect && effect.name === 'Intimidate') this.boost({spe: 1});
    //   }
    // +1 Spe on Bug/Ghost/Dark incoming move; also +1 Spe when
    // Intimidate'd (Intimidate trigger handled at the Intimidate site
    // — TODO when Rattled holders see Intimidate). Gumshoos / Sableye HA.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Rattled_(Ability)>.
    if ability_id == data::ability_id::RATTLED && target_alive {
        let move_type = hit_move_type(battle, attacker_side, attacker_slot, move_id);
        if matches!(move_type, 11 | 13 | 15) {
            battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
            // Rattled self-boost (+1 Spe) on incoming Bug/Ghost/Dark.
            battle.apply_boosts_lent(rng, true, target_side, target_slot, &[(4, 1)], target_side, target_slot);
        }
    }
    // Anger Shell — PS `data/abilities.ts:angershell`:
    //   onDamage(damage, target, source, effect) {
    //     if (effect.effectType !== 'Move') return;
    //     if (!damage || !target.hp) return;
    //     if (target.hp <= target.maxhp / 2 && target.hp + damage > target.maxhp / 2) {
    //       this.boost({atk: 1, spa: 1, spe: 1, def: -1, spd: -1}, target, target);
    //     }
    //   }
    // Same crossed-50% detection as Berserk. Sheer-Force gating: if the
    // attacker's move had its secondary stripped, the PS handler doesn't
    // fire (sheerforce sets `move.hasSheerForce` which the damage event
    // suppresses). Tatsugiri signature.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Anger_Shell_(Ability)>.
    if ability_id == data::ability_id::ANGERSHELL && target_alive && !sheer_force && !battle.multihit_now && !foes_all_down(battle, target_side) {
        let sheer_force_strip = battle
            .side(attacker_side)
            .active_mon(attacker_slot as usize)
            .is_some_and(crate::damage::attacker_has_sheer_force)
            && crate::damage::move_is_sheer_force_boosted(&data::MOVES[move_id as usize]);
        if !sheer_force_strip {
            if let Some(t) = battle.side(target_side).active_mon(target_slot as usize) {
                let max = t.stats.hp as u32;
                let post = t.current_hp as u32;
                let dmg = t.last_damage_taken as u32;
                let pre = post + dmg;
                let half = max / 2;
                if pre > half && post <= half && dmg > 0 && !foes_down_after_loop(battle, target_side) {
                    battle.p_boost_fx(crate::protocol::BoostFx::Ability(ability_id));
                    // onAfterMoveSecondary: after Poison Touch and the other DamagingHit lines.
                    let saved = battle.p_key_save();
                    battle.p_set_hit(255);
                    battle.p_tag(crate::protocol::step::AFTER_SECONDARY, target_side, target_slot);
                    if battle.side(target_side).active_mon(target_slot as usize).is_some_and(|m| m.item_id == data::item_id::EJECTBUTTON) {
                        // ejectbutton onAfterMoveSecondaryPriority 2 (data/items.ts).
                        battle.p_sub(15);
                    }
                    // Anger Shell self-boost: +1 Atk/SpA/Spe, -1 Def/SpD.
                    battle.rises_at = crate::battle::RISES_LATE;
                    battle.apply_boosts_lent(
                    rng,
                    true,
                        target_side,
                        target_slot,
                        &[(0, 1), (2, 1), (4, 1), (1, -1), (3, -1)],
                        target_side,
                        target_slot,
                    );
                    battle.rises_at = 0;
                    battle.p_key_restore(saved);
                }
            }
        }
    }
    // Gulp Missile — PS a5df8274 data/abilities.ts:1746-1757 onDamagingHit:
    //   if (!source.hp || !source.isActive || target.isSemiInvulnerable()) return;
    //   if (loaded) { damage(source.baseMaxhp / 4); Gulping: boost def -1,
    //   Gorging: source.trySetStatus('par'); target.formeChange('cramorant') }
    // Any damaging move, contact or not; it also fires on the hit that KOs
    // the holder (before faintMessages). The ability is `cantsuppress` and
    // `notransform`: a transformed copy's is inert. The damage is an
    // ordinary indirect hit, so Magic Guard blocks it. No RNG.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Gulp_Missile_(Ability)>.
    if ability_id == data::ability_id::GULPMISSILE {
        let holder = battle.side(target_side).active_mon(target_slot as usize);
        let loaded = holder.is_some_and(|m| Battle::gulp_missile_loaded(m) && m.semi_invuln == 0);
        let gorging = holder.is_some_and(|m| m.species_id == data::species_id::CRAMORANTGORGING);
        let source_live = battle.side(attacker_side).active_mon(attacker_slot as usize).is_some_and(|a| a.is_alive());
        if loaded && source_live {
            battle.ps_damage_event_with(rng, (attacker_side, attacker_slot));
            let guarded = battle.side(attacker_side).active_mon(attacker_slot as usize).is_some_and(has_magic_guard);
            if let Some(a) = battle.side_mut(attacker_side).active_mon_mut(attacker_slot as usize) {
                if !guarded {
                    let dmg = (a.stats.hp / 4).max(1);
                    a.current_hp = a.current_hp.saturating_sub(dmg);
                    if a.current_hp == 0 {
                        a.fainted = true;
                    }
                }
            }
            if guarded {
                // magicguard onDamage names the ability it stopped (data/abilities.ts).
                pmon!(battle, "-activate", target_side, target_slot, "|ability: Gulp Missile");
            } else {
                // The battle's rng is lent to this call.
                battle.note_fx_damage_with(rng, attacker_side, attacker_slot);
                if battle.plog() {
                    let of = battle.p_ident(target_side, target_slot);
                    battle.p_damage(attacker_side, attacker_slot, &format!("|[from] ability: Gulp Missile|[of] {of}"));
                }
            }
            let source = battle.side(attacker_side).active_mon(attacker_slot as usize);
            let source_ok = source.is_some_and(|a| a.status == crate::pokemon::Status::None);
            if source.is_some_and(|a| a.is_alive()) {
                if gorging {
                    // trySetStatus gets the move as its effect: a plain line.
                    // The holder is the status source (trySetStatus('par',
                    // target)), so the attacker's Synchronize reflects onto it.
                    battle.try_set_status_from_src(
                        attacker_side,
                        attacker_slot,
                        crate::pokemon::Status::Paralysis,
                        target_side,
                        target_slot,
                    );
                    // safeguard onSetStatus: its line comes unless the running move has
                    // secondaries (data/moves.ts safeguard).
                    if source_ok
                        && !battle.moves()[move_id as usize].has_secondary
                        && !matches!(battle.moves()[move_id as usize].slug, "firefang" | "icefang" | "thunderfang" | "triplearrows")
                        && battle.safeguard_stops((attacker_side, attacker_slot), (target_side, target_slot))
                    {
                        pmon!(battle, "-activate", attacker_side, attacker_slot, "|move: Safeguard");
                    }
                } else if !source.is_some_and(|a| blocks_opposing_stat_drop_for(a, 1)) {
                    let before = source.map_or(0, |a| a.boosts[1]);
                    battle.p_boost_fx(crate::protocol::BoostFx::AbilitySecondary(ability_id));
                    battle.apply_boosts_lent(rng, true, attacker_side, attacker_slot, &[(1, -1)], target_side, target_slot);
                    let after = battle.side(attacker_side).active_mon(attacker_slot as usize).map_or(0, |a| a.boosts[1]);
                    if after < before {
                        react_to_opposing_stat_drop(battle, attacker_side, attacker_slot);
                        crate::item::try_consume_white_herb(battle, attacker_side, attacker_slot);
                    }
                }
            }
            // boost() does nothing for a mon the missile took down (sim/battle.ts boost).
            if !gorging && battle.side(attacker_side).active_mon(attacker_slot as usize).is_some_and(|a| a.is_alive()) {
                // The ability is the effect, no move secondary: a veto prints its line.
                battle.p_drop_blocked(attacker_side, attacker_slot, &[1]);
            }
            battle.gulp_missile_set_forme(target_side, target_slot, data::species_id::CRAMORANT);
            // formeChange('cramorant', move) (data/abilities.ts gulpmissile).
            pmon!(battle, "-formechange", target_side, target_slot, "|Cramorant|");
        }
    }

    // Rough Skin (Garchomp/Carvanha) and Iron Barbs (Ferrothorn): 1/8
    // max HP recoil to any contact attacker. PS handlers are functionally
    // identical — `checkMoveMakesContact(move, source, target, true)` gate
    // plus `this.damage(source.baseMaxhp / 8, source, target)`. The final
    // arg to checkMoveMakesContact is `nofreeze`-style overrideable; gen-9
    // contact negators (Long Reach, Protective Pads, Punching Glove on
    // punch moves) aren't modeled yet, so a plain `flags.contact` check is
    // currently equivalent. PS routes the recoil through the standard
    // `onDamage` event, so Magic Guard on the attacker blocks it.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Rough_Skin_(Ability)>,
    //             <https://bulbapedia.bulbagarden.net/wiki/Iron_Barbs_(Ability)>.
    // Compute contact-vs-attacker once, accounting for Punching Glove's
    // contact-strip on punch moves.
    let move_makes_contact_from_attacker = battle
        .side(attacker_side)
        .active_mon(attacker_slot as usize)
        .map(|a| crate::damage::move_makes_contact(&data::MOVES[move_id as usize], a))
        .unwrap_or(false);
    if ability_id == data::ability_id::ROUGHSKIN || ability_id == data::ability_id::IRONBARBS {
        if move_makes_contact_from_attacker {
            battle.ps_damage_event_with(rng, (attacker_side, attacker_slot));
            let attacker_alive_and_no_mg = battle
                .side(attacker_side)
                .active_mon(attacker_slot as usize)
                .is_some_and(|a| a.is_alive() && !has_magic_guard(a));
            if attacker_alive_and_no_mg {
                if let Some(a) = battle
                    .side_mut(attacker_side)
                    .active_mon_mut(attacker_slot as usize)
                {
                    let recoil = (a.stats.hp / 8).max(1);
                    a.current_hp = a.current_hp.saturating_sub(recoil);
                    if a.current_hp == 0 {
                        a.fainted = true;
                    }
                }
                battle.ps_note_hit_ko(attacker_side, attacker_slot);
                // Focus Band's onDamage rolls on this damage event too
                // (data/items.ts focusband). `p_damage` draws it for other
                // sources, but the battle's rng is lent to this call.
                battle.note_fx_damage_with(rng, attacker_side, attacker_slot);
                // roughskin / ironbarbs onDamagingHit: damage(..., source=target).
                if battle.plog() {
                    let of = battle.p_ident(target_side, target_slot);
                    // onDamagingHitOrder: 1 (data/abilities.ts roughskin, ironbarbs).
                    battle.p_sub(1);
                    battle.p_damage(attacker_side, attacker_slot, &format!("|[from] ability: {}|[of] {of}", crate::battle_protocol::ability_name(ability_id)));
                    battle.p_sub(3);
                }
            } else if battle.side(attacker_side).active_mon(attacker_slot as usize).is_some_and(|a| a.is_alive()) && battle.plog() {
                // magicguard onDamage names the ability it stops, on its holder
                // (data/abilities.ts magicguard).
                battle.p_sub(1);
                pmon!(battle, "-activate", target_side, target_slot, "|ability: {}", crate::battle_protocol::ability_name(ability_id));
                battle.p_sub(3);
            }
        } else if battle.plog() {
            battle.p_sub(1);
            announce_pads(battle, move_id, (attacker_side, attacker_slot), (target_side, target_slot));
            battle.p_sub(3);
        }
    }
    // Contact-status abilities — Static (paralyze), Flame Body (burn),
    // Poison Point (poison). PS handlers all share the shape:
    //   onDamagingHit(damage, target, source, move) {
    //     if (this.checkMoveMakesContact(move, source, target)) {
    //       if (this.randomChance(3, 10)) source.trySetStatus(<status>);
    //     }
    //   }
    // 30% chance per contact hit. `trySetStatus` enforces the standard
    // status-immunity gates (already-statused / type immunity / Sub),
    // and Magic Guard / Substitute on the attacker block the status
    // landing for the same reasons damage doesn't tick. Cute Charm
    // (infatuate volatile) deferred — infatuation isn't modelled yet.
    let contact_status = match ability_id {
        data::ability_id::STATIC => Some(crate::pokemon::Status::Paralysis),
        data::ability_id::FLAMEBODY => Some(crate::pokemon::Status::Burn),
        data::ability_id::POISONPOINT => Some(crate::pokemon::Status::Poison),
        _ => None,
    };
    if let Some(status) = contact_status {
        if move_makes_contact_from_attacker {
            let attacker_alive = battle
                .side(attacker_side)
                .active_mon(attacker_slot as usize)
                .is_some_and(|a| a.is_alive());
            // The roll comes first even if Rocky Helmet already knocked out the
            // attacker; only trySetStatus needs it alive (data/abilities.ts flamebody).
            if proc_chance(battle, rng, (target_side, target_slot), ability_id, 3, 10) && attacker_alive {
                battle.p_status_fx(crate::protocol::StatusFx::Ability(ability_id, target_side as u8, target_slot));
                // Contact-ability status (Static/Flame Body/Poison Point):
                // the ABILITY HOLDER (the defender) is the source, so
                // Safeguard on the attacker's side vetoes it.
                battle.try_set_status_from_src(
                    attacker_side,
                    attacker_slot,
                    status,
                    target_side,
                    target_slot,
                );
            }
        }
    }
    // Spicy Spray (Pokémon Champions, Mega Scovillain) — "When the Pokémon
    // takes damage from a move, it burns the attacker."
    // (serebii.net/pokemonchampions/newabilities.shtml). Unlike Flame Body
    // this is NOT contact-gated and has no chance roll (always burns), so it
    // draws no RNG. It fires even when the holder faints from the hit (the
    // hook is still invoked on a KO hit), and — because `on_damaging_hit` runs
    // only on real HP damage to the holder — it naturally does not trigger
    // when the holder is behind a Substitute. The holder is the status source
    // (so the attacker's Safeguard vetoes it); `try_set_status_from` enforces
    // the usual immunity gates (Fire-type / already-statused / Sub on the
    // attacker). Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Spicy_Spray_(Ability)>.
    if ability_id == data::ability_id::SPICYSPRAY {
        // A Final Gambit user is at 0 HP by now (its damageCallback).
        let attacker_alive = move_id != data::move_id::FINALGAMBIT && battle
            .side(attacker_side)
            .active_mon(attacker_slot as usize)
            .is_some_and(|a| a.is_alive());
        if attacker_alive {
            battle.p_status_fx(crate::protocol::StatusFx::Ability(ability_id, target_side as u8, target_slot));
            battle.try_set_status_from_src(
                attacker_side,
                attacker_slot,
                crate::pokemon::Status::Burn,
                target_side,
                target_slot,
            );
        }
    }
    // Cute Charm — PS `data/abilities.ts:788` `onDamagingHit`:
    //   if (this.checkMoveMakesContact(move, source, target)) {
    //     if (this.randomChance(3, 10)) {
    //       source.addVolatile('attract', this.effectState.target);
    //     }
    //   }
    // 30% chance on a CONTACT hit received to infatuate the attacker, with
    // the Cute Charm holder as the Attract source. Same RNG-draw shape as
    // the Static / Flame Body / Poison Point 30%-on-contact block above —
    // the draw fires whenever the contact gate passes (load-bearing for
    // PsGen5 PRNG alignment). The Attract `addVolatile` is then gated by
    // the standard infatuation rules (opposite non-genderless genders,
    // Oblivious-immune, not already attracted) exactly as the Attract move
    // applies them. Clefable / Wigglytuff signature. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Cute_Charm_(Ability)>.
    if ability_id == data::ability_id::CUTECHARM && move_makes_contact_from_attacker {
        let attacker_alive = battle
            .side(attacker_side)
            .active_mon(attacker_slot as usize)
            .is_some_and(|a| a.is_alive());
        // The roll comes first, a fainted attacker included (data/abilities.ts
        // cutecharm onDamagingHit): Rocky Helmet may have just knocked it out.
        if proc_chance(battle, rng, (target_side, target_slot), ability_id, 3, 10) && attacker_alive {
            // Gender gate: opposite, non-genderless (M↔F). Source = the
            // Cute Charm holder; target of infatuation = the attacker.
            let holder_gender = battle
                .side(target_side)
                .active_mon(target_slot as usize)
                .map(|m| m.gender);
            let attacker_gender = battle
                .side(attacker_side)
                .active_mon(attacker_slot as usize)
                .map(|m| m.gender);
            let opposite = matches!(
                (holder_gender, attacker_gender),
                (Some(data::Gender::Male), Some(data::Gender::Female))
                    | (Some(data::Gender::Female), Some(data::Gender::Male))
            );
            // Oblivious on the attacker blocks infatuation (PS onTryHit
            // -immune); a no-op if already attracted (PS volatileStatus add).
            let attacker_immune = battle
                .side(attacker_side)
                .active_mon(attacker_slot as usize)
                .is_some_and(|a| {
                    a.effective_ability_id() == data::ability_id::OBLIVIOUS || a.is_attracted()
                });
            // Aroma Veil — the would-be-infatuated attacker (or a partner on
            // its side) being immune vetoes the Attract. PS
            // `data/abilities.ts:234` `onAllyTryAddVolatile` blocks the
            // `attract` volatile from any source, so a Cute Charm-induced
            // infatuation is blocked too, unless the active move ignores the
            // veil's ability (`side_has_aroma_veil`).
            let aroma_veil_protects = battle.side_has_aroma_veil(attacker_side);
            if opposite && !attacker_immune && !aroma_veil_protects {
                // Holder = the infatuated attacker; source = the Cute Charm
                // holder. `apply_infatuation` folds in the Destiny Knot mirror
                // (a Destiny-Knot-holding attacker reflects back onto the
                // Cute Charm mon).
                battle.apply_infatuation(attacker_side, attacker_slot, target_side, target_slot, true);
            }
        }
    }
    // Cursed Body — PS `data/abilities.ts:774` `onDamagingHit`:
    //   if (source.volatiles['disable']) return;
    //   if (!move.isMax && !move.flags['futuremove'] && move.id !== 'struggle') {
    //     if (this.randomChance(3, 10)) {
    //       source.addVolatile('disable', this.effectState.target);
    //     }
    //   }
    // 30% chance on ANY damaging hit received (no contact requirement) to
    // Disable the move the attacker just used. Same RNG-draw shape as the
    // 30%-on-contact block above — a single percent_1_100 draw, fired once
    // the eligibility gates pass, keeping the PsGen5 golden harness aligned.
    // Gates: the attacker isn't already Disabled, and the move isn't
    // Struggle (Max moves / future moves aren't modelled, so those PS
    // exclusions are vacuous here). Disable lands on the attacker's move
    // SLOT with effective duration 4 — PS's `duration: 5` condition
    // decrements its first turn because the attacker is the active mon
    // mid-move (`activeMove` set, not external). Gengar / Froslass HA.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Cursed_Body_(Ability)>.
    if ability_id == data::ability_id::CURSEDBODY {
        let attacker_eligible = battle
            .side(attacker_side)
            .active_mon(attacker_slot as usize)
            .is_some_and(|a| a.disabled_move_slot() == 255);
        // Aroma Veil — the would-be-disabled attacker (or a partner on its
        // side) being immune vetoes the Disable. PS `data/abilities.ts:234`
        // `onAllyTryAddVolatile` returns null for any effect type, so
        // Cursed Body (an ability, not a move) is blocked too, unless the
        // active move ignores the veil's ability. The 30% RNG draw still fires for PsGen5 PRNG alignment.
        let aroma_veil_protects = battle.side_has_aroma_veil(attacker_side);
        if attacker_eligible
            && move_id != data::move_id::STRUGGLE
            // data/abilities.ts cursedbody: !move.flags['futuremove'].
            && !matches!(move_id, data::move_id::FUTURESIGHT | data::move_id::DOOMDESIRE)
            && proc_chance(battle, rng, (target_side, target_slot), ability_id, 3, 10)
            && !aroma_veil_protects
            // addVolatile does nothing for a source at 0 HP, after the roll
            // (sim/pokemon.ts addVolatile): Misty Explosion, a Rocky Helmet KO.
            && (battle.side(attacker_side).active_mon(attacker_slot as usize).is_some_and(|a| a.is_alive())
                || battle.destiny_bond_downed & (1 << (attacker_side as u8 * 2 + attacker_slot.min(1))) != 0)
        {
            // The disabled slot is the attacker's move-array index that
            // holds its `lastMove` (sim/battle-actions.ts runMove moveUsed): the
            // move it selected, so the caller when the hit came from a called
            // move. disable onStart fails when that slot is out of PP
            // (data/moves.ts disable).
            let caller = if battle.dancing { battle.dancer_last } else { battle.called_from };
            let saved3 = battle.called_saved3;
            let last = battle
                .side(attacker_side)
                .active_mon(attacker_slot as usize)
                .and_then(|a| {
                    if caller == u16::MAX && !battle.dancing {
                        a.moves.iter().position(|&mid| mid == move_id).map(|i| (i, a.pp[i]))
                    } else if let Some(i) = a.moves[..3].iter().position(|&mid| mid == caller) {
                        Some((i, a.pp[i]))
                    } else if saved3.0 == caller {
                        Some((3, saved3.1))
                    } else {
                        None
                    }
                });
            let move_id = if caller == u16::MAX { move_id } else { caller };
            let move_slot = match last {
                Some((_, 0)) => None,
                Some((i, _)) => Some(i),
                None => None,
            };
            if let Some(slot) = move_slot {
                if let Some(a) = battle
                    .side_mut(attacker_side)
                    .active_mon_mut(attacker_slot as usize)
                {
                    a.set_disable(4, slot as u8);
                }
                // disable onStart with Cursed Body as the effect (data/moves.ts disable).
                if battle.plog() {
                    let of = battle.p_ident(target_side, target_slot);
                    pmon!(battle, "-start", attacker_side, attacker_slot, "|Disable|{}|[from] ability: Cursed Body|[of] {of}", crate::battle_protocol::move_name(move_id));
                }
            }
        }
    }
    // Effect Spore — PS data/abilities.ts:effectspore. On contact hit
    // (and attacker passes powder-immunity gates), single `random(100)`
    // roll: 0-10 → sleep, 11-20 → par, 21-29 → poison, 30+ → nothing.
    // The draw fires regardless of outcome (load-bearing for PsGen5
    // PRNG alignment).
    //
    // Powder immunity gates: Grass-types, Overcoat, Safety Goggles.
    // PS source uses `runStatusImmunity('powder')` — we approximate by
    // skipping Grass-type attackers. Overcoat/Safety Goggles deferred.
    if ability_id == data::ability_id::EFFECTSPORE {
        if move_makes_contact_from_attacker {
            // source.runStatusImmunity('powder'): not fainted, not Grass, no Overcoat or
            // Safety Goggles. An already-statused source still rolls
            // (data/abilities.ts effectspore), and so does one a Rocky Helmet just
            // KO'd: `fainted` is only set in faintMessages (sim/pokemon.ts).
            let attacker_present = battle.side(attacker_side).active_mon(attacker_slot as usize).is_some();
            let attacker_alive = battle
                .side(attacker_side)
                .active_mon(attacker_slot as usize)
                .is_some_and(|a| a.is_alive());
            if attacker_present && !battle.target_is_powder_immune(attacker_side, attacker_slot) {
                // PS uses `random(100)` returning 0..=99. Our percent_1_100
                // returns 1..=100. Translate: r in 1..=11 → slp, 12..=21
                // → par, 22..=30 → psn (matches PS's `< 11`, `< 21`, `< 30`
                // boundaries plus the +1 offset).
                let turn = battle.turn() + 1;
                let r = rng.ability_random(turn, holder_ref((target_side, target_slot)), ability_id, 100);
                let to_apply = if r < 11 {
                    Some(crate::pokemon::Status::Sleep)
                } else if r < 21 {
                    Some(crate::pokemon::Status::Paralysis)
                } else if r < 30 {
                    Some(crate::pokemon::Status::Poison)
                } else {
                    None
                };
                if let Some(s) = to_apply.filter(|_| attacker_alive) {
                    battle.p_status_fx(crate::protocol::StatusFx::Ability(ability_id, target_side as u8, target_slot));
                    // Effect Spore: the holder (defender) is the source, so
                    // Safeguard on the attacker's side vetoes it.
                    battle.with_rng_installed(rng, |b| {
                        b.try_set_status_from_src(attacker_side, attacker_slot, s, target_side, target_slot)
                    });
                }
            }
        }
    }

    // Mummy / Lingering Aroma — PS data/abilities.ts:
    //   mummy:          on contact hit, source.setAbility('mummy')
    //   lingeringaroma: on contact hit, source.setAbility('lingeringaroma')
    // PS guards on: source !== target, source.ability !== replacement,
    // and source ability not in the un-replaceable list (Ability Shield,
    // Multitype, Disguise, Ice Face, Comatose, As One, Battle Bond, Gulp
    // Missile, Power Construct, RKS System, Schooling, Shields Down,
    // Stance Change, Zen Mode, Zero to Hero, plus mummy/lingeringaroma).
    // Coverage cut: we check alive + contact + "not already the same".
    // The permanent-ability list + Ability Shield gate are deferred.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Mummy_(Ability)>
    //             <https://bulbapedia.bulbagarden.net/wiki/Lingering_Aroma_(Ability)>.
    let mummy_replacement = match ability_id {
        data::ability_id::MUMMY => Some(data::ability_id::MUMMY),
        data::ability_id::LINGERINGAROMA => Some(data::ability_id::LINGERINGAROMA),
        _ => None,
    };
    if let Some(rep) = mummy_replacement {
        if move_makes_contact_from_attacker {
            let attacker_curr_id = battle
                .side(attacker_side)
                .active_mon(attacker_slot as usize)
                .map(current_ability)
                .unwrap_or(u16::MAX);
            // setAbility needs hp (sim/pokemon.ts setAbility): a Destiny Bond the
            // hit triggered hasn't knocked the attacker out yet in PS.
            let attacker_alive = battle
                .side(attacker_side)
                .active_mon(attacker_slot as usize)
                .is_some_and(|a| a.is_alive())
                || battle.destiny_bond_downed & (1 << (attacker_side as u8 * 2 + attacker_slot.min(1))) != 0;
            // Ability Shield on the attacker blocks Mummy / Lingering
            // Aroma from rewriting their ability — PS `onSetAbility`.
            let attacker_shielded = battle
                .side(attacker_side)
                .active_mon(attacker_slot as usize)
                .is_some_and(has_ability_shield);
            // mummy onDamagingHit: `sourceAbility.flags['cantsuppress']` keeps it.
            if attacker_alive
                && attacker_curr_id != u16::MAX
                && attacker_curr_id != rep
                && !attacker_shielded
                && !crate::battle::ps_cantsuppress(attacker_curr_id)
            {
                // setAbility's End of the old ability (data/abilities.ts supremeoverlord
                // onEnd, flashfire onEnd).
                battle.p_swap_end_lines(attacker_side, attacker_slot, attacker_curr_id);
                // ...and Cloud Nine / Air Lock's onEnd: eachEvent('WeatherChange')
                // inside the hit (data/abilities.ts cloudnine).
                #[cfg(feature = "ps-rng")]
                {
                    std::mem::swap(&mut battle.rng, rng);
                    battle.ps_weather_suppressor_end_in_hit(attacker_curr_id);
                    std::mem::swap(&mut battle.rng, rng);
                }
                // Illusion's onEnd: `replace` and `-end` ahead of the `-activate`
                // (data/abilities.ts illusion onEnd).
                if attacker_curr_id == data::ability_id::ILLUSION {
                    battle.p_illusion_break(attacker_side, attacker_slot);
                }
                let gas = attacker_curr_id == data::ability_id::NEUTRALIZINGGAS;
                if gas {
                    neutralizing_gas_end(battle, attacker_side, attacker_slot, false);
                }
                if let Some(a) = battle
                    .side_mut(attacker_side)
                    .active_mon_mut(attacker_slot as usize)
                {
                    a.ability_override = rep;
                    a.sync_ability();
                    a.protean_used = false;
                }
                if gas {
                    recompute_neutralizing_gas(battle);
                }
                battle.stamp_ability_order(attacker_side, attacker_slot);
                // setAbility from Mummy / Lingering Aroma (sim/pokemon.ts:1928-1931).
                if battle.plog() {
                    let src = battle.p_ident(attacker_side, attacker_slot);
                    pmon!(battle, "-activate", target_side, target_slot, "|ability: {}|{src}|[ability] {}", crate::battle_protocol::ability_name(rep), crate::battle_protocol::ability_name(attacker_curr_id));
                }
            } else if attacker_alive && attacker_shielded && attacker_curr_id != rep && !crate::battle::ps_cantsuppress(attacker_curr_id) {
                // abilityshield onSetAbility names the ability it stops (data/items.ts).
                pmon!(battle, "-ability", target_side, target_slot, "|{}", crate::battle_protocol::ability_name(rep));
                pmon!(battle, "-block", attacker_side, attacker_slot, "|item: Ability Shield");
            }
        } else if battle.plog() && attacker_side != target_side {
            // checkMoveMakesContact announces a foe's Protective Pads, once the
            // attacker's ability is one it could replace (data/abilities.ts mummy).
            let ab = battle.side(attacker_side).active_mon(attacker_slot as usize).map_or(u16::MAX, current_ability);
            if ab != u16::MAX && ab != rep && !crate::battle::ps_cantsuppress(ab) {
                announce_pads(battle, move_id, (attacker_side, attacker_slot), (target_side, target_slot));
            }
        }
    }

    // Wandering Spirit — PS data/abilities.ts:wanderingspirit. On a
    // contact hit, swap abilities between holder and attacker (unless
    // the attacker's ability is in the un-swappable list). Coverage
    // cut matches Mummy: alive + contact + ids both real + ids differ;
    // permanent-ability gate deferred. Runerigus signature.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Wandering_Spirit_(Ability)>.
    // The holder's onDamagingHit runs ahead of the attacker's onSourceDamagingHit
    // (Poison Touch, Toxic Chain): findEventHandlers lists the target's handlers
    // first and neither has an order (sim/battle.ts runEvent, compareLeftToRightOrder).
    if ability_id == data::ability_id::WANDERINGSPIRIT && move_makes_contact_from_attacker {
        // skillSwap checks `source.fainted`, which faintMessages sets after the
        // move: an attacker the holder's Rocky Helmet just knocked out still
        // swaps (sim/battle.ts skillSwap).
        let attacker_alive = battle
            .side(attacker_side)
            .active_mon(attacker_slot as usize)
            .is_some();
        let attacker_id = battle
            .side(attacker_side)
            .active_mon(attacker_slot as usize)
            .map(current_ability)
            .unwrap_or(u16::MAX);
        let target_id = battle
            .side(target_side)
            .active_mon(target_slot as usize)
            .map(current_ability)
            .unwrap_or(u16::MAX);
        // Ability Shield on either side cancels the swap — PS gates the
        // swap on both `onSetAbility` (attacker) and `onCopyAbility`
        // (target self).
        let attacker_shielded = battle
            .side(attacker_side)
            .active_mon(attacker_slot as usize)
            .is_some_and(has_ability_shield);
        let target_shielded = battle
            .side(target_side)
            .active_mon(target_slot as usize)
            .is_some_and(has_ability_shield);
        // wanderingspirit onDamagingHit: `source.getAbility().flags['failskillswap']`
        // leaves it alone (data/abilities.ts).
        if attacker_alive
            && attacker_id != u16::MAX
            && target_id != u16::MAX
            && !crate::battle::ability_fails_skill_swap(data::ABILITIES[attacker_id as usize].slug)
            && !((attacker_shielded || target_shielded)
                && battle.skill_swap_shielded((target_side, target_slot), (attacker_side, attacker_slot)))
        {
            if let Some(a) = battle
                .side_mut(attacker_side)
                .active_mon_mut(attacker_slot as usize)
            {
                a.ability_override = target_id;
                a.sync_ability();
                a.protean_used = false;
            }
            if let Some(t) = battle
                .side_mut(target_side)
                .active_mon_mut(target_slot as usize)
            {
                t.ability_override = attacker_id;
                t.sync_ability();
                t.protean_used = false;
            }
            battle.stamp_ability_order(attacker_side, attacker_slot);
            battle.stamp_ability_order(target_side, target_slot);
            battle.skill_swap_staleness((attacker_side, attacker_slot), (target_side, target_slot));
            // battle.skillSwap(source = attacker, target = holder)
            // (sim/battle.ts:1325-1332).
            if battle.plog() {
                let of = battle.p_ident(target_side, target_slot);
                if attacker_side == target_side {
                    pmon!(battle, "-activate", attacker_side, attacker_slot, "|Skill Swap|||[of] {of}");
                    battle.p_push("|-hint|Skill Swap does not announce the abilities of the Pokémon when used between allies.".to_string());
                } else {
                    pmon!(battle, "-activate", attacker_side, attacker_slot, "|Skill Swap|{}|{}|[of] {of}", crate::battle_protocol::ability_name(target_id), crate::battle_protocol::ability_name(attacker_id));
                }
            }
            // skillSwap's End for the lost abilities (sim/battle.ts skillSwap).
            battle.p_swap_end_lines(attacker_side, attacker_slot, attacker_id);
            // battle.skillSwap ends with singleEvent('Start') for each new ability.
            // The hit holds the PRNG: a Start that draws (Forewarn, Trace) needs it back.
            std::mem::swap(battle.rng_mut(), rng);
            #[cfg(feature = "ps-rng")]
            battle.ps_weather_suppressor_end_in_hit(attacker_id);
            // A holder the hit took to 0 HP has not fainted yet: Mimicry still retypes it.
            if battle.side(target_side).active_mon(target_slot as usize).is_some_and(|t| t.current_hp == 0) {
                start_at_zero_hp(battle, target_side, target_slot);
            } else {
                on_start(battle, target_side, target_slot);
            }
            on_start(battle, attacker_side, attacker_slot);
            std::mem::swap(battle.rng_mut(), rng);
            // The holder has the attacker's Berserk by the move's AfterMoveSecondary.
            if attacker_id == data::ability_id::BERSERK && target_alive && !sheer_force {
                berserk_after_move_secondary(battle, target_side, target_slot);
            }
        }
    }

    // Poison Touch — PS `data/abilities.ts:3325`:
    //   onSourceDamagingHit(damage, target, source, move) {
    //     if (target.hasAbility('shielddust') || target.hasItem('covertcloak')) return;
    //     if (this.checkMoveMakesContact(move, source, target)) {
    //       if (this.randomChance(3, 10)) target.trySetStatus('psn', source);
    //     }
    //   }
    // The ATTACKER holds Poison Touch and poisons the target on contact.
    // 30% chance. Mirror of Static's shape. Toxicroak signature.
    // Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Poison_Touch_(Ability)>.
    // PS (a5df8274) returns before the roll when the target has Shield Dust
    // or Covert Cloak, and rolls even when the hit knocked the target out
    // (trySetStatus then fails).
    let poison_touch_blocked = battle.side(target_side).active_mon(target_slot as usize).is_some_and(|t| {
        t.effective_ability_id() == data::ability_id::SHIELDDUST
            || matches!(t.effective_item_id(), data::item_id::COVERTCLOAK | data::item_id::PROTECTIVEPADS)
    });
    // checkMoveMakesContact gets (move, target, source) here: the Protective Pads
    // that count are the target's, not the user's (data/abilities.ts poisontouch,
    // sim/battle.ts checkMoveMakesContact).
    if attacker_ability_id == data::ability_id::POISONTOUCH
        && (move_makes_contact_from_attacker
            || (data::MOVES[move_id as usize].makes_contact
                && battle.side(attacker_side).active_mon(attacker_slot as usize)
                    .is_some_and(|a| a.effective_item_id() == data::item_id::PROTECTIVEPADS)))
        && !poison_touch_blocked
        && proc_chance(battle, rng, (attacker_side, attacker_slot), attacker_ability_id, 3, 10)
        && target_alive
    {
        battle.p_status_fx(crate::protocol::StatusFx::Ability(attacker_ability_id, attacker_side as u8, attacker_slot));
        // Poison Touch: the ATTACKER holds it and is the source, so
        // Safeguard on the target's side vetoes it.
        battle.try_set_status_from_src(
            target_side,
            target_slot,
            crate::pokemon::Status::Poison,
            attacker_side,
            attacker_slot,
        );
    }

    // Toxic Chain — PS `data/abilities.ts:5082`:
    //   onSourceDamagingHit(damage, target, source, move) {
    //     // Despite not being a secondary, Shield Dust / Covert Cloak block it
    //     if (target.hasAbility('shielddust') || target.hasItem('covertcloak')) return;
    //     if (this.randomChance(3, 10)) target.trySetStatus('tox', source);
    //   }
    // The ATTACKER holds Toxic Chain; on ANY damaging hit (not contact-
    // gated, unlike Poison Touch) there is a 30% chance to badly-poison the
    // target. The Shield Dust ability / Covert Cloak item on the target
    // block the effect, and — per PS's `return` before `randomChance` — also
    // suppress the RNG draw entirely. One draw per unblocked hit keeps the
    // oracle stream aligned. Gliscor / Pecharunt signature.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Toxic_Chain_(Ability)>.
    if attacker_ability_id == data::ability_id::TOXICCHAIN {
        let blocked = battle
            .side(target_side)
            .active_mon(target_slot as usize)
            .is_some_and(|m| {
                m.effective_ability_id() == data::ability_id::SHIELDDUST
                    || m.effective_item_id() == data::item_id::COVERTCLOAK
            });
        if !blocked && proc_chance(battle, rng, (attacker_side, attacker_slot), attacker_ability_id, 3, 10) {
            battle.p_status_fx(crate::protocol::StatusFx::Ability(attacker_ability_id, attacker_side as u8, attacker_slot));
            battle.try_set_status_from_src(target_side, target_slot, crate::pokemon::Status::Toxic, attacker_side, attacker_slot);
        }
    }

    // Magician (data/abilities.ts magician onAfterMoveSecondarySelf) runs once the
    // move is over, after its recoil: see the move's closing steps in battle.rs.

}

/// berserk onAfterMoveSecondary (data/abilities.ts): +1 SpA when the move took
/// the holder from above half its HP to half or less.
/// [`berserk_after_move_secondary`] for a multi-hit move: once after the
/// hits, on `move.totalDamage`.
pub(crate) fn berserk_after_multihit(battle: &mut Battle, ts: SideRef, tsl: u8, move_id: u16, a_side: SideRef, a_slot: u8, total: u16) {
    let sheer_force = !battle.champions && crate::damage::move_is_sheer_force_boosted(&data::MOVES[move_id as usize])
        && battle.side(a_side).active_mon(a_slot as usize).is_some_and(crate::damage::attacker_has_sheer_force);
    if sheer_force {
        return;
    }
    // Anger Shell waits for the last hit and reads the total too (data/abilities.ts angershell).
    future_hit_after_move_secondary(battle, ts, tsl, total);
}

/// A Future Sight / Doom Desire hit's AfterMoveSecondary: futuremove onEnd runs
/// trySpreadMoveHit, so Berserk and Anger Shell check the hit's damage like any
/// move's (data/conditions.ts futuremove, data/abilities.ts berserk, angershell).
pub(crate) fn future_hit_after_move_secondary(battle: &mut Battle, ts: SideRef, tsl: u8, dmg: u16) {
    let Some(t) = battle.side(ts).active_mon(tsl as usize).filter(|t| t.is_alive()) else { return };
    match t.effective_ability_id() {
        data::ability_id::BERSERK => berserk_check(battle, ts, tsl, dmg as u32),
        data::ability_id::ANGERSHELL => {
            let half = t.stats.hp / 2;
            if dmg > 0 && t.current_hp <= half && t.current_hp + dmg > half && !foes_all_down(battle, ts) {
                battle.p_boost_fx(crate::protocol::BoostFx::Ability(data::ability_id::ANGERSHELL));
                battle.apply_boosts(ts, tsl, &[(0, 1), (2, 1), (4, 1), (1, -1), (3, -1)], ts, tsl);
            }
        }
        _ => {}
    }
}

fn berserk_after_move_secondary(battle: &mut Battle, target_side: SideRef, target_slot: u8) {
    let dmg = battle.side(target_side).active_mon(target_slot as usize).map_or(0, |t| t.last_damage_taken as u32);
    berserk_check(battle, target_side, target_slot, dmg);
}

/// `!target.side.foePokemonLeft()` at a move's AfterMoveSecondary: the hit
/// loop's resolveFaints already took every foe down, so boost() returns false
/// before the ability announces (sim/battle.ts boost).
///
/// A user its own recoil took down after that still counts (sim/battle.ts faintMessages).
pub(crate) fn foes_all_down(battle: &Battle, side: SideRef) -> bool {
    battle.side(side.opposing()).team.iter().all(|m| !m.is_alive())
        // One behind in the faint queue isn't counted out yet.
        && battle.faints_to_come >> (side.opposing() as u8 * 2) & 3 == 0
        && !(battle.user_up_after_loop && battle.after_move_user.is_some_and(|u| u.0 != side))
}

/// The same for AfterMoveSecondary's boosts, which the engine applies in the holder's own hit: a spread move's later
/// targets are down by then.
fn foes_down_after_loop(battle: &Battle, side: SideRef) -> bool {
    let foe = battle.side(side.opposing());
    foes_all_down(battle, side)
        || foe.team.iter().enumerate().all(|(i, m)| {
            !m.is_alive() || (0..2u8).any(|s| foe.active.get(s as usize).is_some_and(|&a| a as usize == i) && battle.downed_by_spread(side.opposing(), s))
        })
}

fn berserk_check(battle: &mut Battle, target_side: SideRef, target_slot: u8, dmg: u32) {
    if foes_down_after_loop(battle, target_side) {
        return;
    }
    let Some(t) = battle.side(target_side).active_mon(target_slot as usize) else { return };
    let max = t.stats.hp as u32;
    let post = t.current_hp as u32;
    let pre = post + dmg;
    let half = max / 2;
    // Crossed the half line: pre > half AND post <= half.
    if pre > half && post <= half && dmg > 0 {
        battle.p_boost_fx(crate::protocol::BoostFx::Ability(data::ability_id::BERSERK));
        // berserk onAfterMoveSecondary: after the hit loop's Update.
        let saved = battle.p_key_save();
        battle.p_set_hit(255);
        battle.p_tag(crate::protocol::step::AFTER_SECONDARY, target_side, target_slot);
        if battle.side(target_side).active_mon(target_slot as usize).is_some_and(|m| m.item_id == data::item_id::EJECTBUTTON) {
            // ejectbutton onAfterMoveSecondaryPriority 2 (data/items.ts).
            battle.p_sub(15);
        }
        // Berserk self-boost (+1 SpA) on crossing 50%.
        battle.rises_at = crate::battle::RISES_LATE;
        battle.apply_boosts(target_side, target_slot, &[(2, 1)], target_side, target_slot);
        battle.rises_at = 0;
        battle.p_key_restore(saved);
    }
}

/// onAlly handlers include the user's own (sim/battle.ts findPokemonEventHandlers):
/// a recipient with Symbiosis too, slower than its donor, takes the item it just
/// got from itself and gives it back (data/abilities.ts symbiosis).
#[inline(never)]
fn symbiosis_to_self(battle: &mut Battle, side: SideRef, slot: u8, item: u16) {
    let own = battle.side(side).active_mon(slot as usize).is_some_and(|m| {
        m.is_alive() && m.item_id == item && m.effective_ability_id() == data::ability_id::SYMBIOSIS
    });
    if !own {
        return;
    }
    battle.p_air_balloon(side, slot);
    if battle.plog() {
        let of = battle.p_ident(side, slot);
        pmon!(battle, "-activate", side, slot, "|ability: Symbiosis|{}|[of] {of}", data::ITEMS[item as usize].name);
    }
}

/// Item-loss ability triggers. Call **once** at a point where the mon at
/// (`side`, `slot`) has just *used up* its held item (a berry eaten, an
/// herb / seed / Focus Sash consumed). Drives the two abilities that key
/// off "the item left":
///
/// * **Unburden** (PS `data/abilities.ts:unburden` `onAfterUseItem` /
///   `onTakeItem`): latch `unburden_active` on the holder so
///   [`crate::order::effective_speed`] doubles its Speed while itemless.
/// * **Symbiosis** (PS `data/abilities.ts:4829` `onAllyAfterUseItem`): a
///   partner holding Symbiosis with a spare item immediately hands that
///   item to the now-itemless mon (PS timing: right after the ally's item
///   is used). The donor giving its item away can itself trip its own
///   Unburden.
///
/// Heap-free — touches at most the holder and one ally slot.
pub fn on_item_consumed(battle: &mut Battle, side: SideRef, slot: u8) {
    // Unburden — latch on the mon that just lost its item.
    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        if m.is_alive() && m.effective_ability_id() == data::ability_id::UNBURDEN {
            m.unburden_active = true;
        }
    }
    // AfterUseItem sorts the holder's Unburden with its partner's Symbiosis
    // (sim/pokemon.ts useItem, data/abilities.ts unburden, symbiosis).
    #[cfg(feature = "ps-rng")]
    if battle.format().active_count() > 1 && battle.rng.is_ps() {
        let has = |s: u8, a: u16| battle.side(side).active_mon(s as usize).is_some_and(|m| m.is_alive() && current_ability(m) == a);
        if has(slot, data::ability_id::UNBURDEN)
            && has(slot ^ 1, data::ability_id::SYMBIOSIS)
            && battle.handler_speed(side, 0) == battle.handler_speed(side, 1)
        {
            let _ = battle.rng.ps_random_range("shuffle", 0, 2);
        }
    }
    // AfterUseItem sorts the Symbiosis of both partners by Speed.
    let both = battle.format().active_count() > 1
        && (0..2).all(|s| battle.side(side).active_mon(s).is_some_and(|m| m.is_alive() && m.effective_ability_id() == data::ability_id::SYMBIOSIS));
    #[allow(unused_mut)]
    let mut second_first = both && battle.handler_speed(side, 1) > battle.handler_speed(side, 0);
    #[cfg(feature = "ps-rng")]
    if both && battle.rng.is_ps() && battle.handler_speed(side, 1) == battle.handler_speed(side, 0) {
        second_first = battle.rng.ps_random_range("shuffle", 0, 2) == 1;
    }
    // Symbiosis only passes an item when the consumer now holds none.
    let needs_item = battle
        .side(side)
        .active_mon(slot as usize)
        .is_some_and(|m| m.is_alive() && m.item_id == u16::MAX);
    // Focus Sash and the Berries that halve a hit go in the damage itself, every other item once the spread move has
    // hit all its targets (sim/battle-actions.ts spreadMoveHit).
    let resist_berry = battle.side(side).active_mon(slot as usize).is_some_and(|m| crate::item::is_resist_berry(m.consumed_item));
    let in_damage = resist_berry
        || battle.side(side).active_mon(slot as usize).is_some_and(|m| m.consumed_item == data::item_id::FOCUSSASH);
    // symbiosis `if (pokemon.switchFlag) return` (data/abilities.ts): a U-turn's, not a Red Card's forceSwitchFlag.
    if !needs_item || battle.side(side).active_mon(slot as usize).is_some_and(|m| m.pending_self_switch()) {
        return;
    }
    let n = battle.format().active_count() as u8;
    for partner_slot in 0..n {
        if partner_slot == slot {
            continue;
        }
        // The donor's `takeItem` fails for its own Mega Stone (PS
        // data/abilities.ts:4841 symbiosis, items.ts mega stone onTakeItem).
        let (has_symbiosis, partner_item) =
            match battle.side(side).active_mon(partner_slot as usize) {
                // A partner this spread move also takes to 0 HP gives nothing once it is down
                // (sim/pokemon.ts alliesAndSelf).
                // A Berry that halves the hit goes in getDamage, before any target of the move
                // loses HP: the partner is still up.
                Some(p) if p.is_alive() && (in_damage || !battle.downed_by_spread(side, partner_slot))
                    || resist_berry && battle.downed_by_spread(side, partner_slot) => (
                    p.effective_ability_id() == data::ability_id::SYMBIOSIS && p.item_for(p).is_some(),
                    p.item_id,
                ),
                _ => (false, u16::MAX),
            };
        if has_symbiosis && partner_item != u16::MAX {
            // Donor parts with its own item (which can latch the donor's
            // Unburden, mirroring PS's `takeItem` → `onTakeItem`).
            if let Some(p) = battle.side_mut(side).active_mon_mut(partner_slot as usize) {
                p.item_id = u16::MAX;
                p.sync_item();
                p.sync_can_mega_evolve();
                if p.effective_ability_id() == data::ability_id::UNBURDEN {
                    p.unburden_active = true;
                }
            }
            battle.umbrella_end(side, partner_slot, partner_item);
            // symbiosis's singleEvent('TakeItem', myItem, ..., pokemon): the item's
            // onTakeItem against the recipient (a Mega Stone can't go to its own
            // species); the donor keeps it then.
            let accepts = match (battle.side(side).active_mon(slot as usize), battle.side(side).active_mon(partner_slot as usize)) {
                (Some(r), Some(donor)) => crate::item_take::allows(partner_item, r, donor),
                _ => false,
            };
            if !accepts {
                if let Some(p) = battle.side_mut(side).active_mon_mut(partner_slot as usize) {
                    p.item_id = partner_item;
                    p.sync_item();
                    p.sync_can_mega_evolve();
                }
                break;
            }
            // Recipient receives the donated item.
            if let Some(r) = battle.side_mut(side).active_mon_mut(slot as usize) {
                r.gain_item(partner_item);
            }
            // setItem runs the item's Start before Symbiosis prints its own line:
            // Air Balloon announces itself (sim/pokemon.ts setItem; data/items.ts
            // airballoon onStart; data/abilities.ts symbiosis).
            // A White Herb, a terrain seed, Room Service and Booster Energy are used at once.
            battle.gift_due |= 1 << (side as u8 * 2 + slot.min(1));
            crate::item::item_start(battle, side, slot);
            if battle.plog() {
                let of = battle.p_ident(side, slot);
                pmon!(battle, "-activate", side, partner_slot, "|ability: Symbiosis|{}|[of] {of}", data::ITEMS[partner_item as usize].name);
            }
            if both && (partner_slot == 1) == second_first {
                symbiosis_to_self(battle, side, slot, partner_item);
            }
            break;
        }
    }
}
