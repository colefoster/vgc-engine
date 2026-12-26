//! Held-item dispatch.
//!
//! Currently: Leftovers (top corpus item). Subsequent PRs add Sitrus
//! Berry (on-low-hp heal), Focus Sash (on-fatal-hit survive), Life Orb
//! (×1.3 damage, 10% recoil), Choice Band/Specs/Scarf, Assault Vest,
//! Black Sludge, Black Glasses, etc.

use crate::battle::Battle;
use crate::side::SideRef;
use vgc_engine_data as data;

/// True if any **active opposing** Pokémon has Unnerve in effect.
///
/// Unnerve is an aura/field effect: while ANY opposing active mon has it,
/// this side's Pokémon cannot eat their held Berries (PS suppresses the
/// eat via `onFoeTryEatItem` returning false). Uses
/// `effective_ability_id()` so ability suppression / Neutralizing Gas /
/// overrides correctly disable the aura. Heap-free — scans at most the
/// two opposing active slots.
///
/// PS `data/abilities.ts:unnerve` (line 5250):
/// ```text
/// unnerve: {
///   onStart(pokemon) { ... this.effectState.unnerved = true; },
///   onEnd() { this.effectState.unnerved = false; },
///   onFoeTryEatItem() { return !this.effectState.unnerved; },
/// }
/// ```
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Unnerve_(Ability)>.
#[inline]
pub fn foe_has_unnerve(battle: &Battle, side: SideRef) -> bool {
    let opp = side.opposing();
    let n = battle.format().active_count();
    (0..n).any(|s| {
        battle.unnerve_unstarted & (1 << (opp as u8 * 2 + s as u8)) == 0
            && battle
                .side(opp)
                .active_mon(s)
                .is_some_and(|m| {
                    m.is_alive() && crate::ability::unnerves(m.effective_ability_id())
                })
    })
}

/// Single gate every Berry-consumption site routes through. Returns
/// `false` when the holder's item is a Berry AND an opposing active mon
/// has Unnerve — in which case the eat must be suppressed. Non-Berry
/// items (Air Balloon, Focus Sash, Weakness Policy, booster orbs, …) are
/// never affected, so this only ever blocks actual Berries.
#[inline]
pub fn can_eat_berry(battle: &Battle, side: SideRef, item_id: u16) -> bool {
    if item_id == u16::MAX {
        return false;
    }
    if !data::ITEMS[item_id as usize].is_berry {
        return true;
    }
    !foe_has_unnerve(battle, side)
}

/// Type-resist berries — halve incoming damage of a specific type when the
/// hit is super-effective (Chilan halves any Normal hit regardless of
/// effectiveness). PS handler shape (one entry per berry):
///
/// ```text
/// chopleberry: onSourceModifyDamage(damage, source, target, move) {
///   if (move.type === 'Fighting' && target.getMoveHitData(move).typeMod > 0) {
///     if (target.eatItem()) return this.chainModify(0.5);
///   }
/// }
/// chilanberry: same shape, no SE gate.
/// ```
///
/// Consumed on use (item set to `u16::MAX`). Berry-resist halving applies
/// once per hit and runs before Substitute interception so the sub sees
/// the halved value too — matching PS's `onSourceModifyDamage`.
///
/// Returns `true` if a berry fired (caller should halve the damage value).
///
/// Currently only Chople Berry is wired (Fighting / SE). Other type-resist
/// berries follow in PR-289 via the same table.
///
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Type-resist_Berry>.
pub fn try_consume_type_resist_berry(
    battle: &mut Battle,
    target_side: SideRef,
    target_slot: u8,
    move_id: u16,
    move_type: u8,
    defender: &crate::pokemon::Pokemon,
    attacker: Option<(SideRef, u8)>,
) -> bool {
    if !holds_resist_berry(battle, target_side, target_slot) {
        return false;
    }
    let breaks_mold = battle.suppressed(target_side, target_slot);
    let category = attacker.map_or(battle.moves()[move_id as usize].category, |(s, sl)| battle.hit_category(s, sl, move_id));
    if !resist_berry_asks(battle, target_side, target_slot, move_id, move_type, defender, breaks_mold, category) {
        return false;
    }
    #[cfg(feature = "ps-rng")]
    if battle.rng_mut().is_ps() {
        battle.ps_try_eat_ties(target_side, target_slot);
    }
    if !resist_berry_allowed(battle, target_side, target_slot) {
        return false;
    }
    let item_id = match battle.side(target_side).active_mon(target_slot as usize) {
        Some(m) => m.effective_item_id(),
        None => return false,
    };
    // Consume the berry.
    if let Some(t) = battle.side_mut(target_side).active_mon_mut(target_slot as usize) {
        t.consume_item();
    }
    // eatItem's `[eat]` (sim/pokemon.ts:1783), then the berry's
    // onSourceModifyDamage `[weaken]` (data/items.ts occaberry et al.).
    battle.p_item_line("-enditem", target_side, target_slot, item_id, "|[eat]");
    // eatItem's runEvent('EatItem'), ahead of onEat's return (sim/pokemon.ts eatItem,
    // data/abilities.ts cheekpouch). The eat happens inside the attacker's
    // ModifyDamage event, so eatItem's source is the attacker and Cheek Pouch's
    // heal names it with `[of]` (sim/pokemon.ts eatItem, sim/battle.ts heal).
    on_eat_item_event(battle, target_side, target_slot, item_id, attacker);
    // eatItem ends with runEvent('AfterUseItem') (Symbiosis), before the berry's
    // own `[weaken]` line (sim/pokemon.ts eatItem).
    maybe_on_item_consumed(battle, target_side, target_slot, item_id);
    battle.p_item_line("-enditem", target_side, target_slot, item_id, "|[weaken]");
    true
}

/// The type-resist Berries and the type each halves.
const RESIST_BERRY_TYPES: [(u16, u8); 18] = [
    (data::item_id::OCCABERRY, 1), // Fire
    (data::item_id::PASSHOBERRY, 2), // Water
    (data::item_id::WACANBERRY, 3), // Electric
    (data::item_id::RINDOBERRY, 4), // Grass
    (data::item_id::YACHEBERRY, 5), // Ice
    (data::item_id::CHOPLEBERRY, 6), // Fighting
    (data::item_id::KEBIABERRY, 7), // Poison
    (data::item_id::SHUCABERRY, 8), // Ground
    (data::item_id::COBABERRY, 9), // Flying
    (data::item_id::PAYAPABERRY, 10), // Psychic
    (data::item_id::TANGABERRY, 11), // Bug
    (data::item_id::CHARTIBERRY, 12), // Rock
    (data::item_id::KASIBBERRY, 13), // Ghost
    (data::item_id::HABANBERRY, 14), // Dragon
    (data::item_id::COLBURBERRY, 15), // Dark
    (data::item_id::BABIRIBERRY, 16), // Steel
    (data::item_id::ROSELIBERRY, 17), // Fairy
    (data::item_id::CHILANBERRY, 0), // Normal
];

const RESIST_BERRIES: [u64; 16] = {
    let mut ids = [0; 18];
    let mut k = 0;
    while k < ids.len() {
        ids[k] = RESIST_BERRY_TYPES[k].0;
        k += 1;
    }
    id_mask(ids)
};

/// Berries with `onEat: false` (data/items.ts): fed by Fling, Bug Bite,
/// Pluck or Cud Chew, they set neither `ateBerry` nor off EatItem.
const NO_ON_EAT: [u64; 16] = id_mask([
    data::item_id::BELUEBERRY,
    data::item_id::BLUKBERRY,
    data::item_id::CORNNBERRY,
    data::item_id::DURINBERRY,
    data::item_id::GREPABERRY,
    data::item_id::HONDEWBERRY,
    data::item_id::KELPSYBERRY,
    data::item_id::MAGOSTBERRY,
    data::item_id::NANABBERRY,
    data::item_id::NOMELBERRY,
    data::item_id::PAMTREBERRY,
    data::item_id::PINAPBERRY,
    data::item_id::POMEGBERRY,
    data::item_id::QUALOTBERRY,
    data::item_id::RABUTABERRY,
    data::item_id::RAZZBERRY,
    data::item_id::SPELONBERRY,
    data::item_id::TAMATOBERRY,
    data::item_id::WATMELBERRY,
    data::item_id::WEPEARBERRY,
]);

#[inline]
pub(crate) fn berry_has_on_eat(item_id: u16) -> bool {
    !in_mask(&NO_ON_EAT, item_id)
}

#[inline]
pub(crate) fn is_resist_berry(item_id: u16) -> bool {
    in_mask(&RESIST_BERRIES, item_id)
}

/// The cheap test ahead of [`type_resist_berry_fires`].
#[inline]
pub(crate) fn holds_resist_berry(battle: &Battle, side: SideRef, slot: u8) -> bool {
    battle.side(side).active_mon(slot as usize).is_some_and(|m| is_resist_berry(m.effective_item_id()))
}

/// Whether the defender's type-resist berry fires on this hit (see
/// [`try_consume_type_resist_berry`]), without eating it. The damage calc
/// chains its ×0.5 into the ModifyDamage event.
///
/// `move_type` is the move's type after type-changing effects (the -ate
/// abilities, Liquid Voice, Weather Ball, Tera Blast ...: PS reads
/// `move.type` after onModifyType), and the super-effective gate is PS's
/// `getMoveHitData(move).typeMod > 0`: effectiveness against the
/// defender's current (Tera, Soak, Burn Up ...) types.
#[allow(clippy::too_many_arguments)]
pub fn type_resist_berry_fires(
    battle: &Battle,
    target_side: SideRef,
    target_slot: u8,
    move_id: u16,
    move_type: u8,
    defender: &crate::pokemon::Pokemon,
    breaks_mold: bool,
    category: u8,
) -> bool {
    resist_berry_allowed(battle, target_side, target_slot)
        && resist_berry_asks(battle, target_side, target_slot, move_id, move_type, defender, breaks_mold, category)
}

/// eatItem's TryEatItem lets the holder eat: no foe's Unnerve is in the way.
fn resist_berry_allowed(battle: &Battle, target_side: SideRef, target_slot: u8) -> bool {
    let item_id = match battle.side(target_side).active_mon(target_slot as usize) {
        Some(m) if m.is_alive() => m.effective_item_id(),
        _ => return false,
    };
    if !can_eat_berry(battle, target_side, item_id) {
        return false;
    }
    // A spread move's getSpreadDamage runs before any of its damage lands: an
    // Unnerve foe an earlier target's hit knocked out still has HP there
    // (sim/battle-actions.ts spreadMoveHit, data/abilities.ts unnerve).
    let opp = target_side.opposing();
    if data::ITEMS[item_id as usize].is_berry
        && (0..battle.format().active_count()).any(|s| {
            battle.spread_hit_before & (1 << (opp as u8 * 2 + s as u8)) != 0
                && battle.unnerve_unstarted & (1 << (opp as u8 * 2 + s as u8)) == 0
                && battle.side(opp).active_mon(s).is_some_and(|m| m.current_hp == 0 && crate::ability::unnerves(m.effective_ability_id()))
        })
    {
        return false;
    }
    true
}

/// The hit is one the holder's resist Berry calls eatItem for, Unnerve or not.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resist_berry_asks(
    battle: &Battle,
    target_side: SideRef,
    target_slot: u8,
    move_id: u16,
    move_type: u8,
    defender: &crate::pokemon::Pokemon,
    breaks_mold: bool,
    category: u8,
) -> bool {
    let item_id = match battle.side(target_side).active_mon(target_slot as usize) {
        Some(m) if m.is_alive() => m.effective_item_id(),
        _ => return false,
    };
    // (item id, type_code, requires_se). Type codes match
    // `vgc-engine-data` TYPE_NAMES — 0=Normal, 1=Fire, 2=Water, 3=Electric,
    // 4=Grass, 5=Ice, 6=Fighting, 7=Poison, 8=Ground, 9=Flying, 10=Psychic,
    // 11=Bug, 12=Rock, 13=Ghost, 14=Dragon, 15=Dark, 16=Steel, 17=Fairy.
    // Table covers every gen-9 type-resist berry. Chilan halves any
    // Normal hit regardless of effectiveness (`requires_se`); every other berry requires the hit to be super-effective.
    // Type codes match `vgc-engine-data` TYPE_NAMES.
    let Some(&(_, type_code)) = RESIST_BERRY_TYPES.iter().find(|r| r.0 == item_id) else { return false };
    let requires_se = item_id != data::item_id::CHILANBERRY;
    if move_type != type_code {
        return false;
    }
    // struggle onModifyMove: `move.type = '???'` (data/moves.ts).
    if move_id == data::move_id::STRUGGLE {
        return false;
    }
    if requires_se {
        // An intact Disguise's onEffectiveness makes typeMod 0 (data/abilities.ts disguise).
        if !breaks_mold
            && defender.intact_shield_forme(category)
        {
            return false;
        }
        // Tera Shell makes the hit resisted (data/abilities.ts terashell onEffectiveness).
        if !breaks_mold
            && defender.species_id == data::species_id::TERAPAGOSTERASTAL
            && defender.effective_ability_id() == data::ability_id::TERASHELL
            && (defender.current_hp >= defender.stats.hp || battle.hit_shelled)
        {
            return false;
        }
        use crate::damage::TypeEff;
        let mut eff = crate::damage::effectiveness_for_move_type(move_id, move_type, defender);
        // A Normal or Fighting hit that lands on a Ghost went past the immunity
        // (Scrappy, Mind's Eye, Foresight): typeMod sums the other types, the
        // Ghost entry counting 0 (sim/pokemon.ts runEffectiveness, sim/dex.ts
        // getEffectiveness).
        if eff == TypeEff::Immune {
            eff = crate::damage::effectiveness_inner(move_id, move_type, defender, true);
        }
        if crate::damage::delta_stream_applies(battle.effective_weather(), battle.champions, move_id, move_type, defender) {
            eff = eff.step_down();
        }
        if !matches!(eff, TypeEff::DoubleX | TypeEff::QuadrupleX | TypeEff::OctupleX) {
            return false;
        }
    }
    true
}

/// Called on the *defender* immediately before a damaging hit's HP is
/// applied. Returning a damage override (`Some(new_dmg)`) replaces the
/// caller's damage value; returning `None` leaves it unchanged.
///
/// Focus Sash: when a fatal hit would land on a full-HP holder, cap
/// damage so the mon survives with 1 HP, and consume the item.
///
/// Focus Band: 10% chance to survive any otherwise-lethal hit at 1 HP —
/// no full-HP gate, and the item is NOT consumed (persists across hits).
///
/// `rng` draws the Focus Band proc (PS `randomChance(1, 10)`). Both
/// checks run on `Move`-source damage only; the engine's damage path
/// only calls this hook for move damage, so the `effect.effectType ===
/// 'Move'` gate is implicit.
pub fn on_before_damage(
    battle: &mut Battle,
    side: SideRef,
    slot: u8,
    incoming: u16,
    rng: &mut crate::rng::Rng,
) -> Option<u16> {
    let item_id = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => m.effective_item_id(),
        _ => return None,
    };
    if item_id == data::item_id::FOCUSSASH {
        let (max, current) = match battle.side(side).active_mon(slot as usize) {
            Some(m) => (m.stats.hp, m.current_hp),
            None => return None,
        };
        if current == max && incoming >= current {
            // Survive on 1 HP; consume the sash.
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                m.consume_item();
            }
            battle.p_item_line("-enditem", side, slot, item_id, "");
            maybe_on_item_consumed(battle, side, slot, item_id);
            return Some(current - 1);
        }
    }
    // Focus Band — PS `data/items.ts:focusband` (line 2248):
    //   onDamagePriority: -40,
    //   onDamage(damage, target, source, effect) {
    //     if (this.randomChance(1, 10) && damage >= target.hp &&
    //         effect && effect.effectType === 'Move') {
    //       this.add('-activate', target, 'item: Focus Band');
    //       return target.hp - 1;
    //     }
    //   }
    // 10% chance to survive an otherwise-lethal Move hit at 1 HP. No
    // full-HP requirement (unlike Focus Sash) and NOT consumed — Focus
    // Band can save the holder repeatedly. Priority -40 means it resolves
    // after Sturdy and Focus Sash; the Sash branch above already returned
    // when it fired, so Band only rolls when Sash didn't (PS's ordering).
    // PS's `onDamage` fires on EVERY move-damage instance to the holder
    // and evaluates `this.randomChance(1, 10) && damage >= target.hp`.
    // Because `&&` short-circuits with the chance as the FIRST operand,
    // PS draws `randomChance(1, 10)` once per damaging hit (lethal or
    // not), THEN checks lethality. We mirror that draw order exactly:
    // draw on any non-zero move-damage hit so the PsGen5 stream stays
    // aligned, then apply the 1-HP save only when the hit is lethal.
    // `randomChance(1, 10)` ≡ `random(10) < 1` ≡ `range(10) == 0` —
    // bit-exact under PsGen5.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Focus_Band>.
    if item_id == data::item_id::FOCUSBAND {
        let current = match battle.side(side).active_mon(slot as usize) {
            Some(m) => m.current_hp,
            None => return None,
        };
        // Only meaningful on a damaging hit (PS `onDamage` runs when
        // damage > 0). `incoming == 0` hits don't reach the draw.
        if incoming > 0 && current > 0 {
            // spreadDamage applies damage after getSpreadDamage has rolled every
            // target (sim/battle-actions.ts spreadMoveHit), so this draw sorts
            // after all of the move's damage rolls.
            #[cfg(feature = "ps-rng")]
            let proc = if rng.is_ps() { rng.ps_random_range("focusband", 0, 10) == 0 } else { rng.range_is_zero(10) };
            #[cfg(not(feature = "ps-rng"))]
            let proc = rng.range_is_zero(10);
            if proc && incoming >= current {
                pmon!(battle, "-activate", side, slot, "|item: Focus Band");
                return Some(current - 1);
            }
        }
    }
    None
}

