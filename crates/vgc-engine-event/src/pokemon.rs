//! `sim/pokemon.ts`.

use crate::add;
use crate::battle::{Battle, Mons};
use crate::dex::{Cat, Et, Tg, mp, pre};
use crate::gens::champions::Spread;
use crate::ids::{ab, af, cn, ev, it, mf, mv, sp};
use crate::state::*;
use crate::val::*;

const BOOST: [f64; 7] = [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0];
fn boosted(stat: f64, b: i8) -> f64 {
    let b = b.clamp(-6, 6);
    if b >= 0 { (stat * BOOST[b as usize]).floor() } else { (stat / BOOST[-b as usize]).floor() }
}
pub const MODIFY_STAT: [u8; 5] = [ev::MODIFY_ATK, ev::MODIFY_DEF, ev::MODIFY_SP_A, ev::MODIFY_SP_D, ev::MODIFY_SPE];

impl Battle {
    // ---- stats ----

    /// `battle.runEvent('ModifyBoost', pokemon, null, null, {...boosts})`.
    pub fn modified_boosts(&mut self, p: P, b: Boosts) -> Boosts {
        match self.run_event(ev::MODIFY_BOOST, p, NONE, Fx::NONE, Val::B(b)) {
            Val::B(b) => b,
            _ => b,
        }
    }
    /// `calculateStat(stat, boost, 1, statUser)`.
    pub fn calculate_stat(&mut self, p: P, stat: usize, boost: i8, user: P) -> f64 {
        let mut from = stat;
        if self.field.pseudo.get(cn::WONDERROOM).is_some() {
            from = match stat {
                DEF => SPD,
                SPD => DEF,
                s => s,
            };
        }
        let base = self.p(p).stored[from] as f64;
        let b = self.modified_boosts(user, Boosts::of(&[(stat, boost)])).get(stat).unwrap_or(0);
        modify(boosted(base, b), 1.0)
    }
    /// `getStat(stat, unboosted, unmodified)`.
    pub fn base_get_stat(&mut self, p: P, stat: usize, unboosted: bool, unmodified: bool) -> f64 {
        let mut x = self.p(p).stored[stat] as f64;
        let mut stat = stat;
        if unmodified && self.field.pseudo.get(cn::WONDERROOM).is_some() {
            stat = match stat {
                DEF => SPD,
                SPD => DEF,
                s => s,
            };
        }
        if !unboosted {
            let b = self.p(p).boosts;
            let b = if unmodified || self.no_handlers(ev::MODIFY_BOOST, p, NONE) {
                b[stat]
            } else {
                self.modified_boosts(p, Boosts::full(&b)).get(stat).unwrap_or(0)
            };
            x = boosted(x, b);
        }
        if !unmodified {
            x = self.run_event(MODIFY_STAT[stat], p, NONE, Fx::NONE, Val::N(x)).n0();
        }
        if stat == SPE { x.min(10000.0) } else { x }
    }
    /// `pokemon.getActionSpeed()`.
    pub fn base_action_speed_of(&mut self, p: P) -> f64 {
        let s = self.get_stat(p, SPE, false, false);
        let room = self.field.pseudo.get(cn::TRICKROOM).is_some();
        if self.gen_ == 4 {
            // data/mods/gen4/scripts.ts
            return if room { -s } else { s };
        }
        trunc_bits(if room { 10000.0 - s } else { s }, 13)
    }

    pub fn capped_boost(&self, p: P, b: Boosts) -> Boosts {
        let mut out = Boosts::EMPTY;
        for (s, v) in b.iter().filter(|x| x.1 != 0) {
            let cur = self.p(p).boosts[s];
            out.set(s, (cur + v).clamp(-6, 6) - cur);
        }
        out
    }
    /// `boostBy({stat: by})`: the change made.
    pub fn base_boost_by(&mut self, p: P, stat: usize, by: i8) -> i8 {
        let cur = self.p(p).boosts[stat];
        let d = (cur + by).clamp(-6, 6) - cur;
        self.pm(p).boosts[stat] += d;
        d
    }

    // ---- HP ----

    /// `pokemon.damage(d)`.
    pub fn damage_hp(&mut self, p: P, d: f64, source: P, fx: Fx) -> i32 {
        let hp = self.p(p).hp as i32;
        if hp == 0 || d.is_nan() || d <= 0.0 {
            return 0;
        }
        let d = trunc(d.max(1.0)).min(1e9) as i32;
        if hp - d <= 0 {
            self.pm(p).hp = 0;
            self.faint(p, source, fx);
            return hp;
        }
        self.pm(p).hp = (hp - d) as u16;
        d
    }
    /// `sethp`.
    pub fn set_hp(&mut self, p: P, d: f64) {
        let k = self.pm(p);
        if k.hp > 0 {
            k.hp = d.trunc().clamp(1.0, k.maxhp as f64) as u16;
        }
    }
    /// `pokemon.heal(d)`.
    pub fn heal_hp(&mut self, p: P, d: f64) -> Option<i32> {
        let k = self.pm(p);
        let d = trunc(d) as i32;
        if k.hp == 0 || d <= 0 || k.hp >= k.maxhp {
            return None;
        }
        let d = d.min((k.maxhp - k.hp) as i32);
        k.hp += d as u16;
        Some(d)
    }
    /// `pokemon.faint(source, effect)`.
    pub fn faint(&mut self, p: P, source: P, fx: Fx) {
        let k = self.pm(p);
        if k.fainted || k.faint_queued {
            return;
        }
        k.hp = 0;
        k.switch_flag = SW_NO;
        k.faint_queued = true;
        self.faint_queue[self.n_faint as usize] = FaintData { target: p, source, fx, event_done: false };
        self.n_faint += 1;
    }

    // ---- types ----

