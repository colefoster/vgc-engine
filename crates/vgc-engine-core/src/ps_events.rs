//! `ps-rng` only: the speed sort of PS's `runEvent` handler list for the
//! stat and power events of a damage calc and of `getStat`.
//!
//! `runEvent` collects every handler of the event (sim/battle.ts
//! findEventHandlers): the target's own `on<Event>` handlers (status,
//! volatiles, ability, item), each living ally's and its own `onAlly` /
//! `onAny`, each living foe's `onFoe` / `onAny`, the source's `onSource`,
//! the sides' conditions and the field's weather and terrain. It collects
//! them whether or not they apply (a suppressed ability or item is skipped
//! only later), then `speedSort`s them by (order, priority, speed,
//! subOrder) (comparePriority, resolvePriority) and shuffles each tied run,
//! one `random(i, end)` per position but the last. The engine applies the
//! modifiers its own way; this only makes the draws.
//!
//! The ability and item priorities below are PS's `on<Prefix><Event>Priority`
//! from the Champions dex (none of these handlers has an order or a subOrder).

use crate::battle::Battle;
use crate::side::SideRef;
use vgc_engine_data as data;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PsEvent {
    BasePower,
    ModifyAtk,
    ModifyDef,
    ModifySpA,
    ModifySpD,
    ModifySpe,
    ModifyBoost,
    TryAddVolatile,
    Damage,
    Immunity,
    TryMove,
    SetStatus,
    AfterSetStatus,
    BeforeMove,
    AfterBoost,
    TryBoost,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PsPrefix {
    On,
    Ally,
    Foe,
    Source,
    Any,
}

/// (priority, speed, subOrder) of one collected handler.
type Key = (i64, i64, i64);
const CAP: usize = 32;

/// What a collected handler belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PsHandlerKind {
    Status,
    Volatile,
    Ability,
    Item,
    SideCondition,
    Weather,
    Terrain,
    PseudoWeather,
}

/// One collected handler: its sort key, what it is, and its holder (the
/// target's side for a side condition; unused for the field's).
#[derive(Clone, Copy, Debug)]
pub(crate) struct PsHandler {
    pub key: Key,
    pub kind: PsHandlerKind,
    pub prefix: PsPrefix,
    pub side: SideRef,
    pub slot: u8,
}

const NO_HANDLER: PsHandler =
    PsHandler { key: (0, 0, 0), kind: PsHandlerKind::Status, prefix: PsPrefix::On, side: SideRef::P1, slot: 0 };

/// A runEvent's handler list in run order ([`Battle::ps_event_order`]).
pub(crate) struct PsHandlers {
    pub list: [PsHandler; CAP],
    pub n: usize,
}