/// Called on the *defender* immediately after damage is applied. Used
/// by HP-trigger items like Sitrus Berry (heal at ≤50%) and Air Balloon
/// (already burst in on_before_damage, but this hook supports e.g.
/// Weakness Policy +2 atk/spa on SE hits in a future PR).
pub fn on_after_damage(
    battle: &mut Battle,
    side: SideRef,
    slot: u8,
    rng: &mut crate::rng::Rng,
) {
    if battle.side(side).active_mon(slot as usize).map_or(true, update_idle) {
        return;
    }
    // trace onUpdate: still seeking a foe to copy (data/abilities.ts trace),
    // once its Start has run.
    // Beside a Gulp Missile it samples with the Update's other draws (`trace_seek`).
    if battle.unnerve_unstarted & (1 << (side as u8 * 2 + slot.min(1))) == 0
        && !(trace_seeks_with_ties(rng) && battle.side(side.opposing()).any_active(|m| m.effective_ability_id() == data::ability_id::GULPMISSILE))
        && battle.side(side).active_mon(slot as usize).is_some_and(|m| m.is_alive() && m.effective_ability_id() == data::ability_id::TRACE && !crate::ability::has_ability_shield(m) && !m.trace_stopped)
    {
        // Its `sample` comes from the battle's stream, lent to this Update.
        std::mem::swap(battle.rng_mut(), rng);
        crate::ability::trace_update(battle, side, slot);
        std::mem::swap(battle.rng_mut(), rng);
    }
    hp_berries_on_update(battle, side, slot, rng);
    // The Update before runSwitch sees no new status on a newcomer: the engine has
    // applied the hazards, whose handlers PS runs in runSwitch (sim/battle-actions.ts).
    if battle.unnerve_unstarted & (1 << (side as u8 * 2 + slot.min(1))) == 0 {
        on_update_cures(battle, side, slot);
    }
}

/// A bitset of ids, for handlers that every active asks about after every hit.
pub(crate) const fn id_mask<const N: usize>(ids: [u16; N]) -> [u64; 16] {
    let mut mask = [0u64; 16];
    let mut k = 0;
    while k < N {
        // Out of range fails the build.
        mask[(ids[k] >> 6) as usize] |= 1 << (ids[k] & 63);
        k += 1;
    }
    mask
}

/// `u16::MAX` (none) reads bit 1023, which no id has: every table is shorter.
#[inline]
pub(crate) fn in_mask(mask: &[u64; 16], id: u16) -> bool {
    const { assert!(data::ITEMS.len() < 1023 && data::ABILITIES.len() < 1023 && data::MOVES.len() < 1023) };
    debug_assert!(id < 1024 || id == u16::MAX);
    mask[(id >> 6 & 15) as usize] >> (id & 63) & 1 != 0
}

/// The items `hp_berries_on_update` acts on.
const HP_BERRIES: [u64; 16] = id_mask([
    data::item_id::SITRUSBERRY,
    data::item_id::ORANBERRY,
    data::item_id::FIGYBERRY,
    data::item_id::WIKIBERRY,
    data::item_id::MAGOBERRY,
    data::item_id::AGUAVBERRY,
    data::item_id::IAPAPABERRY,
    data::item_id::LIECHIBERRY,
    data::item_id::GANLONBERRY,
    data::item_id::PETAYABERRY,
    data::item_id::APICOTBERRY,
    data::item_id::SALACBERRY,
    data::item_id::LANSATBERRY,
    data::item_id::STARFBERRY,
]);

/// The items `on_update_cures` acts on.
const UPDATE_CURE_ITEMS: [u64; 16] = id_mask([
    data::item_id::LEPPABERRY,
    data::item_id::CHERIBERRY,
    data::item_id::CHESTOBERRY,
    data::item_id::PECHABERRY,
    data::item_id::RAWSTBERRY,
    data::item_id::ASPEARBERRY,
    data::item_id::LUMBERRY,
    data::item_id::PERSIMBERRY,
    data::item_id::MENTALHERB,
    data::item_id::BOOSTERENERGY,
]);

/// The abilities `on_update_cures` acts on.
const UPDATE_CURE_ABILITIES: [u64; 16] = id_mask([
    data::ability_id::IMMUNITY,
    data::ability_id::PASTELVEIL,
    data::ability_id::INSOMNIA,
    data::ability_id::VITALSPIRIT,
    data::ability_id::LIMBER,
    data::ability_id::MAGMAARMOR,
    data::ability_id::THERMALEXCHANGE,
    data::ability_id::WATERBUBBLE,
    data::ability_id::WATERVEIL,
    data::ability_id::OWNTEMPO,
    data::ability_id::OBLIVIOUS,
]);

/// Either Update item set: one lookup rejects every other item.
const UPDATE_ITEMS: [u64; 16] = {
    let mut mask = [0u64; 16];
    let mut k = 0;
    while k < 16 {
        mask[k] = HP_BERRIES[k] | UPDATE_CURE_ITEMS[k];
        k += 1;
    }
    mask
};

/// The abilities that keep a mon's Update busy: the cures and Trace.
const UPDATE_ABILITIES: [u64; 16] = {
    let mut mask = UPDATE_CURE_ABILITIES;
    let t = data::ability_id::TRACE;
    mask[(t >> 6) as usize] |= 1 << (t & 63);
    mask
};

/// The Update's ties are drawn from a Showdown stream.
#[inline]
fn trace_seeks_with_ties(rng: &crate::rng::Rng) -> bool {
    #[cfg(feature = "ps-rng")]
    return rng.is_ps();
    #[cfg(not(feature = "ps-rng"))]
    {
        let _ = rng;
        false
    }
}

/// `on_after_damage` has nothing to do for this mon. It runs for every active
/// after every action and hit. The HP berries eat at half HP at most (a quarter,
/// or a half with Gluttony); the rest of eachEvent('Update') is `on_update_cures`.
#[inline(always)]
pub(crate) fn update_idle(m: &crate::pokemon::Pokemon) -> bool {
    let item = m.item_id;
    if in_mask(&UPDATE_ITEMS, item) && (in_mask(&UPDATE_CURE_ITEMS, item) || m.current_hp * 2 <= m.stats.hp) {
        return false;
    }
    !in_mask(&UPDATE_ABILITIES, m.effective_ability_id())
}

/// The Berries whose onEat may draw: Starf's pick, and the confusion of a disliked flavor
/// (data/items.ts starfberry, figyberry).
#[cfg(feature = "ps-rng")]
pub(crate) const DRAWING_BERRIES: [u64; 16] = id_mask([
    data::item_id::STARFBERRY,
    data::item_id::FIGYBERRY,
    data::item_id::WIKIBERRY,
    data::item_id::MAGOBERRY,
    data::item_id::AGUAVBERRY,
    data::item_id::IAPAPABERRY,
]);

/// One the next Update may eat, by its holder's HP alone.
#[cfg(feature = "ps-rng")]
pub(crate) fn drawing_berry_due(m: &crate::pokemon::Pokemon) -> bool {
    in_mask(&DRAWING_BERRIES, m.item_id) && m.is_alive() && in_a_pinch(m)
}

/// The holder's Berry calls eatItem at this Update: an HP Berry in range, a cure with
/// something to cure, a Leppa Berry with a move out of PP (data/items.ts onUpdate).
#[cfg(feature = "ps-rng")]
pub(crate) fn berry_asks_at_update(m: &crate::pokemon::Pokemon) -> bool {
    use crate::pokemon::Status;
    use data::item_id as I;
    let confused = m.volatiles.has(crate::pokemon::VolatileKind::Confusion);
    match m.effective_item_id() {
        I::SITRUSBERRY | I::ORANBERRY => m.current_hp * 2 <= m.stats.hp,
        I::CHERIBERRY => m.status == Status::Paralysis,
        I::CHESTOBERRY => m.status == Status::Sleep,
        I::PECHABERRY => matches!(m.status, Status::Poison | Status::Toxic),
        I::RAWSTBERRY => m.status == Status::Burn,
        I::ASPEARBERRY => m.status == Status::Freeze,
        I::LUMBERRY => m.status != Status::None || confused,
        I::PERSIMBERRY => confused,
        I::LEPPABERRY => m.moves.iter().zip(&m.pp).any(|(&id, &pp)| id != u16::MAX && pp == 0),
        // Micle Berry asks in the residual.
        I::MICLEBERRY => false,
        id => in_mask(&HP_BERRIES, id) && in_a_pinch(m),
    }
}

/// An HP berry its holder would eat at the next Update, by its HP alone.
#[inline]
pub(crate) fn hp_berry_due(m: &crate::pokemon::Pokemon) -> bool {
    in_mask(&HP_BERRIES, m.item_id) && m.current_hp * 2 <= m.stats.hp
}

/// ripen onChangeBoost doubles the stages a Berry gives (data/abilities.ts ripen).
/// <https://bulbapedia.bulbagarden.net/wiki/Ripen_(Ability)>.
fn ripened(battle: &Battle, side: SideRef, slot: u8) -> i8 {
    if battle.side(side).active_mon(slot as usize).is_some_and(|m| m.effective_ability_id() == data::ability_id::RIPEN) { 2 } else { 1 }
}

/// A Figy, Wiki, Mago, Aguav or Iapapa Berry's onEat, after its heal: confuses an
/// eater whose nature lowers the stat of the flavor (data/items.ts figyberry et al.).
/// <https://bulbapedia.bulbagarden.net/wiki/Figy_Berry>.
#[inline(never)]
fn disliked_berry(battle: &mut Battle, side: SideRef, slot: u8, berry_id: u16, of: Option<(SideRef, u8)>) {
    use crate::pokemon::Stat;
    let stat = match berry_id {
        data::item_id::FIGYBERRY => Stat::Atk,
        data::item_id::WIKIBERRY => Stat::Spa,
        data::item_id::MAGOBERRY => Stat::Spe,
        data::item_id::AGUAVBERRY => Stat::Spd,
        _ => Stat::Def,
    };
    if battle.side(side).active_mon(slot as usize)
        .is_some_and(|m| m.is_alive() && crate::pokemon::nature_by_id(m.nature_id).minus == Some(stat))
    {
        battle.confuse_from_berry(side, slot, of);
    }
}

/// Lansat Berry's onEat: addVolatile('focusenergy'), refused when it is up already
/// or under Dragon Cheer (data/items.ts lansatberry, data/moves.ts focusenergy).
/// <https://bulbapedia.bulbagarden.net/wiki/Lansat_Berry>.
#[inline(never)]
fn berry_focus_energy(battle: &mut Battle, side: SideRef, slot: u8) {
    use crate::pokemon::VolatileKind as V;
    if !battle.side(side).active_mon(slot as usize).is_some_and(|m| m.volatiles.has(V::FocusEnergy)) {
        battle.ps_try_add_volatile_ties((side, slot), (side, slot));
    }
    let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) else { return };
    if !m.is_alive() || m.volatiles.has(V::FocusEnergy) || m.volatiles.has(V::DragonCheer) {
        return;
    }
    let _ = m.volatiles.add(crate::pokemon::Volatile { kind: V::FocusEnergy, turns_remaining: 0, payload: 0 });
    m.crit_stage_volatile = m.crit_stage_volatile.saturating_add(2);
    pmon!(battle, "-start", side, slot, "|move: Focus Energy");
}

/// Runs `f`, whose events' sorts belong to the hit loop's Update, after every target of a spread move
/// (sim/battle-actions.ts hitStepMoveHitLoop). `rng` is the battle's, lent out.
#[inline]
fn at_update_place(battle: &mut Battle, rng: &mut crate::rng::Rng, _side: SideRef, _slot: u8, f: impl FnOnce(&mut Battle, &mut crate::rng::Rng)) {
    #[cfg(feature = "ps-rng")]
    if rng.is_ps() {
        use crate::ps_rng::phase;
        let (step, first) = if battle.closing_update { (phase::LOOP_END, 1) } else { (phase::LOOP_UPDATE, 0) };
        let rank = (first + battle.ps_update_rank(_side, _slot)).min(7);
        let was = rng.ps_mut().map(|p| p.window_swap_force((step, rank)));
        f(battle, rng);
        if let (Some(p), Some(was)) = (rng.ps_mut(), was) {
            p.window_swap_force(was);
        }
        return;
    }
    f(battle, rng);
}

/// Micle Berry's two residual handlers, both without an order, so after every other
/// one: the volatile's duration (2, counted from the residual after it was eaten)
/// and the berry's own onResidual, which eats it in a pinch (data/items.ts
/// micleberry; sim/battle.ts fieldEvent).
/// <https://bulbapedia.bulbagarden.net/wiki/Micle_Berry>.
#[inline(never)]
pub(crate) fn micle_residual(battle: &mut Battle, side: SideRef, slot: u8) {
    let item_id = data::item_id::MICLEBERRY;
    let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) else { return };
    if m.micle_next_move {
        m.micle_turns = m.micle_turns.saturating_sub(1);
        m.micle_next_move = m.micle_turns > 0;
    }
    let bit = 1u8 << (side as u8 * 2 + slot.min(1));
    if battle.item_fresh & bit != 0 {
        battle.item_fresh &= !bit;
        return;
    }
    let Some(m) = battle.side(side).active_mon(slot as usize) else { return };
    if !m.is_alive() || m.effective_item_id() != item_id || !in_a_pinch(m) {
        return;
    }
    #[cfg(feature = "ps-rng")]
    if battle.rng_mut().is_ps() {
        battle.ps_try_eat_ties(side, slot);
    }
    if !can_eat_berry(battle, side, item_id) {
        return;
    }
    battle.p_res(255, 8, Some((side, slot)));
    battle.p_item_line("-enditem", side, slot, item_id, "|[eat]");
    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        m.consume_item();
        m.micle_next_move = true;
        m.micle_turns = 2;
    }
    after_berry_eaten(battle, side, slot, item_id);
    maybe_on_item_consumed(battle, side, slot, item_id);
}

/// The Micle volatile's onSourceAccuracy as the user's move checks accuracy: it
/// announces itself and goes, sure hits included (data/items.ts micleberry
/// condition; sim/battle-actions.ts hitStepAccuracy).
#[inline(never)]
pub(crate) fn use_up_micle(battle: &mut Battle, side: SideRef, slot: u8) {
    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        // removeVolatile does nothing at 0 HP: an Explosion's user keeps it for each target
        // (sim/pokemon.ts removeVolatile).
        if m.current_hp > 0 {
            m.micle_next_move = false;
            m.micle_turns = 0;
        }
    }
    pmon!(battle, "-enditem", side, slot, "|Micle Berry");
}