    /// `getTypes(true)`: without the added type.
    pub fn own_types(&mut self, p: P) -> Types {
        let added = std::mem::take(&mut self.pm(p).added_type);
        let t = self.types(p);
        self.pm(p).added_type = added;
        t
    }
    /// Gens 7 and later show a changed type at the end of the turn.
    pub fn show_types(&mut self, p: P) {
        let seen = if self.p(p).illusion != NONE { self.p(p).illusion } else { p };
        let t = self.own_types(seen);
        if t == self.p(seen).apparent {
            return;
        }
        add!(self, "|-start|{}|typechange|{}|[silent]", self.nm(p), t.join());
        self.pm(seen).apparent = t;
        let added = self.p(p).added_type;
        if added != 0 {
            add!(self, "|-start|{}|typeadd|{}|[silent]", self.nm(p), ty::NAMES[added as usize]);
        }
    }
    /// `setType(types, enforce)`.
    pub fn set_type(&mut self, p: P, t: Types, enforce: bool) -> bool {
        if !enforce {
            let num = self.dex.species[self.p(p).species as usize].num;
            if (self.gen_ >= 5 && matches!(num, 493 | 773)) || (self.gen_ == 4 && self.has_ability(p, ab::MULTITYPE)) {
                return false;
            }
        }
        let k = self.pm(p);
        k.types = t;
        k.added_type = 0;
        k.known_type = true;
        k.apparent = t;
        true
    }
    /// `addType`.
    pub fn add_type(&mut self, p: P, t: u8) -> bool {
        self.pm(p).added_type = t;
        true
    }
    /// `getWeight()`, in hectograms.
    pub fn get_weight(&mut self, p: P) -> f64 {
        let w = self.p(p).weighthg as f64;
        self.run_event(ev::MODIFY_WEIGHT, p, NONE, Fx::NONE, Val::N(w)).n0().max(1.0)
    }
    /// `transformInto(target, effect)`. Roost's `typeWas` is not looked at.
    pub fn transform_into(&mut self, p: P, t: P, fx: Fx) -> bool {
        let (me, k, g) = (*self.p(p), *self.p(t), self.gen_);
        if k.fainted || me.illusion != NONE || k.illusion != NONE || (g >= 5 && self.has_vol(t, cn::SUBSTITUTE)) || (k.transformed && g >= 2) || (me.transformed && g >= 5) {
            return false;
        }
        self.set_species(p, k.species, true);
        let types = self.own_types(t);
        let types = self.vol(t, cn::ROOST).map_or(types, |s| Types::from_d(s.d));
        self.set_type(p, types, true);
        let ally = self.is_ally(p, t);
        // `this.ppUps[i] || 0`: those of the user's own moves.
        let ups: [u8; 4] = std::array::from_fn(|i| self.slot_ups(p, i));
        let slots = std::array::from_fn(|i| {
            k.slots().get(i).map_or(MoveSlot::default(), |s| {
                let d = self.md(s.id);
                let pp = d.pp.min(5);
                MoveSlot { id: s.id, pp, maxpp: if g >= 5 { pp } else { self.pp_with(s.id, ups[i]) }, virtual_: true, tg: s.tg, ..Default::default() }
            })
        });
        let o = self.pm(p);
        o.transformed = true;
        o.weighthg = k.weighthg;
        o.added_type = k.added_type;
        o.known_type = ally && k.known_type;
        o.apparent = k.apparent;
        o.stored = k.stored;
        if g == 1 {
            o.modified = k.modified;
        }
        if g < 5 {
            (o.hp_type, o.hp_power) = (k.hp_type, k.hp_power);
        }
        o.times_attacked = k.times_attacked;
        o.own_slots = Some((slots, k.slots().len() as u8));
        o.boosts = k.boosts;
        self.touch();
        if g >= 6 {
            let crit = [cn::DRAGONCHEER, cn::FOCUSENERGY, cn::GMAXCHISTRIKE, cn::LASERFOCUS];
            for v in crit {
                self.remove_volatile(p, v);
            }
            for v in crit {
                if let Some(s) = self.vol(t, v).copied() {
                    self.add_volatile(p, v, NONE, Fx::NONE);
                    if let Some(x) = self.vol_mut(p, v) {
                        x.d = s.d;
                    }
                }
            }
        }
        if fx.is_none() {
            add!(self, "|-transform|{}|{}", self.nm(p), self.nm(t));
        } else {
            add!(self, "|-transform|{}|{}|[from] {}", self.nm(p), self.nm(t), self.fullname(fx.e));
        }
        if g > 2 {
            self.set_ability(p, k.ability, p, Fx::NONE, true, true);
        }
        if g == 1 {
            self.sides[me.side as usize].last_selected_slot = 0;
        }
        if g == 4 {
            // The copy takes the forme its own item gives.
            let k = self.p(p);
            let forme = match self.dex.species[k.species as usize].num {
                487 if k.item == it::GRISEOUSORB => sp::GIRATINAORIGIN,
                487 => sp::GIRATINA,
                493 => arceus(self.dex.items[k.item as usize].plate),
                _ => k.species,
            };
            if forme != k.species {
                self.forme_change(p, forme, Fx::NONE, false, "");
            }
        }
        true
    }
    /// The PP Ups a move has on its set.
    fn pp_ups(&self, id: u16) -> u8 {
        if self.md(id).is(mp::NO_PP_BOOSTS) || id == mv::TRUMPCARD { 0 } else { 3 }
    }
    /// `pokemon.ppUps[i] || 0`: set when the battle starts, so Sketch leaves its slot at 0.
    fn slot_ups(&self, p: P, i: usize) -> u8 {
        let k = self.p(p);
        if i < k.n_base_slots as usize && k.sketched >> i & 1 == 0 { self.pp_ups(k.base_slots[i].id) } else { 0 }
    }
    /// `calculatePP(move, pokemon.ppUps[i] || 0)`: the most PP a move learned into slot `i` can have.
    pub fn slot_pp(&self, p: P, i: usize, id: u16) -> u8 {
        self.pp_with(id, self.slot_ups(p, i))
    }
    /// How the format makes stats out of a set.
    pub fn spread(&self) -> Spread {
        match (self.dex.champions, self.format.level_clause) {
            (false, _) => Spread::Evs,
            (_, false) => Spread::Points,
            _ => Spread::PointsByLevel,
        }
    }
    /// `calculatePP(move, ppUps)`.
    fn pp_with(&self, id: u16, ups: u8) -> u8 {
        if self.dex.champions {
            return self.champions_pp(id);
        }
        let d = self.md(id);
        if d.is(mp::NO_PP_BOOSTS) {
            return d.pp;
        }
        (d.pp as u16 * (5 + ups as u16) / 5) as u8 - if self.gen_ <= 2 && d.pp == 40 { ups } else { 0 }
    }
    /// A move's PP on its set.
    pub fn full_pp(&self, id: u16) -> u8 {
        self.pp_with(id, self.pp_ups(id))
    }

