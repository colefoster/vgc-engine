//! Action-order resolution for one battle turn.
//!
//! Pure function over a (Battle snapshot, choices, RNG). PS resolves
//! actions in this order:
//!
//!   1. Switches (PS treats them as priority +6; in our scope they don't
//!      interact, so we order them deterministically by (side, slot)).
//!   2. Moves, sorted by:
//!        - priority bracket (desc) — Fake Out +3 before Tackle 0 before
//!          Trick Room −7
//!        - effective speed (desc) — boosts applied, paralysis halved
//!        - genuine speed ties broken by a Fisher-Yates shuffle that draws
//!          RNG ONLY when ≥2 actions share the full sort key — mirroring PS
//!          `speedSort` (`sim/battle.ts:428`) + `prng.shuffle`
//!          (`sim/prng.ts:150`). A fully speed-ordered turn draws ZERO
//!          tie-RNG, keeping the downstream stream in phase with PS.
//!   3. End-of-turn effects (its own PR).
//!
//! Deferred to subsequent PRs (each adds a single multiplier or override
//! into `effective_speed` / priority computation):
//!   - Trick Room (priority sort *reversed* under Trick Room)
//!   - Tailwind ×2 speed, Swift Swim / Chlorophyll / Sand Rush ×2
//!   - Choice Scarf ×1.5 speed
//!   - Quick Claw / Quark Drive / Custap Berry (priority bumps)
//!   - Stall / Mycelium Might (priority drops)
//!   - Prankster +1 priority to status moves
//!   - Gale Wings +1 priority to Flying-type moves at full HP

use crate::battle::Battle;
use crate::choice::Choice;
use crate::damage::apply_boost;
use crate::pokemon::{Pokemon, Status};
use crate::rng::Rng;
use crate::side::SideRef;
use vgc_engine_data as data;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledAction {
    pub side: SideRef,
    pub actor_slot: u8,
    pub choice: Choice,
}

/// Inert placeholder used to fill the unused tail of the fixed action
/// buffers. Never observed: `ActionOrder` only ever exposes `buf[..len]`.
const PLACEHOLDER_ACTION: ScheduledAction = ScheduledAction {
    side: SideRef::P1,
    actor_slot: 0,
    choice: Choice::Pass { actor_slot: 0 },
};

/// Inline capacity of [`ActionOrder`]. VGC self-play passes at most 4
/// actions per turn (2 mons × 2 sides), so the hot loop stays entirely on
/// the stack. The larger margin (8) also covers normal doubles turns where
/// both sides queue replacements; only the offline replay scorer — which
/// crams a whole PS turn's worth of mid-turn replacement switches into one
/// `step()` — can exceed it, and that path spills to the heap (see
/// [`ActionOrder::Heap`]). The self-play hot loop NEVER spills.
const ACTION_INLINE_CAP: usize = 8;

/// Result of [`action_order`]: an ordered list of this turn's actions.
///
/// Inline-by-default, heap-free for every VGC self-play turn. Derefs to
/// `&[ScheduledAction]`, so every existing call site (`order.iter()`,
/// `order[i..]`, `order[0]`, `order.len()`) keeps working unchanged.
#[derive(Debug, Clone)]
pub enum ActionOrder {
    /// Stack-allocated common case (≤ [`ACTION_INLINE_CAP`] actions).
    Inline {
        buf: [ScheduledAction; ACTION_INLINE_CAP],
        len: usize,
    },
    /// Spill for pathologically large offline replay turns. Never hit by
    /// the self-play `step()` hot loop.
    Heap(Vec<ScheduledAction>),
}

impl ActionOrder {
    #[inline]
    fn new() -> Self {
        ActionOrder::Inline { buf: [PLACEHOLDER_ACTION; ACTION_INLINE_CAP], len: 0 }
    }

    #[inline]
    fn push(&mut self, a: ScheduledAction) {
        match self {
            ActionOrder::Inline { buf, len } => {
                if *len < ACTION_INLINE_CAP {
                    buf[*len] = a;
                    *len += 1;
                } else {
                    // Overflow: migrate to heap (offline path only).
                    let mut v: Vec<ScheduledAction> = buf[..*len].to_vec();
                    v.push(a);
                    *self = ActionOrder::Heap(v);
                }
            }
            ActionOrder::Heap(v) => v.push(a),
        }
    }

    #[inline(always)]
    pub fn as_slice(&self) -> &[ScheduledAction] {
        match self {
            ActionOrder::Inline { buf, len } => &buf[..*len],
            ActionOrder::Heap(v) => v.as_slice(),
        }
    }

    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [ScheduledAction] {
        match self {
            ActionOrder::Inline { buf, len } => &mut buf[..*len],
            ActionOrder::Heap(v) => v.as_mut_slice(),
        }
    }

    /// Re-position the pending move action of `(side, slot)` within the
    /// still-unprocessed tail of the queue (indices `after + 1 ..`).
    ///
    /// `to_front = true` (After You) moves it to act immediately next — i.e.
    /// to index `after + 1`, sliding the actions it jumped over back by one.
    /// `to_front = false` (Quash) moves it to act last — to the end of the
    /// queue, sliding the actions after it forward by one. Only move /
    /// terastallize actions are matched (switches already ran up-front). A
    /// no-op when the target has no pending action left this turn — which is
    /// exactly when PS's After You / Quash `onHit` returns false. Pure
    /// in-place rotation; no allocation.
    pub fn reorder_remaining(&mut self, after: usize, side: SideRef, slot: u8, to_front: bool) {
        let s = self.as_mut_slice();
        let start = after + 1;
        if start >= s.len() {
            return;
        }
        let Some(rel) = s[start..].iter().position(|a| {
            a.side == side
                && a.actor_slot == slot
                && matches!(
                    a.choice,
                    Choice::Move { .. } | Choice::Terastallize { .. } | Choice::MegaEvolve { .. }
                )
        }) else {
            return;
        };
        let j = start + rel;
        if to_front {
            // Bring index j to `start`, shifting [start, j) right by one.
            s[start..=j].rotate_right(1);
        } else {
            // Send index j to the end, shifting (j, len) left by one.
            s[j..].rotate_left(1);
        }
    }
}

impl core::ops::Deref for ActionOrder {
    type Target = [ScheduledAction];
    #[inline(always)]
    fn deref(&self) -> &[ScheduledAction] {
        self.as_slice()
    }
}

impl PartialEq for ActionOrder {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}
impl Eq for ActionOrder {}