fn hp_berries_on_update(
    battle: &mut Battle,
    side: SideRef,
    slot: u8,
    rng: &mut crate::rng::Rng,
) {
    let (item_id, max, current) = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => (m.effective_item_id(), m.stats.hp, m.current_hp),
        _ => return,
    };
    // Every item handled here is an HP-triggered Berry (Sitrus, Oran, the
    // pinch stat berries, Figy family, Micle, Lansat, Starf). If an
    // opposing mon has Unnerve, none of them may be eaten.
    if !can_eat_berry(battle, side, item_id) {
        return;
    }
    // berserk onTryEatItem: no healing berry until the move's AfterMoveSecondary
    // has checked Berserk (data/abilities.ts berserk).
    if (battle.berserk_unchecked & (1 << (side as u8 * 2 + slot)) != 0
        || battle.side(side).active_mon(slot as usize).is_some_and(|m| m.gluttony_off))
        && matches!(
            item_id,
            data::item_id::SITRUSBERRY
                | data::item_id::ORANBERRY
                | data::item_id::FIGYBERRY
                | data::item_id::WIKIBERRY
                | data::item_id::MAGOBERRY
                | data::item_id::AGUAVBERRY
                | data::item_id::IAPAPABERRY
        )
        && battle.side(side).active_mon(slot as usize).is_some_and(|m| matches!(m.effective_ability_id(), data::ability_id::BERSERK | data::ability_id::ANGERSHELL))
    {
        return;
    }
    // Healing berries' onTryEatItem asks runEvent('TryHeal'), and Heal Block's
    // onTryHeal says no, so they stay uneaten (data/items.ts sitrusberry et al.,
    // data/moves.ts healblock).
    if matches!(
        item_id,
        data::item_id::SITRUSBERRY
            | data::item_id::ORANBERRY
            | data::item_id::FIGYBERRY
            | data::item_id::WIKIBERRY
            | data::item_id::MAGOBERRY
            | data::item_id::AGUAVBERRY
            | data::item_id::IAPAPABERRY
    ) && battle.side(side).active_mon(slot as usize).is_some_and(|m| m.is_heal_blocked())
    {
        return;
    }
    // Gluttony — PS data/abilities.ts:gluttony: berries that normally fire at
    // <=1/4 max HP (the pinch stat berries, Figy family, Micle, Lansat, Starf)
    // instead fire at <=1/2 HP. Berries already at 1/2 (Sitrus / Oran) are
    // unaffected. Each ≤1/4 check below reads `quarter` so the holder's
    // Gluttony raises the trigger to half HP.
    let gluttony = battle
        .side(side)
        .active_mon(slot as usize)
        .is_some_and(|m| m.effective_ability_id() == data::ability_id::GLUTTONY && !m.gluttony_off)
        // Its own Start sets it off (data/abilities.ts gluttony).
        && battle.unnerve_unstarted & (1 << (side as u8 * 2 + slot.min(1))) == 0;
    let quarter = if gluttony { current * 2 <= max } else { current * 4 <= max };
    if item_id == data::item_id::SITRUSBERRY && current * 2 <= max {
        // Heal 25% max HP, consume berry. PS data/items.ts:sitrusberry —
        // gen 6+ heals 1/4 max (was 30 flat HP in gen 4).
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            if !m.is_heal_blocked() {
                let heal = (m.stats.hp / 4).max(1) * if m.effective_ability_id() == data::ability_id::RIPEN { 2 } else { 1 };
                m.current_hp = m.current_hp.saturating_add(heal).min(m.stats.hp);
            }
            m.consume_item();
        }
        battle.p_berry_heal(side, slot, item_id, current);
    }
    // Pinch stat berries — fire at ≤25% HP (Gluttony ≤50%, deferred).
    // Each consumes for a +1 stat boost. PS data/items.ts:
    //   liechiberry  3379 — +1 Atk
    //   ganlonberry  2381 — +1 Def
    //   salacberry   5481 — +1 Spe
    //   petayaberry  4532 — +1 SpA
    //   apicotberry   262 — +1 SpD
    // Each `onUpdate` eats if `pokemon.hp <= pokemon.maxhp / 4`, then
    // `onEat` calls `this.boost({<stat>: 1})`. Self-boost — Clear Body /
    // Clear Amulet don't block. Bulbapedia hub:
    // <https://bulbapedia.bulbagarden.net/wiki/Liechi_Berry>.
    // (slug, stat index — 0=Atk, 1=Def, 2=SpA, 3=SpD, 4=Spe).
    let pinch_entry = match item_id {
        data::item_id::LIECHIBERRY => Some(0usize),
        data::item_id::GANLONBERRY => Some(1),
        data::item_id::PETAYABERRY => Some(2),
        data::item_id::APICOTBERRY => Some(3),
        data::item_id::SALACBERRY  => Some(4),
        _ => None,
    };
    if let Some(stat_idx) = pinch_entry {
        if quarter {
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                m.consume_item();
            }
            battle.p_item_line("-enditem", side, slot, item_id, "|[eat]");
            battle.p_boost_fx(crate::protocol::BoostFx::Item(item_id));
            // Self-boost (+1) on the pinch-berry holder.
            let n = ripened(battle, side, slot);
            let at = std::mem::replace(&mut battle.rises_at, crate::battle::RISES_UPDATE);
            at_update_place(battle, rng, side, slot, |b, rng| b.apply_boosts_lent(rng, false, side, slot, &[(stat_idx as u8, n)], side, slot));
            battle.rises_at = at;
        }
    }
    // Oran Berry — PS data/items.ts:oranberry (line 4392): onUpdate eats
    // at <=50% HP; onEat heals a flat 10 HP. Same shape as Sitrus but
    // smaller heal. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Oran_Berry>.
    if item_id == data::item_id::ORANBERRY && current * 2 <= max {
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            // Eaten even under Heal Block; `onTryHeal` vetoes the recovery.
            if !m.is_heal_blocked() {
                m.current_hp = m.current_hp.saturating_add(if m.effective_ability_id() == data::ability_id::RIPEN { 20 } else { 10 }).min(m.stats.hp);
            }
            m.consume_item();
        }
        battle.p_berry_heal(side, slot, item_id, current);
    }
    // Figy-family healing berries — PS data/items.ts:
    //   figyberry  2040 (Atk-dislike → -Atk nature confuses)
    //   wikiberry  7723 (SpA-dislike)
    //   magoberry  3699 (Spe-dislike)
    //   aguavberry  159 (SpD-dislike)
    //   iapapaberry 2908 (Def-dislike)
    // Each `onUpdate` eats at <=25% HP; `onEat` heals `baseMaxhp/3`, then
    // confuses a holder whose nature lowers that stat (`disliked_berry`).
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Figy_Berry>.
    let figy_family = matches!(
        item_id,
        data::item_id::FIGYBERRY
            | data::item_id::WIKIBERRY
            | data::item_id::MAGOBERRY
            | data::item_id::AGUAVBERRY
            | data::item_id::IAPAPABERRY
    );
    if figy_family && quarter {
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            // Eaten even under Heal Block; `onTryHeal` vetoes the recovery.
            if !m.is_heal_blocked() {
                let heal = (m.stats.hp / 3).max(1) * if m.effective_ability_id() == data::ability_id::RIPEN { 2 } else { 1 };
                m.current_hp = m.current_hp.saturating_add(heal).min(m.stats.hp);
            }
            m.consume_item();
        }
        battle.p_berry_heal(side, slot, item_id, current);
        std::mem::swap(&mut battle.rng, rng);
        disliked_berry(battle, side, slot, item_id, None);
        std::mem::swap(&mut battle.rng, rng);
    }
    // Starf Berry — PS data/items.ts:starfberry (line 5984): onUpdate eats
    // at <=25% HP (Gluttony <=50%, deferred); onEat raises a RANDOM stat
    // by +2:
    //   const stats = [];
    //   for (stat in pokemon.boosts)
    //     if (stat !== 'accuracy' && stat !== 'evasion' && pokemon.boosts[stat] < 6)
    //       stats.push(stat);
    //   if (stats.length) boost[this.sample(stats)] = 2;
    // PS iterates `pokemon.boosts` in object order atk→def→spa→spd→spe
    // (acc/eva excluded), keeping only stages < +6, then `this.sample(arr)`
    // == `arr[this.random(arr.length)]` — exactly the Moody +2 selection.
    // We mirror that draw: build the candidate list in the same index
    // order, then one `rng.range(n)` pick. Self-boost routed through
    // apply_boosts (Clear Body / Clear Amulet don't block self-boosts).
    // Single use. Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/Starf_Berry>.
    // Lansat Berry — PS data/items.ts:lansatberry (line 3248): onUpdate
    // eats at <=25% HP (Gluttony <=50%, deferred); onEat adds the
    // `focusenergy` volatile (+2 crit stage).
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Lansat_Berry>.
    if item_id == data::item_id::LANSATBERRY && quarter {
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.consume_item();
        }
        battle.p_item_line("-enditem", side, slot, item_id, "|[eat]");
        at_update_place(battle, rng, side, slot, |b, rng| b.with_rng_installed(rng, |b| berry_focus_energy(b, side, slot)));
    }
    if item_id == data::item_id::STARFBERRY && quarter {
        let boosts = match battle.side(side).active_mon(slot as usize) {
            Some(m) => m.boosts,
            None => return,
        };
        // Candidate combat stats (atk=0 def=1 spa=2 spd=3 spe=4) with
        // stage < +6, in PS iteration order.
        let mut cands: [u8; 5] = [0; 5];
        let mut n = 0usize;
        for i in 0u8..5 {
            if boosts[i as usize] < 6 {
                cands[n] = i;
                n += 1;
            }
        }
        // Consume the berry regardless (PS `eatItem` fires on the HP gate);
        // the +2 only applies if at least one stat is unmaxed.
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.consume_item();
        }
        battle.p_item_line("-enditem", side, slot, item_id, "|[eat]");
        if n > 0 {
            // The hit loop's Update, after every target of a spread move.
            #[cfg(feature = "ps-rng")]
            if let Some(p) = rng.ps_mut() {
                use crate::ps_rng::phase;
                let (step, first) = if battle.closing_update { (phase::LOOP_END, 1) } else { (phase::LOOP_UPDATE, 0) };
                p.window_force_ranked(step, first + battle.ps_update_rank(side, slot));
            }
            let chosen = cands[sample_index(rng, n)];
            #[cfg(feature = "ps-rng")]
            if let Some(p) = rng.ps_mut() {
                p.window_force_phase(None);
            }
            battle.p_boost_fx(crate::protocol::BoostFx::Item(item_id));
            let n = 2 * ripened(battle, side, slot);
            let at = std::mem::replace(&mut battle.rises_at, crate::battle::RISES_UPDATE);
            at_update_place(battle, rng, side, slot, |b, rng| b.apply_boosts_lent(rng, false, side, slot, &[(chosen, n)], side, slot));
            battle.rises_at = at;
        }
    }

    after_berry_eaten(battle, side, slot, item_id);
    // AfterUseItem's ties draw from the battle's stream, lent out as `rng`, in this Update's place.
    #[cfg(feature = "ps-rng")]
    if rng.is_ps() {
        use crate::ps_rng::phase;
        let (step, first) = if battle.closing_update { (phase::LOOP_END, 1) } else { (phase::LOOP_UPDATE, 0) };
        let rank = first + battle.ps_update_rank(side, slot);
        if let Some(p) = rng.ps_mut() {
            p.window_force_ranked(step, rank);
        }
        std::mem::swap(battle.rng_mut(), rng);
        maybe_on_item_consumed(battle, side, slot, item_id);
        std::mem::swap(battle.rng_mut(), rng);
        if let Some(p) = rng.ps_mut() {
            p.window_force_phase(None);
        }
        return;
    }
    // Unburden speed latch / Symbiosis ally hand-off — fire once if a real
    // item was just consumed.
    maybe_on_item_consumed(battle, side, slot, item_id);
}

/// `eatItem`'s EatItem event (sim/pokemon.ts eatItem): Cud Chew remembers the
/// berry and Cheek Pouch heals. Runs after the berry's own onEat.
fn after_berry_eaten(battle: &mut Battle, side: SideRef, slot: u8, item_id: u16) {
    // ripen onEatItem (data/abilities.ts): any Berry rewrites berryWeaken, so a
    // non-resist one eaten after a Flung resist Berry disarms the halving.
    if item_id != u16::MAX
        && data::ITEMS[item_id as usize].is_berry
        && battle.side(side).active_mon(slot as usize).is_some_and(|m| m.item_id == u16::MAX)
    {
        ripen_on_eat_item(battle, side, slot, item_id);
    }
    // Cud Chew — PS `data/abilities.ts:732` `onEatItem`: when the holder
    // eats a Berry, store it on `effectState.berry` with `counter = 2` so
    // it is re-eaten one more time at the end of the next turn. We detect
    // the eat by snapshotting the pre-hook (effective) item — a Berry —
    // and confirming the slot is now empty. The `bugbite`/`pluck` exclusion
    // in PS doesn't apply here (those steal-and-eat off the holder, a
    // different path). The re-eat fires in `ability::on_residual`.
    if item_id != u16::MAX && data::ITEMS[item_id as usize].is_berry {
        let in_residual = battle.in_residual || battle.between_turns;
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            if m.item_id == u16::MAX && m.effective_ability_id() == data::ability_id::CUDCHEW {
                m.cud_chew_berry = item_id;
                // PS abilities.ts:748: eaten during residuals (empty queue)
                // starts at 1, so the same turn's order-28 tick re-eats it.
                m.cud_chew_counter = if in_residual { 1 } else { 2 };
            }
        }
    }
    // Cheek Pouch — PS `data/abilities.ts:cheekpouch` `onEatItem`: heals
    // baseMaxhp/3 whenever the holder eats a Berry (any berry), AFTER the
    // berry's own effect. Same eat-detection as Cud Chew above (the pre-hook
    // item was a Berry and the slot is now empty). Heal Block vetoes the
    // recovery — the berry is still eaten. NOTE: berries eaten OUTSIDE this
    // HP-trigger hook (type-resist / status-cure berries, Bug Bite / Pluck
    // theft) don't yet route Cheek Pouch — a documented follow-up; the common
    // Sitrus / pinch-berry eats the conformance corpus exercises do.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Cheek_Pouch_(Ability)>.
    if item_id != u16::MAX && data::ITEMS[item_id as usize].is_berry {
        let ate = battle.side(side).active_mon(slot as usize).is_some_and(|m| {
            m.item_id == u16::MAX
                && m.effective_ability_id() == data::ability_id::CHEEKPOUCH
                // heal() does nothing at 0 HP (sim/battle.ts heal): a Rowap Berry's holder may be down.
                && m.current_hp > 0
        });
        if ate {
            let before = battle.side(side).active_mon(slot as usize).map_or(0, |m| m.current_hp);
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                if !m.is_heal_blocked() {
                    let heal = (m.stats.hp / 3).max(1);
                    m.current_hp = m.current_hp.saturating_add(heal).min(m.stats.hp);
                }
            }
            if battle.side(side).active_mon(slot as usize).is_some_and(|m| m.current_hp != before) {
                battle.p_heal(side, slot, "|[from] ability: Cheek Pouch");
            }
        }
    }
}

/// The rest of `eachEvent('Update')`: berries and abilities that cure a status
/// or volatile, and Mental Herb (data/items.ts cheriberry et al. `onUpdate`,
/// data/abilities.ts immunity et al. `onUpdate`).
pub fn on_update_cures(battle: &mut Battle, side: SideRef, slot: u8) {
    use crate::pokemon::{Status, VolatileKind as VK};
    // Called for every active after every action: nothing below concerns most mons.
    let Some(m) = battle.side(side).active_mon(slot as usize) else { return };
    if !m.is_alive() || !(in_mask(&UPDATE_CURE_ITEMS, m.item_id) || in_mask(&UPDATE_CURE_ABILITIES, m.effective_ability_id())) {
        return;
    }
    // boosterenergy onUpdate, once the sun or terrain is gone (data/items.ts).
    if m.item_id == data::item_id::BOOSTERENERGY {
        crate::ability::try_activate_booster_energy(battle, side, slot);
    }
    // leppaberry onUpdate (data/items.ts).
    on_pp_depleted(battle, side, slot);
    let Some(m) = battle.side(side).active_mon(slot as usize) else { return };
    if !m.is_alive() {
        return;
    }
    // An ability the active move ignores waits for the Update after the move (sim/battle.ts runEvent).
    let (ability, item, status) = (battle.unbroken_ability(side, slot), m.effective_item_id(), m.status);
    let confused = m.volatiles.has(VK::Confusion);
    let attracted = m.volatiles.has(VK::Attract);
    let taunted = m.volatiles.has(VK::Taunt);
    let cured_by_ability = match ability {
        data::ability_id::IMMUNITY | data::ability_id::PASTELVEIL => matches!(status, Status::Poison | Status::Toxic),
        data::ability_id::INSOMNIA | data::ability_id::VITALSPIRIT => status == Status::Sleep,
        data::ability_id::LIMBER => status == Status::Paralysis,
        data::ability_id::MAGMAARMOR => status == Status::Freeze,
        data::ability_id::THERMALEXCHANGE | data::ability_id::WATERBUBBLE | data::ability_id::WATERVEIL => status == Status::Burn,
        _ => false,
    };
    if cured_by_ability {
        pmon!(battle, "-activate", side, slot, "|ability: {}", crate::battle_protocol::ability_name(ability));
        cure_status_with_line(battle, side, slot);
    }
    if ability == data::ability_id::OWNTEMPO && confused {
        pmon!(battle, "-activate", side, slot, "|ability: Own Tempo");
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.volatiles.remove(VK::Confusion);
        }
        pmon!(battle, "-end", side, slot, "|confusion");
    }
    if ability == data::ability_id::OBLIVIOUS && (attracted || taunted) {
        // oblivious onUpdate: each volatile gets its own `-activate`, then
        // removeVolatile runs its onEnd: attract's silent `-end` ahead of
        // Oblivious's own, Taunt's `-end|move: Taunt` (data/abilities.ts
        // oblivious; data/conditions.ts attract).
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.volatiles.remove(VK::Attract);
            m.volatiles.remove(VK::Taunt);
            m.sync_move_locks();
        }
        if attracted {
            pmon!(battle, "-activate", side, slot, "|ability: Oblivious");
            pmon!(battle, "-end", side, slot, "|Attract|[silent]");
            pmon!(battle, "-end", side, slot, "|move: Attract|[from] ability: Oblivious");
        }
        if taunted {
            pmon!(battle, "-activate", side, slot, "|ability: Oblivious");
            pmon!(battle, "-end", side, slot, "|move: Taunt");
        }
    }
    let _ = item;
    eat_cure_berry(battle, side, slot);
    try_consume_mental_herb(battle, side, slot);
}