impl PsHandlers {
    fn push(&mut self, h: PsHandler) {
        if self.n < CAP {
            self.list[self.n] = h;
            self.n += 1;
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &PsHandler> {
        self.list[..self.n].iter()
    }
}

impl Battle {
    /// `runEvent(ev, target, source)`'s speedSort draws.
    #[track_caller]
    pub(crate) fn ps_event_ties(&mut self, ev: PsEvent, target: (SideRef, u8), source: Option<(SideRef, u8)>) {
        self.ps_event_ties_as(ev, target, source, "shuffle");
    }

    /// [`Battle::ps_event_ties`] with the draws traced under `op`, which a
    /// spread move's reorder window keys its step on (ps_rng.rs).
    #[track_caller]
    pub(crate) fn ps_event_ties_as(&mut self, ev: PsEvent, target: (SideRef, u8), source: Option<(SideRef, u8)>, op: &'static str) {
        if !self.rng.is_ps() {
            return;
        }
        let _ = self.ps_event_order(ev, target, source, op);
    }

    /// `runEvent(ev, target, source)`'s handlers in the order it runs them:
    /// collected as findEventHandlers does, then speedSort (sim/battle.ts),
    /// whose tied runs shuffle with PS draws under `ps-rng` (none otherwise).
    #[track_caller]
    pub(crate) fn ps_event_order(&mut self, ev: PsEvent, target: (SideRef, u8), source: Option<(SideRef, u8)>, op: &'static str) -> PsHandlers {
        self.ps_event_order_with(ev, target, source, op, false)
    }

    /// The draws of an event in hitStepAccuracy or getDamage. A spread move runs those for
    /// every target before any of them loses HP, so a holder it has already taken to 0 HP
    /// here still has its handler (sim/battle-actions.ts trySpreadMoveHit, spreadMoveHit).
    #[track_caller]
    fn ps_hit_step_ties(&mut self, ev: PsEvent, target: (SideRef, u8), source: Option<(SideRef, u8)>, op: &'static str) {
        if self.rng.is_ps() {
            let _ = self.ps_event_order_with(ev, target, source, op, true);
        }
    }

    /// A mon's Speed for a hit step's sort: one the spread move has already felled here
    /// keeps the cached one, a Transform's too.
    pub(crate) fn ps_hit_step_speed(&self, side: SideRef, slot: usize) -> i64 {
        let cached = || {
            let i = *self.side(side).active.get(slot)? as usize;
            self.ps_speed_cache[side as usize].get(i).copied()
        };
        self.downed_by_spread(side, slot as u8).then(cached).flatten().or_else(|| self.ps_speed(side, slot)).unwrap_or(0)
    }

    #[track_caller]
    fn ps_event_order_with(&mut self, ev: PsEvent, target: (SideRef, u8), source: Option<(SideRef, u8)>, op: &'static str, hit_step: bool) -> PsHandlers {
        let mut h = PsHandlers { list: [NO_HANDLER; CAP], n: 0 };
        let (ts, tslot) = (target.0, target.1 as usize);
        let n_active = self.format().active_count().min(2);
        self.ps_mon_handlers(ev, PsPrefix::On, ts, tslot, &mut h, hit_step);
        // alliesAndSelf / foes: the living actives (sim/side.ts allies). A secondary comes after
        // every target's damage: one the spread move still has to fell here is down by then
        // (sim/battle-actions.ts spreadMoveHit).
        // An absorber's own rise in the TryHit step comes before all damage.
        let try_hit = self.spread_downed & crate::battle::SPREAD_TRY_HIT != 0;
        let hit_step = hit_step || try_hit;
        let after_damage = !try_hit
            && matches!(ev, PsEvent::SetStatus | PsEvent::AfterSetStatus | PsEvent::TryAddVolatile | PsEvent::TryBoost | PsEvent::AfterBoost);
        for (side, pre) in [(ts, PsPrefix::Ally), (ts.opposing(), PsPrefix::Foe)] {
            for slot in 0..n_active {
                let felled = self.downed_by_spread(side, slot as u8);
                if felled && after_damage {
                    continue;
                }
                let downed = hit_step && felled;
                if self.side(side).active_mon(slot).is_some_and(|m| m.current_hp > 0 || downed) {
                    self.ps_mon_handlers(ev, pre, side, slot, &mut h, hit_step);
                    self.ps_mon_handlers(ev, PsPrefix::Any, side, slot, &mut h, hit_step);
                }
            }
        }
        if let Some((ss, sslot)) = source {
            self.ps_mon_handlers(ev, PsPrefix::Source, ss, sslot as usize, &mut h, hit_step);
        }
        let field = |key: Key, kind: PsHandlerKind| PsHandler { key, kind, prefix: PsPrefix::On, side: ts, slot: 0 };
        // Side conditions on the target's side: no holder Speed, subOrder 4
        // (Tailwind's onModifySpe, Safeguard's onTryAddVolatile).
        let c = self.side(ts).conditions;
        if (ev == PsEvent::ModifySpe && c.tailwind_turns > 0)
            || (matches!(ev, PsEvent::TryAddVolatile | PsEvent::SetStatus) && c.safeguard_turns > 0)
        {
            h.push(field((0, 0, 4), PsHandlerKind::SideCondition));
        }
        if ev == PsEvent::ModifySpe && c.grass_pledge_turns > 0 {
            h.push(field((0, 0, 4), PsHandlerKind::SideCondition));
        }
        // Field: weather (effectType Weather, subOrder 5) and terrain
        // (effectType Terrain, which resolvePriority gives no subOrder).
        use crate::terrain::Terrain;
        use crate::weather::Weather;
        match (ev, self.weather) {
            (PsEvent::ModifySpD, Weather::Sand) | (PsEvent::ModifyDef, Weather::Snow) => h.push(field((10, 0, 5), PsHandlerKind::Weather)),
            // sunnyday / desolateland onImmunity (data/conditions.ts).
            (PsEvent::Immunity, Weather::Sun) => h.push(field((0, 0, 5), PsHandlerKind::Weather)),
            _ => {}
        }
        // gravity onBeforeMovePriority 6 (data/moves.ts gravity condition).
        if ev == PsEvent::BeforeMove && self.gravity_turns > 0 {
            h.push(field((6, 0, 5), PsHandlerKind::PseudoWeather));
        }
        match (ev, self.terrain) {
            (_, Terrain::None) => {}
            (PsEvent::BasePower, _) => h.push(field((6, 0, 0), PsHandlerKind::Terrain)),
            (PsEvent::TryAddVolatile | PsEvent::SetStatus, Terrain::Electric | Terrain::Misty) => {
                h.push(field((0, 0, 0), PsHandlerKind::Terrain))
            }
            _ => {}
        }
        self.ps_speed_sort(&mut h, op);
        h
    }

    /// PS speedSort (sim/battle.ts): a selection sort by (priority desc,
    /// speed desc, subOrder asc) that swaps each pass's best run into place
    /// and shuffles it (sim/prng.ts shuffle: `random(i, end)` per position
    /// but the last) when it has more than one handler.
    #[track_caller]
    fn ps_speed_sort(&mut self, h: &mut PsHandlers, op: &'static str) {
        let cmp = |a: &Key, b: &Key| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2));
        let n = h.n;
        let mut sorted = 0;
        while sorted + 1 < n {
            let mut next = [0u8; CAP];
            let mut k = 1usize;
            next[0] = sorted as u8;
            for i in sorted + 1..n {
                match cmp(&h.list[next[0] as usize].key, &h.list[i].key) {
                    std::cmp::Ordering::Less => {}
                    std::cmp::Ordering::Greater => {
                        next[0] = i as u8;
                        k = 1;
                    }
                    std::cmp::Ordering::Equal => {
                        next[k] = i as u8;
                        k += 1;
                    }
                }
            }
            for (i, &idx) in next[..k].iter().enumerate() {
                if idx as usize != sorted + i {
                    h.list.swap(sorted + i, idx as usize);
                }
            }
            if k > 1 && self.rng.is_ps() {
                for i in sorted..sorted + k - 1 {
                    let j = self.rng.ps_random_range(op, i as u32, (sorted + k) as u32) as usize;
                    if j != i {
                        h.list.swap(i, j);
                    }
                }
            }
            sorted += k;
        }
    }

