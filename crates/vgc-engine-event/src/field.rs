//! `sim/field.ts`, and the side and slot conditions of `sim/side.ts`.

use crate::battle::{Battle, pseudo_eff};
use crate::dex::{Et, pre};
use crate::ids::ev;
use crate::state::*;
use crate::val::*;

impl Battle {
    fn source_or_event(&self, source: P) -> P {
        if source == NONE && is_poke(self.event.target) { self.event.target } else { source }
    }
    pub fn wref(&self) -> StRef {
        StRef { loc: Loc::Weather, owner: 0, id: self.field.weather, serial: self.field.weather_state.serial }
    }
    /// `field.setWeather`.
    pub fn set_weather(&mut self, id: u16, source: P, fx: Fx) -> Val {
        let fx = if fx.is_none() { self.effect } else { fx };
        let source = self.source_or_event(source);
        let by_ability = self.et(fx.e) == Et::Ability;
        if self.field.weather == id {
            if by_ability {
                if self.gen_ > 5 || self.field.weather_state.duration == 0 {
                    return Val::F;
                }
            } else {
                return Val::F;
            }
        }
        if source != NONE {
            let r = self.run_event(ev::SET_WEATHER, source, source, Fx::of(Eff::cn(id)), Val::U);
            if !r.truthy() {
                if r == Val::F {
                    let cur = crate::ids::cn::NAMES[self.field.weather as usize];
                    if fx.e.kind() == Kind::Move && self.md(fx.e.id()).hit.weather != 0 {
                        crate::add!(self, "|-fail|{}|{}|[from] {cur}", self.nm(source), self.name(fx.e));
                    } else if by_ability {
                        crate::add!(self, "|-ability|{}|{}|[from] {cur}|[fail]", self.nm(source), self.name(fx.e));
                    }
                }
                return Val::Null;
            }
        }
        let prev = (self.field.weather, self.field.weather_state);
        let mut st = self.init_state(id, NONE);
        if source != NONE {
            st.source = source;
            st.source_slot = self.slot_ix(source) + 1;
        }
        st.duration = self.dex.conds[id as usize].duration;
        self.field.weather = id;
        self.field.weather_state = st;
        self.touch();
        // durationCallback(source, source, sourceEffect)
        if let Val::N(n) = self.callback(Eff::cn(id), ev::DURATION_CALLBACK, source, source, fx) {
            self.field.weather_state.duration = n as u8;
        }
        if !self.single(ev::START, pre::FIELD, Eff::cn(id), self.wref(), FIELD, source, fx, Val::U).truthy() {
            self.field.weather = prev.0;
            self.field.weather_state = prev.1;
            self.touch();
            return Val::F;
        }
        self.each_event(ev::WEATHER_CHANGE, fx, Val::U);
        Val::T
    }
    pub fn clear_weather(&mut self) -> bool {
        if self.field.weather == 0 {
            return false;
        }
        self.single(ev::END, pre::FIELD, Eff::cn(self.field.weather), self.wref(), FIELD, NONE, Fx::NONE, Val::U);
        self.field.weather = 0;
        Battle::clear_state(&mut self.field.weather_state);
        self.touch();
        self.each_event(ev::WEATHER_CHANGE, Fx::NONE, Val::U);
        true
    }
    /// `suppressingWeather` (Cloud Nine, Air Lock).
    pub fn suppressing_weather(&self) -> bool {
        self.sides.iter().any(|s| {
            s.active[..self.per_half as usize].iter().any(|&p| {
                p != NONE && {
                    let k = self.p(p);
                    matches!(k.ability, crate::ids::ab::CLOUDNINE | crate::ids::ab::AIRLOCK) && !k.fainted && !self.ignoring_ability(p) && !k.ability_state.ending
                }
            })
        })
    }
    /// `effectiveWeather`.
    pub fn effective_weather(&self) -> u16 {
        if self.field.weather == 0 || self.suppressing_weather() { 0 } else { self.field.weather }
    }