    /// `getTypes()`.
    pub fn types(&mut self, p: P) -> Types {
        let mut t = match self.run_event(ev::TYPE, p, NONE, Fx::NONE, Val::Ty(self.p(p).types)) {
            Val::Ty(t) => t,
            _ => self.p(p).types,
        };
        if t.list().is_empty() {
            t.push(if self.gen_ >= 5 { ty::NORMAL } else { ty::UNKNOWN });
        }
        if self.p(p).added_type != 0 {
            t.push(self.p(p).added_type);
        }
        t
    }
    pub fn has_type(&mut self, p: P, t: u8) -> bool {
        self.types(p).has(t)
    }
    /// `isGrounded`: `Null` when an ability lifts it.
    pub fn is_grounded(&mut self, p: P, negate: bool) -> Val {
        if self.field.pseudo.get(cn::GRAVITY).is_some() || (self.has_vol(p, cn::INGRAIN) && self.gen_ >= 4) || self.has_vol(p, cn::SMACKDOWN) {
            return Val::T;
        }
        let item = if self.ignoring_item(p) { 0 } else { self.p(p).item };
        if item == it::IRONBALL {
            return Val::T;
        }
        if !negate {
            let t = self.types(p);
            if t.has(ty::FLYING) && !(t.has(ty::UNKNOWN) && self.has_vol(p, cn::ROOST)) {
                return Val::F;
            }
        }
        let lifts = self.has_ability(p, ab::LEVITATE) || (self.gen_ == 9 && self.has_ability(p, ab::EELEVATE));
        if lifts && !self.suppressing_ability(p) {
            return Val::Null;
        }
        if self.has_vol(p, cn::MAGNETRISE) || self.has_vol(p, cn::TELEKINESIS) {
            return Val::F;
        }
        Val::b(item != it::AIRBALLOON)
    }
    /// `runImmunity(type)`.
    pub fn run_immunity_to(&mut self, p: P, t: u8) -> bool {
        self.immunity_to(p, t).truthy()
    }
    /// `Null` when an ability is what lifts it off the ground.
    fn immunity_to(&mut self, p: P, t: u8) -> Val {
        let negate = !self.run_event(ev::NEGATE_IMMUNITY, p, TYPE0 + t, Fx::NONE, Val::U).truthy();
        if t == ty::GROUND {
            self.is_grounded(p, negate)
        } else {
            Val::b(negate || !self.dex.type_immune(t, self.types(p)))
        }
    }
    /// `runImmunity(move, message)`.
    pub fn run_immunity(&mut self, p: P, m: u8, message: bool) -> bool {
        let a = *self.m(m);
        let t = a.ty;
        if a.ignore_immunity == Some(true) || a.ignore_immunity_types >> t & 1 != 0 || t == ty::UNKNOWN {
            return true;
        }
        let ok = self.immunity_to(p, t);
        if ok.truthy() {
            return true;
        }
        if message {
            let why = match ok {
                Val::Null if self.has_ability(p, ab::LEVITATE) => "|[from] ability: Levitate",
                Val::Null if self.has_ability(p, ab::EELEVATE) => "|[from] ability: Eelevate",
                _ => "",
            };
            add!(self, "|-immune|{}{why}", self.nm(p));
        }
        false
    }
    /// `runEffectiveness(move)`.
    pub fn run_effectiveness(&mut self, p: P, m: u8) -> i32 {
        let total = self.type_effectiveness(p, m);
        // Tera Shell. `ability_state.d[0]`: `resisted`.
        if self.p(p).species != sp::TERAPAGOSTERASTAL || !self.has_ability(p, ab::TERASHELL) || self.suppressing_ability(p) {
            return total;
        }
        let k = *self.m(m);
        if k.hit == 1 {
            self.pm(p).ability_state.d[0] = 0;
        }
        if self.p(p).ability_state.d[0] != 0 {
            return -1;
        }
        if k.cat == Cat::Status || k.id == mv::STRUGGLE || !self.run_immunity(p, m, false) || total < 0 || self.p(p).hp < self.p(p).maxhp {
            return total;
        }
        add!(self, "|-activate|{}|ability: Tera Shell", self.nm(p));
        self.pm(p).ability_state.d[0] = 1;
        -1
    }
    fn type_effectiveness(&mut self, p: P, m: u8) -> i32 {
        let mut total = 0.0;
        let id = self.m(m).id;
        for &t in self.types(p).list() {
            let mut x = Val::N(self.dex.effectiveness(self.m(m).ty, t) as f64);
            x = self.single(ev::EFFECTIVENESS, pre::ON, Eff::mv(id), StRef::default(), p, TYPE0 + t, self.mfx(m), x);
            total += self.run_event(ev::EFFECTIVENESS, p, TYPE0 + t, self.mfx(m), x).n0();
        }
        total as i32
    }
    pub fn run_trapping_immunity(&mut self, p: P) -> bool {
        !(self.gen_ >= 6 && self.has_type(p, ty::GHOST))
    }
    /// `runStatusImmunity(id)` for a status, weather or volatile.
    pub fn run_status_immunity(&mut self, p: P, id: u16, message: bool) -> bool {
        if self.p(p).fainted {
            return false;
        }
        if id == 0 {
            return true;
        }
        let mask = self.dex.immune[id as usize];
        if mask != 0 && self.types(p).list().iter().any(|&t| mask >> t & 1 != 0) {
            if message {
                add!(self, "|-immune|{}", self.nm(p));
            }
            return false;
        }
        let r = self.run_event(ev::IMMUNITY, p, NONE, Fx::NONE, Val::E(Eff::cn(id)));
        if !r.truthy() {
            if message && r != Val::Null {
                add!(self, "|-immune|{}", self.nm(p));
            }
            return false;
        }
        true
    }
    pub fn try_trap(&mut self, p: P, hidden: bool) -> bool {
        if !self.run_trapping_immunity(p) {
            return false;
        }
        if self.p(p).trapped != 0 && hidden {
            return true;
        }
        self.pm(p).trapped = if hidden { TRAP_HIDDEN } else { TRAPPED };
        true
    }

    // ---- ability and item ----

    pub fn ignoring_ability(&self, p: P) -> bool {
        let k = self.p(p);
        if self.gen_ >= 5 && !k.is_active {
            return true;
        }
        let flags = self.dex.abilities[k.ability as usize].flags;
        if flags & af::NOTRANSFORM != 0 && k.transformed {
            return true;
        }
        if flags & af::CANTSUPPRESS != 0 {
            return false;
        }
        if self.has_vol(p, cn::GASTROACID) {
            return true;
        }
        if self.gen_ < 8 || k.ability == ab::NEUTRALIZINGGAS || self.has_item(p, it::ABILITYSHIELD) {
            return false;
        }
        self.all_active(false).into_iter().any(|q| {
            let o = self.p(q);
            o.ability == ab::NEUTRALIZINGGAS && !self.has_vol(q, cn::GASTROACID) && !o.transformed && !o.ability_state.ending && !self.has_vol(p, cn::COMMANDING)
        })
    }
    pub fn has_ability(&self, p: P, a: u16) -> bool {
        self.p(p).ability == a && !self.ignoring_ability(p)
    }
    pub fn ignoring_item(&self, p: P) -> bool {
        self.ignores_item(p, false)
    }
    /// `ignoringItem(isFling)`. Nothing stops a Red Orb or a Blue Orb.
    pub fn ignores_item(&self, p: P, fling: bool) -> bool {
        self.item_stopped(p, fling) && !self.dex.items[self.p(p).item as usize].primal
    }
    /// Klutz stops Fling from gen 5 on, whatever the item.
    fn item_stopped(&self, p: P, fling: bool) -> bool {
        let k = self.p(p);
        if self.gen_ >= 5 && !k.is_active {
            return true;
        }
        if self.has_vol(p, cn::EMBARGO) || self.field.pseudo.get(cn::MAGICROOM).is_some() {
            return true;
        }
        if fling {
            return self.gen_ >= 5 && self.has_ability(p, ab::KLUTZ);
        }
        k.ability == ab::KLUTZ && !self.dex.items[k.item as usize].ignore_klutz && self.has_ability(p, ab::KLUTZ)
    }
    pub fn has_item(&self, p: P, i: u16) -> bool {
        self.p(p).item == i && i != 0 && !self.ignoring_item(p)
    }