    /// findPokemonEventHandlers(mon, `on<pre><ev>`): status (subOrder 0),
    /// volatiles (2), ability (7), item (8), on the holder's cached Speed.
    fn ps_mon_handlers(&self, ev: PsEvent, pre: PsPrefix, side: SideRef, slot: usize, h: &mut PsHandlers, hit_step: bool) {
        let Some(m) = self.side(side).active_mon(slot) else { return };
        let spe = if hit_step { self.ps_hit_step_speed(side, slot) } else { self.ps_speed(side, slot).unwrap_or(0) };
        let mut push = |key: Key, kind: PsHandlerKind| h.push(PsHandler { key, kind, prefix: pre, side, slot: slot as u8 });
        use crate::pokemon::VolatileKind as V;
        use PsEvent as E;
        if pre == PsPrefix::On {
            // par onModifySpePriority -101 (data/conditions.ts).
            if ev == E::ModifySpe && m.status == crate::pokemon::Status::Paralysis {
                push((-101, spe, 0), PsHandlerKind::Status);
            }
            if ev == E::BeforeMove {
                // onBeforeMovePriority: par 1, slp / frz 10 (data/conditions.ts).
                use crate::pokemon::Status as S;
                match m.status {
                    S::Paralysis => push((1, spe, 0), PsHandlerKind::Status),
                    S::Sleep | S::Freeze => push((10, spe, 0), PsHandlerKind::Status),
                    _ => {}
                }
                // The volatiles' onBeforeMovePriority (data/conditions.ts
                // mustrecharge 11, flinch 8, confusion 3; data/moves.ts
                // glaiverush 100, disable 7, healblock 6, throatchop 6,
                // taunt 5, attract 2, destinybond -1).
                let vols = [
                    (m.must_recharge, 11),
                    (m.volatiles.has(V::GlaiveRush), 100),
                    (m.volatiles.has(V::Flinch), 8),
                    (m.volatiles.has(V::Disable), 7),
                    (m.volatiles.has(V::HealBlock), 6),
                    (m.volatiles.has(V::ThroatChop), 6),
                    (m.volatiles.has(V::Taunt), 5),
                    (m.volatiles.has(V::Confusion), 3),
                    (m.volatiles.has(V::Attract), 2),
                    (m.volatiles.has(V::DestinyBond), -1),
                ];
                for (on, p) in vols {
                    if on {
                        push((p, spe, 2), PsHandlerKind::Volatile);
                    }
                }
            }
            // Volatiles: flashfire, protosynthesis / quarkdrive (every stat
            // event; the callback picks the stat), unburden, helpinghand,
            // charge, foresight / miracleeye.
            let paradox = m.boosted_stat != 255;
            let vol: [(bool, i64); 3] = match ev {
                E::ModifyAtk | E::ModifySpA => [(m.volatiles.has(V::FlashFire), 5), (paradox, 5), (false, 0)],
                E::ModifyDef | E::ModifySpD => [(paradox, 6), (false, 0), (false, 0)],
                E::ModifySpe => [(paradox, 0), (m.unburden_active, 0), (false, 0)],
                E::BasePower => [(m.volatiles.has(V::HelpingHand), 10), (m.is_charged(), 9), (false, 0)],
                E::ModifyBoost => [(m.volatiles.has(V::Foresight), 0), (m.volatiles.has(V::MiracleEye), 0), (false, 0)],
                E::TryAddVolatile => [(false, 0), (false, 0), (false, 0)],
                // endure's onDamagePriority -10 (data/moves.ts endure).
                E::Damage => [(m.volatiles.has(V::Endure), -10), (false, 0), (false, 0)],
                // powder (-1) and the Metronome item's volatile (-2) never tie.
                E::TryMove => [(false, 0), (false, 0), (false, 0)],
                // uproar's onAnySetStatus is a prefixed handler (below).
                E::SetStatus | E::AfterSetStatus => [(false, 0), (false, 0), (false, 0)],
                E::BeforeMove | E::AfterBoost | E::TryBoost => [(false, 0), (false, 0), (false, 0)],
                // dig / dive, magnetrise, telekinesis onImmunity (data/moves.ts).
                E::Immunity => [
                    (matches!(m.semi_invuln, 1 | 2), 0),
                    (m.volatiles.has(V::MagnetRise), 0),
                    (m.volatiles.has(V::Telekinesis), 0),
                ],
            };
            for (on, p) in vol {
                if on {
                    push((p, spe, 2), PsHandlerKind::Volatile);
                }
            }
        }
        // imprison onFoeBeforeMovePriority 4 (data/moves.ts imprison condition).
        if ev == E::BeforeMove && pre == PsPrefix::Foe && m.volatiles.has(V::Imprison) {
            push((4, spe, 2), PsHandlerKind::Volatile);
        }
        // uproar onAnySetStatus (data/moves.ts uproar condition).
        if ev == E::SetStatus && pre == PsPrefix::Any && m.volatiles.has(V::Uproar) {
            push((0, spe, 2), PsHandlerKind::Volatile);
        }
        let ability = if m.ability_override != u16::MAX { m.ability_override } else { m.ability_id };
        if let Some(p) = ps_ability_handler(ev, pre, ability) {
            push((p, spe, 7), PsHandlerKind::Ability);
        }
        if let Some(p) = ps_item_handler(ev, pre, m.item_id) {
            push((p, spe, 8), PsHandlerKind::Item);
        }
    }

    /// `getStat(stat)` with boosts and modifiers: runEvent('ModifyBoost')
    /// then runEvent('Modify<Stat>'), target the mon, no source
    /// (sim/pokemon.ts getStat).
    #[track_caller]
    pub(crate) fn ps_get_stat_ties(&mut self, side: SideRef, slot: u8, stat: PsEvent) {
        // A fainted mon is no longer active: no handlers (findEventHandlers).
        if !self.side(side).active_mon(slot as usize).is_some_and(|m| m.current_hp > 0) {
            return;
        }
        self.ps_event_ties(PsEvent::ModifyBoost, (side, slot), None);
        self.ps_event_ties(stat, (side, slot), None);
    }