impl<'a> IntoIterator for &'a ActionOrder {
    type Item = &'a ScheduledAction;
    type IntoIter = core::slice::Iter<'a, ScheduledAction>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

/// The items with an onModifySpe (data/items.ts).
const SPEED_ITEMS: [u64; 16] = crate::item::id_mask([
    data::item_id::CHOICESCARF,
    data::item_id::IRONBALL,
    data::item_id::MACHOBRACE,
    data::item_id::POWERANKLET,
    data::item_id::POWERBAND,
    data::item_id::POWERBELT,
    data::item_id::POWERBRACER,
    data::item_id::POWERLENS,
    data::item_id::POWERWEIGHT,
    data::item_id::QUICKPOWDER,
]);

/// The abilities with an onModifySpe (data/abilities.ts).
const SPEED_ABILITIES: [u64; 16] = crate::item::id_mask([
    data::ability_id::CHLOROPHYLL,
    data::ability_id::QUICKFEET,
    data::ability_id::SANDRUSH,
    data::ability_id::SLOWSTART,
    data::ability_id::SLUSHRUSH,
    data::ability_id::SURGESURFER,
    data::ability_id::SWIFTSWIM,
    data::ability_id::UNBURDEN,
]);

/// The chainModify of one of the [`SPEED_ITEMS`]: Choice Scarf is x1.5, Quick
/// Powder doubles an untransformed Ditto's Speed, the rest halve the holder's
/// (data/items.ts choicescarf, quickpowder, ironball, machobrace, poweranklet ... onModifySpe).
/// <https://bulbapedia.bulbagarden.net/wiki/Power_item>,
/// <https://bulbapedia.bulbagarden.net/wiki/Quick_Powder>.
#[inline(never)]
fn speed_item_modifier(mon: &Pokemon, item: u16) -> u32 {
    if item == data::item_id::CHOICESCARF {
        6144
    } else if item != data::item_id::QUICKPOWDER {
        2048
    } else if mon.species_id == data::species_id::DITTO && mon.transform_base.is_none() {
        8192
    } else {
        4096
    }
}

/// The chainModify of one of the [`SPEED_ABILITIES`] but Quick Feet, whose
/// condition is the status; 4096 when it does nothing now.
#[inline(never)]
fn speed_ability_modifier(mon: &Pokemon, ability: u16, weather: crate::weather::Weather, terrain: crate::terrain::Terrain) -> u32 {
    // Unburden — PS `data/abilities.ts:unburden` (line 5227). The
    // `unburden` volatile is latched (`unburden_active`) when the holder's
    // item is used up or taken; its `onModifySpe` returns chainModify(2)
    // ONLY while `!pokemon.item`. So we double the holder's Speed when the
    // latch is set AND it is currently itemless — a regained item silently
    // suspends the boost (the latch persists until switch-out). Hawlucha /
    // Sceptile / Hitmonlee signature.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Unburden_(Ability)>.
    if ability == data::ability_id::UNBURDEN && mon.unburden_active && mon.item_id == u16::MAX {
        return 8192;
    }
    // Weather speed abilities — PS `data/abilities.ts` `onModifySpe`
    // returns `this.chainModify(2)` for Swift Swim under Rain,
    // Chlorophyll under Sun, Sand Rush under Sand, Slush Rush under Snow.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Swift_Swim_(Ability)>.
    use crate::weather::Weather;
    let weather_double = matches!(
        (ability, weather),
        (data::ability_id::SWIFTSWIM, Weather::Rain)
            | (data::ability_id::CHLOROPHYLL, Weather::Sun)
            | (data::ability_id::SANDRUSH, Weather::Sand)
            | (data::ability_id::SLUSHRUSH, Weather::Snow)
    );
    // Surge Surfer — PS data/abilities.ts surgesurfer `onModifySpe`:
    // chainModify(2) in Electric Terrain (no grounding check).
    let surge_double = ability == data::ability_id::SURGESURFER
        && matches!(terrain, crate::terrain::Terrain::Electric);
    // effectiveWeather() is '' for a Utility Umbrella holder in sun or rain
    // (sim/pokemon.ts effectiveWeather; data/abilities.ts chlorophyll, swiftswim).
    let weather_double = weather_double && crate::damage::weather_for_holder(weather, mon) == weather;
    if weather_double || surge_double {
        return 8192;
    }
    // Slow Start — PS `data/abilities.ts:4266` while volatile alive,
    // `onModifySpe` returns chainModify(0.5). Regigigas signature.
    if ability == data::ability_id::SLOWSTART && mon.slow_start_active_turns > 0 {
        return 2048;
    }
    4096
}

/// Which side conditions with an onModifySpe are up: bit 0 Tailwind (x2), bit 1
/// the Grass Pledge swamp (x0.25). A bare bool means Tailwind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SideSpeed(pub u8);

impl From<bool> for SideSpeed {
    #[inline(always)]
    fn from(tailwind: bool) -> Self {
        SideSpeed(tailwind as u8)
    }
}

/// Speed of `mon` after stage boosts, paralysis, side conditions
/// (Tailwind), held item (Choice Scarf), Paradox booster, and weather-
/// keyed speed abilities (Swift Swim / Chlorophyll / Sand Rush / Slush
/// Rush). Trick Room is handled by the comparator at the call site.
pub fn effective_speed(
    mon: &Pokemon,
    side: impl Into<SideSpeed>,
    weather: crate::weather::Weather,
    terrain: crate::terrain::Terrain,
) -> u16 {
    // A fainted mon keeps its queued action (gen 5+) but faintMessages ran
    // clearVolatile on it (sim/battle.ts:2563): no boosts or volatiles
    // (Protosynthesis / Quark Drive, Unburden, Slow Start) in the Speed
    // the gen-8+ re-sort reads for it.
    // Nor any ModifySpe handler at all: faintMessages also sets
    // `isActive = false`, and runEvent collects no handlers for an inactive
    // target (sim/battle.ts findEventHandlers: `target.isActive ||
    // source?.isActive`), so Tailwind, paralysis, items and abilities drop
    // out: getStat('spe') is the bare stored stat.
    if !mon.is_alive() {
        return mon.stats.spe;
    }
    let boosted = apply_boost(mon.stats.spe as u32, mon.boosts[4]);
    // Quick Feet — PS `data/abilities.ts:quickfeet`:
    //   onModifySpe(spe, pokemon) {
    //     if (pokemon.status) return this.chainModify(1.5);
    //   }
    //   (and PS skips the paralysis ×0.5 in sim/pokemon.ts when the holder
    //    has Quick Feet)
    // ×1.5 Spe while statused, and paralysis no longer halves. Jolteon /
    // Linoone / Ursaring HA.
    // Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Quick_Feet_(Ability)>.
    let statused = !matches!(mon.status, Status::None);
    // The current ability: Mummy, Skill Swap and Neutralizing Gas count.
    let ability = mon.effective_ability_id();
    let speed_ability = crate::item::in_mask(&SPEED_ABILITIES, ability);
    let has_quick_feet = speed_ability && ability == data::ability_id::QUICKFEET;
    // Every onModifySpe below is a chainModify: PS chains them into one
    // 4096-based modifier (sim/battle.ts chainModify) applied once, then
    // paralysis (onModifySpePriority -101) finalModify()s and floors half
    // (data/conditions.ts par). Applying each in turn with flooring loses
    // a point (167 paralysed under Tailwind: 167, not 166).
    let mut modifier: u32 = 4096;
    let mut chain = |next: u32| modifier = (modifier * next + 2048) >> 12;
    if has_quick_feet && statused {
        chain(6144);
    }
    let side = side.into().0;
    if side != 0 {
        if side & 1 != 0 {
            chain(8192);
        }
        // grasspledge condition onModifySpe (data/moves.ts).
        if side & 2 != 0 {
            chain(1024);
        }
    }
    // Choice Scarf: ×1.5 to final speed.
    // effective_item_id: the item's onModifySpe doesn't run under Magic Room.
    let item = mon.effective_item_id();
    if crate::item::in_mask(&SPEED_ITEMS, item) {
        chain(speed_item_modifier(mon, item));
    }
    // Paradox booster on Spe (index 4): ×1.5 to speed. PS chainModify(1.5)
    // for protosynthesisspe / quarkdrivespe volatile flavors.
    if mon.boosted_stat == 4 && !mon.ability_suppressed {
        chain(6144);
    }
    if speed_ability {
        chain(speed_ability_modifier(mon, ability, weather, terrain));
    }
    // sim/battle.ts modify: tr((tr(value * modifier) + 2048 - 1) / 4096).
    let mut spe = (boosted * modifier + 2047) / 4096;
    if matches!(mon.status, Status::Paralysis) && !has_quick_feet {
        spe = spe * 50 / 100;
    }
    spe.min(u16::MAX as u32) as u16
}

/// One move action's sort key plus the action itself:
/// (negative priority, fractional-priority sub-bucket, signed speed key,
/// queue index, action) — sorted ascending. `frac_pri` resolves Custap
/// Berry (= -1, "first in bracket") vs Lagging Tail / Full Incense (= +1,
/// "last in bracket"); default 0. PS analog: `onFractionalPriority`.
///
/// The trailing `queue_index` is the action's original insertion position.
/// It is the FINAL sort key, so `sort_unstable_by_key` is deterministic
/// (replacing the old injective RNG nonce) WITHOUT drawing any RNG — and it
/// is *excluded* from the tie-group key so genuinely speed-tied actions
/// still land adjacent and get shuffled. PS's `comparePriority`
/// (`sim/battle.ts:404`) has the analogous `subOrder`/`effectOrder` tail.
type MoveEntry = (i32, i8, i64, u16, ScheduledAction);

/// PS's `FractionalPriority` rolls for one move action: Quick Draw, then
/// Quick Claw unless Quick Draw fired. Returns whether either fired (+0.1).
pub(crate) fn quick_fractional_roll(battle: &Battle, side: SideRef, actor_slot: u8, move_id: u16, rng: &mut Rng) -> bool {
    quick_fractional_source(battle, side, actor_slot, move_id, rng) != 0
}

/// [`quick_fractional_roll`], saying which fired: 1 Quick Draw, 2 Quick
/// Claw, 0 neither (a holder of both rolls Quick Draw first).
pub(crate) fn quick_fractional_source(battle: &Battle, side: SideRef, actor_slot: u8, move_id: u16, rng: &mut Rng) -> u8 {
    let Some(m) = battle.side(side).active_mon(actor_slot as usize) else { return 0 };
    let status = move_id == u16::MAX || data::MOVES[move_id as usize].category == 2;
    if m.effective_ability_id() == data::ability_id::QUICKDRAW && !status {
        // Keyed by the holder (RngDecision::Ability, docs/conformance-key-contract.md).
        let holder = (match side { SideRef::P1 => 0u8, SideRef::P2 => 2 }) + actor_slot;
        if rng.ability_chance(battle.turn() + 1, holder, data::ability_id::QUICKDRAW, 3, 10) {
            return 1;
        }
    }
    // An ignored item has no handler (sim/battle.ts findPokemonEventHandlers).
    if m.effective_item_id() == data::item_id::QUICKCLAW
        && !(status && m.effective_ability_id() == data::ability_id::MYCELIUMMIGHT)
    {
        let holder = (match side { SideRef::P1 => 0u8, SideRef::P2 => 2 }) + actor_slot;
        return if rng.item_chance(battle.turn() + 1, holder, data::item_id::QUICKCLAW, 1, 5) { 2 } else { 0 };
    }
    0
}

/// The fractional-priority sub-bucket of `side`/`actor_slot` using move
/// `mid` (`u16::MAX` = none): -1 first in its bracket, 0, +1 last.
/// `quick` is whether Quick Draw / Quick Claw fired for this move
/// ([`quick_fractional_roll`]).
///   Custap Berry (data/items.ts custapberry) at <= 1/4 HP, edible (an
///   opposing Unnerve blocks it; `battle.rs:consume_fractional_pri_items`
///   gates identically): -1. Lagging Tail / Full Incense: +1. Quick Draw /
///   Quick Claw (+0.1): -1, over those. Mycelium Might on a Status move
///   (data/abilities.ts myceliummight, -0.1): +1, over everything (Quick
///   Draw never fires on a Status move).
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Custap_Berry>,
/// <https://bulbapedia.bulbagarden.net/wiki/Lagging_Tail>,
/// <https://bulbapedia.bulbagarden.net/wiki/Mycelium_Might_(Ability)>.
pub(crate) fn fractional_key(battle: &Battle, side: SideRef, actor_slot: u8, mid: u16, quick: bool) -> i8 {
    let Some(m) = battle.side(side).active_mon(actor_slot as usize) else { return 0 };
    // The 'recharge' pseudo-move has no category (sim/pokemon.ts getLockedMove).
    // In a step the ability counts as it was when the choices committed.
    let mycelium = match battle.quick_frac {
        Some(_) => battle.mycelium_slow & (1 << (side as u8 * 2 + actor_slot.min(1))) != 0,
        None => m.effective_ability_id() == data::ability_id::MYCELIUMMIGHT,
    };
    if mycelium && !m.must_recharge && (mid == u16::MAX || data::MOVES[mid as usize].category == 2) {
        return 1;
    }
    if quick {
        return -1;
    }
    // Klutz, Embargo and Magic Room stop the items (sim/pokemon.ts ignoringItem).
    let item = m.effective_item_id();
    if item == data::item_id::CUSTAPBERRY
        && m.current_hp > 0
        && crate::item::in_a_pinch(m)
        && crate::item::can_eat_berry(battle, side, item)
    {
        -1
    } else if item == data::item_id::LAGGINGTAIL
        || item == data::item_id::FULLINCENSE
        || (m.effective_ability_id() == data::ability_id::STALL
            && !battle.mega_late_stall[side as usize][(actor_slot as usize).min(1)])
        || battle.mega_keeps_stall[side as usize][(actor_slot as usize).min(1)]
    {
        1
    } else {
        0
    }
}

/// Compute the [`MoveEntry`] sort key for one queued move/terastallize.
///
/// Draws NO speed-tie RNG (that now happens once per genuine tie group in
/// [`shuffle_tie_groups`], matching PS). It *may* still draw, for a Quick
/// Claw holder with a priority-≤0 move, one `rng.range(5)`, and for a Quick
/// Draw holder on a non-Status move, one `rng.percent_1_100_t(30)` — those
/// fractional-priority draws are UNCHANGED and fire exactly as before (PS
/// `onFractionalPriority`; see [`feedback_ps_draws_then_vetoes`]). Shared by
/// both `action_order` code paths so the RNG stream is identical regardless
/// of which path runs.
///
/// `queue_index` is the action's original insertion position, threaded
/// through as the final (RNG-free) sort key for deterministic grouping.
fn schedule_move(
    battle: &Battle,
    side: SideRef,
    actor_slot: u8,
    move_slot: u8,
    choice: Choice,
    queue_index: u16,
    rng: &mut Rng,
) -> MoveEntry {
    let tailwind = battle.side(side).conditions.speed_mods();
    let mon = battle.side(side).active_mon(actor_slot as usize);
    let (priority, frac_pri, speed) = match mon {
        Some(m) => {
            // Struggle is dispatched via the `STRUGGLE_MOVE_SLOT` sentinel,
            // not a real moveslot; map it so its priority (0) and category
            // (Physical) drive ordering correctly (e.g. so a Prankster holder
            // does NOT get the +1 status bump on Struggle).
            let mid = if move_slot == crate::choice::STRUGGLE_MOVE_SLOT {
                data::move_id::STRUGGLE
            } else {
                m.moves.get(move_slot as usize).copied().unwrap_or(u16::MAX)
            };
            // A recharging mon's action is PS's 'recharge' move (not in the
            // dex, so priority 0 and no category): data/conditions.ts
            // mustrecharge onLockMove, sim/battle.ts getActionSpeed.
            let (base_pri, category) = if mid == u16::MAX {
                (0i32, 2u8)
            } else if m.must_recharge {
                (0i32, 0u8)
            } else {
                let mv = &data::MOVES[mid as usize];
                (mv.priority as i32, mv.category)
            };
            // ModifyPriority handlers (Prankster, Grassy Glide): see
            // `effective_move_priority`. Prankster's Dark-type immunity is
            // enforced at resolve time (gen 7+), not here. Quick Claw and
            // Quick Draw are fractional priority (+0.1): see `quick` below.
            let pri_after_item = if m.must_recharge {
                base_pri
            } else {
                effective_move_priority(battle, m, mid, base_pri, category)
            };
            // Fractional-priority items:
            //   Custap Berry — PS `data/items.ts:custapberry`
            //   `onFractionalPriority(priority, pokemon) {
            //      if (pokemon.hp <= pokemon.maxhp / 4) {
            //        if (pokemon.eatItem()) return 0.1;
            //      }
            //   }`
            //   Lagging Tail / Full Incense — PS
            //   `data/items.ts:laggingtail`/`fullincense`
            //   `onFractionalPriority() { return -0.1; }`
            // Custap is consumed when it fires; the consume happens at
            // queue-build time in `battle.rs:step`
            // (`consume_fractional_pri_items`), mirroring the way Quick
            // Claw's RNG draw is committed here even though the item is a
            // one-shot. We model the fractional bump as an i8 sub-bucket:
            // -1 = first in bracket (Custap), +1 = last (Lagging Tail /
            // Full Incense), 0 = default. Bulbapedia:
            //   <https://bulbapedia.bulbagarden.net/wiki/Custap_Berry>
            //   <https://bulbapedia.bulbagarden.net/wiki/Lagging_Tail>
            //   <https://bulbapedia.bulbagarden.net/wiki/Full_Incense>
            // Fractional priority (Custap Berry, Lagging Tail / Full
            // Incense, Mycelium Might): `fractional_key`.
            // Quick Draw, then Quick Claw: PS's FractionalPriority handlers
            // (onFractionalPriorityPriority -1 and -2, so Quick Draw runs
            // first). Each returns 0.1, which we model as the "first in
            // bracket" sub-bucket as for Custap Berry.
            //   Quick Draw (data/abilities.ts:3735): a non-Status move,
            //   `randomChance(3, 10)`.
            //   Quick Claw (data/items.ts:4989): no roll for a Mycelium
            //   Might holder's Status move; otherwise `priority <= 0 &&
            //   randomChance(1, 5)`, where `priority` is the event's relay
            //   (0, or Quick Draw's 0.1), not the move's priority
            //   (sim/battle-queue.ts:249).
            // Inside a step the rolls were made as the choices committed.
            let quick = match battle.quick_frac {
                Some(q) => q[side as usize][(actor_slot as usize).min(1)],
                None => quick_fractional_roll(battle, side, actor_slot, mid, rng),
            };
            let frac = fractional_key(battle, side, actor_slot, mid, quick);
            (pri_after_item, frac, effective_speed(m, tailwind, battle.effective_weather(), battle.terrain) as i64)
        }
        None => (0, 0, 0),
    };
    // Trick Room reverses speed sort within a priority bracket (priority
    // itself is NOT reversed).
    let speed_key = battle.tr_speed_key(speed);
    (
        -priority,
        frac_pri,
        speed_key,
        queue_index,
        ScheduledAction { side, actor_slot, choice },
    )
}

/// Break genuine speed ties in the **already-sorted** move slice with an
/// in-place Fisher-Yates shuffle, drawing RNG ONLY on real ties — the exact
/// PS behavior:
///   * `speedSort` (`sim/battle.ts:428`) selection-sorts, and shuffles a
///     block only when `nextIndexes.length > 1` (≥2 actions share the full
///     sort key) — `sim/battle.ts:455`.
///   * `prng.shuffle` (`sim/prng.ts:150`) is Fisher-Yates left-to-right:
///     for a tie group of size `k` it draws exactly `k-1` values
///     (`random(i, end)`, `sim/prng.ts:152`); the rightmost element draws
///     nothing.
/// A turn with no genuine tie draws ZERO RNG here, so the downstream damage
/// / crit / secondary stream stays in phase with PS (the whole point of
/// this PR). Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/Speed#Speed_ties>.
///
/// `entries` must be pre-sorted by `(prio, frac_pri, speed_key, queue_idx)`
/// so tie groups are contiguous runs. Runs are processed front-to-back —
/// the same order PS's selection sort finds them — so the draw ORDER (not
/// just count) matches. Heap-free: operates in place on the caller's fixed
/// buffer; only `next_u64`-sized locals.
fn shuffle_tie_groups(entries: &mut [MoveEntry], rng: &mut Rng) {
    let n = entries.len();
    if n < 2 {
        return; // can't tie with yourself
    }
    // PS mode sorts the turn's queue itself, with PS's own speedSort
    // (`Battle::ps_order_turn`).
    #[cfg(feature = "ps-rng")]
    if rng.is_ps() {
        return;
    }
    // Key that defines a genuine tie: everything the games compare EXCEPT
    // the deterministic queue-index tail. (prio, frac_pri, speed_key).
    let key = |e: &MoveEntry| (e.0, e.1, e.2);
    let mut start = 0usize;
    while start < n {
        // Extend the run while the tie key matches.
        let mut end = start + 1;
        while end < n && key(&entries[end]) == key(&entries[start]) {
            end += 1;
        }
        let len = end - start;
        if len >= 2 {
            // Fisher-Yates, left-to-right; `k-1` draws (rightmost gets none).
            for i in start..end - 1 {
                let span = (end - i) as u64; // ≥ 2
                // PS `shuffle` draws `random(i, end)` — a scaled draw, not
                // a modulus — so the PS stream needs its exact index.
                #[cfg(feature = "ps-rng")]
                if rng.is_ps() {
                    let j = rng.ps_random_range("shuffle", i as u32, end as u32) as usize;
                    if j != i {
                        entries.swap(i, j);
                    }
                    continue;
                }
                let v = rng.tiebreak_shuffle_span(span);
                let j = i + (v % span) as usize;
                if j != i {
                    entries.swap(i, j);
                }
            }
        }
        start = end;
    }
}

fn move_slot_of(choice: Choice) -> Option<u8> {
    match choice {
        Choice::Move { move_slot, .. }
        | Choice::Terastallize { move_slot, .. }
        | Choice::MegaEvolve { move_slot, .. } => Some(move_slot),
        _ => None,
    }
}

/// The state-derived part of a queued move's priority, as PS's
/// getActionSpeed recomputes it (sim/battle.ts:2641-2647): the move's
/// priority, Prankster on a status move, Grassy Glide on grounded users in
/// Grassy Terrain. Mirrors [`schedule_move`] without its Quick Claw roll.
pub(crate) fn state_priority(battle: &Battle, side: SideRef, actor_slot: u8, move_slot: u8) -> i32 {
    let Some(m) = battle.side(side).active_mon(actor_slot as usize) else { return 0 };
    let mid = if move_slot == crate::choice::STRUGGLE_MOVE_SLOT {
        data::move_id::STRUGGLE
    } else {
        // A fainted mon's Transform is gone, its queued action still the copied move
        // (sim/battle.ts getActionSpeed `action.move`).
        #[cfg(feature = "ps-rng")]
        let copied = Some(battle.ps_fainted_transform_moves[side as usize][(actor_slot as usize).min(1)]).filter(|c| !m.is_alive() && c[0] != u16::MAX);
        #[cfg(not(feature = "ps-rng"))]
        let copied: Option<[u16; 4]> = None;
        copied.unwrap_or(m.moves).get(move_slot as usize).copied().unwrap_or(u16::MAX)
    };
    let (base, category) = if mid == u16::MAX {
        (0i32, 2u8)
    } else if m.must_recharge {
        (0i32, 0u8) // 'recharge' (see `schedule_move`)
    } else {
        let mv = &data::MOVES[mid as usize];
        (mv.priority as i32, mv.category)
    };
    if m.must_recharge {
        return base;
    }
    effective_move_priority(battle, m, mid, base, category)
}

/// `move.priority` of the move being used: one an Encore swapped in keeps the queued
/// move's (sim/battle-actions.ts runMove), and any other has its own.
#[inline]
pub(crate) fn running_move_priority(battle: &Battle, m: &Pokemon, mid: u16, base: i32, category: u8) -> i32 {
    if battle.encore_swapped != u16::MAX {
        let queued = &battle.moves()[battle.encore_swapped as usize];
        return move_priority(battle, m, battle.encore_swapped, queued.priority as i32, queued.category);
    }
    effective_move_priority(battle, m, mid, base, category)
}

/// A move's integer priority after the `ModifyPriority` handlers, the value
/// PS writes back to `action.move.priority` (sim/battle.ts:2643-2649) and
/// that Quick Guard / Dazzling read as `move.priority`. Fractional bumps
/// (Quick Claw, Custap) are excluded: PS keeps them in
/// `action.fractionalPriority`. `base`/`category` come from the caller's
/// move record.
pub(crate) fn effective_move_priority(battle: &Battle, m: &Pokemon, mid: u16, base: i32, category: u8) -> i32 {
    // A called move takes the active move's priority (sim/battle-actions.ts:478).
    let (mid, base, category) = if battle.called_from != u16::MAX {
        let caller = &battle.moves()[battle.called_from as usize];
        (battle.called_from, caller.priority as i32, caller.category)
    } else {
        (mid, base, category)
    };
    move_priority(battle, m, mid, base, category)
}

/// `base` after ModifyPriority.
#[inline]
fn move_priority(battle: &Battle, m: &Pokemon, mid: u16, base: i32, category: u8) -> i32 {
    let mut pri = base;
    // A fainted mon keeps its queued action, but it is no longer active and
    // runEvent('ModifyPriority') collects no handlers for it (sim/battle.ts
    // findEventHandlers: `target.isActive`): the re-sort reads the move's own
    // priority. The move's singleEvent (Grassy Glide) still runs.
    let ability = if m.is_alive() { m.effective_ability_id() } else { u16::MAX };
    if category == 2 && ability == data::ability_id::PRANKSTER {
        pri += 1;
    }
    if mid == data::move_id::GRASSYGLIDE
        && matches!(battle.terrain, crate::terrain::Terrain::Grassy)
        && m.is_grounded()
    {
        pri += 1;
    }
    // Triage — PS data/abilities.ts:5172 `if (move?.flags['heal']) return
    // priority + 3;` (Draining Kiss, Drain Punch, Giga Drain, Recover, ...).
    // https://bulbapedia.bulbagarden.net/wiki/Triage_(Ability)
    if ability == data::ability_id::TRIAGE
        && (mid as usize) < data::MOVES.len()
        && data::MOVES[mid as usize].is_heal
    {
        pri += 3;
    }
    // Gale Wings — PS data/abilities.ts:1588-1590 `if (move?.type ===
    // 'Flying' && pokemon.hp === pokemon.maxhp) return priority + 1;`. The
    // type is the dex type: ModifyType runs at use time, after the sort.
    // https://bulbapedia.bulbagarden.net/wiki/Gale_Wings_(Ability)
    if ability == data::ability_id::GALEWINGS
        && m.current_hp == m.stats.hp
        && (mid as usize) < data::MOVES.len()
        && data::MOVES[mid as usize].type_ == 9
    {
        pri += 1;
    }
    pri
}

fn record_turn_keys(battle: &Battle, moves: &[MoveEntry], keys: &mut TurnKeys) {
    for e in moves {
        let a = e.4;
        let Some(move_slot) = move_slot_of(a.choice) else { continue };
        let (s, k) = (a.side as usize, (a.actor_slot as usize).min(1));
        keys.qc_bump[s][k] = (-e.0 - state_priority(battle, a.side, a.actor_slot, move_slot)) as i8;
        keys.frac[s][k] = e.1;
    }
}

/// Gen-8+ dynamic re-sort (PS sim/battle.ts:2917-2924): after an action,
/// when the next queued action is a move, PS refreshes every queued move's
/// priority and Speed and re-sorts the queue by (order, priority, Speed)
/// (sim/battle.ts:404 comparePriority). Re-sorts `order[after + 1..]` in
/// place; ties keep their current relative order. Returns the sorted tail's
/// tie keys (for PS's tie shuffle) and their count, or 0 when the tail is
/// empty or holds a non-move action.
pub(crate) fn resort_remaining(
    battle: &Battle,
    order: &mut ActionOrder,
    after: usize,
    keys: &TurnKeys,
    #[allow(unused_variables)] ps: Option<&mut Rng>,
) -> usize {
    resort_from(battle, order, after + 1, keys, ps)
}

/// [`resort_remaining`] from index `start`. With an rng (PS or the keyed
/// oracle) it sorts with PS's own speedSort, shuffling tie groups as PS
/// does.
pub(crate) fn resort_from(
    battle: &Battle,
    order: &mut ActionOrder,
    start: usize,
    keys: &TurnKeys,
    #[allow(unused_variables)] ps: Option<&mut Rng>,
) -> usize {
    let mut out = [(0i8, 0i32, 0i8, 0i64); ACTION_INLINE_CAP];
    let s = order.as_mut_slice();
    if start >= s.len() || s.len() - start > ACTION_INLINE_CAP {
        return 0;
    }
    let n = s.len() - start;
    // One action left has nothing to sort against, and its key isn't used.
    if n == 1 {
        return move_slot_of(s[start].choice).is_some() as usize;
    }
    for (k, a) in s[start..].iter().enumerate() {
        let Some(move_slot) = move_slot_of(a.choice) else { return 0 };
        let (si, sl) = (a.side as usize, (a.actor_slot as usize).min(1));
        // A mon forced out mid-turn had its action cancelled
        // (sim/battle-actions.ts:107 queue.cancelAction): sort it last,
        // tied with nothing.
        // So did one queue.cancelMove dropped (Smack Down grounding a Fly or
        // Bounce user, data/moves.ts smackdown; a Pursuit already run).
        // And a Tatsugiri a Dondozo just took in (data/abilities.ts commander).
        if battle.replaced_mid_turn[si][sl]
            || battle.pursuit_consumed[si][sl]
            || battle.side(a.side).active_mon(a.actor_slot as usize).is_some_and(|m| m.commanding)
        {
            out[k] = (i8::MAX, k as i32, 0, 0);
            continue;
        }
        out[k] = queued_move_key_tr(battle, a.side, a.actor_slot, move_slot, keys);
    }
    if let Some(rng) = ps {
        ps_speed_sort(&mut out[..n], &mut s[start..], |a, b| rng.speed_sort_draw(a, b));
        return n;
    }
    // Stable insertion sort (n <= 8, heap-free): ties keep queue order.
    for i in 1..n {
        let mut j = i;
        while j > 0 && out[j] < out[j - 1] {
            out.swap(j, j - 1);
            s.swap(start + j, start + j - 1);
            j -= 1;
        }
    }
    n
}

/// A queued move's key in the gen-8+ re-sort (ascending = acts earlier):
/// PS comparePriority's (order, priority, fractional priority, Speed)
/// (sim/battle.ts:404), with priority refreshed from state as getActionSpeed
/// does.
#[cfg(feature = "ps-rng")]
pub(crate) fn queued_move_key(battle: &Battle, side: SideRef, actor_slot: u8, move_slot: u8, keys: &TurnKeys) -> (i8, i32, i8, i64) {
    queued_move_key_tr(battle, side, actor_slot, move_slot, keys)
}

fn queued_move_key_tr(battle: &Battle, side: SideRef, actor_slot: u8, move_slot: u8, keys: &TurnKeys) -> (i8, i32, i8, i64) {
    let (si, sl) = (side as usize, (actor_slot as usize).min(1));
    let pri = state_priority(battle, side, actor_slot, move_slot) + keys.qc_bump[si][sl] as i32;
    let speed = battle
        .side(side)
        .active_mon(actor_slot as usize)
        .map(|m| effective_speed(m, battle.side(side).conditions.speed_mods(), battle.effective_weather(), battle.terrain) as i64)
        .unwrap_or(0);
    let speed_key = battle.tr_speed_key(speed);
    (keys.bias[si][sl], -pri, keys.frac[si][sl], speed_key)
}

/// PS `Battle.speedSort` (sim/battle.ts:429-461): a selection sort that
/// swaps each run of best-and-tied items into place, then Fisher-Yates
/// shuffles the run with `random(i, end)` (sim/prng.ts shuffle). `keys`
/// ascending = earlier. The swaps can reorder later tie groups before
/// their own shuffle, so a stable sort would not reproduce PS's order.
pub(crate) fn ps_speed_sort<K: Ord + Copy, T: Copy>(keys: &mut [K], items: &mut [T], mut draw: impl FnMut(u32, u32) -> u32) {
    let n = keys.len().min(items.len());
    let mut sorted = 0;
    while sorted + 1 < n {
        let mut next = [0usize; 16];
        let mut len = 1;
        next[0] = sorted;
        for i in sorted + 1..n {
            match keys[next[0]].cmp(&keys[i]) {
                std::cmp::Ordering::Less => {}
                std::cmp::Ordering::Greater => {
                    next[0] = i;
                    len = 1;
                }
                std::cmp::Ordering::Equal => {
                    if len < next.len() {
                        next[len] = i;
                        len += 1;
                    }
                }
            }
        }
        for (t, &index) in next[..len].iter().enumerate() {
            if index != sorted + t {
                keys.swap(sorted + t, index);
                items.swap(sorted + t, index);
            }
        }
        if len > 1 {
            let end = sorted + len;
            for i in sorted..end - 1 {
                let j = draw(i as u32, end as u32) as usize;
                if j != i {
                    keys.swap(i, j);
                    items.swap(i, j);
                }
            }
        }
        sorted += len;
    }
}

/// Resolve one turn's action order.
///
/// `p1` and `p2` are the per-active-slot choices for each side. `Pass`
/// choices are dropped (they don't produce actions).
pub fn action_order(
    battle: &Battle,
    p1: &[Choice],
    p2: &[Choice],
    rng: &mut Rng,
) -> ActionOrder {
    let mut keys = TurnKeys::default();
    action_order_keyed(battle, p1, p2, rng, &mut keys)
}

/// Per-slot sort keys fixed when the turn's queue is built, for the gen-8+
/// re-sort ([`resort_remaining`]): the priority bump a Quick Claw roll gave
/// and the fractional priority (Custap Berry, Quick Draw, Lagging Tail ...).
/// PS decides `fractionalPriority` once, in resolveAction
/// (sim/battle-queue.ts:249); the re-sort only refreshes priority
/// (ModifyPriority) and Speed. `bias` is PS's action order for After You
/// (3, first) and Quash (201, last).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TurnKeys {
    pub qc_bump: [[i8; 2]; 2],
    pub frac: [[i8; 2]; 2],
    pub bias: [[i8; 2]; 2],
}