    /// `eatItem()`.
    pub fn eat_item(&mut self, p: P, force: bool, source: P, fx: Fx) -> bool {
        let k = *self.p(p);
        if k.item == 0 || (k.hp == 0 && k.item != it::JABOCABERRY && k.item != it::ROWAPBERRY) || !k.is_active {
            return false;
        }
        let fx = if fx.is_none() { self.effect } else { fx };
        let source = if source == NONE && is_poke(self.event.target) { self.event.target } else { source };
        if self.et(fx.e) == Et::Item && k.item != fx.e.id() && source == p {
            return false;
        }
        let item = Eff::it(k.item);
        if !self.run_event(ev::USE_ITEM, p, NONE, Fx::NONE, Val::E(item)).truthy()
            || !(force || self.run_event(ev::TRY_EAT_ITEM, p, NONE, Fx::NONE, Val::E(item)).truthy())
        {
            return false;
        }
        add!(self, "|-enditem|{}|{}|[eat]", self.nm(p), self.name(item));
        self.single(ev::EAT, pre::ON, item, self.iref(p), p, source, fx, Val::U);
        self.run_event(ev::EAT_ITEM, p, source, fx, Val::E(item));
        let restorative = self.dex.items[item.id() as usize].restorative;
        let k = self.pm(p);
        if restorative && k.pending_staleness != 0 {
            if k.staleness != 2 {
                k.staleness = k.pending_staleness;
            }
            k.pending_staleness = 0;
        }
        k.last_item = k.item;
        k.item = 0;
        Battle::clear_state(&mut k.item_state);
        k.used_item_this_turn = true;
        k.ate_berry = true;
        self.touch_poke(p);
        self.run_event(ev::AFTER_USE_ITEM, p, NONE, Fx::NONE, Val::E(item));
        true
    }
    /// `useItem()`.
    pub fn use_item(&mut self, p: P, source: P, fx: Fx) -> bool {
        let k = *self.p(p);
        let d = &self.dex.items[k.item as usize];
        if (k.hp == 0 && !d.is_gem) || !k.is_active || k.item == 0 {
            return false;
        }
        let fx = if fx.is_none() { self.effect } else { fx };
        let source = if source == NONE && is_poke(self.event.target) { self.event.target } else { source };
        if self.et(fx.e) == Et::Item && k.item != fx.e.id() && source == p {
            return false;
        }
        let item = Eff::it(k.item);
        if !self.run_event(ev::USE_ITEM, p, NONE, Fx::NONE, Val::E(item)).truthy() {
            return false;
        }
        if k.item == it::REDCARD {
            add!(self, "|-enditem|{}|{}|[of] {}", self.nm(p), self.name(item), self.nm(source));
        } else if d.is_gem {
            add!(self, "|-enditem|{}|{}|[from] gem|[move] {}", self.nm(p), self.name(item), self.name(self.mfx(self.active_move).e));
        } else {
            add!(self, "|-enditem|{}|{}", self.nm(p), self.name(item));
        }
        if !d.boosts.is_empty() {
            self.boost(d.boosts, p, source, Fx::of(item), false, false);
        }
        self.single(ev::USE, pre::ON, item, self.iref(p), p, source, fx, Val::U);
        let k = self.pm(p);
        k.last_item = k.item;
        k.item = 0;
        Battle::clear_state(&mut k.item_state);
        k.used_item_this_turn = true;
        self.touch_poke(p);
        self.run_event(ev::AFTER_USE_ITEM, p, NONE, Fx::NONE, Val::E(item));
        true
    }
    /// `takeItem(source)`: the item taken, or 0.
    pub fn take_item(&mut self, p: P, source: P) -> u16 {
        let k = *self.p(p);
        let source = if source == NONE { p } else { source };
        if k.item == 0 || (self.gen_ == 4 && (k.item_knocked_off || self.p(source).item_knocked_off)) {
            return 0;
        }
        let item = Eff::it(k.item);
        if !self.run_event(ev::TAKE_ITEM, p, source, Fx::NONE, Val::E(item)).truthy() {
            return 0;
        }
        let k = self.pm(p);
        k.item = 0;
        Battle::clear_state(&mut k.item_state);
        k.pending_staleness = 0;
        self.touch_poke(p);
        self.single(ev::END, pre::ON, item, self.iref(p), p, NONE, Fx::NONE, Val::U);
        self.run_event(ev::AFTER_TAKE_ITEM, p, NONE, Fx::NONE, Val::E(item));
        item.id()
    }
    /// `setItem(item)`; 0 clears it.
    pub fn set_item(&mut self, p: P, item: u16, source: P, fx: Fx) -> bool {
        if self.p(p).hp == 0 || !self.p(p).is_active {
            return false;
        }
        let by = self.effect.e;
        let external = (by == Eff::mv(mv::TRICK) || by == Eff::mv(mv::SWITCHEROO)) && source != NONE && !self.is_ally(source, p);
        let old = Eff::it(self.p(p).item);
        let old_ref = self.iref(p);
        let st = self.init_state(item, p);
        let k = self.pm(p);
        k.pending_staleness = if external { 2 } else { 1 };
        k.item = item;
        // The old state is gone; its End handler writes to the scratch state.
        k.item_state = st;
        self.touch_poke(p);
        if old.id() != 0 {
            self.single(ev::END, pre::ON, old, old_ref, p, NONE, Fx::NONE, Val::U);
        }
        if item != 0 {
            self.single(ev::START, pre::ON, Eff::it(item), self.iref(p), p, source, fx, Val::U);
        }
        true
    }
    /// `setAbility`.
    pub fn set_ability(&mut self, p: P, a: u16, source: P, fx: Fx, from_forme: bool, is_transform: bool) -> Val {
        if self.p(p).hp == 0 {
            return Val::F;
        }
        let fx = if fx.is_none() { self.effect } else { fx };
        let old = self.p(p).ability;
        let cant = |b: &Battle, a: u16| b.dex.abilities[a as usize].flags & af::CANTSUPPRESS != 0;
        if !from_forme && (cant(self, a) || cant(self, old)) {
            return Val::F;
        }
        if !from_forme && !is_transform {
            let r = self.run_event(ev::SET_ABILITY, p, source, fx, Val::E(Eff::ab(a)));
            if !r.truthy() {
                return r;
            }
        }
        self.single(ev::END, pre::ON, Eff::ab(old), self.aref(p), p, source, Fx::NONE, Val::U);
        let st = self.init_state(a, p);
        self.pm(p).ability = a;
        self.pm(p).ability_state = st;
        self.touch_poke(p);
        if matches!(fx.e, e if e == Eff::ab(ab::MUMMY) || e == Eff::ab(ab::LINGERINGAROMA)) && !from_forme && !is_transform {
            add!(self, "|-activate|{}|{}|{}|[ability] {}", self.nm(source), self.fullname(fx.e), self.nm(p), self.name(Eff::ab(old)));
        } else if !fx.is_none() && !from_forme && !is_transform {
            let of = if source != NONE && self.log.is_some() { format!("|[of] {}", self.nm(source)) } else { String::new() };
            add!(self, "|-ability|{}|{}|{}|[from] {}{of}", self.nm(p), self.name(Eff::ab(a)), self.name(Eff::ab(old)), self.fullname(fx.e));
        }
        if a != 0 && self.gen_ > 3 && (!is_transform || old != a || self.gen_ <= 4) {
            self.single(ev::START, pre::ON, Eff::ab(a), self.aref(p), p, source, Fx::NONE, Val::U);
        }
        Val::E(Eff::ab(old))
    }