    /// hitStepAccuracy's two runEvent('ModifyBoost') sorts, the user's
    /// (accuracy) and the target's (evasion), after ModifyAccuracy when the
    /// move has a numeric accuracy (sim/battle-actions.ts hitStepAccuracy).
    /// Keen Eye, Illuminate and Mind's Eye, and the ignoreEvasion moves,
    /// skip the target's.
    pub(crate) fn ps_accuracy_boost_ties(&mut self, user: (SideRef, u8), target: (SideRef, u8), m: &data::MoveDef) {
        // onModifyMove made it `true` in its weather or on a mon called back (data/moves.ts hurricane, blizzard, pursuit).
        let sure = match m.slug {
            "hurricane" | "thunder" => {
                self.effective_weather_for(target.0, target.1) == crate::weather::Weather::Rain
                    && !self.side(user.0).active_mon(user.1 as usize).is_some_and(|u| u.effective_ability_id() == data::ability_id::MEGASOL)
            }
            "blizzard" => self.effective_weather() == crate::weather::Weather::Snow,
            "bleakwindstorm" | "sandsearstorm" | "wildboltstorm" => self.storm_sure_hit,
            "pursuit" => self.pursuit_intercepting,
            _ => false,
        };
        if m.accuracy == 255 || sure {
            return;
        }
        self.ps_hit_step_ties(PsEvent::ModifyBoost, user, None, "acc_sort");
        use data::ability_id as A;
        let ignore_evasion = matches!(m.slug, "chipaway" | "darkestlariat" | "nihillight" | "sacredsword")
            || self.side(user.0).active_mon(user.1 as usize).is_some_and(|u| {
                matches!(u.effective_ability_id(), A::KEENEYE | A::ILLUMINATE | A::MINDSEYE)
            });
        if !ignore_evasion {
            self.ps_hit_step_ties(PsEvent::ModifyBoost, target, None, "acc_sort");
        }
    }

    /// A future move's runEvent('Accuracy') sorts every No Guard on the field
    /// (sim/battle-actions.ts hitStepAccuracy, data/abilities.ts noguard onAnyAccuracy).
    pub(crate) fn ps_no_guard_ties(&mut self) {
        let ng = |m: &crate::pokemon::Pokemon| m.is_alive() && m.effective_ability_id() == data::ability_id::NOGUARD;
        if !self.p1.any_active(ng) && !self.p2.any_active(ng) {
            return;
        }
        let mut keys = [0i64; 4];
        let mut n = 0;
        for side in [SideRef::P1, SideRef::P2] {
            for slot in 0..self.format().active_count().min(2) {
                if self.side(side).active_mon(slot).is_some_and(ng) {
                    keys[n] = self.ps_speed(side, slot).unwrap_or(0);
                    n += 1;
                }
            }
        }
        keys[..n].sort_unstable_by(|a, b| b.cmp(a));
        let _ = self.ps_shuffle_ties(&keys[..n], "acc_sort");
    }

    /// runStatusImmunity(type)'s runEvent('Immunity', target) sort
    /// (sim/pokemon.ts runStatusImmunity), run once the type chart let the
    /// type through; the caller checks that.
    #[track_caller]
    pub(crate) fn ps_immunity_ties(&mut self, target: (SideRef, u8)) {
        if !self.side(target.0).active_mon(target.1 as usize).is_some_and(|m| m.current_hp > 0) {
            return;
        }
        self.ps_event_ties(PsEvent::Immunity, target, None);
    }

    /// addVolatile's runStatusImmunity(id) and runEvent('TryAddVolatile',
    /// target, source) sorts (sim/pokemon.ts addVolatile): only for a
    /// volatile the target lacks (an existing one restarts instead) and that
    /// passes its status immunity; the caller checks both.
    #[track_caller]
    pub(crate) fn ps_try_add_volatile_ties(&mut self, target: (SideRef, u8), source: (SideRef, u8)) {
        if !self.side(target.0).active_mon(target.1 as usize).is_some_and(|m| m.current_hp > 0) {
            return;
        }
        self.ps_event_ties(PsEvent::Immunity, target, None);
        if !self.rng.is_ps() {
            return;
        }
        let order = self.ps_event_order(PsEvent::TryAddVolatile, target, Some(source), "shuffle");
        if self.plog() {
            let aroma = order.iter().find(|h| {
                h.kind == PsHandlerKind::Ability
                    && matches!(h.prefix, PsPrefix::Ally)
                    && !self.suppressed(h.side, h.slot)
                    && self.side(h.side).active_mon(h.slot as usize).is_some_and(|m| m.effective_ability_id() == data::ability_id::AROMAVEIL)
            });
            let first = aroma.map_or(255, |h| h.slot);
            if let Some(l) = self.protocol.log_mut() {
                l.aroma_first = first;
            }
        }
    }

    /// heal()'s runEvent('TryHeal', target, source): Ripen on the healed mon and Liquid Ooze on
    /// the source, fainted or not, tie at one Speed, behind Heal Block and Big Root
    /// (sim/battle.ts heal, data/abilities.ts ripen, liquidooze, data/items.ts bigroot).
    #[track_caller]
    pub(crate) fn ps_heal_ties(&mut self, target: (SideRef, u8), source: (SideRef, u8)) {
        if !self.rng.is_ps() {
            return;
        }
        let (Some(t), Some(s)) = (self.side(target.0).active_mon(target.1 as usize), self.side(source.0).active_mon(source.1 as usize)) else { return };
        if crate::ability::current_ability(t) != data::ability_id::RIPEN || crate::ability::current_ability(s) != data::ability_id::LIQUIDOOZE {
            return;
        }
        let ahead = t.is_heal_blocked() as u32 + (t.item_id == data::item_id::BIGROOT) as u32;
        if self.ps_speed(target.0, target.1 as usize) == self.ps_speed(source.0, source.1 as usize) {
            let _ = self.rng.ps_random_range("shuffle", ahead, ahead + 2);
        }
    }

    /// [`Battle::ps_try_add_volatile_ties`] on an rng the caller has moved
    /// out of the battle.
    #[track_caller]
    pub(crate) fn ps_try_add_volatile_ties_with(&mut self, rng: &mut crate::rng::Rng, target: (SideRef, u8), source: (SideRef, u8)) {
        std::mem::swap(&mut self.rng, rng);
        self.ps_try_add_volatile_ties(target, source);
        std::mem::swap(&mut self.rng, rng);
    }