/// A status / confusion cure Berry's eat: Cheri ... Lum, Persim (data/items.ts
/// onUpdate; Lum's onAfterSetStatus too).
pub(crate) fn eat_cure_berry(battle: &mut Battle, side: SideRef, slot: u8) {
    use crate::pokemon::{Status, VolatileKind as VK};
    let Some(m) = battle.side(side).active_mon(slot as usize) else { return };
    if !m.is_alive() {
        return;
    }
    let item = m.effective_item_id();
    let Some(m) = battle.side(side).active_mon(slot as usize) else { return };
    let (status, confused) = (m.status, m.volatiles.has(VK::Confusion));
    let cures_status = match item {
        data::item_id::CHERIBERRY => status == Status::Paralysis,
        data::item_id::CHESTOBERRY => status == Status::Sleep,
        data::item_id::PECHABERRY => matches!(status, Status::Poison | Status::Toxic),
        data::item_id::RAWSTBERRY => status == Status::Burn,
        data::item_id::ASPEARBERRY => status == Status::Freeze,
        data::item_id::LUMBERRY => status != Status::None,
        _ => false,
    };
    let cures_confusion = confused && matches!(item, data::item_id::PERSIMBERRY | data::item_id::LUMBERRY);
    if (cures_status || cures_confusion) && can_eat_berry(battle, side, item) {
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.consume_item();
        }
        battle.p_item_line("-enditem", side, slot, item, "|[eat]");
        if cures_status {
            cure_status_with_line(battle, side, slot);
        }
        if cures_confusion {
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                m.volatiles.remove(VK::Confusion);
            }
            pmon!(battle, "-end", side, slot, "|confusion");
        }
        after_berry_eaten(battle, side, slot, item);
        maybe_on_item_consumed(battle, side, slot, item);
    }
}

/// `cureStatus()`: `-curestatus|<status>|[msg]` (sim/pokemon.ts).
pub(crate) fn cure_status_with_line(battle: &mut Battle, side: SideRef, slot: u8) {
    if let Some(st) = battle.side(side).active_mon(slot as usize).map(|m| crate::battle_protocol::status_id(m.status)) {
        pmon!(battle, "-curestatus", side, slot, "|{st}|[msg]");
        battle.nightmare_end_on_cure(side, slot);
    }
    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        m.status = crate::pokemon::Status::None;
        m.set_toxic_counter(0);
        m.set_sleep_turns(0);
    }
    battle.sync_status_dot_bit(side, slot);
}

/// Cud Chew re-eat — re-apply a Berry's `onEat` effect for the Cud Chew
/// (Farigiraf) end-of-turn second eat. The Berry has already been consumed
/// (item slot empty) and the HP gate does NOT apply: PS
/// `data/abilities.ts:732` calls the Berry's `onEat` directly via
/// `singleEvent('Eat', ...)` / `runEvent('EatItem', ...)`, bypassing the
/// `onUpdate`/`onResidual` HP triggers. We mirror each Berry's `onEat`
/// below; berries with no combat-relevant `onEat` are a no-op.
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Cud_Chew_(Ability)>.
pub fn cud_chew_reeat(
    battle: &mut Battle,
    side: SideRef,
    slot: u8,
    berry_id: u16,
    rng: &mut crate::rng::Rng,
) {
    eat_effect(battle, side, slot, berry_id, rng, None);
}

/// A berry's heal: sim/battle.ts heal prints nothing when no HP moved, and
/// `[of]` a source other than the eater (Fling's user).
fn eat_heal(battle: &mut Battle, side: SideRef, slot: u8, amount: u16, name: &str, of: Option<(SideRef, u8)>, fresh_block: bool) {
    let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) else { return };
    if (m.is_heal_blocked() && !fresh_block) || m.current_hp == 0 || m.current_hp >= m.stats.hp {
        return;
    }
    // ripen onTryHeal doubles a berry's heal (data/abilities.ts ripen).
    let amount = if m.effective_ability_id() == data::ability_id::RIPEN { amount.saturating_mul(2) } else { amount };
    m.current_hp = m.current_hp.saturating_add(amount).min(m.stats.hp);
    if battle.plog() {
        let suffix = match of {
            Some((s, sl)) => format!("|[from] item: {name}|[of] {}", battle.p_ident(s, sl)),
            None => format!("|[from] item: {name}"),
        };
        battle.p_heal(side, slot, &suffix);
    }
}

/// runEvent('EatItem') for a berry fed from outside (Fling): Cud Chew schedules
/// the re-eat, Cheek Pouch heals (data/abilities.ts cudchew, cheekpouch).
pub(crate) fn on_eat_item_event(battle: &mut Battle, side: SideRef, slot: u8, berry_id: u16, of: Option<(SideRef, u8)>) {
    ripen_on_eat_item(battle, side, slot, berry_id);
    let in_residual = battle.in_residual || battle.between_turns;
    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        if m.effective_ability_id() == data::ability_id::CUDCHEW {
            m.cud_chew_berry = berry_id;
            m.cud_chew_counter = if in_residual { 1 } else { 2 };
        }
    }
    on_cheek_pouch(battle, side, slot, berry_id, of);
}

/// data/abilities.ts ripen onEatItem: `abilityState.berryWeaken` records whether
/// the Berry just eaten is one of the resist Berries, whoever fed it (its own
/// trigger, Fling, Bug Bite). Ripen's onSourceModifyDamage halves the next
/// damage calc against the holder and clears it.
pub(crate) fn ripen_on_eat_item(battle: &mut Battle, side: SideRef, slot: u8, berry_id: u16) {
    let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) else { return };
    if m.effective_ability_id() != data::ability_id::RIPEN {
        return;
    }
    m.ripen_weaken = is_resist_berry(berry_id);
}

/// data/abilities.ts cheekpouch onEatItem: heals a third; `[of]` an outside source.
pub(crate) fn on_cheek_pouch(battle: &mut Battle, side: SideRef, slot: u8, berry_id: u16, of: Option<(SideRef, u8)>) {
    if !data::ITEMS[berry_id as usize].is_berry {
        return;
    }
    let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) else { return };
    if !m.is_alive() || m.effective_ability_id() != data::ability_id::CHEEKPOUCH || m.is_heal_blocked() {
        return;
    }
    let before = m.current_hp;
    m.current_hp = m.current_hp.saturating_add((m.stats.hp / 3).max(1)).min(m.stats.hp);
    if m.current_hp != before && battle.plog() {
        let suffix = match of {
            Some((s, sl)) => format!("|[from] ability: Cheek Pouch|[of] {}", battle.p_ident(s, sl)),
            None => "|[from] ability: Cheek Pouch".to_string(),
        };
        battle.p_heal(side, slot, &suffix);
    }
}

/// A berry's onEat on `side`/`slot`. `of`: the source when someone else fed it.
pub(crate) fn eat_effect(
    battle: &mut Battle,
    side: SideRef,
    slot: u8,
    berry_id: u16,
    rng: &mut crate::rng::Rng,
    of: Option<(SideRef, u8)>,
) {
    // Heal berries — fixed-fraction heal regardless of current HP (capped
    // at max). Heal Block vetoes recovery (PS `onTryHeal`). Sitrus 1/4,
    // Oran flat 10, Figy-family 1/3.
    if berry_id == data::item_id::SITRUSBERRY {
        let heal = battle.side(side).active_mon(slot as usize).map_or(1, |m| (m.stats.hp / 4).max(1));
        eat_heal(battle, side, slot, heal, "Sitrus Berry", of, false);
        return;
    }
    // Status berries (data/items.ts lumberry et al. onEat), reached by
    // Bug Bite, Fling, Teatime and Cud Chew.
    let cures = match berry_id {
        data::item_id::LUMBERRY => Some(None),
        data::item_id::CHERIBERRY => Some(Some(crate::pokemon::Status::Paralysis)),
        data::item_id::CHESTOBERRY => Some(Some(crate::pokemon::Status::Sleep)),
        data::item_id::PECHABERRY => Some(Some(crate::pokemon::Status::Poison)),
        data::item_id::RAWSTBERRY => Some(Some(crate::pokemon::Status::Burn)),
        data::item_id::ASPEARBERRY => Some(Some(crate::pokemon::Status::Freeze)),
        _ => None,
    };
    if let Some(want) = cures {
        use crate::pokemon::Status as St;
        let Some(cur) = battle.side(side).active_mon(slot as usize).map(|m| m.status) else { return };
        let hit = match want {
            None => cur != St::None,
            Some(St::Poison) => matches!(cur, St::Poison | St::Toxic),
            Some(x) => cur == x,
        };
        if hit {
            pmon!(battle, "-curestatus", side, slot, "|{}|[msg]", crate::battle_protocol::status_id(cur));
            battle.nightmare_end_on_cure(side, slot);
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                m.status = St::None;
            }
            battle.sync_status_dot_bit(side, slot);
        }
        if berry_id == data::item_id::LUMBERRY {
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                if m.volatiles.has(crate::pokemon::VolatileKind::Confusion) {
                    m.volatiles.remove(crate::pokemon::VolatileKind::Confusion);
                    pmon!(battle, "-end", side, slot, "|confusion");
                }
            }
        }
        return;
    }
    if berry_id == data::item_id::PERSIMBERRY {
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            if m.volatiles.has(crate::pokemon::VolatileKind::Confusion) {
                m.volatiles.remove(crate::pokemon::VolatileKind::Confusion);
                pmon!(battle, "-end", side, slot, "|confusion");
            }
        }
        return;
    }
    // data/items.ts leppaberry onEat: the first move at 0 PP, else the first
    // that has spent any; `-activate` names it.
    if berry_id == data::item_id::LEPPABERRY {
        let ripen = battle.side(side).active_mon(slot as usize).is_some_and(|m| m.effective_ability_id() == data::ability_id::RIPEN);
        let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) else { return };
        let known = |m: &crate::pokemon::Pokemon, i: usize| m.moves[i] != u16::MAX;
        let found = (0..m.pp.len()).find(|&i| known(m, i) && m.pp[i] == 0)
            .or_else(|| (0..m.pp.len()).find(|&i| known(m, i) && m.pp[i] < m.max_pp(i)));
        if let Some(i) = found {
            let max = m.max_pp(i);
            m.pp[i] = m.pp[i].saturating_add(if ripen { 20 } else { 10 }).min(max);
            let mv = m.moves[i];
            pmon!(battle, "-activate", side, slot, "|item: Leppa Berry|{}|[consumed]", crate::battle_protocol::move_name(mv));
        }
        return;
    }
    if berry_id == data::item_id::ORANBERRY {
        eat_heal(battle, side, slot, 10, "Oran Berry", of, false);
        return;
    }
    if matches!(
        berry_id,
        data::item_id::FIGYBERRY
            | data::item_id::WIKIBERRY
            | data::item_id::MAGOBERRY
            | data::item_id::AGUAVBERRY
            | data::item_id::IAPAPABERRY
    ) {
        let heal = battle.side(side).active_mon(slot as usize).map_or(1, |m| (m.stats.hp / 3).max(1));
        eat_heal(battle, side, slot, heal, crate::battle_protocol::item_name(berry_id), of, false);
        std::mem::swap(&mut battle.rng, rng);
        disliked_berry(battle, side, slot, berry_id, of);
        std::mem::swap(&mut battle.rng, rng);
        return;
    }
    // Pinch stat berries — +1 to one stat (atk=0 def=1 spa=2 spd=3 spe=4).
    let pinch = match berry_id {
        data::item_id::LIECHIBERRY => Some(0u8),
        data::item_id::GANLONBERRY => Some(1),
        data::item_id::PETAYABERRY => Some(2),
        data::item_id::APICOTBERRY => Some(3),
        data::item_id::SALACBERRY => Some(4),
        data::item_id::KEEBERRY => Some(1),
        data::item_id::MARANGABERRY => Some(3),
        _ => None,
    };
    if let Some(stat_idx) = pinch {
        battle.p_boost_fx(crate::protocol::BoostFx::Item(berry_id));
        let n = ripened(battle, side, slot);
        battle.apply_boosts_lent(rng, false, side, slot, &[(stat_idx, n)], side, slot);
        return;
    }
    // Lansat Berry — +2 crit stage (Focus Energy).
    if berry_id == data::item_id::LANSATBERRY {
        std::mem::swap(&mut battle.rng, rng);
        berry_focus_energy(battle, side, slot);
        std::mem::swap(&mut battle.rng, rng);
        return;
    }
    // Micle Berry — set the next-move accuracy latch.
    if berry_id == data::item_id::MICLEBERRY {
        if battle.side(side).active_mon(slot as usize).is_some_and(|m| !m.micle_next_move) {
            battle.ps_add_volatile_ties_with(rng, (side, slot), (side, slot), false);
        }
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.micle_next_move = true;
            m.micle_turns = 2;
        }
        return;
    }
    // Starf Berry — +2 to a random unmaxed combat stat (PS iteration order).
    if berry_id == data::item_id::STARFBERRY {
        let boosts = match battle.side(side).active_mon(slot as usize) {
            Some(m) => m.boosts,
            None => return,
        };
        let mut cands: [u8; 5] = [0; 5];
        let mut n = 0usize;
        for i in 0u8..5 {
            if boosts[i as usize] < 6 {
                cands[n] = i;
                n += 1;
            }
        }
        if n > 0 {
            let chosen = cands[sample_index(rng, n)];
            battle.p_boost_fx(crate::protocol::BoostFx::Item(berry_id));
            let n = 2 * ripened(battle, side, slot);
            battle.apply_boosts_lent(rng, false, side, slot, &[(chosen, n)], side, slot);
        }
    }
}

/// Shared tail for held-item consumption hooks: if `entry_item` was a real
/// item that is now gone from the mon at (`side`, `slot`), fire the
/// item-loss ability triggers exactly once. No-op if the item is still
/// held (the consume gate didn't fire) or was already absent.
#[inline]
fn maybe_on_item_consumed(battle: &mut Battle, side: SideRef, slot: u8, entry_item: u16) {
    if entry_item == u16::MAX {
        return;
    }
    let gone = battle
        .side(side)
        .active_mon(slot as usize)
        .is_some_and(|m| m.item_id == u16::MAX);
    if gone {
        crate::ability::on_item_consumed(battle, side, slot);
    }
}