    /// `swapPosition(pokemon, newPosition, attributes)`; `attrs` is what follows the position (`[from] move: Ally Switch`).
    pub fn swap_position(&mut self, p: P, to: usize, attrs: &str) -> bool {
        let (s, from) = (self.p(p).side as usize, self.p(p).position as usize);
        let t = self.sides[s].active[to];
        if to != 1 && (t == NONE || self.p(t).fainted) {
            return false;
        }
        add!(self, "|swap|{}|{to}|{attrs}", self.nm(p));
        let side = &mut self.sides[s];
        side.order.swap(from, to);
        side.active.swap(from, to);
        if t != NONE {
            self.pm(t).position = from as u8;
        }
        self.pm(p).position = to as u8;
        self.touch();
        self.run_event(ev::SWAP, t, p, Fx::NONE, Val::U);
        self.run_event(ev::SWAP, p, t, Fx::NONE, Val::U);
        true
    }
    /// `skillSwap(source, target)`.
    pub fn skill_swap(&mut self, p: P, t: P) -> Val {
        let (a, b) = (self.p(p).ability, self.p(t).ability);
        let cant = |a: u16| self.dex.abilities[a as usize].flags & af::FAILSKILLSWAP != 0;
        if self.p(p).fainted || self.p(t).fainted || self.has_vol(p, cn::DYNAMAX) || self.has_vol(t, cn::DYNAMAX) || cant(a) || cant(b) {
            return Val::F;
        }
        if self.gen_ <= 5 && a == b {
            return Val::F;
        }
        let by = Fx::of(Eff::cn(cn::SKILLSWAP));
        for (x, new) in [(t, a), (p, b)] {
            let r = self.run_event(ev::SET_ABILITY, x, p, by, Val::E(Eff::ab(new)));
            if !r.truthy() {
                return r;
            }
        }
        if self.gen_ <= 4 || self.is_ally(p, t) {
            add!(self, "|-activate|{}|Skill Swap|||[of] {}", self.nm(p), self.nm(t));
            if self.gen_ > 4 {
                self.hint("Skill Swap does not announce the abilities of the Pokémon when used between allies.", false, NONE);
            }
        } else {
            let (x, y) = (self.name(Eff::ab(b)), self.name(Eff::ab(a)));
            add!(self, "|-activate|{}|Skill Swap|{x}|{y}|[of] {}", self.nm(p), self.nm(t));
        }
        self.single(ev::END, pre::ON, Eff::ab(a), self.aref(p), p, NONE, Fx::NONE, Val::U);
        self.single(ev::END, pre::ON, Eff::ab(b), self.aref(t), t, NONE, Fx::NONE, Val::U);
        self.pm(p).ability = b;
        self.pm(t).ability = a;
        self.pm(p).ability_state = self.init_state(b, p);
        self.pm(t).ability_state = self.init_state(a, t);
        self.pm(p).volatile_staleness = 0;
        if !self.is_ally(p, t) {
            self.pm(t).volatile_staleness = 2;
        }
        self.touch();
        if self.gen_ > 3 {
            self.single(ev::START, pre::ON, Eff::ab(a), self.aref(t), t, NONE, Fx::NONE, Val::U);
            self.single(ev::START, pre::ON, Eff::ab(b), self.aref(p), p, NONE, Fx::NONE, Val::U);
        }
        Val::U
    }

    // ---- status and volatiles ----

    /// `trySetStatus`.
    pub fn try_set_status(&mut self, p: P, status: u16, source: P, fx: Fx) -> Val {
        let s = if self.p(p).status != 0 { self.p(p).status } else { status };
        self.set_status(p, s, source, fx, false)
    }
    /// `setStatus`; status 0 clears.
    pub fn set_status(&mut self, p: P, status: u16, source: P, fx: Fx, ignore_immunities: bool) -> Val {
        if self.p(p).hp == 0 || (!self.p(p).is_active && status != 0) {
            return Val::F;
        }
        let mut source = if source == NONE && is_poke(self.event.source) { self.event.source } else { source };
        let fx = if fx.is_none() { self.effect } else { fx };
        if source == NONE {
            source = p;
        }
        // Psycho Shift gets its status only when used.
        let move_status = match fx.e.kind() {
            Kind::Move if fx.m != NOMV => self.m(fx.m).main.status,
            Kind::Move => self.md(fx.e.id()).hit.status,
            _ => fx.e.synchronized(),
        };
        if self.p(p).status == status {
            if move_status != 0 && move_status == status {
                add!(self, "|-fail|{}|{}", self.nm(p), cn::NAMES[status as usize]);
            } else if move_status != 0 {
                add!(self, "|-fail|{}", self.nm(source));
                self.attr_last_move("[still]");
            }
            return Val::F;
        }
        if !ignore_immunities && status != 0 && !(self.has_ability(source, ab::CORROSION) && matches!(status, cn::TOX | cn::PSN)) {
            let as_ = if status == cn::TOX { cn::PSN } else { status };
            if !self.run_status_immunity(p, as_, false) {
                if move_status != 0 {
                    add!(self, "|-immune|{}", self.nm(p));
                }
                return Val::F;
            }
        }
        let prev = (self.p(p).status, self.p(p).status_state);
        if status != 0 {
            let r = self.run_event(ev::SET_STATUS, p, source, fx, Val::E(Eff::cn(status)));
            if !r.truthy() {
                return r;
            }
        }
        let mut st = self.init_state(status, p);
        st.source = source;
        st.duration = self.dex.conds[status as usize].duration;
        self.pm(p).status = status;
        self.pm(p).status_state = st;
        self.touch_poke(p);
        if status != 0 {
            if let Val::N(d) = self.callback(Eff::cn(status), ev::DURATION_CALLBACK, p, source, fx) {
                self.pm(p).status_state.duration = d as u8;
            }
            if !self.single(ev::START, pre::ON, Eff::cn(status), self.sref(p), p, source, fx, Val::U).truthy() {
                self.pm(p).status = prev.0;
                self.pm(p).status_state = prev.1;
                self.touch_poke(p);
                return Val::F;
            }
            if !self.run_event(ev::AFTER_SET_STATUS, p, source, fx, Val::E(Eff::cn(status))).truthy() {
                return Val::F;
            }
        }
        Val::T
    }
    /// `cureStatus`: with a message.
    pub fn cure_status(&mut self, p: P, silent: bool) -> bool {
        let s = self.p(p).status;
        if self.p(p).hp == 0 || s == 0 {
            return false;
        }
        add!(self, "|-curestatus|{}|{}|{}", self.nm(p), cn::NAMES[s as usize], if silent { "[silent]" } else { "[msg]" });
        self.clear_status(p)
    }
    /// `clearStatus`: without one.
    pub fn clear_status(&mut self, p: P) -> bool {
        if self.p(p).hp == 0 || self.p(p).status == 0 {
            return false;
        }
        if self.p(p).status == cn::SLP && self.remove_volatile(p, cn::NIGHTMARE) {
            add!(self, "|-end|{}|Nightmare|[silent]", self.nm(p));
        }
        self.set_status(p, 0, NONE, Fx::NONE, false);
        true
    }