    /// The same for a volatile the target may be immune to by its ability's onImmunity,
    /// which ends addVolatile before TryAddVolatile.
    #[track_caller]
    pub(crate) fn ps_add_volatile_ties_with(&mut self, rng: &mut crate::rng::Rng, target: (SideRef, u8), source: (SideRef, u8), immune: bool) {
        std::mem::swap(&mut self.rng, rng);
        if immune {
            self.ps_immunity_ties(target);
        } else {
            self.ps_try_add_volatile_ties(target, source);
        }
        std::mem::swap(&mut self.rng, rng);
    }

    /// A move hit's spreadDamage: runEvent('Damage', target, source) sorts
    /// before Sturdy, Endure and the Focus items act (sim/battle.ts
    /// spreadDamage). Traced as `damage_sort`, so a spread move's window
    /// puts it after every target's getDamage, with Focus Band's roll.
    #[track_caller]
    pub(crate) fn ps_move_damage_ties(&mut self, target: (SideRef, u8), source: (SideRef, u8)) {
        if !self.side(target.0).active_mon(target.1 as usize).is_some_and(|m| m.current_hp > 0) {
            return;
        }
        self.ps_event_ties_as(PsEvent::Damage, target, Some(source), "damage_sort");
    }

    /// Any other damage() (recoil, Life Orb, contact punishers, residual
    /// chip, hazards ...): spreadDamage's runEvent('Damage', target, source,
    /// effect) sorts its handlers whether or not one then blocks the damage,
    /// Magic Guard included (sim/battle.ts spreadDamage). Struggle's recoil
    /// and directDamage skip it. Damage takes no onSource handlers, so the
    /// source is left out.
    #[track_caller]
    pub(crate) fn ps_damage_event(&mut self, target: (SideRef, u8)) {
        if !self.side(target.0).active_mon(target.1 as usize).is_some_and(|m| m.current_hp > 0) {
            return;
        }
        self.ps_event_ties(PsEvent::Damage, target, None);
    }

    /// [`Battle::ps_damage_event`] on an rng the caller has moved out of the
    /// battle.
    #[track_caller]
    pub(crate) fn ps_damage_event_with(&mut self, rng: &mut crate::rng::Rng, target: (SideRef, u8)) {
        std::mem::swap(&mut self.rng, rng);
        self.ps_damage_event(target);
        std::mem::swap(&mut self.rng, rng);
    }

    /// boost()'s runEvent('TryBoost', target) (sim/battle.ts boost): Clear Body and its
    /// like tie with a Flower Veil of equal Speed.
    #[cfg(feature = "ps-rng")]
    pub(crate) fn ps_try_boost_ties(&mut self, target: (SideRef, u8)) {
        if self.rng.is_ps() && self.side(target.0).active_mon(target.1 as usize).is_some_and(|m| m.current_hp > 0) {
            self.ps_event_ties(PsEvent::TryBoost, target, None);
        }
    }

    /// boost()'s closing runEvent('AfterBoost', target) (sim/battle.ts boost),
    /// which runs whether or not a stage moved: the target's Adrenaline Orb and
    /// each foe's Mirror Herb tie at equal Speed.
    #[track_caller]
    pub(crate) fn ps_after_boost_ties(&mut self, target: (SideRef, u8)) {
        if !self.rng.is_ps() || !self.side(target.0).active_mon(target.1 as usize).is_some_and(|m| m.current_hp > 0) {
            return;
        }
        self.ps_event_ties(PsEvent::AfterBoost, target, None);
    }

    /// [`Battle::ps_after_boost_ties`] for any boost() but a copier's own. A foe's Opportunist makes its record even
    /// if nothing rose, and spends it on a boost() of nothing, whose events still sort (data/abilities.ts opportunist
    /// onFoeAfterBoost).
    #[track_caller]
    pub(crate) fn ps_after_boost(&mut self, target: (SideRef, u8)) {
        if !self.rng.is_ps() || !self.side(target.0).active_mon(target.1 as usize).is_some_and(|m| m.current_hp > 0) {
            return;
        }
        self.ps_event_ties(PsEvent::AfterBoost, target, None);
        for slot in 0..self.format().active_count() {
            if let Some(m) = self.side_mut(target.0.opposing()).active_mon_mut(slot) {
                if m.is_alive() && m.effective_ability_id() == data::ability_id::OPPORTUNIST {
                    m.foe_boosts_order |= crate::battle::RISES_HEARD;
                }
            }
        }
    }

    /// eachEvent('Update') then runs runEvent('Update') on each active in
    /// turn (sim/battle.ts eachEvent), which sorts that mon's own onUpdate
    /// handlers (Update takes no prefixed ones). Its Attract, Syrup Bomb and
    /// Telekinesis volatiles (subOrder 2, its Speed) tie with each other,
    /// with the ones this Update's own handlers already ended
    /// ([`Battle::ps_update_gone`]).
    pub(crate) fn ps_update_volatile_ties(&mut self) {
        self.ps_update_volatile_ties_with(false);
    }