/// Leppa Berry — PS `data/items.ts:leppaberry` (line 3347).
///   onUpdate(pokemon) {
///     if (!pokemon.hp) return;
///     if (pokemon.moveSlots.some(move => move.pp === 0)) pokemon.eatItem();
///   }
///   onEat(pokemon) {
///     const moveSlot = pokemon.moveSlots.find(m => m.pp === 0) ||
///                      pokemon.moveSlots.find(m => m.pp < m.maxpp);
///     const addedPP = pokemon.hasAbility('ripen') ? 20 : 10;
///     moveSlot.pp = Math.min(moveSlot.pp + addedPP, moveSlot.maxpp);
///   }
///
/// Called immediately after a move's PP is decremented. If the holder is a
/// living Leppa holder and *any* of its move slots has reached 0 PP, eat the
/// berry and restore +10 PP to the first 0-PP slot (Ripen → +20), capped at
/// that move's max PP. Single use — the item is consumed (`item_id = MAX`).
///
/// Max-PP cap uses `team::boosted_max_pp` (base PP with +3 PP-Ups, matching
/// PS's PP-maxed build), so the restore clamps to the move's true maximum.
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Leppa_Berry>.
pub fn on_pp_depleted(battle: &mut Battle, side: SideRef, slot: u8) {
    let (item_id, ripen) = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => (m.effective_item_id(), m.effective_ability_id() == data::ability_id::RIPEN),
        _ => return,
    };
    if item_id != data::item_id::LEPPABERRY {
        return;
    }
    // Opposing Unnerve suppresses the Leppa eat (it is a Berry).
    if !can_eat_berry(battle, side, item_id) {
        return;
    }
    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        // First slot at 0 PP (PS `onUpdate` gate + `onEat` target selection).
        let zero_slot = (0..m.pp.len()).find(|&i| m.pp[i] == 0);
        let Some(i) = zero_slot else { return };
        let move_id = m.moves[i];
        if move_id == u16::MAX {
            return;
        }
        let max_pp = m.max_pp(i);
        let added: u8 = if ripen { 20 } else { 10 };
        m.pp[i] = m.pp[i].saturating_add(added).min(max_pp);
        m.consume_item();
        if battle.plog() {
            battle.p_item_line("-enditem", side, slot, item_id, "|[eat]");
            pmon!(battle, "-activate", side, slot, "|item: Leppa Berry|{}|[consumed]", crate::battle_protocol::move_name(move_id));
        }
    }
    // eatItem's EatItem event after onEat: Cheek Pouch, Cud Chew (sim/pokemon.ts eatItem).
    after_berry_eaten(battle, side, slot, item_id);
    maybe_on_item_consumed(battle, side, slot, item_id);
}

/// Defender's held item reacts to an incoming contact hit. Mirrors PS's
/// `onDamagingHit` step for items: runs after damage application, only
/// when the move made contact and the hit wasn't absorbed by a
/// Substitute (caller-enforced). Currently dispatches Rocky Helmet.
///
/// Rocky Helmet — PS `data/items.ts:rockyhelmet`
/// `onDamagingHitOrder: 2`, `onDamagingHit(damage, target, source, move)`:
///   `if (this.checkMoveMakesContact(move, source, target)) {
///      this.damage(source.baseMaxhp / 6, source, target);
///    }`
/// Magic Guard on the attacker blocks it (PS routes through onDamage,
/// which Magic Guard returns false on for non-Move sources). Long Reach
/// / Protective Pads / Punching Glove negators aren't wired yet —
/// the `flags.contact` check is currently equivalent.
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Rocky_Helmet>.
pub fn on_attacker_contact_hit(
    battle: &mut Battle,
    target_side: SideRef,
    target_slot: u8,
    attacker_side: SideRef,
    attacker_slot: u8,
) {
    let item_id = match battle.side(target_side).active_mon(target_slot as usize) {
        Some(m) => m.effective_item_id(),
        None => return,
    };
    // Sticky Barb — PS `data/items.ts:stickybarb`
    //   onHit(target, source, move) {
    //     if (source && source !== target && !source.item && this.checkMoveMakesContact(move, source, target)) {
    //       const barb = target.takeItem();
    //       source.setItem(barb);
    //     }
    //   }
    // On contact hit received, if the attacker holds no item, the Barb
    // transfers from defender to attacker. Magic Guard doesn't matter
    // (this isn't damage); but a target that fainted from the same hit
    // CAN'T transfer in PS (`target.takeItem()` fails on fainted holders
    // in the contact path). We gate on `is_alive` as the function does
    // overall. Both sides must still be holding/having-no-item — i.e.
    // the attacker must hold nothing, otherwise the swap doesn't happen.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Sticky_Barb>.
    if item_id == data::item_id::STICKYBARB {
        let attacker_holds_nothing = battle
            .side(attacker_side)
            .active_mon(attacker_slot as usize)
            // onHit runs ahead of the DamagingHit handlers, so an attacker Rough Skin
            // then knocked out still took it.
            .is_some_and(|a| a.item_id == u16::MAX);
        if attacker_holds_nothing {
            // Move the Barb item id from defender to attacker. Read the
            // numeric id once to avoid a double-borrow.
            let barb_id = item_id;
            if let Some(t) = battle
                .side_mut(target_side)
                .active_mon_mut(target_slot as usize)
            {
                t.item_id = u16::MAX;
                t.sync_item();
                t.sync_can_mega_evolve();
                // takeItem's TakeItem event (data/abilities.ts unburden).
                if t.effective_ability_id() == data::ability_id::UNBURDEN {
                    t.unburden_active = true;
                }
            }
            if let Some(a) = battle
                .side_mut(attacker_side)
                .active_mon_mut(attacker_slot as usize)
            {
                a.item_id = barb_id;
                a.stale |= crate::endless::ITEM_GAINED;
                a.sync_item();
                a.sync_can_mega_evolve();
            }
        }
    }
    if item_id == data::item_id::ROCKYHELMET {
        battle.ps_damage_event((attacker_side, attacker_slot));
        let attacker_alive_and_no_mg = battle
            .side(attacker_side)
            .active_mon(attacker_slot as usize)
            .is_some_and(|a| a.is_alive() && !crate::ability::has_magic_guard(a));
        if attacker_alive_and_no_mg {
            if let Some(a) = battle
                .side_mut(attacker_side)
                .active_mon_mut(attacker_slot as usize)
            {
                let recoil = (a.stats.hp / 6).max(1);
                a.current_hp = a.current_hp.saturating_sub(recoil);
                if a.current_hp == 0 {
                    a.fainted = true;
                }
            }
            battle.ps_note_hit_ko(attacker_side, attacker_slot);
            if battle.plog() {
                let of = battle.p_ident(target_side, target_slot);
                // onDamagingHitOrder: 2 (data/items.ts rockyhelmet).
                battle.p_sub(2);
                battle.p_damage(attacker_side, attacker_slot, &format!("|[from] item: Rocky Helmet|[of] {of}"));
                battle.p_sub(3);
            } else {
                battle.note_fx_damage(attacker_side, attacker_slot);
            }
        }
    }
}

/// Defender's held item reacts to an incoming damaging hit that *isn't*
/// gated on contact. Mirrors PS's `onDamagingHit` for berries that
/// trigger on category alone (Jaboca → physical, Rowap → special). The
/// contact-gated bucket (Rocky Helmet) still lives in
/// `on_attacker_contact_hit`.
///
/// `this.sample` of `n` things: Showdown draws for a single one too (sim/prng.ts sample).
pub(crate) fn sample_index(rng: &mut crate::rng::Rng, n: usize) -> usize {
    #[cfg(feature = "ps-rng")]
    if n == 1 && rng.is_ps() {
        let _ = rng.ps_random_range("sample", 0, 1);
    }
    rng.range(n as u32) as usize
}

/// Jaboca Berry — PS `data/items.ts:jabocaberry`
/// `onDamagingHit(damage, target, source, move)`:
///   `if (move.category === 'Physical' && source.hp && source.isActive &&
///        !source.hasAbility('magicguard')) {
///      if (target.eatItem()) {
///        this.damage(source.baseMaxhp / (target.hasAbility('ripen') ? 4 : 8),
///                    source, target);
///      }
///    }`
/// Ripen (Tropius/Bounsweet/etc.) isn't wired yet — Jaboca always uses
/// the /8 branch here. Magic Guard on the attacker blocks the recoil.
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Jaboca_Berry>.
/// airballoon onDamagingHit (data/items.ts): the balloon pops.
pub(crate) fn pop_air_balloon(battle: &mut Battle, side: SideRef, slot: u8) {
    if let Some(t) = battle.side_mut(side).active_mon_mut(slot as usize) {
        t.consume_item();
        // The pop clears the item without setting lastItem: Recycle can't bring
        // it back (data/items.ts airballoon).
        t.consumed_item = u16::MAX;
    }
    battle.p_item_line("-enditem", side, slot, data::item_id::AIRBALLOON, "");
    crate::ability::on_item_consumed(battle, side, slot);
}

pub fn on_damaging_hit(
    battle: &mut Battle,
    target_side: SideRef,
    target_slot: u8,
    attacker_side: SideRef,
    attacker_slot: u8,
    move_id: u16,
) {
    let held = battle.side(target_side).active_mon(target_slot as usize).map_or(u16::MAX, |m| m.item_id);
    damaging_hit_item(battle, target_side, target_slot, attacker_side, attacker_slot, move_id);
    // useItem / eatItem end in runEvent('AfterUseItem') (sim/pokemon.ts): Unburden's
    // volatile, an ally's Symbiosis. The balloon's pop has run it already.
    if !matches!(held, data::item_id::AIRBALLOON | data::item_id::JABOCABERRY | data::item_id::ROWAPBERRY) {
        maybe_on_item_consumed(battle, target_side, target_slot, held);
    }
}

/// `target.getMoveHitData(move).typeMod > 0` for the hit just taken: the move's
/// runtime type against the holder's current types.
fn hit_is_super_effective(
    battle: &Battle,
    target_side: SideRef,
    target_slot: u8,
    attacker_side: SideRef,
    attacker_slot: u8,
    move_id: u16,
) -> bool {
    match (
        battle.side(attacker_side).active_mon(attacker_slot as usize),
        battle.side(target_side).active_mon(target_slot as usize),
    ) {
        // disguise onEffectiveness: the hit an intact Disguise takes is neutral
        // (data/abilities.ts disguise; it is breakable).
        (_, Some(d)) if d.intact_shield_forme(battle.hit_category(attacker_side, attacker_slot, move_id))
            && !battle.suppressed(target_side, target_slot) => false,
        // A future move whose source has left the field hits with its own type.
        (None, Some(d)) => {
            use crate::damage::TypeEff;
            let own = data::MOVES[move_id as usize].type_;
            matches!(
                crate::damage::effectiveness_for_attack(d, move_id, if battle.landing_type != 0 { battle.landing_type - 1 } else { own }, d),
                TypeEff::DoubleX | TypeEff::QuadrupleX | TypeEff::OctupleX
            )
        }
        // Tera Shell made the hit resisted (sim/pokemon.ts runEffectiveness).
        (_, Some(_)) if battle.hit_shelled => false,
        (Some(a), Some(d)) if battle.landing_type != 0 => {
            use crate::damage::TypeEff;
            matches!(
                crate::damage::effectiveness_for_attack(a, move_id, battle.landing_type - 1, d),
                TypeEff::DoubleX | TypeEff::QuadrupleX | TypeEff::OctupleX
            )
        }
        (Some(a), Some(d)) => {
            let move_type = crate::damage::move_type_in_ctx(a, move_id, &crate::damage::DamageContext {
                weather: battle.effective_weather(),
                terrain: battle.terrain,
                champions: battle.champions,
                ..crate::damage::DamageContext::default()
            });
            use crate::damage::TypeEff;
            // Stellar is super effective on a Terastallized target (sim/battle-actions.ts
            // runEffectiveness).
            (move_type < 18
                || (a.terastallized && matches!(move_id, data::move_id::TERABLAST | data::move_id::TERASTARSTORM)))
                && matches!(
                    crate::damage::effectiveness_for_attack(a, move_id, move_type, d),
                    TypeEff::DoubleX | TypeEff::QuadrupleX | TypeEff::OctupleX
                )
        }
        _ => false,
    }
}

/// Jaboca Berry (a physical hit) and Rowap Berry (a special one): the holder,
/// even one the hit just took to 0 HP, eats it and the attacker loses 1/8 of its
/// max HP, 1/4 with Ripen (data/items.ts jabocaberry, rowapberry onDamagingHit;
/// sim/pokemon.ts eatItem lets exactly these two be eaten at 0 HP).
/// <https://bulbapedia.bulbagarden.net/wiki/Jaboca_Berry>,
/// <https://bulbapedia.bulbagarden.net/wiki/Rowap_Berry>.
#[inline(never)]
fn retaliation_berry(
    battle: &mut Battle,
    side: SideRef,
    slot: u8,
    attacker_side: SideRef,
    attacker_slot: u8,
    move_id: u16,
    item_id: u16,
) {
    let wanted = if item_id == data::item_id::JABOCABERRY { 0 } else { 1 };
    #[cfg(feature = "ps-rng")]
    if battle.rng_mut().is_ps()
        && battle.hit_category(attacker_side, attacker_slot, move_id) == wanted
        && battle.side(attacker_side).active_mon(attacker_slot as usize).is_some_and(|a| a.is_alive() && !crate::ability::has_magic_guard(a))
    {
        battle.ps_try_eat_ties(side, slot);
    }
    if battle.hit_category(attacker_side, attacker_slot, move_id) != wanted
        || !can_eat_berry(battle, side, item_id)
        || !battle
            .side(attacker_side)
            .active_mon(attacker_slot as usize)
            .is_some_and(|a| a.is_alive() && !crate::ability::has_magic_guard(a))
    {
        return;
    }
    battle.p_item_line("-enditem", side, slot, item_id, "|[eat]");
    let mut part = 8;
    if let Some(t) = battle.side_mut(side).active_mon_mut(slot as usize) {
        t.consume_item();
        if t.effective_ability_id() == data::ability_id::RIPEN {
            part = 4;
        }
    }
    after_berry_eaten(battle, side, slot, item_id);
    maybe_on_item_consumed(battle, side, slot, item_id);
    battle.ps_damage_event((attacker_side, attacker_slot));
    if let Some(a) = battle.side_mut(attacker_side).active_mon_mut(attacker_slot as usize) {
        a.current_hp = a.current_hp.saturating_sub((a.stats.hp / part).max(1));
        if a.current_hp == 0 {
            a.fainted = true;
        }
    }
    battle.ps_note_hit_ko(attacker_side, attacker_slot);
    if battle.plog() {
        let of = battle.p_ident(side, slot);
        battle.p_damage(attacker_side, attacker_slot, &format!("|[from] item: {}|[of] {of}", crate::battle_protocol::item_name(item_id)));
    } else {
        battle.note_fx_damage(attacker_side, attacker_slot);
    }
}

/// Enigma Berry: a super-effective hit heals its holder 1/4 of its max HP
/// (Ripen doubles it). It is an onHit handler, so it runs ahead of the move's
/// secondaries and DamagingHit; Heal Block keeps the berry uneaten through its
/// onTryEatItem (data/items.ts enigmaberry, sim/battle-actions.ts runMoveEffects).
/// <https://bulbapedia.bulbagarden.net/wiki/Enigma_Berry>.
#[inline(never)]
pub(crate) fn enigma_berry(
    battle: &mut Battle,
    side: SideRef,
    slot: u8,
    attacker_side: SideRef,
    attacker_slot: u8,
    move_id: u16,
) {
    let item_id = data::item_id::ENIGMABERRY;
    if data::MOVES[move_id as usize].category == 2
        || is_fixed_damage_move(move_id)
        || !battle.side(side).active_mon(slot as usize)
            .is_some_and(|t| t.is_alive() && t.effective_item_id() == item_id
                // (Not the Heal Block this very hit's Psychic Noise put up: a secondary.)
                && !battle.enigma_status_before.map_or(t.is_heal_blocked(), |b| b.1))
        || !hit_is_super_effective(battle, side, slot, attacker_side, attacker_slot, move_id)
    {
        return;
    }
    #[cfg(feature = "ps-rng")]
    if battle.rng_mut().is_ps() {
        battle.ps_try_eat_ties(side, slot);
    }
    if !can_eat_berry(battle, side, item_id) || battle.awaits_berserk_check(side, slot, attacker_side, attacker_slot, move_id) {
        return;
    }
    battle.p_tag(crate::protocol::step::EFFECTS, side, slot);
    // Behind Anger Point in the same Hit event: an ability's subOrder (sim/battle.ts resolvePriority).
    battle.p_sub(9);
    battle.p_item_line("-enditem", side, slot, item_id, "|[eat]");
    if let Some(t) = battle.side_mut(side).active_mon_mut(slot as usize) {
        t.consume_item();
    }
    after_berry_eaten(battle, side, slot, item_id);
    maybe_on_item_consumed(battle, side, slot, item_id);
    let heal = battle.side(side).active_mon(slot as usize).map_or(1, |t| (t.stats.hp / 4).max(1));
    // `[of]` the attacker: heal() takes its source from the Hit event (sim/battle.ts heal).
    let of = ((side, slot) != (attacker_side, attacker_slot)).then_some((attacker_side, attacker_slot));
    // onHit runs in runMoveEffects, before the hit's secondaries give a status.
    let given = battle.enigma_status_before.take();
    let shown = battle.side(side).active_mon(slot as usize).map(|t| t.status);
    if let (Some(old), Some(t)) = (given, battle.side_mut(side).active_mon_mut(slot as usize)) {
        t.status = old.0; // AUDIT-OK: put back below, for the line only.
    }
    eat_heal(battle, side, slot, heal, "Enigma Berry", of, given.is_some_and(|g| !g.1));
    if let (Some(_), Some(now), Some(t)) = (given, shown, battle.side_mut(side).active_mon_mut(slot as usize)) {
        t.status = now; // AUDIT-OK: as it was.
    }
}