    /// `addVolatile(status, source, sourceEffect)`.
    pub fn add_volatile(&mut self, p: P, id: u16, source: P, fx: Fx) -> Val {
        let d = &self.dex.conds[id as usize];
        if self.p(p).hp == 0 && !d.affects_fainted {
            return Val::F;
        }
        let mut source = if source == NONE && is_poke(self.event.source) { self.event.source } else { source };
        let fx = if fx.is_none() { self.effect } else { fx };
        if source == NONE {
            source = p;
        }
        if self.has_vol(p, id) {
            if !d.has(ev::RESTART, pre::ON) {
                return Val::F;
            }
            return self.single(ev::RESTART, pre::ON, Eff::cn(id), self.vref(p, id), p, source, fx, Val::U);
        }
        if !self.run_status_immunity(p, id, false) {
            if fx.e.kind() == Kind::Move && self.md(fx.e.id()).hit.status != 0 {
                add!(self, "|-immune|{}", self.nm(p));
            }
            return Val::F;
        }
        let r = self.run_event(ev::TRY_ADD_VOLATILE, p, source, fx, Val::E(Eff::cn(id)));
        if !r.truthy() {
            return r;
        }
        let mut st = self.init_state(id, p);
        st.source = source;
        st.source_slot = self.slot_ix(source) + 1;
        st.source_effect = fx.e;
        st.duration = d.duration;
        self.put_vol(p, st);
        if let Val::N(n) = self.callback(Eff::cn(id), ev::DURATION_CALLBACK, p, source, fx) {
            if let Some(s) = self.vol_mut(p, id) {
                s.duration = n as u8;
            }
        }
        let r = self.single(ev::START, pre::ON, Eff::cn(id), self.vref(p, id), p, source, fx, Val::U);
        if !r.truthy() {
            self.delete_vol(p, id);
            return r;
        }
        Val::T
    }
    /// `removeVolatile`.
    pub fn remove_volatile(&mut self, p: P, id: u16) -> bool {
        if self.p(p).hp == 0 {
            return false;
        }
        let Some(&s) = self.vol(p, id) else { return false };
        self.single(ev::END, pre::ON, Eff::cn(id), self.vref(p, id), p, NONE, Fx::NONE, Val::U);
        self.delete_vol(p, id);
        self.remove_linked(p, &s);
        true
    }
    /// `addVolatile(status, source, sourceEffect, linkedStatus)`: `trapped` with `trapper`.
    pub fn add_linked_volatile(&mut self, p: P, id: u16, source: P, fx: Fx, linked: u16) -> Val {
        if source != NONE && self.p(source).hp == 0 {
            return Val::F;
        }
        let had = self.has_vol(p, id);
        let r = self.add_volatile(p, id, source, fx);
        if r != Val::T || had || source == NONE {
            return r;
        }
        if !self.has_vol(source, linked) {
            self.add_volatile(source, linked, p, fx);
        }
        for (a, x, b, y) in [(source, linked, p, id), (p, id, source, linked)] {
            if let Some(s) = self.vol_mut(a, x) {
                s.linked |= 1 << b;
                s.linked_status = y;
            }
        }
        r
    }
    /// `removeLinkedVolatiles`.
    fn remove_linked(&mut self, p: P, s: &EffectState) {
        for q in 0..MONS as P {
            if s.linked >> q & 1 != 0 {
                if let Some(v) = self.vol_mut(q, s.linked_status) {
                    v.linked &= !(1 << p);
                    if v.linked == 0 {
                        self.remove_volatile(q, s.linked_status);
                    }
                }
            }
        }
    }
    /// `copyVolatileFrom` (Baton Pass).
    pub fn copy_volatile_from(&mut self, p: P, from: P, shed_tail: bool) {
        self.clear_volatile(p, true);
        if !shed_tail {
            self.pm(p).boosts = self.p(from).boosts;
        }
        let mut i = 0;
        while let Some(&v) = self.vols(from).get(i) {
            if (shed_tail && v.id != cn::SUBSTITUTE) || self.dex.conds[v.id as usize].no_copy {
                i += 1;
                continue;
            }
            let st = self.init_state(v.id, p);
            // The other end of a link now names the newcomer.
            for q in (0..MONS as P).filter(|q| v.linked >> q & 1 != 0) {
                if let Some(o) = self.vol_mut(q, v.linked_status) {
                    o.linked = o.linked & !(1 << from) | 1 << p;
                }
            }
            // It moves over, so that the two never take room for both.
            self.delete_vol(from, v.id);
            self.put_vol(p, EffectState { target: p, serial: st.serial, effect_order: st.effect_order, ..v });
        }
        self.clear_volatile(from, true);
        // Gastro Acid's handler can remove its own volatile, so the list may shrink on the way.
        let mut ids = [0u16; VOLS];
        let n = self.vols(p).len();
        for (i, s) in ids.iter_mut().zip(self.vols(p)) {
            *i = s.id;
        }
        for &id in &ids[..n] {
            self.single(ev::COPY, pre::ON, Eff::cn(id), self.vref(p, id), p, NONE, Fx::NONE, Val::U);
        }
        self.touch();
    }
    /// `clearVolatile`.
    pub fn clear_volatile(&mut self, p: P, switch_flags: bool) {
        for i in 0..self.vols(p).len() {
            if let Some(s) = self.vols(p).get(i).copied().filter(|s| s.linked != 0) {
                self.remove_linked(p, &s);
            }
        }
        self.drop_vols(p);
        let champions = self.dex.champions;
        let k = self.pm(p);
        k.boosts = [0; 7];
        k.own_slots = None;
        k.transformed = false;
        k.illusion = NONE;
        k.ability = k.base_ability;
        (k.hp_type, k.hp_power) = k.base_hp;
        if switch_flags {
            k.switch_flag = SW_NO;
            k.force_switch_flag = false;
        }
        k.last_move = 0;
        k.last_move_encore = 0;
        k.last_move_used = 0;
        k.move_this_turn = 0;
        k.move_last_turn_result = Tri::U;
        k.move_this_turn_result = Tri::U;
        k.last_damage = 0;
        k.n_attacked = 0;
        if champions {
            k.times_attacked = 0;
        }
        k.hurt_this_turn = -1;
        k.newly_switched = true;
        k.being_called_back = false;
        k.volatile_staleness = 0;
        k.ability_state.started = false;
        k.item_state.started = false;
        let s = k.base_species;
        self.touch();
        self.set_species(p, s, false);
    }
    /// `setSpecies`.
    pub fn set_species(&mut self, p: P, species: u16, is_transform: bool) {
        let species = match self.run_event(ev::MODIFY_SPECIES, p, NONE, self.effect, Val::E(Eff::sp(species))) {
            Val::E(e) => e.id(),
            _ => return,
        };
        let d = &self.dex.species[species as usize];
        let how = self.spread();
        let k = self.pm(p);
        k.species = species;
        k.types = d.types;
        k.added_type = 0;
        k.known_type = true;
        k.apparent = d.types;
        k.weighthg = d.weighthg;
        let s = stats(&d.base, k, how);
        if k.maxhp == 0 {
            let hp = if d.max_hp != 0 { d.max_hp } else { s[0] };
            k.base_maxhp = hp;
            k.maxhp = hp;
            k.hp = hp;
        }
        let rest = [s[1], s[2], s[3], s[4], s[5]];
        if !is_transform {
            k.base_stored = rest;
        }
        k.stored = rest;
        k.speed = rest[SPE] as f32;
        if self.gen_ == 1 {
            self.pm(p).modified = rest;
            match self.p(p).status {
                cn::PAR => self.modify_stat(p, SPE, 0.25),
                cn::BRN => self.modify_stat(p, ATK, 0.5),
                _ => {}
            }
        }
    }

    // ---- moves ----