    /// `downed`: a mon the hit just took to 0 HP is not `fainted` yet and runs them too.
    pub(crate) fn ps_update_volatile_ties_with(&mut self, downed: bool) {
        if !self.rng.is_ps() {
            return;
        }
        // A Trace whose sample was Gulp Missile samples again (data/abilities.ts trace onUpdate).
        let has = |a: u16| move |m: &crate::pokemon::Pokemon| m.effective_ability_id() == a;
        for (side, foe) in [(SideRef::P1, SideRef::P2), (SideRef::P2, SideRef::P1)] {
            if !self.trace_later && self.side(side).any_active(has(data::ability_id::TRACE)) && self.side(foe).any_active(has(data::ability_id::GULPMISSILE)) {
                self.trace_seek(side);
            }
        }
        use crate::pokemon::VolatileKind as V;
        let gone = std::mem::take(&mut self.ps_update_gone);
        for side in [SideRef::P1, SideRef::P2] {
            for slot in 0..self.format().active_count().min(2) {
                let pending = downed && self.ps_action_live & (1 << (side as usize * 2 + slot)) != 0;
                let Some(m) = self.side(side).active_mon(slot).filter(|m| m.current_hp > 0 || pending) else { continue };
                let n = [V::Attract, V::SyrupBomb, V::Telekinesis].iter().filter(|&&k| m.volatiles.has(k)).count() as u32
                    + gone[side as usize * 2 + slot] as u32;
                // Its Berry's onUpdate asks to eat at every Update.
                let hungry = m.current_hp > 0 && crate::item::berry_asks_at_update(m);
                for i in 0..n.saturating_sub(1) {
                    let _ = self.rng.ps_random_range("shuffle", i, n);
                }
                if hungry {
                    self.ps_try_eat_ties(side, slot as u8);
                }
            }
        }
    }

    /// eatItem's runEvent('TryEatItem'): two foes' Unnerve or As One (onFoeTryEatItem) and the
    /// eater's own Berserk or Anger Shell (onTryEatItem) shuffle at one Speed (sim/pokemon.ts
    /// eatItem, data/abilities.ts unnerve, berserk).
    #[track_caller]
    pub(crate) fn ps_try_eat_ties(&mut self, side: SideRef, slot: u8) {
        if self.format().active_count() < 2 && !self.side(side).active_mon(slot as usize).is_some_and(|m| gates_own_berry(crate::ability::current_ability(m))) {
            return;
        }
        let (mut keys, mut n) = ([0i64; 3], 0);
        let foe = side.opposing();
        let asks = |b: &Self, s: SideRef, sl: usize, f: fn(u16) -> bool| {
            b.side(s).active_mon(sl).filter(|m| m.current_hp > 0 && f(crate::ability::current_ability(m))).and_then(|_| b.ps_speed(s, sl))
        };
        let own = asks(self, side, slot as usize, gates_own_berry);
        for k in [own, asks(self, foe, 0, crate::ability::unnerves), asks(self, foe, 1, crate::ability::unnerves)].into_iter().flatten() {
            keys[n] = k;
            n += 1;
        }
        if n > 1 {
            keys[..n].sort_unstable_by(|a, b| b.cmp(a));
            let _ = self.ps_shuffle_ties(&keys[..n], "shuffle");
        }
    }

    /// A multi-hit move's later hit runs getDamage again: BasePower and the
    /// stat events, after that hit's crit roll.
    pub(crate) fn ps_later_hit_damage_ties(&mut self, inv: &crate::damage::PerHitInvariants, attacker: &crate::pokemon::Pokemon, stats: bool) {
        let (us, usl, ts, tsl) = inv.ps_pair;
        if !stats {
            return self.ps_base_power_ties((us, usl), (ts, tsl));
        }
        let stats = ps_damage_stat_events(attacker, inv.move_id, inv.inputs.ssa_physical);
        self.ps_damage_stat_ties((us, usl), (ts, tsl), stats);
    }

    /// getDamage's runEvent('BasePower') after the crit roll (target the
    /// user, source the target; sim/battle-actions.ts getDamage).
    pub(crate) fn ps_base_power_ties(&mut self, user: (SideRef, u8), target: (SideRef, u8)) {
        self.ps_hit_step_ties(PsEvent::BasePower, user, Some(target), "shuffle");
    }

    /// getDamage's events after BasePower (sim/battle-actions.ts getDamage):
    /// the user's and the target's calculateStat ModifyBoost, then the
    /// user's Modify<Atk|SpA> (source the target) and the target's
    /// Modify<Def|SpD> (source the user). `stats` is
    /// [`ps_damage_stat_events`].
    pub(crate) fn ps_damage_stat_ties(&mut self, user: (SideRef, u8), target: (SideRef, u8), stats: (bool, bool)) {
        self.ps_hit_step_ties(PsEvent::ModifyBoost, user, None, "shuffle");
        self.ps_hit_step_ties(PsEvent::ModifyBoost, target, None, "shuffle");
        let atk = if stats.0 { PsEvent::ModifyAtk } else { PsEvent::ModifySpA };
        let def = if stats.1 { PsEvent::ModifyDef } else { PsEvent::ModifySpD };
        self.ps_hit_step_ties(atk, user, Some(target), "shuffle");
        self.ps_hit_step_ties(def, target, Some(user), "shuffle");
    }
}

/// Berserk and Anger Shell have an onTryEatItem of their own (data/abilities.ts).
fn gates_own_berry(ability: u16) -> bool {
    matches!(ability, data::ability_id::BERSERK | data::ability_id::ANGERSHELL)
}

/// Whether getDamage runs ModifyAtk (else ModifySpA) and ModifyDef (else
/// ModifySpD): the attack event follows the move's category after
/// onModifyMove (Photon Geyser, Tera Blast, Shell Side Arm), the defense
/// event the stat read (Psyshock's overrideDefensiveStat).
pub(crate) fn ps_damage_stat_events(attacker: &crate::pokemon::Pokemon, move_id: u16, ssa_physical: bool) -> (bool, bool) {
    use data::move_id as M;
    let boosted = |stat: u16, stage: i8| {
        let (num, den) = if stage >= 0 { (2 + stage as u32, 2) } else { (2, 2 + (-stage) as u32) };
        stat as u32 * num / den
    };
    let physical = if matches!(move_id, M::PHOTONGEYSER | M::LIGHTTHATBURNSTHESKY)
        || (matches!(move_id, M::TERABLAST | M::TERASTARSTORM) && attacker.terastallized)
    {
        boosted(attacker.stats.atk, attacker.boosts[0]) > boosted(attacker.stats.spa, attacker.boosts[2])
    } else if move_id == M::SHELLSIDEARM {
        ssa_physical
    } else {
        data::MOVES[move_id as usize].category == 0
    };
    (physical, physical || matches!(move_id, M::PSYSHOCK | M::PSYSTRIKE | M::SECRETSWORD))
}