/// Kee Berry (+1 Def after a physical move) and Maranga Berry (+1 Sp. Def after a
/// special one), once per move (data/items.ts keeberry, marangaberry
/// onAfterMoveSecondary). <https://bulbapedia.bulbagarden.net/wiki/Kee_Berry>,
/// <https://bulbapedia.bulbagarden.net/wiki/Maranga_Berry>.
#[inline(never)]
pub(crate) fn kee_or_maranga_berry(
    battle: &mut Battle,
    side: SideRef,
    slot: u8,
    attacker_side: SideRef,
    attacker_slot: u8,
    move_id: u16,
    item_id: u16,
) {
    let (wanted, stat) = if item_id == data::item_id::KEEBERRY { (0, 1) } else { (1, 3) };
    if battle.hit_category(attacker_side, attacker_slot, move_id) != wanted
    {
        return;
    }
    eat_kee_or_maranga(battle, side, slot, item_id, stat);
}

/// Future Sight and Doom Desire are special moves to the Maranga Berry
/// (data/conditions.ts futuremove onEnd runs the hit's AfterMoveSecondary).
#[inline(never)]
pub(crate) fn maranga_berry_future(battle: &mut Battle, side: SideRef, slot: u8) {
    eat_kee_or_maranga(battle, side, slot, data::item_id::MARANGABERRY, 3);
}

fn eat_kee_or_maranga(battle: &mut Battle, side: SideRef, slot: u8, item_id: u16, stat: u8) {
    #[cfg(feature = "ps-rng")]
    if battle.rng_mut().is_ps() && battle.side(side).active_mon(slot as usize).is_some_and(|t| t.is_alive() && t.effective_item_id() == item_id) {
        battle.ps_try_eat_ties(side, slot);
    }
    if !battle.side(side).active_mon(slot as usize).is_some_and(|t| t.is_alive() && t.effective_item_id() == item_id)
        || !can_eat_berry(battle, side, item_id)
        // The faints before AfterMoveSecondary ended the gas: a foe's Unnerve is back
        // (sim/battle-actions.ts hitStepMoveHitLoop, data/abilities.ts neutralizinggas).
        || crate::ability::gas_down(battle)
            && battle.side(side.opposing()).any_active(|m| {
                m.is_alive() && crate::ability::unnerves(crate::ability::current_ability(m)) && !m.volatiles.has(crate::pokemon::VolatileKind::GastroAcid)
            })
    {
        return;
    }
    battle.p_item_line("-enditem", side, slot, item_id, "|[eat]");
    if let Some(t) = battle.side_mut(side).active_mon_mut(slot as usize) {
        t.consume_item();
    }
    // boost() returns false once the last foe is gone (sim/battle.ts boost).
    if !crate::ability::foes_all_down(battle, side) {
        battle.p_boost_fx(crate::protocol::BoostFx::Item(item_id));
        let n = ripened(battle, side, slot);
        battle.rises_at = crate::battle::RISES_LATE;
        battle.apply_boosts(side, slot, &[(stat, n)], side, slot);
        battle.rises_at = 0;
    }
    after_berry_eaten(battle, side, slot, item_id);
    maybe_on_item_consumed(battle, side, slot, item_id);
}

/// `pokemon.hp <= pokemon.maxhp / 4`, or half with Gluttony: when the pinch
/// berries are eaten (data/items.ts custapberry, liechiberry, ...).
pub(crate) fn in_a_pinch(m: &crate::pokemon::Pokemon) -> bool {
    m.current_hp * 4 <= m.stats.hp
        || (m.current_hp * 2 <= m.stats.hp && m.effective_ability_id() == data::ability_id::GLUTTONY && !m.gluttony_off)
}

/// Custap Berry's onFractionalPriority, run as the holder's move is queued: eaten
/// in a pinch, which gives +0.1 priority. A Status move under Mycelium Might
/// doesn't eat it (data/items.ts custapberry; sim/battle-queue.ts:249).
/// <https://bulbapedia.bulbagarden.net/wiki/Custap_Berry>.
#[inline(never)]
pub(crate) fn eat_custap(battle: &mut Battle, side: SideRef, slot: u8, move_id: u16) -> bool {
    let item_id = data::item_id::CUSTAPBERRY;
    let status = move_id != u16::MAX && data::MOVES[move_id as usize].category == 2;
    #[cfg(feature = "ps-rng")]
    if battle.rng_mut().is_ps()
        && battle.side(side).active_mon(slot as usize).is_some_and(|m| {
            m.is_alive() && m.effective_item_id() == item_id && in_a_pinch(m) && !(status && m.effective_ability_id() == data::ability_id::MYCELIUMMIGHT)
        })
    {
        battle.ps_try_eat_ties(side, slot);
    }
    if !battle.side(side).active_mon(slot as usize).is_some_and(|m| {
        m.is_alive()
            && m.effective_item_id() == item_id
            && in_a_pinch(m)
            && !(status && m.effective_ability_id() == data::ability_id::MYCELIUMMIGHT)
    }) || !can_eat_berry(battle, side, item_id)
    {
        return false;
    }
    battle.p_item_line("-enditem", side, slot, item_id, "|[eat]");
    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        m.consume_item();
    }
    after_berry_eaten(battle, side, slot, item_id);
    maybe_on_item_consumed(battle, side, slot, item_id);
    pmon!(battle, "-activate", side, slot, "|item: Custap Berry|[consumed]");
    true
}

fn damaging_hit_item(
    battle: &mut Battle,
    target_side: SideRef,
    target_slot: u8,
    attacker_side: SideRef,
    attacker_slot: u8,
    move_id: u16,
) {
    // Air Balloon pops even when the hit KO'd the holder — PS announces
    // `-enditem ... [silent]` then proceeds. We mirror by consuming
    // regardless of `is_alive`; the rest of the function still gates on
    // alive (Jaboca recoil into a fainted defender's attacker would be
    // wrong-headed).
    let raw_item_id = match battle.side(target_side).active_mon(target_slot as usize) {
        Some(m) => m.effective_item_id(),
        None => return,
    };
    if raw_item_id == data::item_id::AIRBALLOON {
        pop_air_balloon(battle, target_side, target_slot);
    }
    if matches!(raw_item_id, data::item_id::JABOCABERRY | data::item_id::ROWAPBERRY) {
        retaliation_berry(battle, target_side, target_slot, attacker_side, attacker_slot, move_id, raw_item_id);
        return;
    }
    let item_id = match battle.side(target_side).active_mon(target_slot as usize) {
        Some(m) if m.is_alive() => m.effective_item_id(),
        _ => return,
    };
    // Weakness Policy — PS `data/items.ts:7602-7606` weaknesspolicy
    //   onDamagingHit(damage, target, source, move) {
    //     if (!move.damage && !move.damageCallback &&
    //         target.getMoveHitData(move).typeMod > 0) target.useItem();
    //   }
    // +2 Atk / +2 SpA (`boosts`), consumed. typeMod is the hit's real
    // effectiveness: the move's runtime type (-ate, Weather Ball, Tera Blast,
    // Liquid Voice, ...) against the holder's current (Tera) types, with
    // Freeze-Dry / Scrappy handled by `effectiveness_for_attack`. Fixed-damage
    // moves (Seismic Toss, Super Fang, Counter, ...) never trigger it. Self-
    // boost → Clear Amulet / Clear Body don't gate it.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Weakness_Policy>.
    if item_id == data::item_id::WEAKNESSPOLICY
        && data::MOVES[move_id as usize].category != 2
        && !is_fixed_damage_move(move_id)
    {
        let super_effective = hit_is_super_effective(battle, target_side, target_slot, attacker_side, attacker_slot, move_id);
        if super_effective {
            if let Some(t) = battle.side_mut(target_side).active_mon_mut(target_slot as usize) {
                t.consume_item();
            }
            battle.p_item_line("-enditem", target_side, target_slot, item_id, "");
            battle.p_boost_fx(crate::protocol::BoostFx::Item(item_id));
            battle.apply_boosts(target_side, target_slot, &[(0, 2), (2, 2)], target_side, target_slot);
        }
    }
    // Air Balloon pop: handled above the alive-gate. PS
    // `data/items.ts:airballoon onDamagingHit` consumes the item on every
    // damaging hit; Ground immunity in `Pokemon::is_grounded` reads the
    // slug, so the sentinel `u16::MAX` immediately drops the immunity.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Air_Balloon>.
    // Booster orbs — type-match hit consumes for +1 stat:
    //   absorbbulb   Water →  +1 SpA (PS data/items.ts:58)
    //   cellbattery  Electric → +1 Atk (PS data/items.ts:744)
    //   snowball     Ice → +1 Atk (PS data/items.ts:5835)
    //   luminousmoss Water →  +1 SpD (PS data/items.ts:3556)
    // Each `onDamagingHit(damage, target, source, move)` checks
    // `move.type === '<Type>'` then `target.useItem()` followed by
    // `boost({stat: 1})`. The hit's category (Phys/Spec) doesn't matter
    // for these — only the move type. No Magic Guard gate; the boost is
    // a self-boost so Clear Body / Clear Amulet don't block (those gate
    // OPPOSING boosts). Bulbapedia hub:
    // <https://bulbapedia.bulbagarden.net/wiki/Absorb_Bulb>.
    // Aura Wheel's onModifyType has already run (data/moves.ts:801-807):
    // Dark from a Morpeko-Hangry, so it doesn't trigger Cell Battery.
    let move_type = crate::ability::hit_move_type(battle, attacker_side, attacker_slot, move_id);
    // (slug, required type, stat index — 0=Atk, 2=SpA, 3=SpD).
    let booster_entry = match item_id {
        data::item_id::ABSORBBULB   => Some((2u8, 2usize)), // Water → SpA
        data::item_id::CELLBATTERY  => Some((3u8, 0usize)), // Electric → Atk
        data::item_id::SNOWBALL     => Some((5u8, 0usize)), // Ice → Atk
        data::item_id::LUMINOUSMOSS => Some((2u8, 3usize)), // Water → SpD
        _ => None,
    };
    if let Some((req_type, stat_idx)) = booster_entry {
        if move_type == req_type {
            if let Some(t) = battle
                .side_mut(target_side)
                .active_mon_mut(target_slot as usize)
            {
                t.consume_item();
            }
            // Booster-orb self-boost (+1) on the type-matched hit.
            battle.p_item_line("-enditem", target_side, target_slot, item_id, "");
            battle.p_boost_fx(crate::protocol::BoostFx::Item(item_id));
            battle.apply_boosts(target_side, target_slot, &[(stat_idx as u8, 1)], target_side, target_slot);
        }
        let _ = attacker_side; let _ = attacker_slot;
    }
}

/// On-switch-in hook for held items. PS canonical order on a
/// switch-in: hazards damage → Heavy Boots gate → Air Balloon
/// announce → ability `onStart` → item `onStart` → forme change.
/// We currently land hazards (Stealth Rock) and ability `on_switch_in`
/// in `Battle::do_switch` / `Battle::apply_switches`; this hook is the
/// PS slot for item-driven on-start effects:
///
///   - Booster Energy (Paradox boost trigger) — already self-fires in
///     the paradox-ability hook because PS uses `onUpdate`, not
///     `onStart`; intentionally no-op here.
///   - Air Balloon: PS emits a "popped" announce flag; the in-engine
///     side-effect (Ground immunity) is already read from the held
///     item at `is_grounded()` time, so this is a UI-only announce.
///   - Mirror Herb (gen 9): copies the foe's most recent boost on
///     switch-in. TBD.
///   - White Herb: clears negative boosts on switch-in if any are
///     pending from prior turns. TBD.
///
/// Currently a no-op stub so callers wire correctly. Per-item arms
/// land additively.
pub fn on_switch_in(battle: &mut Battle, side: SideRef, slot: u8) {
    // White Herb — PS `data/items.ts:7658-7712` (a5df8274): onStart restores
    // every negative stage and uses the item; it reruns on onAnySwitchIn
    // (priority -2), onAnyAfterMega, onAnyAfterMove and onResidual (order
    // 29). There is no onUpdate. Drop sites call `try_consume_white_herb`,
    // which waits for the end of a running move action
    // (`Battle::white_herb_after_move`). Bulbapedia:
    // <https://bulbapedia.bulbagarden.net/wiki/White_Herb>.
    // Mental Herb cleans up Encore / Taunt / etc carried across a switch.
    try_consume_mental_herb(battle, side, slot);
    // Terrain seeds — fire if the matching terrain is active when the
    // holder switches in. Mirrors PS's `onStart` arm; the `onTerrainChange`
    // arm is dispatched separately from the terrain-set sites.
    try_consume_terrain_seed(battle, side, slot);
    // Persim Berry — PS `onUpdate` also fires on switch-in if somehow
    // confused (confusion normally clears on switch, so this is a safety
    // net mirroring PS running onUpdate every tick).
    try_consume_persim_berry(battle, side, slot);
    // Room Service — PS `onStart`: consume for -1 Spe if Trick Room is
    // already active when the holder switches in.
    try_consume_room_service(battle, side, slot);
    // Its onStart adds a volatile, which sorts (data/items.ts metronome).
    if battle.side(side).active_mon(slot as usize).is_some_and(|m| m.is_alive() && m.effective_item_id() == data::item_id::METRONOME) {
        battle.ps_try_add_volatile_ties((side, slot), (side, slot));
    }
    if std::mem::take(&mut battle.herbs_wait) {
        battle.white_herb_any_switch_in();
    }
    // Commander's onAnySwitchIn and White Herb's, both priority -2, after the
    // priority -1 seeds and Room Service (data/abilities.ts commander: having an
    // onAnySwitchIn, its onStart is no SwitchIn handler, sim/battle.ts getCallback).
    if battle.defer_commander {
        try_consume_white_herb(battle, side, slot);
    } else if battle.commander_or_white_herb_active() {
        let mut order = [(side, 0), (side, 1)];
        let n = battle.format().active_count().min(2);
        if n == 2 && battle.p_res_speed(side, 1) > battle.p_res_speed(side, 0) {
            order.swap(0, 1);
        }
        battle.commanders_and_white_herbs(&order[..n]);
    }
    // onAnySwitchInPriority -3 (data/abilities.ts opportunist, data/items.ts mirrorherb);
    // a batched switch-in runs it after every White Herb (-2).
    if !battle.defer_white_herb_batch() {
        battle.flush_foe_boost_copies();
    }
    // HP-threshold berries (Sitrus et al. onUpdate) in runSwitch's Update.
    // A batch of replacements has its own pass after all of it.
    if battle.defer_white_herb_batch() && battle.turn() > 0 {
        return;
    }
    if battle.ps_entry_berries_wait {
        return;
    }
    let mut rng = battle.lend_rng();
    on_after_damage(battle, side, slot, &mut rng);
    battle.restore_rng(rng);
}

/// Terrain seed dispatch — consumes the holder's seed if it's currently
/// holding one AND the matching terrain is active. +1 Def (electricseed /
/// grassyseed) or +1 SpD (mistyseed / psychicseed). PS `data/items.ts`:
///   electricseed (1794): onStart + onTerrainChange — boost def 1 when
///                        Electric Terrain is active.
///   grassyseed   (2590): same shape, Grassy Terrain.
///   mistyseed    (4195): boost spd 1 when Misty Terrain is active.
///   psychicseed  (4898): boost spd 1 when Psychic Terrain is active.
///
/// Each handler calls `pokemon.useItem()` and short-circuits if the
/// terrain isn't active. Single use. Bulbapedia hub:
/// <https://bulbapedia.bulbagarden.net/wiki/Electric_Seed>.
///
/// Called from `on_switch_in` (matches `onStart`) AND from the terrain-set
/// sites in `battle.rs` / `ability.rs` (matches `onTerrainChange`).
pub fn try_consume_terrain_seed(battle: &mut Battle, side: SideRef, slot: u8) {
    // A flung item stays held until the fling volatile's next Update: a seed
    // Fling threw still reacts to a terrain the hit set (Seed Sower), and the
    // Update then removes nothing (data/moves.ts fling condition onUpdate).
    let flung = battle.fling_pending.filter(|&(s, sl, it)| s == side && sl == slot && it != u16::MAX).map(|p| p.2);
    let item_id = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => match (m.effective_item_id(), flung) {
            (u16::MAX, Some(it)) => it,
            (it, _) => it,
        },
        _ => return,
    };
    let flung = flung.is_some_and(|it| it == item_id);
    use crate::terrain::Terrain;
    // (item id, required terrain, stat index — 1 = Def, 3 = SpD).
    let entry = match item_id {
        data::item_id::ELECTRICSEED => Some((Terrain::Electric, 1usize)),
        data::item_id::GRASSYSEED   => Some((Terrain::Grassy,   1)),
        data::item_id::MISTYSEED    => Some((Terrain::Misty,    3)),
        data::item_id::PSYCHICSEED  => Some((Terrain::Psychic,  3)),
        _ => None,
    };
    let (req_terrain, stat_idx) = match entry {
        Some(e) => e,
        None => return,
    };
    if battle.terrain != req_terrain {
        return;
    }
    if flung {
        // fling onUpdate then sets lastItem to the empty item.
        battle.fling_pending = Some((side, slot, u16::MAX));
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            m.consumed_item = u16::MAX;
        }
    } else if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        m.consume_item();
    }
    // Booster-energy terrain orb self-boost (+1).
    // useItem's `-enditem`, then the seed's `boosts` with the item as the
    // effect (sim/pokemon.ts:1831-1836).
    battle.p_item_line("-enditem", side, slot, item_id, "");
    battle.p_boost_fx(crate::protocol::BoostFx::Item(item_id));
    battle.apply_boosts(side, slot, &[(stat_idx as u8, 1)], side, slot);
    maybe_on_item_consumed(battle, side, slot, item_id);
}