/// [`action_order`] that also records each queued move's [`TurnKeys`].
pub(crate) fn action_order_keyed(
    battle: &Battle,
    p1: &[Choice],
    p2: &[Choice],
    rng: &mut Rng,
    keys: &mut TurnKeys,
) -> ActionOrder {
    // Heap-spill path for pathologically large offline turns: the replay
    // scorer can cram a whole PS turn's worth of mid-turn replacement
    // switches into one `step()`, exceeding the inline capacity. This is
    // NEVER reached by VGC self-play, which passes at most 4 choices, so
    // the hot loop stays heap-free. The spill path iterates choices in the
    // same order and calls the same RNG methods per choice, so the RNG
    // stream — and therefore behavior — is byte-identical to the inline
    // path.
    if p1.len() + p2.len() > ACTION_INLINE_CAP {
        let mut switches: Vec<ScheduledAction> = Vec::new();
        let mut moves: Vec<MoveEntry> = Vec::new();
        let mut queue_index: u16 = 0;
        for (side, choices) in [(SideRef::P1, p1), (SideRef::P2, p2)] {
            for c in choices {
                let c = &battle.locked_move_choice(side, *c);
                match *c {
                    Choice::Pass { .. } => {}
                    Choice::Switch { actor_slot, .. } => {
                        switches.push(ScheduledAction { side, actor_slot, choice: *c });
                    }
                    Choice::Move { actor_slot, move_slot, .. }
                    | Choice::Terastallize { actor_slot, move_slot, .. }
                    | Choice::MegaEvolve { actor_slot, move_slot, .. } => {
                        moves.push(schedule_move(
                            battle, side, actor_slot, move_slot, *c, queue_index, rng,
                        ));
                        queue_index += 1;
                    }
                }
            }
        }
        // Sort into contiguous tie groups (queue-index tail = deterministic,
        // RNG-free), THEN shuffle genuine ties in place.
        moves.sort_unstable_by_key(|t| (t.0, t.1, t.2, t.3));
        shuffle_tie_groups(&mut moves, rng);
        record_turn_keys(battle, &moves, keys);
        let mut v = switches;
        v.extend(moves.into_iter().map(|t| t.4));
        return ActionOrder::Heap(v);
    }

    // Inline fast path — fixed stack buffers, zero heap. Bounded by
    // ACTION_INLINE_CAP (guaranteed by the guard above).
    let mut switches: [ScheduledAction; ACTION_INLINE_CAP] =
        [PLACEHOLDER_ACTION; ACTION_INLINE_CAP];
    let mut n_switch = 0usize;
    let mut moves: [MoveEntry; ACTION_INLINE_CAP] =
        [(0, 0, 0, 0, PLACEHOLDER_ACTION); ACTION_INLINE_CAP];
    let mut n_move = 0usize;

    for (side, choices) in [(SideRef::P1, p1), (SideRef::P2, p2)] {
        for c in choices {
            let c = &battle.locked_move_choice(side, *c);
            match *c {
                Choice::Pass { .. } => {}
                Choice::Switch { actor_slot, .. } => {
                    switches[n_switch] = ScheduledAction { side, actor_slot, choice: *c };
                    n_switch += 1;
                }
                Choice::Move { actor_slot, move_slot, .. }
                | Choice::Terastallize { actor_slot, move_slot, .. }
                | Choice::MegaEvolve { actor_slot, move_slot, .. } => {
                    moves[n_move] = schedule_move(
                        battle, side, actor_slot, move_slot, *c, n_move as u16, rng,
                    );
                    n_move += 1;
                }
            }
        }
    }

    // Sort into contiguous tie groups first. The `queue_index` tail makes
    // every key unique, so `sort_unstable_by_key` is deterministic (it
    // replaces the old injective RNG nonce) and never heap-allocates.
    moves[..n_move].sort_unstable_by_key(|t| (t.0, t.1, t.2, t.3));
    // THEN break genuine ties with a PS-faithful Fisher-Yates shuffle that
    // draws RNG only when ≥2 actions share the full sort key. The keyed
    // oracle instead replays PS's own commitChoices sort
    // (`Battle::keyed_commit_sort`) and the re-sort before the first move.
    if !rng.is_oracle_keyed() {
        shuffle_tie_groups(&mut moves[..n_move], rng);
    }
    record_turn_keys(battle, &moves[..n_move], keys);
    let mut out = ActionOrder::new();
    for s in &switches[..n_switch] {
        out.push(*s);
    }
    for m in &moves[..n_move] {
        out.push(m.4);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::{Battle, BattleConfig};
    use crate::choice::{Choice, Target};
    use crate::team::TeamBuilder;

    // P1: a fast mon (Pelipper, base 65 spe) and Garchomp (102 spe).
    // P2: Iron Hands (50 spe), Flutter Mane (135 spe).
    const P1: &str = r#"[
        {"species":"garchomp","level":50,"ability":"roughskin","item":"lifeorb","nature":"jolly","moves":["earthquake","extremespeed","protect","ironhead"],"evs":{"spe":252,"atk":252,"hp":4}},
        {"species":"pelipper","level":50,"ability":"drizzle","item":"focussash","nature":"modest","moves":["hurricane","weatherball","tailwind","protect"]}
    ]"#;
    const P2: &str = r#"[
        {"species":"ironhands","level":50,"ability":"quarkdrive","item":"assaultvest","nature":"adamant","moves":["fakeout","drainpunch","thunderpunch","wildcharge"],"evs":{"atk":252,"hp":252,"def":4}},
        {"species":"fluttermane","level":50,"ability":"protosynthesis","item":"choicespecs","nature":"timid","moves":["moonblast","shadowball","dazzlinggleam","mysticalfire"],"evs":{"spa":252,"spe":252,"hp":4}}
    ]"#;

    fn make_battle() -> Battle {
        let p1 = TeamBuilder::from_json(P1).unwrap();
        let p2 = TeamBuilder::from_json(P2).unwrap();
        Battle::new(BattleConfig::default(), p1, p2)
    }

    #[test]
    fn prankster_reads_the_current_ability() {
        // A Prankster mon Simple Beamed into Simple loses the +1 (PS
        // data/abilities.ts prankster onModifyPriority runs off the current
        // ability).
        let p1 = TeamBuilder::from_json(r#"[{"species":"grimmsnarl","level":50,"ability":"prankster","moves":["thunderwave"]}]"#).unwrap();
        let p2 = TeamBuilder::from_json(r#"[{"species":"pikachu","level":50,"moves":["tackle"]}]"#).unwrap();
        let mut b = Battle::new(BattleConfig::default(), p1, p2);
        assert_eq!(state_priority(&b, SideRef::P1, 0, 0), 1);
        b.p1.team[0].ability_override = data::ability_id::SIMPLE;
        b.p1.team[0].sync_ability();
        assert_eq!(state_priority(&b, SideRef::P1, 0, 0), 0);
    }

    #[test]
    fn triage_lifts_heal_flag_moves_by_three() {
        // PS data/abilities.ts:5172 triage onModifyPriority: +3 on flags.heal.
        let p1 = TeamBuilder::from_json(r#"[{"species":"comfey","level":50,"ability":"triage","moves":["drainingkiss","dazzlinggleam","recover"]}]"#).unwrap();
        let p2 = TeamBuilder::from_json(r#"[{"species":"pikachu","level":50,"moves":["tackle"]}]"#).unwrap();
        let b = Battle::new(BattleConfig::default(), p1, p2);
        assert_eq!(state_priority(&b, SideRef::P1, 0, 0), 3);
        assert_eq!(state_priority(&b, SideRef::P1, 0, 1), 0);
        assert_eq!(state_priority(&b, SideRef::P1, 0, 2), 3);
    }

    #[test]
    fn gale_wings_lifts_flying_moves_at_full_hp_only() {
        // PS data/abilities.ts:1588 galewings onModifyPriority.
        let p1 = TeamBuilder::from_json(r#"[{"species":"talonflame","level":50,"ability":"galewings","moves":["bravebird","flareblitz","roost"]}]"#).unwrap();
        let p2 = TeamBuilder::from_json(r#"[{"species":"pikachu","level":50,"moves":["tackle"]}]"#).unwrap();
        let mut b = Battle::new(BattleConfig::default(), p1, p2);
        assert_eq!(state_priority(&b, SideRef::P1, 0, 0), 1);
        assert_eq!(state_priority(&b, SideRef::P1, 0, 1), 0);
        assert_eq!(state_priority(&b, SideRef::P1, 0, 2), 1);
        b.p1.team[0].current_hp -= 1;
        assert_eq!(state_priority(&b, SideRef::P1, 0, 0), 0);
    }

    fn t(side: SideRef, slot: u8) -> Target {
        Target { side, slot }
    }

    #[test]
    fn a_fainted_mons_speed_drops_its_boosts() {
        // faintMessages clears the fainted mon's volatiles and boosts
        // (sim/battle.ts:2563) before the re-sort reads its queued action's
        // Speed (sim/battle.ts:2917-2924).
        let mut b = make_battle();
        let m = &mut b.p1.team[0];
        m.boosts[4] = -1;
        let dropped = effective_speed(m, false, crate::weather::Weather::None, crate::terrain::Terrain::None);
        m.current_hp = 0;
        m.fainted = true;
        assert_eq!(effective_speed(m, false, crate::weather::Weather::None, crate::terrain::Terrain::None), m.stats.spe);
        assert!(dropped < m.stats.spe);
    }

    #[test]
    fn a_fainted_mons_speed_ignores_tailwind_status_and_item() {
        // faintMessages sets isActive = false, so runEvent('ModifySpe')
        // finds no handlers for it (sim/battle.ts findEventHandlers): the
        // re-sort reads the bare stat even under Tailwind (seeded study
        // 0fd2fb8dad, a fainted Tailwind Arcanine-Hisui sorting behind
        // Rillaboom).
        let mut b = make_battle();
        let m = &mut b.p1.team[0];
        m.status = Status::Paralysis;
        m.item_id = data::item_id::CHOICESCARF;
        m.sync_item();
        m.current_hp = 0;
        m.fainted = true;
        assert_eq!(effective_speed(m, true, crate::weather::Weather::None, crate::terrain::Terrain::None), m.stats.spe);
    }

    #[test]
    fn higher_priority_goes_first() {
        let b = make_battle();
        let mut rng = Rng::new(0);
        // P1 slot 0 (Garchomp): ExtremeSpeed (priority +2)
        // P2 slot 0 (Iron Hands): Drain Punch (priority 0)
        let p1 = [
            Choice::Move { actor_slot: 0, move_slot: 1, target: Some(t(SideRef::P2, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let p2 = [
            Choice::Move { actor_slot: 0, move_slot: 1, target: Some(t(SideRef::P1, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let order = action_order(&b, &p1, &p2, &mut rng);
        assert_eq!(order[0].side, SideRef::P1);
        assert_eq!(order[1].side, SideRef::P2);
    }

    #[test]
    fn fake_out_outpaces_extreme_speed() {
        let b = make_battle();
        let mut rng = Rng::new(0);
        // P1 Garchomp ExtremeSpeed (+2)
        // P2 Iron Hands Fake Out (+3) — should go first despite lower speed.
        let p1 = [
            Choice::Move { actor_slot: 0, move_slot: 1, target: Some(t(SideRef::P2, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let p2 = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P1, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let order = action_order(&b, &p1, &p2, &mut rng);
        assert_eq!(order[0].side, SideRef::P2, "Fake Out (+3) should outpace ExtremeSpeed (+2)");
    }

    #[test]
    fn speed_tiebreaks_same_priority() {
        let b = make_battle();
        let mut rng = Rng::new(0);
        // Same priority (0) for both:
        // P1 Garchomp Earthquake (jolly 252 spe = high)
        // P2 Iron Hands Drain Punch (adamant 0 EV spe = low)
        // P2 Flutter Mane Moonblast (timid 252 spe = highest)
        let p1 = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let p2 = [
            Choice::Move { actor_slot: 0, move_slot: 1, target: Some(t(SideRef::P1, 0)) },
            Choice::Move { actor_slot: 1, move_slot: 0, target: Some(t(SideRef::P1, 0)) },
        ];
        let order = action_order(&b, &p1, &p2, &mut rng);
        // Flutter Mane should be first (highest speed), Garchomp second, Iron Hands last.
        assert_eq!(order[0].side, SideRef::P2);
        assert_eq!(order[0].actor_slot, 1, "Flutter Mane first by speed");
        assert_eq!(order[1].side, SideRef::P1);
        assert_eq!(order[2].side, SideRef::P2);
        assert_eq!(order[2].actor_slot, 0, "Iron Hands last");
    }

    #[test]
    fn switches_before_moves() {
        let b = make_battle();
        let mut rng = Rng::new(0);
        let p1 = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let p2 = [
            Choice::Switch { actor_slot: 0, team_index: 1 },
            Choice::Pass { actor_slot: 1 },
        ];
        let order = action_order(&b, &p1, &p2, &mut rng);
        assert!(matches!(order[0].choice, Choice::Switch { .. }));
    }

    #[test]
    fn paralysis_halves_speed_for_order() {
        let b = make_battle();
        let mut mon = b.p1.team[0].clone();
        mon.status = Status::Paralysis;
        let before = effective_speed(&b.p1.team[0], false, crate::weather::Weather::None, crate::terrain::Terrain::None);
        let after = effective_speed(&mon, false, crate::weather::Weather::None, crate::terrain::Terrain::None);
        assert_eq!(after, before / 2);
    }

    #[test]
    fn paralysis_halves_after_the_chained_speed_modifiers() {
        // data/conditions.ts par: finalModify the chain (Tailwind x2), then
        // floor half — an odd Speed keeps its last point.
        let b = make_battle();
        let mut mon = b.p1.team[0].clone();
        mon.stats.spe = 167;
        mon.status = Status::Paralysis;
        assert_eq!(effective_speed(&mon, true, crate::weather::Weather::None, crate::terrain::Terrain::None), 167);
    }

    #[test]
    fn tailwind_doubles_speed_for_order() {
        let b = make_battle();
        let base = effective_speed(&b.p1.team[0], false, crate::weather::Weather::None, crate::terrain::Terrain::None);
        let with_tw = effective_speed(&b.p1.team[0], true, crate::weather::Weather::None, crate::terrain::Terrain::None);
        assert_eq!(with_tw, base * 2);
    }

    #[test]
    fn swift_swim_doubles_speed_in_rain_only() {
        let b = make_battle();
        let mut mon = b.p1.team[0].clone();
        let ss_id = data::ABILITIES.iter()
            .position(|a| a.slug == "swiftswim").unwrap() as u16;
        mon.ability_id = ss_id;
        mon.sync_ability();
        let dry = effective_speed(&mon, false, crate::weather::Weather::None, crate::terrain::Terrain::None);
        let rain = effective_speed(&mon, false, crate::weather::Weather::Rain, crate::terrain::Terrain::None);
        let sun = effective_speed(&mon, false, crate::weather::Weather::Sun, crate::terrain::Terrain::None);
        assert_eq!(rain, dry * 2, "Swift Swim doubles in Rain");
        assert_eq!(sun, dry, "Swift Swim no-op in Sun");
    }

    #[test]
    fn surge_surfer_doubles_speed_in_electric_terrain_only() {
        // PS data/abilities.ts surgesurfer onModifySpe: chainModify(2) in
        // Electric Terrain. Study 0861359e14 (Raichu-Alola outspeeds Absol).
        let b = make_battle();
        let mut mon = b.p1.team[0].clone();
        mon.ability_id = data::ability_id::SURGESURFER;
        mon.sync_ability();
        let w = crate::weather::Weather::None;
        let none = effective_speed(&mon, false, w, crate::terrain::Terrain::None);
        let electric = effective_speed(&mon, false, w, crate::terrain::Terrain::Electric);
        let grassy = effective_speed(&mon, false, w, crate::terrain::Terrain::Grassy);
        assert_eq!(electric, none * 2);
        assert_eq!(grassy, none);
    }

    #[test]
    fn chlorophyll_doubles_speed_in_sun_only() {
        let b = make_battle();
        let mut mon = b.p1.team[0].clone();
        let id = data::ABILITIES.iter()
            .position(|a| a.slug == "chlorophyll").unwrap() as u16;
        mon.ability_id = id;
        mon.sync_ability();
        let dry = effective_speed(&mon, false, crate::weather::Weather::None, crate::terrain::Terrain::None);
        let sun = effective_speed(&mon, false, crate::weather::Weather::Sun, crate::terrain::Terrain::None);
        assert_eq!(sun, dry * 2);
    }

    #[test]
    fn mycelium_might_status_move_moves_last_in_bracket() {
        // Mycelium Might (Toedscruel) — a Status move always resolves LAST
        // in its priority bracket, even against a SLOWER foe. PS
        // `onFractionalPriority` returns -0.1 for Status moves. The faster
        // MM user must come AFTER the slower foe's status move.
        let p1_json = r#"[
            {"species":"toedscruel","level":50,"ability":"myceliummight","item":"","nature":"timid","moves":["growl","sludgebomb","protect","spore"],"evs":{"spe":252}}
        ]"#;
        let p2_json = r#"[
            {"species":"torkoal","level":50,"ability":"shellarmor","item":"","nature":"quiet","moves":["growl","lavaplume","protect","yawn"]}
        ]"#;
        let p1 = TeamBuilder::from_json(p1_json).unwrap();
        let p2 = TeamBuilder::from_json(p2_json).unwrap();
        let b = Battle::new(
            BattleConfig { format: crate::format::Format::Singles, seed: 1 },
            p1,
            p2,
        );
        let mut rng = Rng::new(0);

        // Sanity: the MM user (Toedscruel, base 100) outspeeds Torkoal
        // (base 20), so any "foe first" result is purely the MM penalty.
        assert!(
            effective_speed(&b.p1.team[0], false, b.weather, b.terrain)
                > effective_speed(&b.p2.team[0], false, b.weather, b.terrain),
            "Toedscruel must outspeed Torkoal for the test to be meaningful",
        );

        // Both use Growl (Status, priority 0). MM forces P1 last.
        let p1c = [Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 0)) }];
        let p2c = [Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P1, 0)) }];
        let order = action_order(&b, &p1c, &p2c, &mut rng);
        assert_eq!(order[0].side, SideRef::P2, "slower foe's status move resolves first");
        assert_eq!(order[1].side, SideRef::P1, "Mycelium Might user's status move moves last");

        // Control: a DAMAGING move from the MM user is unaffected — it goes
        // first by speed (the fractional penalty is Status-only).
        let p1d = [Choice::Move { actor_slot: 0, move_slot: 1, target: Some(t(SideRef::P2, 0)) }];
        let order2 = action_order(&b, &p1d, &p2c, &mut rng);
        assert_eq!(order2[0].side, SideRef::P1, "damaging move from MM user is not delayed");
    }

    #[test]
    fn quick_claw_consumes_range5_draw_each_eligible_turn() {
        // PR-222 oracle alignment check: holders of `quickclaw` with a
        // priority-≤0 move must consume one `rng.range(5)` call per
        // turn. Oracle queue with a single Range(0) → priority bumps,
        // mon outspeeds where it shouldn't otherwise. Range(1) → no
        // bump but draw still consumed.
        let p1_json = r#"[
            {"species":"snorlax","level":50,"ability":"thickfat","item":"quickclaw","nature":"careful","moves":["bodyslam","crunch","sleeptalk","earthquake"],"evs":{"hp":252,"spd":252}},
            {"species":"pelipper","level":50,"ability":"drizzle","item":"focussash","nature":"modest","moves":["hurricane","weatherball","tailwind","protect"]}
        ]"#;
        let p2_json = r#"[
            {"species":"garchomp","level":50,"ability":"roughskin","item":"","nature":"jolly","moves":["earthquake","extremespeed","protect","ironhead"],"evs":{"spe":252,"atk":252}},
            {"species":"fluttermane","level":50,"ability":"protosynthesis","item":"","nature":"timid","moves":["moonblast","shadowball","dazzlinggleam","mysticalfire"],"evs":{"spa":252,"spe":252}}
        ]"#;
        let p1 = TeamBuilder::from_json(p1_json).unwrap();
        let p2 = TeamBuilder::from_json(p2_json).unwrap();
        // Both sides queue priority-0 damaging moves. Snorlax holds
        // Quick Claw — one Range(5) draw per turn at order time.
        let mut rng = Rng::oracle_partial(
            vec![crate::rng::RngEvent::Range(0)], // Quick Claw fires
            0,
        );
        let b = Battle::new(BattleConfig::default(), p1, p2);
        let p1c = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let p2c = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P1, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let order = action_order(&b, &p1c, &p2c, &mut rng);
        // First move action belongs to Snorlax (P1 slot 0) because
        // Quick Claw bumped priority to 1.
        let first_move = order.iter().find(|a| matches!(a.choice, Choice::Move { .. })).unwrap();
        assert_eq!(first_move.side, SideRef::P1);
        assert_eq!(first_move.actor_slot, 0);
        // Oracle pop count: Range(0) consumed for Quick Claw + a
        // Tiebreak each per move action (2 actions, but tiebreaks
        // pop only if Tiebreak event available — none queued, so
        // they fall through to Splitmix). Range count = 1.
        let (consumed, _) = rng.oracle_pops().unwrap();
        assert_eq!(consumed, 1);
    }

    fn mv(side: SideRef, slot: u8) -> ScheduledAction {
        ScheduledAction {
            side,
            actor_slot: slot,
            choice: Choice::Move { actor_slot: slot, move_slot: 0, target: None },
        }
    }

    fn build(actions: &[ScheduledAction]) -> ActionOrder {
        let mut o = ActionOrder::new();
        for a in actions {
            o.push(*a);
        }
        o
    }

    #[test]
    fn reorder_remaining_after_you_moves_target_to_front_of_tail() {
        // Queue: [P1/0, P2/0, P2/1, P1/1]. After P1/0 resolves (idx 0),
        // After You promotes P1/1 to act immediately next (index 1).
        let mut o = build(&[mv(SideRef::P1, 0), mv(SideRef::P2, 0), mv(SideRef::P2, 1), mv(SideRef::P1, 1)]);
        o.reorder_remaining(0, SideRef::P1, 1, true);
        let got: Vec<(SideRef, u8)> = o.iter().map(|a| (a.side, a.actor_slot)).collect();
        assert_eq!(got, vec![
            (SideRef::P1, 0), (SideRef::P1, 1), (SideRef::P2, 0), (SideRef::P2, 1),
        ]);
    }

    #[test]
    fn reorder_remaining_quash_moves_target_to_back() {
        // Queue: [P1/0, P2/0, P2/1, P1/1]. After P1/0 resolves, Quash on
        // P2/0 sends it to the end of the queue.
        let mut o = build(&[mv(SideRef::P1, 0), mv(SideRef::P2, 0), mv(SideRef::P2, 1), mv(SideRef::P1, 1)]);
        o.reorder_remaining(0, SideRef::P2, 0, false);
        let got: Vec<(SideRef, u8)> = o.iter().map(|a| (a.side, a.actor_slot)).collect();
        assert_eq!(got, vec![
            (SideRef::P1, 0), (SideRef::P2, 1), (SideRef::P1, 1), (SideRef::P2, 0),
        ]);
    }

    #[test]
    fn reorder_remaining_noop_when_target_already_acted() {
        // Target P1/0 is at/behind the cursor (already resolved) → no change.
        let mut o = build(&[mv(SideRef::P1, 0), mv(SideRef::P2, 0), mv(SideRef::P1, 1)]);
        o.reorder_remaining(0, SideRef::P1, 0, true);
        let got: Vec<(SideRef, u8)> = o.iter().map(|a| (a.side, a.actor_slot)).collect();
        assert_eq!(got, vec![(SideRef::P1, 0), (SideRef::P2, 0), (SideRef::P1, 1)]);
    }

    #[test]
    fn deterministic_given_seed() {
        let b = make_battle();
        // Equal-speed equal-priority — depends purely on RNG tiebreak.
        let p1 = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let p2 = [
            Choice::Move { actor_slot: 0, move_slot: 1, target: Some(t(SideRef::P1, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let a = action_order(&b, &p1, &p2, &mut Rng::new(123));
        let b2 = action_order(&b, &p1, &p2, &mut Rng::new(123));
        assert_eq!(a, b2);
    }

    #[test]
    fn custap_berry_bumps_low_hp_holder_first_in_bracket() {
        // Snorlax (slow, base 30 spe) @ Custap at ≤25% HP must move
        // before Garchomp (base 102) at the same priority bracket.
        let p1_json = r#"[
            {"species":"snorlax","level":50,"ability":"thickfat","item":"custapberry","nature":"careful","moves":["bodyslam","crunch","sleeptalk","earthquake"],"evs":{"hp":252,"spd":252}},
            {"species":"pelipper","level":50,"ability":"drizzle","item":"focussash","nature":"modest","moves":["hurricane","weatherball","tailwind","protect"]}
        ]"#;
        let p2_json = r#"[
            {"species":"garchomp","level":50,"ability":"roughskin","item":"focussash","nature":"jolly","moves":["earthquake","dragonclaw","rockslide","ironhead"],"evs":{"spe":252,"atk":252}},
            {"species":"fluttermane","level":50,"ability":"protosynthesis","item":"choicespecs","nature":"timid","moves":["moonblast","shadowball","dazzlinggleam","mysticalfire"],"evs":{"spa":252,"spe":252}}
        ]"#;
        let p1 = TeamBuilder::from_json(p1_json).unwrap();
        let p2 = TeamBuilder::from_json(p2_json).unwrap();
        let mut b = Battle::new(BattleConfig::default(), p1, p2);
        // Drop Snorlax to ≤25% HP.
        let max = b.p1.team[0].stats.hp;
        b.p1.team[0].current_hp = max / 5;
        let p1c = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let p2c = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P1, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let mut rng = Rng::new(0);
        let order = action_order(&b, &p1c, &p2c, &mut rng);
        // Snorlax goes first because Custap fires.
        let first_move = order.iter().find(|a| matches!(a.choice, Choice::Move { .. })).unwrap();
        assert_eq!(first_move.side, SideRef::P1, "Custap holder Snorlax must move first");
    }

    #[test]
    fn custap_berry_does_not_fire_above_25_pct_hp() {
        // Same setup but at full HP — Custap NOT triggered, Garchomp
        // outspeeds.
        let p1_json = r#"[
            {"species":"snorlax","level":50,"ability":"thickfat","item":"custapberry","nature":"careful","moves":["bodyslam","crunch","sleeptalk","earthquake"]},
            {"species":"pelipper","level":50,"ability":"drizzle","item":"focussash","nature":"modest","moves":["hurricane","weatherball","tailwind","protect"]}
        ]"#;
        let p2_json = r#"[
            {"species":"garchomp","level":50,"ability":"roughskin","item":"focussash","nature":"jolly","moves":["earthquake","dragonclaw","rockslide","ironhead"],"evs":{"spe":252,"atk":252}},
            {"species":"fluttermane","level":50,"ability":"protosynthesis","item":"choicespecs","nature":"timid","moves":["moonblast","shadowball","dazzlinggleam","mysticalfire"],"evs":{"spa":252,"spe":252}}
        ]"#;
        let p1 = TeamBuilder::from_json(p1_json).unwrap();
        let p2 = TeamBuilder::from_json(p2_json).unwrap();
        let b = Battle::new(BattleConfig::default(), p1, p2);
        let p1c = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let p2c = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P1, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let mut rng = Rng::new(0);
        let order = action_order(&b, &p1c, &p2c, &mut rng);
        let first_move = order.iter().find(|a| matches!(a.choice, Choice::Move { .. })).unwrap();
        assert_eq!(first_move.side, SideRef::P2,
                   "Custap should NOT bump at full HP — Garchomp outspeeds");
    }

    #[test]
    fn lagging_tail_holder_moves_last_in_bracket() {
        // Flutter Mane (fastest) @ Lagging Tail should move AFTER
        // Garchomp at the same priority bracket.
        let p1_json = r#"[
            {"species":"garchomp","level":50,"ability":"roughskin","item":"focussash","nature":"jolly","moves":["earthquake","dragonclaw","rockslide","ironhead"],"evs":{"spe":252,"atk":252}},
            {"species":"snorlax","level":50,"ability":"thickfat","item":"leftovers","nature":"careful","moves":["bodyslam","crunch","sleeptalk","earthquake"]}
        ]"#;
        let p2_json = r#"[
            {"species":"fluttermane","level":50,"ability":"protosynthesis","item":"laggingtail","nature":"timid","moves":["moonblast","shadowball","dazzlinggleam","mysticalfire"],"evs":{"spa":252,"spe":252}},
            {"species":"ironhands","level":50,"ability":"quarkdrive","item":"assaultvest","nature":"adamant","moves":["fakeout","drainpunch","thunderpunch","wildcharge"]}
        ]"#;
        let p1 = TeamBuilder::from_json(p1_json).unwrap();
        let p2 = TeamBuilder::from_json(p2_json).unwrap();
        let b = Battle::new(BattleConfig::default(), p1, p2);
        let p1c = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let p2c = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P1, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let mut rng = Rng::new(0);
        let order = action_order(&b, &p1c, &p2c, &mut rng);
        let first_move = order.iter().find(|a| matches!(a.choice, Choice::Move { .. })).unwrap();
        assert_eq!(first_move.side, SideRef::P1,
                   "Garchomp must outpace Lagging-Tail Flutter Mane");
    }

    #[test]
    fn quick_draw_sometimes_moves_slower_holder_first() {
        // Snorlax (slow, base 30 Spe) holds Quick Draw vs faster Garchomp
        // (base 102), both priority-0 damaging moves. Quick Draw is a ~30%
        // Speed-independent first-in-bracket bump, so over many seeds the
        // slow holder must win the bracket on SOME seeds (Quick Draw fired)
        // and lose on others (it didn't) — proving it's probabilistic, not
        // a flat priority grant.
        let p1_json = r#"[
            {"species":"snorlax","level":50,"ability":"quickdraw","item":"","nature":"careful","moves":["bodyslam","crunch","sleeptalk","earthquake"],"evs":{"hp":252,"spd":252}},
            {"species":"pelipper","level":50,"ability":"drizzle","item":"focussash","nature":"modest","moves":["hurricane","weatherball","tailwind","protect"]}
        ]"#;
        let p2_json = r#"[
            {"species":"garchomp","level":50,"ability":"roughskin","item":"","nature":"jolly","moves":["earthquake","dragonclaw","rockslide","ironhead"],"evs":{"spe":252,"atk":252}},
            {"species":"fluttermane","level":50,"ability":"protosynthesis","item":"","nature":"timid","moves":["moonblast","shadowball","dazzlinggleam","mysticalfire"]}
        ]"#;
        let p1 = TeamBuilder::from_json(p1_json).unwrap();
        let p2 = TeamBuilder::from_json(p2_json).unwrap();
        let b = Battle::new(BattleConfig::default(), p1, p2);
        let p1c = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let p2c = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P1, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let mut holder_first = 0;
        let mut foe_first = 0;
        for seed in 0..300u64 {
            let mut rng = Rng::new(seed);
            let order = action_order(&b, &p1c, &p2c, &mut rng);
            let fm = order.iter().find(|a| matches!(a.choice, Choice::Move { .. })).unwrap();
            if fm.side == SideRef::P1 {
                holder_first += 1;
            } else {
                foe_first += 1;
            }
        }
        assert!(
            holder_first > 0,
            "Quick Draw should fire on some seeds (slow holder moves first): {holder_first}/300"
        );
        assert!(
            foe_first > 0,
            "Quick Draw must NOT fire every seed (faster Garchomp wins otherwise): {foe_first}/300"
        );
    }

    #[test]
    fn quick_feet_boosts_spe_and_skips_para_halve() {
        let b = make_battle();
        let mut mon = b.p1.team[0].clone();
        let qf = data::ABILITIES.iter().position(|a| a.slug == "quickfeet").expect("quickfeet") as u16;
        mon.ability_id = qf;
        mon.sync_ability();
        let healthy = effective_speed(&mon, false, crate::weather::Weather::None, crate::terrain::Terrain::None);
        mon.status = Status::Burn; // statused but not paralyzed // AUDIT-OK: standalone clone, not a Battle slot
        let burned = effective_speed(&mon, false, crate::weather::Weather::None, crate::terrain::Terrain::None);
        assert!(burned > healthy, "Quick Feet should raise Spe when statused (h={healthy}, b={burned})");

        // Paralyzed Quick Feet user: no halve, and the ×1.5 still applies.
        mon.status = Status::Paralysis;
        let para = effective_speed(&mon, false, crate::weather::Weather::None, crate::terrain::Terrain::None);
        assert!(para >= healthy, "Quick Feet should ignore paralysis halve (h={healthy}, p={para})");
    }

    #[test]
    fn grassy_glide_priority_bump_in_grassy_terrain() {
        // P1 Rillaboom-style replacement: use Garchomp with Grassy Glide in
        // move slot 0, vs P2 Iron Hands with Drain Punch (priority 0).
        // Under Grassy Terrain (user grounded), Grassy Glide should jump
        // to +1 priority and resolve before Iron Hands.
        let p1_json = r#"[
            {"species":"garchomp","level":50,"ability":"roughskin","item":"lifeorb","nature":"adamant","moves":["grassyglide","earthquake","protect","ironhead"],"evs":{"atk":252,"spe":252}},
            {"species":"pelipper","level":50,"ability":"drizzle","item":"focussash","nature":"modest","moves":["hurricane","weatherball","tailwind","protect"]}
        ]"#;
        let p2_json = r#"[
            {"species":"ironhands","level":50,"ability":"quarkdrive","item":"assaultvest","nature":"adamant","moves":["fakeout","drainpunch","thunderpunch","wildcharge"],"evs":{"atk":252,"hp":252}},
            {"species":"fluttermane","level":50,"ability":"protosynthesis","item":"choicespecs","nature":"timid","moves":["moonblast","shadowball","dazzlinggleam","mysticalfire"]}
        ]"#;
        let p1 = TeamBuilder::from_json(p1_json).unwrap();
        let p2 = TeamBuilder::from_json(p2_json).unwrap();
        let mut b = Battle::new(BattleConfig::default(), p1, p2);
        // Baseline (no terrain): both at priority 0; faster Garchomp wins
        // on speed anyway — use Iron Hands' Drain Punch on a SLOWER mon
        // to isolate the priority bump. Switch P1 to a slow user instead:
        // simpler — swap Garchomp out for Iron Hands speed comparison.
        // Quick approach: just confirm Grassy Terrain flips order vs no
        // terrain when Garchomp uses Grassy Glide and a faster foe (Flutter
        // Mane) uses a priority-0 move.
        let p1c = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 1)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let p2c = [
            Choice::Pass { actor_slot: 0 },
            Choice::Move { actor_slot: 1, move_slot: 0, target: Some(t(SideRef::P1, 0)) },
        ];
        // No terrain: Flutter Mane (timid 252) is faster than Garchomp;
        // priority equal, Flutter Mane moves first.
        let mut rng = Rng::new(0);
        let order_no = action_order(&b, &p1c, &p2c, &mut rng);
        let first_no = order_no.iter().find(|a| matches!(a.choice, Choice::Move { .. })).unwrap();
        assert_eq!(first_no.side, SideRef::P2, "no terrain: Flutter Mane outspeeds");

        // Grassy Terrain: Garchomp's Grassy Glide gains +1 priority.
        b.set_terrain(crate::terrain::Terrain::Grassy);
        b.terrain_turns = 5;
        let mut rng2 = Rng::new(0);
        let order_g = action_order(&b, &p1c, &p2c, &mut rng2);
        let first_g = order_g.iter().find(|a| matches!(a.choice, Choice::Move { .. })).unwrap();
        assert_eq!(first_g.side, SideRef::P1,
                   "Grassy Terrain: Grassy Glide should out-prioritize Flutter Mane");
    }

    // ---- PS-faithful speed-tie shuffle: draw RNG only on a genuine tie ----

    /// Count the speed-tie shuffle draws recorded for one `action_order`
    /// call. Uses the `Recording` RNG so every draw site is logged; the new
    /// `tiebreak_shuffle` draws tag `speeds_tied: true`.
    fn count_tie_draws(b: &Battle, p1: &[Choice], p2: &[Choice]) -> usize {
        use crate::rng::DrawSpace;
        let mut rng = Rng::recording(0xDEAD_BEEF);
        let _ = action_order(b, p1, p2, &mut rng);
        rng.recording_log()
            .unwrap()
            .iter()
            .filter(|d| matches!(d.space, DrawSpace::Tiebreak { .. }))
            .count()
    }

    #[test]
    fn no_tie_turn_draws_zero_tie_rng() {
        // Fully speed-ordered turn: Flutter Mane (135) > Garchomp (102) >
        // Iron Hands (50), all priority 0. No two actions share a sort key,
        // so PS `speedSort` shuffles nothing — the engine must draw ZERO
        // tie-RNG (the whole point of this PR: keep the stream in phase).
        let b = make_battle();
        let p1 = [
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 0)) },
            Choice::Pass { actor_slot: 1 },
        ];
        let p2 = [
            Choice::Move { actor_slot: 0, move_slot: 1, target: Some(t(SideRef::P1, 0)) },
            Choice::Move { actor_slot: 1, move_slot: 0, target: Some(t(SideRef::P1, 0)) },
        ];
        assert_eq!(
            count_tie_draws(&b, &p1, &p2),
            0,
            "a fully speed-ordered turn must draw zero tie-RNG",
        );
    }

    /// A pair of mirror Garchomps with identical spreads → genuine speed
    /// tie. Both queue priority-0 Earthquake.
    fn tied_mirror_battle() -> Battle {
        const MIRROR: &str = r#"[
            {"species":"garchomp","level":50,"ability":"roughskin","item":"lifeorb","nature":"adamant","moves":["earthquake","dragonclaw","protect","ironhead"]}
        ]"#;
        let p1 = TeamBuilder::from_json(MIRROR).unwrap();
        let p2 = TeamBuilder::from_json(MIRROR).unwrap();
        Battle::new(BattleConfig { format: crate::format::Format::Singles, seed: 1 }, p1, p2)
    }

    #[test]
    fn genuine_two_way_tie_draws_exactly_one_value() {
        // PS `prng.shuffle` draws k-1 = 1 value for a 2-way tie group.
        let b = tied_mirror_battle();
        let p1 = [Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 0)) }];
        let p2 = [Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P1, 0)) }];
        assert_eq!(
            count_tie_draws(&b, &p1, &p2),
            1,
            "a genuine 2-way speed tie must draw exactly one shuffle value",
        );
    }

    #[test]
    fn genuine_two_way_tie_both_orderings_reachable() {
        // Sweep seeds: the shuffle must land P1-first on some, P2-first on
        // others (a real coin flip, not a fixed order).
        let b = tied_mirror_battle();
        let p1 = [Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 0)) }];
        let p2 = [Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P1, 0)) }];
        let mut p1_first = 0;
        let mut p2_first = 0;
        for seed in 0..200u64 {
            let mut rng = Rng::new(seed);
            let order = action_order(&b, &p1, &p2, &mut rng);
            match order[0].side {
                SideRef::P1 => p1_first += 1,
                SideRef::P2 => p2_first += 1,
            }
        }
        assert!(p1_first > 0 && p2_first > 0,
            "both tie orderings must be reachable (P1-first={p1_first}, P2-first={p2_first})");
    }

    #[test]
    fn tie_shuffle_is_deterministic_for_same_seed() {
        let b = tied_mirror_battle();
        let p1 = [Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P2, 0)) }];
        let p2 = [Choice::Move { actor_slot: 0, move_slot: 0, target: Some(t(SideRef::P1, 0)) }];
        let a = action_order(&b, &p1, &p2, &mut Rng::new(777));
        let c = action_order(&b, &p1, &p2, &mut Rng::new(777));
        assert_eq!(a, c, "same seed must yield the same tie ordering");
    }
}