    /// `clearBoosts`.
    pub fn base_clear_boosts(&mut self, p: P) {
        self.pm(p).boosts = [0; 7];
    }
    /// `modifyStat` exists in gen 1 only.
    pub fn base_modify_stat(&mut self, _: P, _: usize, _: f64) {
        self.stop("not ported: engine.modifyStat (gen 1)");
    }
    /// `deductPP`: the PP taken.
    pub fn base_deduct_pp(&mut self, p: P, id: u16, amount: u8) -> u8 {
        let k = self.pm(p);
        let Some(i) = k.slots().iter().position(|s| s.id == id) else { return 0 };
        let s = &mut k.slots_mut()[i];
        s.used = true;
        let n = amount.max(1).min(s.pp);
        s.pp -= n;
        k.share_slot(i);
        n
    }
    /// `moveUsed`.
    pub fn move_used(&mut self, p: P, m: u8, loc: i8) {
        let a = self.m(m);
        let (id, base, z, tg) = (a.id, a.base_move, a.is(mp::IS_Z), a.tg);
        let gen2 = self.gen_ == 2;
        let k = self.pm(p);
        k.last_move = id;
        k.last_move_base = base;
        k.last_move_z = z;
        (k.last_move_tg, k.last_move_m) = (tg, m);
        if gen2 {
            if matches!(id, mv::METRONOME | mv::MIMIC | mv::MIRRORMOVE | mv::SKETCH | mv::SLEEPTALK | mv::TRANSFORM) {
                k.last_move = 0;
            }
            k.last_move_encore = k.last_move;
        }
        k.last_move_target_loc = loc;
        k.move_this_turn = id;
    }
    pub fn got_attacked(&mut self, p: P, id: u16, damage: Val, source: P) {
        let slot = self.get_slot(source);
        let damage = damage.num().map_or(-1, |d| d as i16);
        let k = self.pm(p);
        // Showdown's list grows without end. Its readers want the last entry, the last with a number, and whether a
        // source did damage this turn, so one entry a source with a number and one without say the same.
        let (mut n, mut hurt) = (0, damage > 0);
        for i in 0..k.n_attacked as usize {
            let a = k.attacked_by[i];
            if a.source == source && (a.damage >= 0) == (damage >= 0) {
                hurt |= a.this_turn && a.hurt;
            } else {
                k.attacked_by[n] = a;
                n += 1;
            }
        }
        if n == k.attacked_by.len() {
            return self.stop("overflow: attackers of one Pokemon");
        }
        k.attacked_by[n] = Attacker { source, slot, mv: id, damage, this_turn: true, hurt };
        k.n_attacked = n as u8 + 1;
    }
    /// `getLastAttackedBy()`.
    pub fn last_attacked_by(&self, p: P) -> Option<Attacker> {
        let k = self.p(p);
        k.attacked_by[..k.n_attacked as usize].last().copied()
    }
    /// `getLastDamagedBy(filterOutSameSide)`.
    pub fn last_damaged_by(&self, p: P, foes_only: bool) -> Option<Attacker> {
        let k = self.p(p);
        let ok = |a: &&Attacker| a.damage >= 0 && !(foes_only && self.is_ally(p, a.source));
        k.attacked_by[..k.n_attacked as usize].iter().rfind(ok).copied()
    }
    /// `attackedBy.some(a => a.source === source && a.damage > 0 && a.thisTurn)` (Revenge, Avalanche).
    pub fn hurt_this_turn_by(&self, p: P, source: P) -> bool {
        let k = self.p(p);
        k.attacked_by[..k.n_attacked as usize].iter().any(|a| a.source == source && a.hurt && a.this_turn)
    }
    pub fn age_attacked_by(&mut self, p: P) {
        let k = *self.p(p);
        let mut n = 0;
        for a in &k.attacked_by[..k.n_attacked as usize] {
            if self.p(a.source).is_active {
                self.pm(p).attacked_by[n] = Attacker { this_turn: false, hurt: false, ..*a };
                n += 1;
            }
        }
        self.pm(p).n_attacked = n as u8;
    }
    /// `disableMove`.
    pub fn disable_move(&mut self, p: P, id: u16, hidden: bool, fx: Fx) {
        let by = if fx.is_none() { self.effect.e } else { fx.e };
        for s in self.pm(p).slots_mut() {
            if s.id == id && s.disabled != 2 {
                s.disabled = if hidden { 1 } else { 2 };
                s.disabled_source = by;
            }
        }
    }
    /// `getLockedMove`: a move id, or 0. `mv::NONE` from a lock without a move is Recharge.
    pub fn locked_move(&mut self, p: P) -> Option<u16> {
        match self.priority_event(ev::LOCK_MOVE, p, NONE, Fx::NONE, Val::U) {
            Val::E(e) => Some(e.id()),
            _ => None,
        }
    }
    pub fn semi_locked_move(&mut self, p: P, restrict: bool) -> Option<u16> {
        if restrict && self.p(p).maybe_locked {
            return None;
        }
        match self.priority_event(ev::SEMI_LOCK_MOVE, p, NONE, Fx::NONE, Val::U) {
            Val::E(e) => Some(e.id()),
            _ => None,
        }
    }
    /// `moveSlot.move`: Transform adds the type to a copied Hidden Power's name (sim/pokemon.ts:1331).
    pub fn slot_name(&self, p: P, id: u16) -> String {
        let k = self.p(p);
        let name = self.name(Eff::mv(id));
        if id == mv::HIDDENPOWER && k.transformed { format!("{name} {}", ty::NAMES[k.hp_type as usize]) } else { name.into() }
    }
    /// `getMoves(lockedMove, restrictData)`; no moves when none can be used.
    pub fn get_moves(&mut self, p: P, locked: Option<u16>, restrict: bool) -> MoveReq {
        let mut r = MoveReq::default();
        if let Some(id) = locked {
            r.moves[0] = ReqMove { id, ..Default::default() };
            r.n = 1;
            r.locked = true;
            return r;
        }
        let healblock = self.has_vol(p, cn::HEALBLOCK);
        let ghost_curse = self.p(p).has_move(mv::CURSE) && !self.has_type(p, ty::GHOST);
        let mut valid = false;
        let dynamax = self.has_vol(p, cn::DYNAMAX);
        for (i, s) in self.p(p).slots().iter().enumerate() {
            // Only these can make a Dynamaxed Pokemon Struggle.
            const SHUTS: [&str; 6] = ["Encore", "Disable", "Taunt", "Assault Vest", "Belch", "Stuff Cheeks"];
            let disabled = if dynamax {
                self.max_move_disabled(s.id, p) || (s.disabled != 0 && SHUTS.contains(&self.name(s.disabled_source)))
            } else {
                s.pp == 0 || s.disabled == 2 || (s.disabled == 1 && !restrict)
            };
            valid |= !disabled;
            let tg = match s.id {
                mv::CURSE if ghost_curse => Some(Tg::Self_),
                mv::POLLENPUFF if healblock => Some(Tg::AdjacentFoe),
                _ => s.tg,
            };
            r.moves[i] = ReqMove { id: s.id, pp: s.pp, maxpp: s.maxpp, disabled, refused: false, tg };
            r.n += 1;
        }
        if valid { r } else { MoveReq::default() }
    }
    /// `isLastActive`.
    fn is_last_active(&self, p: P) -> bool {
        let k = self.p(p);
        k.is_active && self.sides[k.side as usize].active[k.position as usize + 1..self.per_half as usize].iter().all(|&q| q == NONE || self.p(q).fainted)
    }
    /// `getMoveRequestData`.
    pub fn move_request(&mut self, p: P) -> MoveReq {
        let mut locked = self.locked_move(p);
        let hard = locked.is_some();
        if hard {
            self.pm(p).trapped = TRAPPED;
        } else if !self.p(p).maybe_locked {
            locked = self.semi_locked_move(p, true);
        }
        let last = self.is_last_active(p);
        let can_switch = self.can_switch(self.p(p).side) > 0;
        let mut r = self.get_moves(p, locked, last);
        if locked.is_none() && self.only_fight(p) && (matches!(self.p(p).status, cn::FRZ | cn::SLP) || !self.p(p).maybe_locked) {
            r = self.get_moves(p, Some(mv::FIGHT), last);
        } else if r.n == 0 {
            r.moves[0] = ReqMove { id: mv::STRUGGLE, tg: Some(Tg::RandomNormal), ..Default::default() };
            r.n = 1;
            r.struggle = true;
        }
        let k = self.pm(p);
        if hard || !last {
            k.maybe_disabled = false;
            k.maybe_locked = false;
            k.maybe_trapped = false;
            r.trapped = (hard || can_switch) && k.trapped != 0;
        } else {
            k.maybe_locked = k.maybe_locked || k.maybe_disabled;
            r.maybe_disabled = k.maybe_disabled;
            r.maybe_locked = k.maybe_locked;
            if can_switch {
                r.trapped = k.trapped == TRAPPED;
                r.maybe_trapped = !r.trapped && k.maybe_trapped;
            }
        }
        if !r.locked && !r.struggle {
            let k = self.p(p);
            r.can_mega = (k.can_mega != 0).then_some(true);
            r.can_ultra = k.can_ultra.then_some(true);
            self.can_z_move(p, &mut r);
            self.dynamax_request(p, &mut r);
        }
        r
    }