/// Persim Berry — PS `data/items.ts:4513` (persimberry).
///   onUpdate(pokemon) {
///     if (pokemon.volatiles['confusion']) pokemon.eatItem();
///   }
///   onEat(pokemon) { pokemon.removeVolatile('confusion'); }
///
/// Cures the holder's own confusion the moment it becomes confused (PS's
/// `onUpdate` runs the same tick the volatile is added). Single use — the
/// berry is consumed. Lum Berry would cure confusion too (separate PR);
/// Persim only handles confusion. Call this immediately after any site
/// that adds the Confusion volatile to the holder, and on switch-in.
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Persim_Berry>.
///
/// Lum Berry (PS `data/items.ts` lumberry) also eats on confusion
/// (`onUpdate`: `pokemon.status || pokemon.volatiles['confusion']`) and its
/// `onEat` cures both.
pub fn try_consume_persim_berry(battle: &mut Battle, side: SideRef, slot: u8) {
    use crate::pokemon::VolatileKind as VK;
    let (item_id, confused) = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => (m.effective_item_id(), m.volatiles.has(VK::Confusion)),
        _ => return,
    };
    if !matches!(item_id, data::item_id::PERSIMBERRY | data::item_id::LUMBERRY) || !confused {
        return;
    }
    on_update_cures(battle, side, slot);
}

/// Room Service — PS `data/items.ts:5305` (roomservice).
///   onStart(pokemon) {  // switch-in, priority -1
///     if (!pokemon.ignoringItem() && field.getPseudoWeather('trickroom'))
///       pokemon.useItem();
///   }
///   onAnyPseudoWeatherChange() {  // any pseudo-weather change
///     if (field.getPseudoWeather('trickroom')) pokemon.useItem();
///   }
///   boosts: { spe: -1 }
///
/// Consumes the item for -1 Speed when Trick Room is active — on switch-in
/// (if TR is already up) or the instant TR is set while the holder is out.
/// Single use. Self-boost-drop (the holder lowers its own Speed), so Clear
/// Body / Clear Amulet don't gate it. No RNG.
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Room_Service>.
pub fn try_consume_room_service(battle: &mut Battle, side: SideRef, slot: u8) {
    if battle.trick_room_turns == 0 {
        return;
    }
    let item_id = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => m.effective_item_id(),
        _ => return,
    };
    if item_id != data::item_id::ROOMSERVICE {
        return;
    }
    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        m.consume_item();
    }
    // -1 Speed self-drop (stat index 4).
    battle.p_item_line("-enditem", side, slot, item_id, "");
    battle.p_boost_fx(crate::protocol::BoostFx::Item(item_id));
    battle.apply_boosts(side, slot, &[(4, -1)], side, slot);
    maybe_on_item_consumed(battle, side, slot, item_id);
}

/// runEvent('PseudoWeatherChange'): the holders in order of the Speed they had before
/// this move, a tie shuffled (sim/battle.ts speedSort).
pub(crate) fn room_service_event(battle: &mut Battle) {
    let mut hs = [(0i64, SideRef::P1, 0u8); 4];
    let mut n = 0;
    for side in [SideRef::P1, SideRef::P2] {
        for slot in 0..battle.format().active_count().min(2) as u8 {
            if battle.side(side).active_mon(slot as usize).is_some_and(|m| m.is_alive() && m.item_id == data::item_id::ROOMSERVICE) {
                hs[n] = (battle.handler_speed(side, slot), side, slot);
                n += 1;
            }
        }
    }
    hs[..n].sort_by_key(|h| std::cmp::Reverse(h.0));
    #[cfg(feature = "ps-rng")]
    let hs = if battle.rng.is_ps() && n > 1 {
        let perm = battle.ps_shuffle_ties(&hs.map(|h| h.0)[..n], "shuffle");
        let mut out = hs;
        for (o, &p) in out[..n].iter_mut().zip(&perm) {
            *o = hs[p as usize];
        }
        out
    } else {
        hs
    };
    for &(_, side, slot) in &hs[..n] {
        try_consume_room_service(battle, side, slot);
    }
}

/// Blunder Policy — PS `sim/battle-actions.ts:740`:
///   if (!move.ohko && pokemon.hasItem('blunderpolicy') && pokemon.useItem()) {
///     this.battle.boost({ spe: 2 }, pokemon);
///   }
/// Fires when the HOLDER's own move misses due to accuracy (the `-miss`
/// branch). Consume the item and grant the user +2 Speed. OHKO moves never
/// trigger it (PS gates `!move.ohko`; the engine's OHKO accuracy path is
/// separate, so the standard-miss caller already excludes them). Self-boost,
/// so Clear Body / Clear Amulet don't gate it. No new RNG draw — the miss
/// already consumed its accuracy roll.
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Blunder_Policy>.
pub fn try_consume_blunder_policy(battle: &mut Battle, side: SideRef, slot: u8) {
    let item_id = data::item_id::BLUNDERPOLICY;
    let Some(m) = battle.side(side).active_mon(slot as usize).filter(|m| m.is_alive()) else { return };
    // Fling's thrower still holds the item it threw until the next Update, which then finds
    // the empty item (data/moves.ts fling onPrepareHit, condition onUpdate).
    let flung = battle.fling_pending == Some((side, slot, item_id)) && m.item_id == u16::MAX;
    if flung {
        battle.fling_pending = Some((side, slot, u16::MAX));
    } else if m.effective_item_id() != item_id {
        return;
    } else if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        m.consume_item();
    }
    // +2 Speed self-boost (stat index 4).
    battle.p_item_line("-enditem", side, slot, item_id, "");
    maybe_on_item_consumed(battle, side, slot, item_id);
    // hitStepAccuracy's `boost({spe: 2}, pokemon)` runs under the move, so the
    // line names no item (sim/battle-actions.ts:812). Inside Magic Bounce's TryHit the effect is the ability.
    if battle.status_bounced {
        battle.p_boost_fx(crate::protocol::BoostFx::Ability(data::ability_id::MAGICBOUNCE));
    }
    battle.apply_boosts(side, slot, &[(4, 2)], side, slot);
}

/// Run the White Herb check on a single active mon. If holder has
/// `whiteherb` AND any of `boosts[0..7]` is negative, zero those entries
/// and consume the item (sentinel `u16::MAX`). Idempotent if no negative
/// stages are present. Called after code paths that lower `boosts[i]`;
/// a no-op while a switch-in batch or a move action defers it.
/// Mental Herb — PS `data/items.ts:mentalherb`
///   onUpdate(pokemon) {
///     for (const ailment of ['attract','taunt','encore','torment','disable','healblock']) {
///       if (pokemon.volatiles[ailment]) { pokemon.removeVolatile(ailment); ... pokemon.useItem(); return; }
///     }
///   }
/// In the engine, of the listed volatiles, Attract / Encore / Taunt /
/// Disable / Torment / HealBlock exist as `VolatileKind`s. Encore and
/// Attract are actually set by a move today (the rest cure no-op until
/// their setter moves land). Item is consumed only if a listed volatile
/// was actually removed. Bulbapedia:
/// <https://bulbapedia.bulbagarden.net/wiki/Mental_Herb>.
pub(crate) fn try_consume_mental_herb(battle: &mut Battle, side: SideRef, slot: u8) {
    let item_id = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => m.effective_item_id(),
        _ => return,
    };
    if item_id != data::item_id::MENTALHERB {
        return;
    }
    use crate::pokemon::VolatileKind as VK;
    // mentalherb onUpdate: useItem, then removeVolatile in this order, each
    // printing its own onEnd line (data/items.ts, data/moves.ts).
    let kinds: [(VK, &str); 6] = [
        (VK::Attract, "|move: Attract|[from] item: Mental Herb"),
        (VK::Taunt, "|move: Taunt"),
        (VK::Encore, "|Encore"),
        (VK::Torment, "|Torment"),
        (VK::Disable, "|Disable"),
        (VK::HealBlock, "|move: Heal Block"),
    ];
    // The residual action's closing Update comes after Taunt, Encore and
    // Disable ran out (onResidualOrder 15-17; their `-end` is printed then, the
    // engine drops them at nextTurn): a timer ending this turn is already gone.
    let in_residual = battle.in_residual || battle.between_turns;
    let ending = |m: &crate::pokemon::Pokemon, k: VK| {
        in_residual
            && match k {
                VK::Taunt => m.taunt_turns() == 1,
                VK::Encore => {
                    let locked = m.encored_move_slot() as usize;
                    m.encore_turns() == 1 || m.pp.get(locked).copied().unwrap_or(0) == 0
                }
                VK::Disable => m.disabled_move_slot() != 255 && m.disable_turns() == 1,
                _ => false,
            }
    };
    let Some(m) = battle.side(side).active_mon(slot as usize) else { return };
    if !kinds.iter().any(|(k, _)| m.volatiles.has(*k) && !ending(m, *k)) {
        return;
    }
    let gone = [VK::Taunt, VK::Encore, VK::Disable].map(|k| m.volatiles.has(k) && ending(m, k));
    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        m.consume_item();
        if gone[0] {
            m.volatiles.remove(VK::Taunt);
        }
        if gone[1] {
            m.clear_encore();
        }
        if gone[2] {
            m.clear_disable();
        }
        m.sync_move_locks();
    }
    battle.p_item_line("-enditem", side, slot, item_id, "");
    // useItem ends with runEvent('AfterUseItem') (Symbiosis), before the
    // volatiles go (sim/pokemon.ts useItem, data/items.ts mentalherb).
    maybe_on_item_consumed(battle, side, slot, item_id);
    mental_herb_end(battle, side, slot, kinds);
}

fn mental_herb_end(battle: &mut Battle, side: SideRef, slot: u8, kinds: [(crate::pokemon::VolatileKind, &str); 6]) {
    for (k, line) in kinds {
        let had = battle.side(side).active_mon(slot as usize).is_some_and(|m| m.volatiles.has(k));
        if had {
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                m.volatiles.remove(k);
                // Keep the `move_locks` bitset in sync (PR-LC3).
                m.sync_move_locks();
            }
            // attract onEnd prints its own silent line first (data/conditions.ts attract).
            if k == crate::pokemon::VolatileKind::Attract {
                pmon!(battle, "-end", side, slot, "|Attract|[silent]");
            }
            pmon!(battle, "-end", side, slot, "{line}");
        }
    }
}

/// A thrown Mental Herb's `fling.effect` (data/items.ts mentalherb).
pub(crate) fn mental_herb_cure(battle: &mut Battle, side: SideRef, slot: u8) {
    use crate::pokemon::VolatileKind as VK;
    mental_herb_end(battle, side, slot, [
        (VK::Attract, "|move: Attract|[from] item: Mental Herb"),
        (VK::Taunt, "|move: Taunt"),
        (VK::Encore, "|Encore"),
        (VK::Torment, "|Torment"),
        (VK::Disable, "|Disable"),
        (VK::HealBlock, "|move: Heal Block"),
    ]);
}

/// Reactive switch trigger — Eject Button.
///
/// PS `data/items.ts:ejectbutton`
///   `onAfterDamage(damage, target, source, move)`:
///     `if (source && source !== target && move && move.category !== 'Status') {
///        if (target.hp && !target.forceSwitchFlag) {
///          if (target.useItem()) target.switchFlag = true;
///        }
///      }`
/// Fires AFTER a damaging hit when the holder survives, the move was
/// non-Status, and the holder has at least one eligible bench mon (PS
/// gates implicitly via `canSwitch` inside the switchFlag resolver — a
/// holder with no bench just consumes the item and stays in, which
/// matches `force_switch_auto` returning false here). We consume the
/// item regardless of whether a swap actually happens (PS's `useItem`
/// runs before the switchFlag resolver), matching the announce-then-
/// resolve order.
///
/// V1 simplification: caller does not supply the replacement; we
/// auto-pick the first eligible bench mon via
/// `Battle::force_switch_auto`. Caller-supplied replacements via a
/// `StepResult::PendingReplacement` round-trip are a follow-up PR.
///
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Eject_Button>.
///
/// Returns true if the holder was switched out (caller may want to
/// short-circuit follow-on per-hit effects on that target — currently
/// we just return the bool so callers can stop iterating attacker hits
/// against this slot if desired).
pub(crate) fn try_consume_eject_button(
    battle: &mut Battle,
    target_side: SideRef,
    target_slot: u8,
) -> bool {
    let (alive, item_id) = match battle.side(target_side).active_mon(target_slot as usize) {
        // Klutz / Embargo / Magic Room leave it unused (sim/pokemon.ts ignoringItem).
        Some(m) => (m.is_alive(), m.effective_item_id()),
        None => return false,
    };
    if !alive || item_id != data::item_id::EJECTBUTTON {
        return false;
    }
    if battle.first_bench_index(target_side).is_none() {
        return false;
    }
    // ...nor while either half of a Commander pair (data/items.ts ejectbutton).
    if battle.side(target_side).active_mon(target_slot as usize).is_some_and(|m| m.commanding || m.commanded) {
        return false;
    }
    // ejectbutton onAfterMoveSecondary: not when already being forced out
    // (`target.forceSwitchFlag`, data/items.ts).
    if battle.force_switch_flags[target_side as usize][(target_slot as usize).min(1)] {
        return false;
    }
    // One Eject Button per move: not while another active is already
    // switching out by item or ability (`pokemon.switchFlag === true`,
    // data/items.ts ejectbutton).
    for side in [SideRef::P1, SideRef::P2] {
        for slot in 0..battle.format().active_count() {
            if battle.side(side).active_mon(slot).is_some_and(|m| m.is_alive() && m.pending_switch_is_forced()) {
                return false;
            }
        }
    }
    // Consume the item, then force-switch.
    let phases = battle.decision_phases;
    battle.p_item_line("-enditem", target_side, target_slot, item_id, "");
    if let Some(t) = battle.side_mut(target_side).active_mon_mut(target_slot as usize) {
        t.consume_item();
        // PS sets `target.switchFlag`: the player picks the replacement
        // after the move (sim/battle.ts runAction -> makeRequest('switch')).
        // With decision phases the caller's queued pick is honoured.
        if phases {
            // useItem's AfterUseItem: the holder's Unburden doubles the Speed its
            // switch action sorts on.
            t.unburden_active |= t.effective_ability_id() == data::ability_id::UNBURDEN;
            t.set_pending_forced_switch();
        }
    }
    // Symbiosis passes over a mon that is about to leave, but its handler sorts (data/abilities.ts symbiosis).
    if phases {
        crate::ability::after_use_item_ties(battle, target_side, target_slot);
        return true;
    }
    battle.force_switch_auto(target_side, target_slot)
}