/// An ability's `on<pre><ev>Priority`, when it has that handler.
pub(crate) fn ps_ability_handler(ev: PsEvent, pre: PsPrefix, id: u16) -> Option<i64> {
    use PsEvent as E;
    use PsPrefix as P;
    use data::ability_id as X;
    let p = match (ev, pre) {
        (E::Damage, P::On) => match id {
            X::ANGERSHELL | X::BERSERK | X::GLUTTONY | X::HEATPROOF | X::MAGICGUARD | X::ROCKHEAD => 0,
            X::DISGUISE | X::ICEFACE | X::POISONHEAL => 1,
            X::STURDY => -30,
            _ => return None,
        },
        (E::AfterBoost, P::On) => match id {
            X::RATTLED => 0,
            _ => return None,
        },
        (E::AfterBoost, P::Foe) => match id {
            X::OPPORTUNIST => 0,
            _ => return None,
        },
        (E::TryBoost, P::On) => match id {
            X::GUARDDOG => 2,
            X::BIGPECKS | X::CLEARBODY | X::FULLMETALBODY | X::HYPERCUTTER | X::ILLUMINATE | X::INNERFOCUS | X::KEENEYE
            | X::MINDSEYE | X::MIRRORARMOR | X::OBLIVIOUS | X::OWNTEMPO | X::SCRAPPY | X::WHITESMOKE => 0,
            _ => return None,
        },
        (E::TryBoost, P::Ally) => match id {
            X::FLOWERVEIL => 0,
            _ => return None,
        },
        (E::Damage, P::Any) => match id {
            X::DAMP => 0,
            _ => return None,
        },
        (E::SetStatus, P::On) => match id {
            X::COMATOSE | X::IMMUNITY | X::INSOMNIA | X::LEAFGUARD | X::LIMBER | X::PASTELVEIL | X::PURIFYINGSALT
            | X::SHIELDSDOWN | X::THERMALEXCHANGE | X::VITALSPIRIT | X::WATERBUBBLE | X::WATERVEIL => 0,
            _ => return None,
        },
        (E::SetStatus, P::Ally) => match id {
            X::FLOWERVEIL | X::PASTELVEIL | X::SWEETVEIL => 0,
            _ => return None,
        },
        (E::AfterSetStatus, P::On) => match id {
            X::SYNCHRONIZE => 0,
            _ => return None,
        },
        (E::AfterSetStatus, P::Any) => match id {
            X::POISONPUPPETEER => 0,
            _ => return None,
        },
        (E::BeforeMove, P::On) => match id {
            X::TRUANT => 9,
            X::GORILLATACTICS => 0,
            _ => return None,
        },
        (E::TryMove, P::Any) => match id {
            X::DAMP => 0,
            _ => return None,
        },
        (E::TryMove, P::Foe) => match id {
            X::ARMORTAIL | X::DAZZLING | X::QUEENLYMAJESTY => 0,
            _ => return None,
        },
        (E::Immunity, P::On) => match id {
            X::ICEBODY | X::MAGMAARMOR | X::OBLIVIOUS | X::OVERCOAT | X::SANDFORCE | X::SANDRUSH | X::SANDVEIL | X::SNOWCLOAK => 0,
            _ => return None,
        },
        (E::BasePower, P::On) => match id {
            X::DRAGONIZE | X::AERILATE | X::GALVANIZE | X::IRONFIST | X::NORMALIZE | X::PIXILATE | X::RECKLESS | X::REFRIGERATE => 23,
            X::ANALYTIC | X::SANDFORCE | X::SHEERFORCE | X::SUPREMEOVERLORD | X::TOUGHCLAWS => 21,
            X::FLAREBOOST | X::MEGALAUNCHER | X::SHARPNESS | X::STRONGJAW | X::TOXICBOOST => 19,
            X::PUNKROCK => 7,
            X::RIVALRY => 24,
            X::TECHNICIAN => 30,
            _ => return None,
        },
        (E::ModifyAtk, P::On) => match id {
            X::FIREMANE | X::BLAZE | X::DEFEATIST | X::DRAGONSMAW | X::GUTS | X::HUGEPOWER | X::HUSTLE | X::ORICHALCUMPULSE | X::OVERGROW | X::PUREPOWER | X::ROCKYPAYLOAD | X::SLOWSTART | X::STAKEOUT | X::STEELWORKER | X::SWARM | X::TORRENT | X::TRANSISTOR => 5,
            X::GORILLATACTICS => 1,
            X::WATERBUBBLE => 0,
            _ => return None,
        },
        (E::ModifySpA, P::On) => match id {
            X::FIREMANE | X::BLAZE | X::DEFEATIST | X::DRAGONSMAW | X::HADRONENGINE | X::MINUS | X::OVERGROW | X::PLUS | X::ROCKYPAYLOAD | X::SOLARPOWER | X::STAKEOUT | X::STEELWORKER | X::SWARM | X::TORRENT | X::TRANSISTOR => 5,
            X::WATERBUBBLE => 0,
            _ => return None,
        },
        (E::BasePower, P::Ally) => match id {
            X::BATTERY | X::POWERSPOT | X::STEELYSPIRIT => 22,
            _ => return None,
        },
        (E::ModifySpD, P::Any) => match id {
            X::BEADSOFRUIN => 0,
            _ => return None,
        },
        (E::ModifySpe, P::On) => match id {
            X::CHLOROPHYLL | X::QUICKFEET | X::SANDRUSH | X::SLOWSTART | X::SLUSHRUSH | X::SURGESURFER | X::SWIFTSWIM => 0,
            _ => return None,
        },
        (E::BasePower, P::Any) => match id {
            X::DARKAURA | X::FAIRYAURA => 20,
            _ => return None,
        },
        (E::BasePower, P::Source) => match id {
            X::DRYSKIN => 17,
            _ => return None,
        },
        (E::TryAddVolatile, P::Ally) => match id {
            X::AROMAVEIL | X::FLOWERVEIL | X::SWEETVEIL => 0,
            _ => return None,
        },
        (E::ModifyAtk, P::Ally) => match id {
            X::FLOWERGIFT => 3,
            _ => return None,
        },
        (E::ModifySpD, P::Ally) => match id {
            X::FLOWERGIFT => 4,
            _ => return None,
        },
        (E::ModifyDef, P::On) => match id {
            X::FURCOAT | X::GRASSPELT | X::MARVELSCALE => 6,
            _ => return None,
        },
        (E::TryAddVolatile, P::On) => match id {
            X::INNERFOCUS | X::INSOMNIA | X::LEAFGUARD | X::OWNTEMPO | X::PURIFYINGSALT | X::SHIELDSDOWN | X::VITALSPIRIT => 0,
            _ => return None,
        },
        (E::ModifyAtk, P::Source) => match id {
            X::HEATPROOF | X::PURIFYINGSALT | X::THICKFAT => 6,
            X::WATERBUBBLE => 5,
            _ => return None,
        },
        (E::ModifySpA, P::Source) => match id {
            X::HEATPROOF | X::PURIFYINGSALT | X::THICKFAT | X::WATERBUBBLE => 5,
            _ => return None,
        },
        (E::ModifyDef, P::Any) => match id {
            X::SWORDOFRUIN => 0,
            _ => return None,
        },
        (E::ModifyAtk, P::Any) => match id {
            X::TABLETSOFRUIN => 0,
            _ => return None,
        },
        (E::ModifyBoost, P::Any) => match id {
            X::UNAWARE => 0,
            _ => return None,
        },
        (E::ModifySpA, P::Any) => match id {
            X::VESSELOFRUIN => 0,
            _ => return None,
        },
        _ => return None,
    };
    Some(p)
}