    pub fn terrain_ref(&self) -> StRef {
        StRef { loc: Loc::Terrain, owner: 0, id: self.field.terrain, serial: self.field.terrain_state.serial }
    }
    pub fn set_terrain(&mut self, id: u16, source: P, fx: Fx) -> Val {
        let fx = if fx.is_none() { self.effect } else { fx };
        let source = self.source_or_event(source);
        if self.field.terrain == id || source == NONE {
            return Val::F;
        }
        let prev = (self.field.terrain, self.field.terrain_state);
        let mut st = self.init_state(id, NONE);
        st.source = source;
        st.source_slot = self.slot_ix(source) + 1;
        st.duration = self.dex.conds[id as usize].duration;
        self.field.terrain = id;
        self.field.terrain_state = st;
        self.touch();
        if let Val::N(n) = self.callback(Eff::cn(id), ev::DURATION_CALLBACK, source, source, fx) {
            self.field.terrain_state.duration = n as u8;
        }
        if !self.single(ev::START, pre::FIELD, Eff::cn(id), self.terrain_ref(), FIELD, source, fx, Val::U).truthy() {
            self.field.terrain = prev.0;
            self.field.terrain_state = prev.1;
            self.touch();
            return Val::F;
        }
        self.each_event(ev::TERRAIN_CHANGE, fx, Val::U);
        Val::T
    }
    pub fn clear_terrain(&mut self) -> bool {
        if self.field.terrain == 0 {
            return false;
        }
        self.single(ev::END, pre::FIELD, Eff::cn(self.field.terrain), self.terrain_ref(), FIELD, NONE, Fx::NONE, Val::U);
        self.field.terrain = 0;
        Battle::clear_state(&mut self.field.terrain_state);
        self.touch();
        self.each_event(ev::TERRAIN_CHANGE, Fx::NONE, Val::U);
        true
    }

    pub fn pref(&self, id: u16) -> StRef {
        StRef { loc: Loc::Pseudo, owner: 0, id, serial: self.field.pseudo.get(id).map_or(0, |s| s.serial) }
    }
    /// `addPseudoWeather`.
    pub fn add_pseudo_weather(&mut self, id: u16, source: P, fx: Fx) -> Val {
        let source = self.source_or_event(source);
        let eff = pseudo_eff(id);
        let d = self.dex.eff(eff);
        if self.field.pseudo.get(id).is_some() {
            if !d.has(ev::RESTART, pre::FIELD) {
                return Val::F;
            }
            return self.single(ev::RESTART, pre::FIELD, eff, self.pref(id), FIELD, source, fx, Val::U);
        }
        let mut st = self.init_state(id, NONE);
        st.source = source;
        st.source_slot = if source == NONE { 0 } else { self.slot_ix(source) + 1 };
        st.duration = d.duration;
        self.field.pseudo.insert(st);
        self.touch();
        if let Val::N(n) = self.callback(eff, ev::DURATION_CALLBACK, source, source, fx) {
            if let Some(s) = self.field.pseudo.get_mut(id) {
                s.duration = n as u8;
            }
        }
        if !self.single(ev::START, pre::FIELD, eff, self.pref(id), FIELD, source, fx, Val::U).truthy() {
            self.field.pseudo.remove(id);
            self.touch();
            return Val::F;
        }
        self.run_event(ev::PSEUDO_WEATHER_CHANGE, source, source, Fx::of(eff), Val::U);
        Val::T
    }
    pub fn remove_pseudo_weather(&mut self, id: u16) -> bool {
        if self.field.pseudo.get(id).is_none() {
            return false;
        }
        self.single(ev::END, pre::FIELD, pseudo_eff(id), self.pref(id), FIELD, NONE, Fx::NONE, Val::U);
        self.field.pseudo.remove(id);
        self.touch();
        true
    }