    /// `isSemiInvulnerable`.
    pub fn is_semi_invulnerable(&self, p: P) -> bool {
        self.vols(p).iter().any(|v| {
            matches!(v.id, cn::FLY | cn::BOUNCE | cn::DIVE | cn::DIG | cn::PHANTOMFORCE | cn::SHADOWFORCE)
        }) || self.is_sky_dropped(p)
    }
    /// `getMoveTargets`: (targets, pressure targets).
    pub fn move_targets(&mut self, p: P, m: u8, target: P) -> (Mons, Mons) {
        let mut t = Mons::EMPTY;
        let tg = self.m(m).tg;
        match tg {
            Tg::All | Tg::FoeSide | Tg::AllySide | Tg::AllyTeam => {
                if tg != Tg::FoeSide {
                    self.allies(self.p(p).side, false).into_iter().for_each(|x| t.push(x));
                }
                if matches!(tg, Tg::All | Tg::FoeSide) {
                    self.foes(p, true).into_iter().for_each(|x| t.push(x));
                }
                if t.n > 0 && !t.has(target) {
                    self.retarget_last_move(t.v[t.n - 1]);
                }
            }
            // Me First can use Recharge, which has no target type and hits one.
            Tg::AllAdjacent | Tg::AllAdjacentFoes if self.m(m).id != mv::NONE => {
                if tg == Tg::AllAdjacent {
                    self.allies(self.p(p).side, false).into_iter().filter(|&a| self.is_adjacent(p, a)).for_each(|x| t.push(x));
                }
                self.foes(p, false).into_iter().for_each(|x| t.push(x));
                if t.n > 0 && !t.has(target) {
                    self.retarget_last_move(t.v[t.n - 1]);
                }
            }
            Tg::Allies => t = self.allies(self.p(p).side, false),
            _ => {
                let mut to = target;
                if to == NONE || (self.p(to).fainted && !self.is_ally(to, p)) {
                    to = self.random_target(p, tg);
                    if to == NONE {
                        return (Mons::EMPTY, Mons::EMPTY);
                    }
                }
                if self.per_half > 1 && !self.m(m).is(mp::TRACKS_TARGET) {
                    if let Val::P(x) = self.priority_event(ev::REDIRECT_TARGET, p, p, self.mfx(m), Val::P(to)) {
                        to = x;
                    }
                }
                if self.m(m).is(mp::SMART_TARGET) {
                    // `getSmartTargets`: Dragon Darts at both foes, or twice at the one that is left.
                    let other = self.allies(self.p(to).side, false).into_iter().find(|&a| self.is_adjacent(to, a) && a != p);
                    match other {
                        Some(o) if self.p(to).hp > 0 => {
                            t.push(to);
                            t.push(o);
                        }
                        _ => {
                            self.mm(m).props &= !mp::SMART_TARGET;
                            to = other.unwrap_or(to);
                            t.push(to);
                        }
                    }
                } else {
                    t.push(to);
                }
                if self.p(to).fainted && !self.m(m).flag(mf::FUTUREMOVE) {
                    return (Mons::EMPTY, Mons::EMPTY);
                }
                if to != target {
                    self.retarget_last_move(to);
                }
            }
        }
        let mut pressure = if tg == Tg::FoeSide { Mons::EMPTY } else { t };
        if self.m(m).flag(mf::MUSTPRESSURE) {
            pressure = self.foes(p, false);
        }
        (t, pressure)
    }
}

/// Return's base power; Frustration's of `255 - happiness`.
pub fn happiness_power(h: u8) -> u8 {
    ((h as u32 * 10 / 25) as u8).max(1)
}
/// `getHiddenPower(ivs)`: (type, power).
pub fn hidden_power(gen_: u8, iv: &[u8; 6]) -> (u8, u8) {
    const T: [u8; 16] = [
        ty::FIGHTING, ty::FLYING, ty::POISON, ty::GROUND, ty::ROCK, ty::BUG, ty::GHOST, ty::STEEL, ty::FIRE, ty::WATER, ty::GRASS, ty::ELECTRIC,
        ty::PSYCHIC, ty::ICE, ty::DRAGON, ty::DARK,
    ];
    let v = iv.map(|x| x as u32);
    if gen_ <= 2 {
        let (atk, def, spe, spc) = (v[1] / 2, v[2] / 2, v[5] / 2, v[3] / 2);
        let p = (5 * ((spc >> 3) + 2 * (spe >> 3) + 4 * (def >> 3) + 8 * (atk >> 3)) + spc % 4) / 2 + 31;
        return (T[(4 * (atk % 4) + def % 4) as usize], p as u8);
    }
    let order = [v[0], v[1], v[2], v[5], v[3], v[4]];
    let sum = |f: fn(u32) -> u32| order.iter().enumerate().map(|(i, &x)| f(x) << i).sum::<u32>();
    let t = sum(|x| x % 2) * 15 / 63;
    (T[t as usize], if gen_ < 6 { (sum(|x| x / 2 % 2) * 40 / 63 + 30) as u8 } else { 60 })
}
/// Arceus's forme with a plate of this type.
pub fn arceus(plate: u8) -> u16 {
    const F: [u16; 19] = [
        sp::ARCEUS, sp::ARCEUS, sp::ARCEUSFIRE, sp::ARCEUSWATER, sp::ARCEUSELECTRIC, sp::ARCEUSGRASS, sp::ARCEUSICE, sp::ARCEUSFIGHTING,
        sp::ARCEUSPOISON, sp::ARCEUSGROUND, sp::ARCEUSFLYING, sp::ARCEUSPSYCHIC, sp::ARCEUSBUG, sp::ARCEUSROCK, sp::ARCEUSGHOST,
        sp::ARCEUSDRAGON, sp::ARCEUSDARK, sp::ARCEUSSTEEL, sp::ARCEUSFAIRY,
    ];
    F[plate as usize]
}
/// `statModify(baseStats, set, 'hp')`.
pub fn max_hp(d: &crate::dex::SpeciesData, k: &Pokemon, how: Spread) -> u16 {
    stats(&d.base, k, how)[0]
}
/// `spreadModify`: HP, then the five stats.
fn stats(base: &[u8; 6], k: &Pokemon, how: Spread) -> [u16; 6] {
    std::array::from_fn(|i| {
        let s = how.raw(i, base[i], k.ivs[i], k.evs[i], k.level);
        if i == 0 {
            return s as u16;
        }
        // Natures by index: plus = n / 5, minus = n % 5, in the order atk, def, spe, spa, spd.
        const ORDER: [usize; 5] = [1, 2, 5, 3, 4];
        let (plus, minus) = (ORDER[k.nature as usize / 5], ORDER[k.nature as usize % 5]);
        (match (plus == i, minus == i) {
            (true, false) => s * 110 / 100,
            (false, true) => s * 90 / 100,
            _ => s,
        }) as u16
    })
}
pub static NATURES: [&str; 25] = [
    "hardy", "lonely", "brave", "adamant", "naughty", "bold", "docile", "relaxed", "impish", "lax", "timid", "hasty", "serious", "jolly",
    "naive", "modest", "mild", "quiet", "bashful", "rash", "calm", "gentle", "sassy", "careful", "quirky",
];