/// An item's `on<pre><ev>Priority`, when it has that handler.
pub(crate) fn ps_item_handler(ev: PsEvent, pre: PsPrefix, id: u16) -> Option<i64> {
    use PsEvent as E;
    use PsPrefix as P;
    use data::item_id as X;
    let p = match (ev, pre) {
        (E::AfterBoost, P::On) => match id {
            X::ADRENALINEORB | X::EJECTPACK => 0,
            _ => return None,
        },
        (E::AfterBoost, P::Foe) => match id {
            X::MIRRORHERB => 0,
            _ => return None,
        },
        (E::Damage, P::On) => match id {
            X::FOCUSBAND | X::FOCUSSASH => -40,
            _ => return None,
        },
        (E::Immunity, P::On) => match id {
            X::SAFETYGOGGLES => 0,
            _ => return None,
        },
        (E::BasePower, P::On) => match id {
            X::ADAMANTCRYSTAL | X::ADAMANTORB | X::CORNERSTONEMASK | X::DRACOPLATE | X::DREADPLATE | X::EARTHPLATE | X::FISTPLATE | X::FLAMEPLATE | X::GRISEOUSCORE | X::GRISEOUSORB | X::HEARTHFLAMEMASK | X::ICICLEPLATE | X::INSECTPLATE | X::IRONPLATE | X::LUSTROUSGLOBE | X::LUSTROUSORB | X::MEADOWPLATE | X::MINDPLATE | X::PIXIEPLATE | X::SKYPLATE | X::SOULDEW | X::SPELLTAG | X::SPLASHPLATE | X::SPOOKYPLATE | X::STONEPLATE | X::TOXICPLATE | X::WELLSPRINGMASK | X::ZAPPLATE | X::BLACKBELT | X::BLACKGLASSES | X::CHARCOAL | X::DRAGONFANG | X::FAIRYFEATHER | X::HARDSTONE | X::MAGNET | X::METALCOAT | X::MIRACLESEED | X::MYSTICWATER | X::NEVERMELTICE | X::ODDINCENSE | X::POISONBARB | X::ROCKINCENSE | X::ROSEINCENSE | X::SEAINCENSE | X::SHARPBEAK | X::SILKSCARF | X::SILVERPOWDER | X::SOFTSAND | X::TWISTEDSPOON | X::WAVEINCENSE => 15,
            X::PUNCHINGGLOVE => 23,
            X::MUSCLEBAND | X::WISEGLASSES => 16,
            X::PINKBOW | X::POLKADOTBOW => 0,
            _ => return None,
        },
        (E::ModifySpD, P::On) => match id {
            X::ASSAULTVEST => 1,
            X::EVIOLITE | X::DEEPSEASCALE => 2,
            _ => return None,
        },
        (E::ModifyAtk, P::On) => match id {
            X::CHOICEBAND | X::LIGHTBALL | X::THICKCLUB => 1,
            _ => return None,
        },
        (E::ModifySpA, P::On) => match id {
            X::CHOICESPECS | X::DEEPSEATOOTH | X::LIGHTBALL => 1,
            _ => return None,
        },
        (E::ModifyDef, P::On) => match id {
            X::EVIOLITE | X::METALPOWDER => 2,
            _ => return None,
        },
        (E::ModifySpe, P::On) => match id {
            X::POWERANKLET | X::POWERBAND | X::POWERBELT | X::POWERBRACER | X::POWERLENS | X::POWERWEIGHT | X::CHOICESCARF | X::IRONBALL | X::MACHOBRACE | X::QUICKPOWDER => 0,
            _ => return None,
        },
        _ => return None,
    };
    Some(p)
}