    pub fn side_ref(&self, s: u8, id: u16) -> StRef {
        StRef { loc: Loc::Side, owner: s, id, serial: self.sides[s as usize].conds.get(id).map_or(0, |x| x.serial) }
    }
    /// `addSideCondition`.
    pub fn add_side_condition(&mut self, s: u8, id: u16, source: P, fx: Fx) -> Val {
        let source = self.source_or_event(source);
        let d = &self.dex.conds[id as usize];
        let holder = SIDE0 + s;
        if self.sides[s as usize].conds.get(id).is_some() {
            if !d.has(ev::RESTART, pre::SIDE) {
                return Val::F;
            }
            return self.single(ev::RESTART, pre::SIDE, Eff::cn(id), self.side_ref(s, id), holder, source, fx, Val::U);
        }
        let mut st = self.init_state(id, holder);
        st.source = source;
        st.source_slot = if source == NONE { 0 } else { self.slot_ix(source) + 1 };
        st.duration = d.duration;
        self.sides[s as usize].conds.insert(st);
        self.touch();
        let first = self.sides[s as usize].active[0];
        if let Val::N(n) = self.callback(Eff::cn(id), ev::DURATION_CALLBACK, first, source, fx) {
            if let Some(x) = self.sides[s as usize].conds.get_mut(id) {
                x.duration = n as u8;
            }
        }
        if !self.single(ev::START, pre::SIDE, Eff::cn(id), self.side_ref(s, id), holder, source, fx, Val::U).truthy() {
            self.sides[s as usize].conds.remove(id);
            self.touch();
            return Val::F;
        }
        self.run_event(ev::CONDITION_START, holder, source, Fx::of(Eff::cn(id)), Val::U);
        Val::T
    }
    pub fn remove_side_condition(&mut self, s: u8, id: u16) -> bool {
        if self.sides[s as usize].conds.get(id).is_none() {
            return false;
        }
        self.single(ev::END, pre::SIDE, Eff::cn(id), self.side_ref(s, id), SIDE0 + s, NONE, Fx::NONE, Val::U);
        self.sides[s as usize].conds.remove(id);
        self.touch();
        true
    }

    pub fn slot_ref(&self, s: u8, pos: u8, id: u16) -> StRef {
        let serial = self.sides[s as usize].slot_conds[pos as usize].get(id).map_or(0, |x| x.serial);
        StRef { loc: Loc::Slot, owner: s << 1 | pos, id, serial }
    }
    /// `addSlotCondition`.
    pub fn add_slot_condition(&mut self, s: u8, pos: u8, id: u16, source: P, fx: Fx) -> Val {
        let source = self.source_or_event(source);
        let d = &self.dex.conds[id as usize];
        if self.sides[s as usize].slot_conds[pos as usize].get(id).is_some() {
            if !d.has(ev::RESTART, pre::ON) {
                return Val::F;
            }
            return self.single(ev::RESTART, pre::ON, Eff::cn(id), self.slot_ref(s, pos, id), SIDE0 + s, source, fx, Val::U);
        }
        let mut st = self.init_state(id, SIDE0 + s);
        st.source = source;
        st.source_slot = if source == NONE { 0 } else { self.slot_ix(source) + 1 };
        st.duration = d.duration;
        st.slot_condition = true;
        self.sides[s as usize].slot_conds[pos as usize].insert(st);
        self.touch();
        let first = self.sides[s as usize].active[0];
        if let Val::N(n) = self.callback(Eff::cn(id), ev::DURATION_CALLBACK, first, source, fx) {
            if let Some(x) = self.sides[s as usize].slot_conds[pos as usize].get_mut(id) {
                x.duration = n as u8;
            }
        }
        let target = self.sides[s as usize].active[pos as usize];
        if !self.single(ev::START, pre::ON, Eff::cn(id), self.slot_ref(s, pos, id), target, source, fx, Val::U).truthy() {
            self.sides[s as usize].slot_conds[pos as usize].remove(id);
            self.touch();
            return Val::F;
        }
        Val::T
    }
    pub fn remove_slot_condition(&mut self, s: u8, pos: u8, id: u16) -> bool {
        if self.sides[s as usize].slot_conds[pos as usize].get(id).is_none() {
            return false;
        }
        let target = self.sides[s as usize].active[pos as usize];
        self.single(ev::END, pre::ON, Eff::cn(id), self.slot_ref(s, pos, id), target, NONE, Fx::NONE, Val::U);
        self.sides[s as usize].slot_conds[pos as usize].remove(id);
        self.touch();
        true
    }
}