/// Reactive switch trigger — Red Card.
///
/// PS `data/items.ts:5152` redcard `onAfterMoveSecondary`: a damaging hit
/// from a living attacker that has a bench, neither side already flagged
/// to be dragged: the card is used up, and unless DragOut blocks it
/// (Suction Cups / Guard Dog / Ingrain) the attacker gets
/// `forceSwitchFlag`. It is dragged out for a random bench mon after its
/// action ends (`Battle::run_pending_drags`, PS sim/battle.ts:2821).
///
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Red_Card>.
pub(crate) fn try_consume_red_card(
    battle: &mut Battle,
    target_side: SideRef,
    target_slot: u8,
    attacker_side: SideRef,
    attacker_slot: u8,
) -> bool {
    // The item event doesn't run under Magic Room or Klutz (sim/pokemon.ts ignoringItem).
    let (alive, item_id) = match battle.side(target_side).active_mon(target_slot as usize) {
        Some(m) => (m.is_alive(), m.effective_item_id()),
        None => return false,
    };
    if !alive || item_id != data::item_id::REDCARD {
        return false;
    }
    let attacker_alive = battle
        .side(attacker_side)
        .active_mon(attacker_slot as usize)
        .is_some_and(|a| a.is_alive());
    if !attacker_alive {
        return false;
    }
    let flagged = |b: &Battle, side: SideRef, slot: u8| b.force_switch_flags[side as usize][(slot as usize).min(1)];
    if battle.first_bench_index(attacker_side).is_none()
        || flagged(battle, attacker_side, attacker_slot)
        || flagged(battle, target_side, target_slot)
    {
        return false;
    }
    // The card is used up even if the attacker can't be dragged out.
    if let Some(t) = battle.side_mut(target_side).active_mon_mut(target_slot as usize) {
        t.consume_item();
    }
    if battle.plog() {
        let of = battle.p_ident(attacker_side, attacker_slot);
        battle.p_item_line("-enditem", target_side, target_slot, item_id, &format!("|[of] {of}"));
    }
    // useItem's AfterUseItem: Symbiosis (data/abilities.ts symbiosis).
    crate::ability::on_item_consumed(battle, target_side, target_slot);
    if !battle.can_be_dragged_out(attacker_side, attacker_slot) {
        // runEvent('DragOut'): the blocker's `-activate` (data/abilities.ts
        // suctioncups, guarddog; data/moves.ts ingrain onDragOut).
        battle.p_drag_blocked(attacker_side, attacker_slot);
        return false;
    }
    battle.force_switch_flags[attacker_side as usize][(attacker_slot as usize).min(1)] = true;
    true
}

/// The Start of an item its holder was just given (sim/pokemon.ts setItem): Air Balloon
/// announces itself; White Herb, a terrain seed, Room Service and Booster Energy are used
/// at once if they can be (data/items.ts airballoon, whiteherb, electricseed,
/// roomservice, boosterenergy onStart).
pub(crate) fn item_start(battle: &mut Battle, side: SideRef, slot: u8) {
    match battle.side(side).active_mon(slot as usize).map_or(u16::MAX, |m| m.item_id) {
        data::item_id::AIRBALLOON => battle.p_air_balloon(side, slot),
        data::item_id::WHITEHERB => white_herb_on_start(battle, side, slot),
        data::item_id::ROOMSERVICE => try_consume_room_service(battle, side, slot),
        data::item_id::BOOSTERENERGY => crate::ability::try_activate_booster_energy(battle, side, slot),
        // Neutralizing Gas lets go of its holder (sim/pokemon.ts ignoringAbility).
        data::item_id::ABILITYSHIELD => crate::ability::recompute_neutralizing_gas(battle),
        // Its volatile is back if Magic Room had ended it, and adding one sorts (data/items.ts
        // metronome onStart, sim/pokemon.ts addVolatile).
        data::item_id::METRONOME => {
            battle.ps_try_add_volatile_ties((side, slot), (side, slot));
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize).filter(|m| m.metronome_move == crate::pokemon::METRONOME_GONE) {
                m.metronome_move = u16::MAX;
            }
        }
        _ => try_consume_terrain_seed(battle, side, slot),
    }
}

#[inline]
/// data/items.ts whiteherb onStart from setItem: at once, not after the move.
pub(crate) fn white_herb_on_start(battle: &mut Battle, side: SideRef, slot: u8) {
    // singleEvent('Start') skips the ignoringItem check, so a Klutz or Magic Room
    // holder uses it too (sim/battle.ts singleEvent).
    if battle.side(side).active_mon(slot as usize).is_some_and(|m| m.is_alive() && m.item_id == data::item_id::WHITEHERB) {
        use_white_herb(battle, side, slot, data::item_id::WHITEHERB);
    }
}

pub(crate) fn try_consume_white_herb(battle: &mut Battle, side: SideRef, slot: u8) {
    // Raw-item prefilter: only a White Herb holder can consume one.
    if battle.side(side).active_mon(slot as usize).is_some_and(|m| m.item_id == data::item_id::WHITEHERB) {
        try_consume_white_herb_inner(battle, side, slot);
    }
}

fn try_consume_white_herb_inner(battle: &mut Battle, side: SideRef, slot: u8) {
    if battle.herbs_wait || battle.white_herb_deferred() {
        return;
    }
    try_consume_white_herb_now(battle, side, slot);
}

/// White Herb's onAnyAfterMove for one holder, ahead of the action's deferred
/// sweep: a handler sorted before another AfterMove handler.
pub(crate) fn white_herb_after_move_now(battle: &mut Battle, side: SideRef, slot: u8) {
    if battle.side(side).active_mon(slot as usize).is_some_and(|m| m.item_id == data::item_id::WHITEHERB) {
        try_consume_white_herb_now(battle, side, slot);
    }
}

fn try_consume_white_herb_now(battle: &mut Battle, side: SideRef, slot: u8) {
    let item_id = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => m.effective_item_id(),
        _ => return,
    };
    if item_id == data::item_id::WHITEHERB {
        use_white_herb(battle, side, slot, item_id);
    }
}

fn use_white_herb(battle: &mut Battle, side: SideRef, slot: u8, item_id: u16) {
    // Its Use event is suppressed for a holder ignoring its item: the herb goes, the
    // stages stay (sim/battle.ts singleEvent, data/items.ts whiteherb onUse).
    let works = battle.side(side).active_mon(slot as usize).is_some_and(|m| m.effective_item_id() == item_id);
    if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
        if m.boosts.iter().any(|&b| b < 0) {
            if works {
                m.boosts.iter_mut().for_each(|b| *b = (*b).max(0));
            }
            m.consume_item();
        }
    }
    // White Herb's useItem, then its clearNegativeBoost (data/items.ts whiteherb).
    if battle.side(side).active_mon(slot as usize).is_some_and(|m| m.item_id == u16::MAX) {
        battle.p_item_line("-enditem", side, slot, item_id, "");
        if works {
            pmon!(battle, "-clearnegativeboost", side, slot, "|[silent]");
        }
    }
    maybe_on_item_consumed(battle, side, slot, item_id);
}

/// End-of-turn item residual: heals / damage from held items.
///
/// Called from `Battle::resolve_end_of_turn` for each active mon.
pub fn on_residual(battle: &mut Battle, side: SideRef, slot: u8) {
    let item_id = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => m.effective_item_id(),
        _ => return,
    };
    if item_id == data::item_id::LEFTOVERS {
        let before = battle.side(side).active_mon(slot as usize).map_or(0, |m| m.current_hp);
        // ripen onTryHeal announces itself for Leftovers without doubling it
        // (data/abilities.ts).
        if battle.side(side).active_mon(slot as usize).is_some_and(|m| m.effective_ability_id() == data::ability_id::RIPEN && !m.is_heal_blocked()) {
            pmon!(battle, "-activate", side, slot, "|ability: Ripen");
        }
        // Heal 1/16 max HP, capped at max. Heal Block vetoes the recovery
        // (PS Heal Block `onTryHeal`).
        if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
            if !m.is_heal_blocked() {
                let heal = (m.stats.hp / 16).max(1);
                m.current_hp = m.current_hp.saturating_add(heal).min(m.stats.hp);
            }
        }
        if battle.side(side).active_mon(slot as usize).is_some_and(|m| m.current_hp != before) {
            battle.p_heal(side, slot, "|[from] item: Leftovers");
        }
    }
    // Black Sludge — PS `data/items.ts:blacksludge`:
    //   onResidual(pokemon) {
    //     if (pokemon.hasType('Poison')) this.heal(pokemon.baseMaxhp / 16);
    //     else this.damage(pokemon.baseMaxhp / 8);
    //   }
    // (Magic Guard blocks the damage branch — PS `onDamage` returns
    // false for any non-Move source, which Black Sludge's residual
    // ticks count as.) Poison type code = 7 per `data/build.rs` TYPE_NAMES.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Black_Sludge>.
    if item_id == data::item_id::BLACKSLUDGE {
        let mon = match battle.side(side).active_mon(slot as usize) {
            Some(m) => m,
            None => return,
        };
        // hasType reads the live typing: Tera, Soak (sim/pokemon.ts hasType).
        let (types, n) = mon.effective_types();
        let is_poison = types[..n as usize].contains(&7) || mon.added_type == 7;
        let magic_guard = crate::ability::has_magic_guard(mon);
        if is_poison {
            let before = battle.side(side).active_mon(slot as usize).map_or(0, |m| m.current_hp);
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                // Heal Block vetoes the recovery (PS Heal Block `onTryHeal`).
                if !m.is_heal_blocked() {
                    let heal = (m.stats.hp / 16).max(1);
                    m.current_hp = m.current_hp.saturating_add(heal).min(m.stats.hp);
                }
            }
            if battle.side(side).active_mon(slot as usize).is_some_and(|m| m.current_hp != before) {
                battle.p_heal(side, slot, "|[from] item: Black Sludge");
            }
        } else {
            battle.ps_damage_event((side, slot));
            if !magic_guard {
                if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                    let chip = (m.stats.hp / 8).max(1);
                    m.current_hp = m.current_hp.saturating_sub(chip);
                    if m.current_hp == 0 {
                        m.fainted = true;
                    }
                }
                battle.p_damage(side, slot, "|[from] item: Black Sludge");
            }
        }
    }
    // Sticky Barb is PS order 28 — fires AFTER status DOT (9-10), not
    // alongside Leftovers / Black Sludge. See `on_residual_late`
    // below; the dispatcher in battle.rs calls it in the correct slot
    // of resolve_end_of_turn.
    //
    // Future: sitrusberry
    // (one-shot on ≤50% HP — handled in damage-side hook), focussash
    // (one-shot — handled on fatal hit, not residual), lifeorb (handled
    // on attack hit, not residual), choice items (modify A/D), etc.
}

/// Late item residuals (PS onResidualOrder ≥ 25). Currently:
/// Sticky Barb (order 28, sub-order 3 — chip holder 1/8 max HP).
///
/// Called from `Battle::resolve_end_of_turn` AFTER status DOT and
/// Leech Seed, just before the ability residual phase. Splitting
/// early/late lets us match PS ordering when a holder has BOTH burn
/// and Sticky Barb: PS chips burn first (order 10) then Sticky Barb
/// (order 28), so a fatal burn shadows the Sticky Barb tick.
pub fn on_residual_late(battle: &mut Battle, side: SideRef, slot: u8) {
    let item_id = match battle.side(side).active_mon(slot as usize) {
        Some(m) if m.is_alive() => m.effective_item_id(),
        _ => return,
    };
    // Pickup got it in this residual.
    if battle.item_fresh & 1u8 << (side as u8 * 2 + slot.min(1)) != 0 {
        return;
    }
    // Sticky Barb — PS `data/items.ts:stickybarb` onResidual:
    //   this.damage(pokemon.baseMaxhp / 8);
    // No type gate; Magic Guard blocks. PR-216 mechanic; PR-218
    // moves to the correct PS order. Contact-swap arm (`onHit`)
    // deferred to a follow-up.
    if item_id == data::item_id::STICKYBARB {
        let mon = match battle.side(side).active_mon(slot as usize) {
            Some(m) => m,
            None => return,
        };
        let magic_guard = crate::ability::has_magic_guard(mon);
        battle.ps_damage_event((side, slot));
        if !magic_guard {
            if let Some(m) = battle.side_mut(side).active_mon_mut(slot as usize) {
                let chip = (m.stats.hp / 8).max(1);
                m.current_hp = m.current_hp.saturating_sub(chip);
                if m.current_hp == 0 {
                    m.fainted = true;
                }
            }
            battle.p_damage(side, slot, "|[from] item: Sticky Barb");
        }
    }
    // Flame Orb — PS `data/items.ts:flameorb`
    // `onResidualOrder: 28, onResidualSubOrder: 4,
    //  onResidual(pokemon) { pokemon.trySetStatus('brn', pokemon); }`
    // Suborder 4 fires AFTER Sticky Barb (suborder 3), so a holder
    // KO'd by Sticky Barb never reaches the burn-set step. Fire-type
    // immunity is handled inside `try_set_status` (the type-immunity
    // table). Magic Guard / status guards block ONLY damage, not the
    // status set itself — PS's `trySetStatus` runs the normal status
    // pipeline regardless.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Flame_Orb>.
    if item_id == data::item_id::FLAMEORB {
        // Re-check the slot is alive after the Sticky Barb arm above —
        // PS's residual scheduler skips KO'd mons within the same
        // suborder boundary.
        let still_alive = battle
            .side(side)
            .active_mon(slot as usize)
            .is_some_and(|m| m.is_alive());
        if still_alive {
            battle.p_status_fx(crate::protocol::StatusFx::Item(item_id));
            // trySetStatus('brn', pokemon): the holder is the source (data/items.ts flameorb).
            battle.try_set_status_from_src(side, slot, crate::pokemon::Status::Burn, side, slot);
        }
    }
    // Toxic Orb — PS `data/items.ts:toxicorb`
    // `onResidualOrder: 28, onResidualSubOrder: 4,
    //  onResidual(pokemon) { pokemon.trySetStatus('tox', pokemon); }`
    // Same residual slot as Flame Orb (mutually-exclusive in practice
    // — a mon holds one item — but kept as sibling arms for parity).
    // Poison/Steel-type immunity is handled by `try_set_status`'s
    // type-immunity table; tox upgrades to plain psn for Poison-types
    // (PS routes through the same trySetStatus path, our impl checks
    // both psn and tox in `is_type_immune_to_status`).
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Toxic_Orb>.
    if item_id == data::item_id::TOXICORB {
        let still_alive = battle
            .side(side)
            .active_mon(slot as usize)
            .is_some_and(|m| m.is_alive());
        if still_alive {
            battle.p_status_fx(crate::protocol::StatusFx::Item(item_id));
            // trySetStatus('tox', pokemon): the holder is the source, so its
            // own Corrosion lets a Poison or Steel type be poisoned (data/items.ts toxicorb).
            battle.try_set_status_from_src(side, slot, crate::pokemon::Status::Toxic, side, slot);
        }
    }
    // (one-shot on ≤50% HP — handled in damage-side hook), focussash
    // (one-shot — handled on fatal hit, not residual), lifeorb (handled
    // on attack hit, not residual), choice items (modify A/D), etc.
}

#[cfg(test)]
mod inert_tests {
    /// Every behavioral item arm in the engine is a string-literal slug
    /// match (e.g. `if slug == "leftovers"`) in one of these four source
    /// files. So "this inert item has no behavioral arm" is machine-checked
    /// by asserting no inert slug appears as a `"<slug>"` literal in any of
    /// them. Pairs with the data-crate `inert_items_registry_is_consistent`
    /// test (which proves each inert slug resolves to a real ITEMS row).
    const ITEM_SRC: &str = include_str!("item.rs");
    const BATTLE_SRC: &str = include_str!("battle.rs");
    const DAMAGE_SRC: &str = include_str!("damage.rs");
    const ABILITY_SRC: &str = include_str!("ability.rs");

    #[test]
    fn inert_items_have_no_behavioral_arm() {
        // This very file (`item.rs`) names some inert slugs inside the
        // doc comment / category list below as literals; strip the test
        // module out before scanning so it doesn't self-trip.
        let item_src = ITEM_SRC
            .split("mod inert_tests")
            .next()
            .unwrap_or(ITEM_SRC);
        let sources = [item_src, BATTLE_SRC, DAMAGE_SRC, ABILITY_SRC];
        for slug in vgc_engine_data::INERT_ITEMS {
            let needle = format!("\"{slug}\"");
            for src in sources {
                assert!(
                    !src.contains(&needle),
                    "inert item {slug:?} has a behavioral arm in the engine \
                     source — it should be inert-by-design, not handled. \
                     Remove it from INERT_ITEMS or remove the arm."
                );
            }
        }
    }
}

/// PS moves with a fixed `damage` or a `damageCallback` (data/moves.ts):
/// their hit carries no type-effectiveness for items that read typeMod.
pub(crate) fn is_fixed_damage_move(move_id: u16) -> bool {
    matches!(
        move_id,
        data::move_id::SEISMICTOSS | data::move_id::NIGHTSHADE
            | data::move_id::DRAGONRAGE | data::move_id::SONICBOOM
            | data::move_id::SUPERFANG | data::move_id::RUINATION
            | data::move_id::ENDEAVOR | data::move_id::FINALGAMBIT
            | data::move_id::COUNTER | data::move_id::MIRRORCOAT
            | data::move_id::METALBURST | data::move_id::COMEUPPANCE
            | data::move_id::PSYWAVE | data::move_id::NATURESMADNESS
            | data::move_id::GUARDIANOFALOLA
    )
}
