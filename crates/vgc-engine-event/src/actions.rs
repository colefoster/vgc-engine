//! `sim/battle-actions.ts`: switching, using moves, hit steps and damage.

use crate::add;
use crate::battle::{Battle, Mons};
use crate::dex::{Cat, HitFx, Multihit, SelfDestruct, SelfSwitch, Tg, mp, pre};
use crate::formes::Power;
use crate::ids::{ab, cn, ev, it, mf, mv};
use crate::state::*;
use crate::val::*;

/// A hit step: one result per target.
type Step = fn(&mut Battle, &[P], P, u8, &mut [Val]) -> bool;

/// `(3 + n) / 3`.
pub const ACC_TABLE: [f64; 7] = [1.0, 4.0 / 3.0, 5.0 / 3.0, 2.0, 7.0 / 3.0, 8.0 / 3.0, 3.0];

impl Battle {
    // ---- switching ----

    /// `runPursuitActivation`.
    pub fn pursuit_activation(&mut self, p: P) {
        if self.p(p).skip_pursuit {
            return;
        }
        self.run_event(ev::BEFORE_SWITCH_OUT, p, NONE, Fx::NONE, Val::U);
        self.clear_active_move(false);
        if self.gen_ >= 5 {
            self.each_event(ev::UPDATE, Fx::NONE, Val::U);
        }
        if self.p(p).pursuit_activated {
            let w = self.gen_ >= 5;
            self.resolve_faints(false, false, w);
        }
        let k = self.pm(p);
        if k.hp > 0 && k.switch_flag == SW_NO {
            k.pursuit_activated = false;
            k.skip_pursuit = false;
        } else {
            k.skip_pursuit = true;
        }
    }

    /// `switchIn`.
    pub fn switch_in(&mut self, p: P, pos: u8, source: Eff, drag: bool) -> bool {
        if p == NONE || self.p(p).is_active {
            self.hint("A switch failed because the Pokémon trying to switch in is already in.", false, NONE);
            return false;
        }
        let side = self.p(p).side as usize;
        let old = self.sides[side].active[pos as usize];
        if old != NONE && self.p(old).hp > 0 {
            self.pm(old).being_called_back = true;
            let copy = self.self_switch(source);
            if !drag {
                self.pursuit_activation(old);
            }
            if !self.run_event(ev::SWITCH_OUT, old, NONE, Fx::NONE, Val::U).truthy() {
                return false;
            }
            if self.p(old).hp == 0 {
                if self.gen_ >= 5 {
                    self.hint("A Pokemon can't switch between when it runs out of HP and when it faints", false, NONE);
                    return false;
                }
                self.hint("Previously chosen switches continue in Gen 2-4 after a Pursuit target faints.", false, NONE);
            } else {
                self.end_ability_and_item(old);
                self.cancel_action(old);
                let new_move = if self.gen_ == 4 && !source.is_none() { self.p(old).last_move } else { 0 };
                if matches!(copy, SelfSwitch::CopyVolatile | SelfSwitch::ShedTail) {
                    self.copy_volatile_from(p, old, copy == SelfSwitch::ShedTail);
                }
                if new_move != 0 {
                    self.pm(p).last_move = new_move;
                }
                self.clear_volatile(old, true);
            }
        }
        if old != NONE {
            let to = self.p(p).position;
            let o = self.pm(old);
            o.is_active = false;
            o.is_started = false;
            o.used_item_this_turn = false;
            o.stats_raised = false;
            o.stats_lowered = false;
            o.pursuit_activated = false;
            o.skip_pursuit = false;
            o.position = to;
            if o.fainted {
                o.status = 0;
            }
            let last = o.last_item;
            if self.gen_ <= 4 {
                self.pm(old).last_item = 0;
                self.pm(p).last_item = last;
            }
            self.pm(p).position = pos;
            self.sides[side].order[pos as usize] = p;
            self.sides[side].order[to as usize] = old;
        }
        let k = self.pm(p);
        k.is_active = true;
        k.active_turns = 0;
        k.active_move_actions = 0;
        k.slots_mut().iter_mut().for_each(|s| s.used = false);
        self.sides[side].active[pos as usize] = p;
        self.touch();
        if self.gen_ <= 4 && self.p(p).item_knocked_off && self.p(p).item != 0 {
            self.hint("In Gens 3-4, Knock Off makes a Pokémon lose its held item every time it switches in.", false, NONE);
            self.pm(p).item = 0;
            self.touch_poke(p);
        }
        if self.gen_ <= 2 {
            // Mirror Move sees this.
            for q in self.all_active(false) {
                self.pm(q).last_move = 0;
            }
            if self.gen_ == 1 {
                self.sides[side].last_selected_slot = 0;
                for q in self.foes(p, false) {
                    let s = &self.sides[side ^ 1];
                    let slot = self.p(q).slots().get(s.last_selected_slot as usize).map(|m| m.id);
                    if self.has_vol(q, cn::PARTIALTRAPPINGLOCK) && slot == Some(mv::METRONOME) {
                        self.sides[side ^ 1].last_selected_move = mv::METRONOME;
                        self.sides[side ^ 1].last_enemy_selected_move = mv::METRONOME;
                        if self.will_move(q).is_some() {
                            self.change_action(q, Action { mv: mv::METRONOME, ..Action::new(Ch::Move, q) });
                        }
                    }
                }
            }
        }
        let (a, i) = (self.p(p).ability, self.p(p).item);
        let st = self.init_state(a, p);
        self.pm(p).ability_state = st;
        let st = self.init_state(i, p);
        self.pm(p).item_state = st;
        self.run_event(ev::BEFORE_SWITCH_IN, p, NONE, Fx::NONE, Val::U);
        if self.log.is_some() {
            let tail = if source.is_none() { String::new() } else { format!("|[from] {}", self.name(source)) };
            self.add_switch(if drag { "|drag" } else { "|switch" }, p, &tail);
        }
        self.pm(p).previously_switched_in += 1;
        if self.gen_ <= 4 {
            self.run_event(ev::ENTRY_HAZARD, p, NONE, Fx::NONE, Val::U);
            if self.gen_ <= 2 && self.sides[side].fainted_this_turn == NONE && !drag {
                self.run_event(ev::AFTER_SWITCH_IN_SELF, p, NONE, Fx::NONE, Val::U);
            }
            if self.p(p).hp == 0 {
                return false;
            }
            if self.gen_ == 3 && self.turn > 0 {
                self.run_event(ev::AFTER_ENTRY_HAZARD, p, NONE, Fx::NONE, Val::U);
            }
        }
        if drag {
            self.run_switch(p);
        } else {
            self.insert_choice(Action::new(Ch::RunSwitch, p));
        }
        self.p(p).hp > 0
    }
    /// `dragIn`.
    pub fn drag_in(&mut self, side: u8, pos: u8) -> bool {
        let l = self.possible_switches(side);
        if l.n == 0 {
            return false;
        }
        let p = l.v[self.prng.random(l.n as u32) as usize];
        let old = self.sides[side as usize].active[pos as usize];
        if self.p(p).is_active || self.p(old).hp == 0 || !self.run_event(ev::DRAG_OUT, old, NONE, Fx::NONE, Val::U).truthy() {
            return false;
        }
        self.switch_in(p, pos, Eff::NONE, true)
    }
    /// `runSwitch`.
    pub fn run_switch(&mut self, p: P) {
        let mut l = Mons::of(&[p]);
        while self.queue.list().first().is_some_and(|a| a.ch == Ch::RunSwitch) {
            if let Some(a) = self.queue.shift() {
                l.push(a.pokemon);
            }
        }
        let act = self.all_active(true);
        let mut k = act.v.map(|p| (p, if p == NONE { 0.0 } else { self.p(p).speed }));
        self.speed_sort(&mut k[..act.n], |a, b| (b.1 - a.1) as f64);
        self.speed_order = [0xFF; 4];
        for (i, x) in k[..act.n].iter().enumerate() {
            self.speed_order[i] = self.field_position(x.0);
        }
        self.field_event(ev::SWITCH_IN, Some(&l));
        for p in l {
            if self.p(p).hp > 0 {
                self.pm(p).is_started = true;
            }
        }
        if self.gen_ == 4 {
            for p in self.all_active(false) {
                self.remove_volatile(p, cn::SUBSTITUTEBROKEN);
            }
        }
    }

    // ---- using a move ----

    /// `runMove`: PP, flinching, paralysis and the rest around using a move.
    pub fn base_run_move(&mut self, id: u16, p: P, loc: i8, source: Fx, external: bool, original: P) {
        let held = self.held;
        self.run_move_inner(id, p, loc, source, external, original);
        self.held = held;
    }
    fn run_move_inner(&mut self, id: u16, p: P, loc: i8, source: Fx, external: bool, original: P) {
        let queued = self.queued.take();
        self.pm(p).active_move_actions += 1;
        let mut source = source;
        let power = queued.map_or(Power::None, |q| q.power);
        let aim = match power {
            Power::None => id,
            Power::Z => self.z_move(id, p, true),
            Power::Max => self.max_move(id, p),
        };
        let mut target = self.get_target(p, aim, self.md(aim).tg, loc, original);
        let mut base = self.new_move(id);
        if let Some(q) = queued {
            self.mm(base).prio = q.prio;
            self.mm(base).prankster = q.prankster;
        }
        if id != mv::STRUGGLE && !external && power == Power::None {
            if let Val::E(e) = self.run_event(ev::OVERRIDE_ACTION, p, target, self.mfx(base), Val::U) {
                let (prio, prank) = (self.m(base).prio, self.m(base).prankster);
                base = self.new_move(e.id());
                self.mm(base).prio = prio;
                self.mm(base).prankster = prank;
                target = self.random_target(p, self.m(base).tg);
            }
        }
        let base_id = self.m(base).id;
        let _ = self.hold(base);
        let mut m = match power {
            Power::None => base,
            Power::Z => self.active_z_move(base, p),
            Power::Max => self.active_max_move(base, p),
        };
        let _ = self.hold(m);
        let id = self.m(m).id;
        self.mm(m).external = external;
        self.set_active_move(m, p, target);
        let will = self.run_event(ev::BEFORE_MOVE, p, target, self.mfx(m), Val::U);
        if !will.truthy() {
            self.run_event(ev::MOVE_ABORTED, p, target, self.mfx(m), Val::U);
            self.clear_active_move(true);
            self.pm(p).move_this_turn_result = will.into();
            return;
        }
        if self.callback(Eff::mv(id), ev::BEFORE_MOVE_CALLBACK, p, target, self.mfx(m)).truthy() {
            self.clear_active_move(true);
            self.pm(p).move_this_turn_result = Tri::F;
            return;
        }
        self.pm(p).last_damage = 0;
        if !external {
            if self.locked_move(p).is_none() {
                if self.deduct_pp(p, base_id, 1) == 0 && id != mv::STRUGGLE {
                    // Recharge comes here when Dancer took the turn that was due.
                    let name = if id == mv::NONE { "recharge" } else { self.name(Eff::mv(id)) };
                    add!(self, "|cant|{}|nopp|{name}", self.nm(p));
                    self.clear_active_move(true);
                    self.pm(p).move_this_turn_result = Tri::F;
                    return;
                }
            } else {
                source = Fx::of(Eff::cn(cn::LOCKEDMOVE));
            }
            self.move_used(p, m, loc);
        }
        let no_lock = external && !self.has_vol(p, cn::LOCKEDMOVE);
        if power == Power::Z {
            if self.p(p).illusion != NONE {
                self.single(ev::END, pre::ON, Eff::ab(ab::ILLUSION), self.aref(p), p, NONE, Fx::NONE, Val::U);
            }
            add!(self, "|-zpower|{}", self.nm(p));
            self.sides[self.p(p).side as usize].z_move_used = true;
        }
        let old = m;
        self.power = power;
        let did = self.use_move(base, p, Some(target), source);
        self.last_successful_move = if did.truthy() && self.active_move != NOMV { self.m(self.active_move).id } else { 0 };
        if self.active_move != NOMV {
            m = self.active_move;
        }
        self.single_mv(ev::AFTER_MOVE, m, p, target, Val::U);
        self.run_event(ev::AFTER_MOVE, p, target, self.mfx(m), Val::U);
        if did.truthy() && !self.m(m).external && self.m(m).flag(mf::DANCE) {
            self.dancers(m, p);
        }
        if no_lock {
            self.delete_vol(p, cn::LOCKEDMOVE);
        }
        if self.gen_ <= 4 {
            let mut i = 0;
            while i < self.n_faint as usize {
                let f = self.faint_queue[i];
                if !f.event_done {
                    self.faint_queue[i].event_done = true;
                    self.run_event(ev::FAINT, f.target, f.source, f.fx, Val::U);
                }
                i += 1;
            }
        }
        self.resolve_faints(false, false, true);
        self.check_win(None);
        if self.gen_ <= 4 {
            self.active_move = old;
        }
    }

    /// Dancer: the slowest first, by its Speed before items and stages.
    fn dancers(&mut self, m: u8, p: P) {
        let mut l = Mons::EMPTY;
        for t in self.all_active(false) {
            if t != p && self.has_ability(t, ab::DANCER) && !self.is_semi_invulnerable(t) {
                l.push(t);
            }
        }
        let n = l.n;
        l.v[..n].sort_by_key(|&t| (self.p(t).stored[SPE], std::cmp::Reverse(self.p(t).ability_state.effect_order)));
        let (id, first) = (self.m(m).id, self.active_target);
        for d in l {
            if self.resolve_faints(false, false, true) == Some(true) {
                break;
            }
            if self.p(d).fainted {
                continue;
            }
            add!(self, "|-activate|{}|ability: Dancer", self.nm(d));
            let t = if !self.is_ally(first, d) && self.is_ally(p, d) { first } else { p };
            let loc = self.loc_of(d, t);
            self.run_move(id, d, loc, Fx::of(Eff::ab(ab::DANCER)), true, NONE);
        }
    }

    /// `useMove` by id: a new copy of the move, with no target given.
    pub fn use_move_id(&mut self, id: u16, p: P, target: Option<P>, source: Fx) -> Val {
        let m = self.new_move(id);
        self.use_move(m, p, target, source)
    }
    /// `useMove`. `target: None` is `undefined`; `Some(NONE)` is `null`.
    pub fn base_use_move(&mut self, m: u8, p: P, target: Option<P>, source: Fx) -> Val {
        self.pm(p).move_this_turn_result = Tri::U;
        let held = self.hold(m);
        let r = self.use_move_inner(m, p, target, source);
        if self.p(p).last_used_m == m {
            self.pm(p).last_used_ty = self.m(m).ty;
        }
        if self.p(p).last_move_m == m {
            let tg = self.m(m).tg;
            let k = self.pm(p);
            (k.last_move_tg, k.last_move_m) = (tg, NOMV);
        }
        self.held = held;
        if self.p(p).move_this_turn_result == Tri::U {
            self.pm(p).move_this_turn_result = r.into();
        }
        r
    }
    /// `pokemon.lastMoveUsed = move`.
    pub fn set_last_used(&mut self, p: P, m: u8) {
        let (id, ty) = (self.m(m).id, self.m(m).ty);
        let k = self.pm(p);
        (k.last_move_used, k.last_used_ty, k.last_used_m) = (id, ty, m);
    }
    pub fn base_use_move_inner(&mut self, m: u8, p: P, target: Option<P>, source: Fx) -> Val {
        let power = std::mem::take(&mut self.power);
        let mut m = m;
        let mut source = source;
        if source.is_none() && !matches!(self.effect.e.kind(), Kind::None | Kind::Anon) {
            source = self.effect;
        }
        if source.e == Eff::mv(mv::INSTRUCT) || source.e == Eff::it(it::CUSTAPBERRY) {
            source = Fx::NONE;
        }
        let base_id = self.m(m).id;
        self.set_last_used(p, m);
        let by = if source.m != NOMV { self.m(source.m).props } else { 0 };
        if power != Power::None || by & (mp::IS_Z | mp::IS_MAX) != 0 {
            let t = target.unwrap_or(NONE);
            let status = self.m(m).cat == Cat::Status;
            if base_id == mv::WEATHERBALL && power == Power::Z {
                // Its type changes only when the player used it.
                self.single_mv(ev::MODIFY_TYPE, m, p, t, Val::M(m));
                if self.m(m).ty != ty::NORMAL {
                    source = self.mfx(m);
                }
            }
            if power == Power::Z || (!status && by & mp::IS_Z != 0) {
                m = self.active_z_move(m, p);
            }
            if power == Power::Max && !status {
                self.single_mv(ev::MODIFY_TYPE, m, p, t, Val::M(m));
                self.run_event(ev::MODIFY_TYPE, p, t, self.mfx(m), Val::M(m));
            }
            if power == Power::Max || (!status && by & mp::IS_MAX != 0) {
                m = self.active_max_move(m, p);
            }
            // `use_move` lets go of it.
            let _ = self.hold(m);
        }
        let id = self.m(m).id;
        if self.active_move != NOMV {
            let a = *self.m(self.active_move);
            self.mm(m).prio = a.prio;
            if !self.m(m).has_bounced {
                self.mm(m).prankster = a.prankster;
            }
        }
        let base_tg = self.m(m).tg;
        let mut target = target;
        if let Val::P(t) = self.run_event_on(ev::MODIFY_TARGET, p, target.unwrap_or(NONE), self.mfx(m), Val::P(target.unwrap_or(NONE))) {
            if t != NONE {
                target = Some(t);
            }
        }
        let mut target = match target {
            Some(t) => t,
            None => self.random_target(p, base_tg),
        };
        if matches!(base_tg, Tg::Self_ | Tg::Allies) {
            target = p;
        }
        if !source.is_none() {
            let ignore = source.m != NOMV && self.m(source.m).is(mp::IGNORE_ABILITY);
            let k = self.mm(m);
            k.source_effect = source.e;
            k.props = if ignore { k.props | mp::IGNORE_ABILITY } else { k.props & !mp::IGNORE_ABILITY };
        }
        self.set_active_move(m, p, target);
        self.single_mv(ev::MODIFY_TYPE, m, p, target, Val::M(m));
        self.single_mv(ev::MODIFY_MOVE, m, p, target, Val::M(m));
        if self.m(m).tg != base_tg {
            target = self.random_target(p, self.m(m).tg);
        }
        let ok = self.run_event(ev::MODIFY_TYPE, p, target, self.mfx(m), Val::M(m)).truthy()
            && self.run_event(ev::MODIFY_MOVE, p, target, self.mfx(m), Val::M(m)).truthy();
        if !ok {
            // `move` is `false` now, whose target is another one too: in doubles that draws a foe (sim/battle-actions.ts:503).
            self.random_target(p, Tg::Normal);
        } else if self.m(m).tg != base_tg {
            target = self.random_target(p, self.m(m).tg);
        }
        if !ok || self.p(p).fainted {
            return Val::F;
        }
        if self.log.is_some() {
            let from = match source.e {
                Eff::NONE => String::new(),
                e if e == Eff::mv(mv::PURSUIT) => "|[from] Pursuit".into(),
                e => format!("|[from] {}", self.fullname(e)),
            };
            let name = if id == mv::HIDDENPOWER { "Hidden Power" } else { self.name(Eff::mv(id)) };
            // `isZ === true`: a status move with Z-Power.
            let line = if power == Power::Z && !self.md(id).is(mp::IS_Z) {
                format!("|move|{}|Z-{name}|{}|[anim]{name}{from}", self.nm(p), self.nm(target))
            } else {
                format!("|move|{}|{name}|{}{from}", self.nm(p), self.nm(target))
            };
            self.add_move(line);
        }
        if power == Power::Z {
            self.run_z_power(m, p);
        }
        if target == NONE {
            self.no_target(p);
            return Val::F;
        }
        let (targets, pressure) = self.move_targets(p, m, target);
        if targets.n > 0 {
            target = targets.v[targets.n - 1];
        }
        let caller = source.e.kind() == Kind::Move;
        if source.is_none() || caller {
            let mut extra = 0;
            for t in pressure {
                extra += self.run_event(ev::DEDUCT_PP, t, p, self.mfx(m), Val::U).n0() as u8;
            }
            if extra > 0 {
                self.deduct_pp(p, if caller { source.e.id() } else { base_id }, extra);
            }
        }
        let mut r = self.single_mv(ev::TRY_MOVE, m, p, target, Val::U);
        if r.truthy() {
            r = self.run_event(ev::TRY_MOVE, p, target, self.mfx(m), Val::U);
        }
        if !r.truthy() {
            return r;
        }
        self.single_mv(ev::USE_MOVE_MESSAGE, m, p, target, Val::U);
        if self.m(m).ignore_immunity.is_none() {
            self.mm(m).ignore_immunity = Some(self.m(m).cat == Cat::Status);
        }
        let boom = selfdestructs(self.md(id));
        if self.gen_ != 4 && boom {
            self.faint(p, p, self.mfx(m));
        }
        let did;
        if matches!(self.m(m).tg, Tg::All | Tg::FoeSide | Tg::AllySide | Tg::AllyTeam) {
            let r = self.try_move_hit(&targets, p, m);
            if r == Val::NotFail {
                self.pm(p).move_this_turn_result = Tri::Null;
            }
            did = r.hit() || r == Val::U;
        } else {
            if targets.n == 0 {
                self.no_target(p);
                return Val::F;
            }
            if self.gen_ == 4 && boom {
                self.faint(p, p, self.mfx(m));
            }
            did = self.try_spread_move_hit(targets, p, m);
        }
        if did && self.m(m).self_boost {
            if let Some(d) = self.md(id).self_boost.as_deref() {
                self.move_hit(p, p, m, Some(d), false, true);
            }
        }
        if self.p(p).hp == 0 {
            self.faint(p, p, self.mfx(m));
        }
        let status = self.m(m).cat == Cat::Status;
        let hp = self.p(p).hp as f64;
        if !did {
            self.single_mv(ev::MOVE_FAIL, m, target, p, Val::U);
            if p != target && !status {
                self.run_event(ev::EMERGENCY_EXIT, p, p, Fx::NONE, Val::N(hp));
            }
            return Val::F;
        }
        if self.gen_ <= 4 {
            self.resolve_faints(false, false, false);
        }
        if !self.suppressing_secondaries() && !self.m(m).flag(mf::FUTUREMOVE) {
            let hp = self.p(p).hp as f64;
            self.single_mv(ev::AFTER_MOVE_SECONDARY_SELF, m, p, target, Val::U);
            self.run_event(ev::AFTER_MOVE_SECONDARY_SELF, p, target, self.mfx(m), Val::U);
            if p != target && !status {
                self.run_event(ev::EMERGENCY_EXIT, p, p, Fx::NONE, Val::N(hp));
            }
        }
        Val::T
    }
    pub fn no_target(&mut self, p: P) {
        self.attr_last_move("[notarget]");
        add!(self, "|{}|{}", if self.gen_ >= 5 { "-fail" } else { "-notarget" }, self.nm(p));
    }
    /// `add('-fail', pokemon)` with `attrLastMove('[still]')`.
    pub fn fail_still(&mut self, p: P) {
        add!(self, "|-fail|{}", self.nm(p));
        self.attr_last_move("[still]");
    }

    // ---- hitting ----

    fn try_prepare(&mut self, m: u8, p: P, target: P) -> Val {
        let mut r = if self.m(m).delayed { Val::T } else { self.single_mv(ev::TRY, m, p, target, Val::U) };
        if r.truthy() {
            r = self.single_mv(ev::PREPARE_HIT, m, target, p, Val::U);
        }
        if r.truthy() {
            r = self.run_event(ev::PREPARE_HIT, p, target, self.mfx(m), Val::U);
        }
        r
    }

    /// `trySpreadMoveHit([target], pokemon, move, true)` of a delayed attack.
    pub fn delayed_hit(&mut self, t: P, p: P, m: u8) -> bool {
        let held = self.hold(m);
        self.mm(m).delayed = true;
        self.set_active_move(m, p, t);
        let r = self.try_spread_move_hit(Mons::of(&[t]), p, m);
        self.held = held;
        r
    }
    /// `trySpreadMoveHit`.
    fn try_spread_move_hit(&mut self, targets: Mons, p: P, m: u8) -> bool {
        if targets.n > 1 && !self.m(m).is(mp::SMART_TARGET) {
            self.mm(m).spread_hit = true;
        }
        let s = self.dex.scripts;
        let mut steps: [Step; 8] = [
            s.hit_step_invulnerability,
            Battle::hit_step_try_hit,
            Battle::hit_step_type_immunity,
            Battle::hit_step_try_immunity,
            s.hit_step_accuracy,
            Battle::hit_step_break_protect,
            Battle::hit_step_steal_boosts,
            Battle::hit_step_loop,
        ];
        if self.gen_ <= 6 {
            steps.swap(1, 2);
        }
        if self.gen_ == 4 {
            steps.swap(2, 4);
        }
        let r = self.try_prepare(m, p, targets.v[0]);
        if !r.truthy() {
            if r == Val::F {
                self.fail_still(p);
            }
            return r == Val::NotFail;
        }
        let mut t = targets;
        let mut failed = false;
        for step in steps {
            let mut res = [Val::U; 6];
            if !step(self, &t.v[..t.n], p, m, &mut res[..t.n]) {
                continue;
            }
            failed |= res[..t.n].contains(&Val::F);
            if failed {
                self.mm(m).props &= !mp::SMART_TARGET;
            }
            let mut left = Mons::EMPTY;
            for i in 0..t.n {
                if res[i].hit() {
                    left.push(t.v[i]);
                }
            }
            t = left;
            if t.n == 0 {
                break;
            }
        }
        self.mm(m).hit_targets = t;
        let did = t.n > 0;
        if !did && !failed {
            self.pm(p).move_this_turn_result = Tri::Null;
        }
        if self.m(m).spread_hit {
            self.attr_spread(&t);
        }
        did
    }
    /// `attrLastMove('[spread] ...')` with the slots of those hit.
    pub fn attr_spread(&mut self, hit: &Mons) {
        if self.log.is_some() {
            let l: Vec<String> = hit.list().iter().map(|&x| format!("p{}{}", self.p(x).side + 1, (b'a' + self.p(x).position) as char)).collect();
            self.attr_last_move(&format!("[spread] {}", l.join(",")));
        }
    }
    /// Dragon Darts that miss one of two foes both go to the other: no message, and no smart target any more.
    pub fn no_longer_smart(&mut self, m: u8) -> bool {
        let smart = self.m(m).is(mp::SMART_TARGET);
        self.mm(m).props &= !mp::SMART_TARGET;
        smart
    }
    pub fn miss(&mut self, p: P, t: P, m: u8) {
        if !self.m(m).spread_hit {
            self.attr_last_move("[miss]");
        }
        add!(self, "|-miss|{}|{}", self.nm(p), self.nm(t));
    }
    pub fn base_hit_step_invulnerability(&mut self, targets: &[P], p: P, m: u8, res: &mut [Val]) -> bool {
        for (i, &t) in targets.iter().enumerate() {
            res[i] = if self.m(m).id == mv::HELPINGHAND || (self.gen_ >= 8 && self.m(m).id == mv::TOXIC && self.has_type(p, ty::POISON)) {
                Val::T
            } else if self.has_vol(t, cn::COMMANDING) {
                Val::F
            } else {
                self.run_event(ev::INVULNERABILITY, t, p, self.mfx(m), Val::U)
            };
            if res[i] == Val::F && !self.no_longer_smart(m) {
                self.miss(p, t, m);
            }
        }
        true
    }
    fn hit_step_try_hit(&mut self, targets: &[P], p: P, m: u8, res: &mut [Val]) -> bool {
        self.run_event_multi(ev::TRY_HIT, targets, p, self.mfx(m), res, false);
        if !res.contains(&Val::T) && res.contains(&Val::F) {
            self.fail_still(p);
        }
        for r in res.iter_mut() {
            if *r != Val::NotFail && !r.truthy() {
                *r = Val::F;
            }
        }
        true
    }
    fn hit_step_type_immunity(&mut self, targets: &[P], _: P, m: u8, res: &mut [Val]) -> bool {
        for (i, &t) in targets.iter().enumerate() {
            res[i] = Val::b(self.run_immunity(t, m, !self.m(m).is(mp::SMART_TARGET)));
        }
        true
    }
    fn hit_step_try_immunity(&mut self, targets: &[P], p: P, m: u8, res: &mut [Val]) -> bool {
        for (i, &t) in targets.iter().enumerate() {
            let immune = if self.gen_ >= 6 && self.m(m).flag(mf::POWDER) && t != p && self.types(t).has(ty::GRASS) {
                true
            } else if !self.single_mv(ev::TRY_IMMUNITY, m, t, p, Val::U).truthy() {
                true
            } else if self.gen_ >= 7 && self.m(m).prankster && self.has_ability(p, ab::PRANKSTER) && !self.is_ally(t, p) && self.types(t).has(ty::DARK) {
                let st = self.m(m).main.status;
                if st == 0 || !self.types(t).list().iter().any(|&x| self.dex.immune[st as usize] >> x & 1 != 0) {
                    self.hint("Since gen 7, Dark is immune to Prankster moves.", false, NONE);
                }
                true
            } else {
                false
            };
            if immune {
                add!(self, "|-immune|{}", self.nm(t));
            }
            res[i] = Val::b(!immune);
        }
        true
    }
    /// The base `hitStepAccuracy` (gens 5 and later).
    pub fn base_hit_step_accuracy(&mut self, targets: &[P], p: P, m: u8, res: &mut [Val]) -> bool {
        for (i, &t) in targets.iter().enumerate() {
            self.active_target = t;
            let k = *self.m(m);
            let mut acc = k.acc.map_or(Val::T, |a| Val::N(a as f64));
            if k.is(mp::OHKO) {
                if !self.is_semi_invulnerable(t) {
                    let ot = self.md(k.id).ohko_type;
                    let base = if ot == ty::ICE && self.gen_ >= 7 && !self.has_type(p, ty::ICE) { 20.0 } else { 30.0 };
                    let (a, b) = (self.p(p).level as f64, self.p(t).level as f64);
                    if !self.has_vol(t, cn::DYNAMAX) && a >= b && (ot == 0 || !self.has_type(t, ot)) {
                        acc = Val::N(base + a - b);
                    } else {
                        add!(self, "|-immune|{}|[ohko]", self.nm(t));
                        res[i] = Val::F;
                        continue;
                    }
                }
            } else {
                acc = self.run_event(ev::MODIFY_ACCURACY, t, p, self.mfx(m), acc);
                if let Val::N(a) = acc {
                    let mut boost = 0;
                    if !k.is(mp::IGNORE_ACCURACY) {
                        let b = Boosts::full(&self.p(p).boosts);
                        boost = self.modified_boosts(p, b).get(ACC).unwrap_or(0).clamp(-6, 6);
                    }
                    if !k.is(mp::IGNORE_EVASION) {
                        let b = Boosts::full(&self.p(t).boosts);
                        boost = (boost - self.modified_boosts(t, b).get(EVA).unwrap_or(0)).clamp(-6, 6);
                    }
                    let x = boost.abs() as f64;
                    acc = Val::N(if boost > 0 { trunc(a * (3.0 + x) / 3.0) } else if boost < 0 { trunc(a * 3.0 / (3.0 + x)) } else { a });
                }
            }
            if (k.id == mv::TOXIC && self.gen_ >= 8 && self.has_type(p, ty::POISON))
                || (k.tg == Tg::Self_ && k.cat == Cat::Status && !self.is_semi_invulnerable(t))
            {
                acc = Val::T;
            } else {
                acc = self.run_event(ev::ACCURACY, t, p, self.mfx(m), acc);
            }
            res[i] = Val::b(self.roll_accuracy(acc, t, p, m));
        }
        true
    }
    pub fn roll_accuracy(&mut self, acc: Val, t: P, p: P, m: u8) -> bool {
        if acc == Val::T || self.random_chance(acc.n0(), 100) {
            return true;
        }
        if !self.no_longer_smart(m) {
            self.miss(p, t, m);
        }
        if !self.m(m).is(mp::OHKO) && self.has_item(p, it::BLUNDERPOLICY) && self.use_item(p, NONE, Fx::NONE) {
            self.boost(Boosts::of(&[(SPE, 2)]), p, NONE, Fx::NONE, false, false);
        }
        false
    }
    fn hit_step_break_protect(&mut self, targets: &[P], p: P, m: u8, _: &mut [Val]) -> bool {
        if self.m(m).is(mp::BREAKS_PROTECT) {
            for &t in targets {
                let mut broke = false;
                for v in [cn::BANEFULBUNKER, cn::BURNINGBULWARK, cn::KINGSSHIELD, cn::OBSTRUCT, cn::PROTECT, cn::SILKTRAP, cn::SPIKYSHIELD] {
                    broke |= self.remove_volatile(t, v);
                }
                if self.gen_ >= 6 || !self.is_ally(t, p) {
                    for c in [cn::CRAFTYSHIELD, cn::MATBLOCK, cn::QUICKGUARD, cn::WIDEGUARD] {
                        broke |= self.remove_side_condition(self.p(t).side, c);
                    }
                }
                if broke {
                    if self.m(m).id == mv::FEINT {
                        add!(self, "|-activate|{}|move: Feint", self.nm(t));
                    } else {
                        add!(self, "|-activate|{}|move: {}|[broken]", self.nm(t), self.name(self.mfx(m).e));
                    }
                    if self.gen_ >= 6 {
                        self.delete_vol(t, cn::STALL);
                    }
                }
            }
        }
        false
    }
    fn hit_step_steal_boosts(&mut self, targets: &[P], p: P, m: u8, _: &mut [Val]) -> bool {
        if self.m(m).is(mp::STEALS_BOOSTS) {
            let t = targets[0];
            let mut b = Boosts::EMPTY;
            for (s, &v) in self.p(t).boosts.iter().enumerate() {
                if v > 0 {
                    b.set(s, v);
                }
            }
            if !b.is_empty() {
                self.attr_last_move("[still]");
                add!(self, "|-clearpositiveboost|{}|{}|move: {}", self.nm(t), self.nm(p), self.name(self.mfx(m).e));
                self.boost(b, p, p, Fx::NONE, false, false);
                b.iter().for_each(|(s, _)| self.pm(t).boosts[s] = 0);
                if self.log.is_some() {
                    let line = format!("|-anim|{}|Spectral Thief|{}", self.nm(p), self.nm(t));
                    self.add_move(line);
                }
            }
        }
        false
    }

    /// `tryMoveHit`: moves that target sides or the field.
    pub fn base_try_move_hit(&mut self, targets: &Mons, p: P, m: u8) -> Val {
        let t = if targets.n > 0 { targets.v[0] } else { NONE };
        self.set_active_move(m, p, t);
        let mut r = self.try_prepare(m, p, t);
        if r.truthy() {
            let e = if self.m(m).tg == Tg::All { ev::TRY_HIT_FIELD } else { ev::TRY_HIT_SIDE };
            r = self.run_event(e, t, p, self.mfx(m), Val::U);
        }
        if !r.truthy() {
            if r == Val::F {
                self.fail_still(p);
            }
            return Val::F;
        }
        self.move_hit(t, p, m, None, false, false)
    }

    /// `hitStepMoveHitLoop`.
    fn hit_step_loop(&mut self, targets: &[P], p: P, m: u8, damage: &mut [Val]) -> bool {
        let n = targets.len();
        damage.fill(Val::ZERO);
        self.mm(m).total_damage = 0;
        self.pm(p).last_damage = 0;
        let id = self.m(m).id;
        let multihit = self.m(m).multihit;
        let mut hits = match multihit {
            Multihit::None => 1,
            Multihit::Fixed(n) => n,
            Multihit::Range(2, 5) if self.gen_ >= 5 => {
                let x = [2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 4, 4, 4, 5, 5, 5][self.prng.random(20) as usize];
                if x < 4 && self.has_item(p, it::LOADEDDICE) { 5 - self.prng.random(2) as u8 } else { x }
            }
            Multihit::Range(2, 5) => [2, 2, 2, 3, 3, 3, 4, 5][self.prng.random(8) as usize],
            Multihit::Range(a, b) => self.prng.range(a as u32, b as u32 + 1) as u8,
        };
        if hits == 10 && self.has_item(p, it::LOADEDDICE) {
            hits -= self.prng.random(7) as u8;
        }
        let src = self.m(m).source_effect;
        let sleep_usable = self.m(m).is(mp::SLEEP_USABLE) || (src.kind() == Kind::Move && self.md(src.id()).is(mp::SLEEP_USABLE));
        let mut null_damage = true;
        let mut dealt = [Val::U; 6];
        let mut copy = [NONE; 6];
        copy[..n].copy_from_slice(targets);
        // Dragon Darts: one hit each while both foes are targets.
        let darts = self.md(id).is(mp::SMART_TARGET);
        let mut hit = 1u8;
        while hit <= hits {
            if damage.contains(&Val::F) {
                break;
            }
            if hit > 1 && self.p(p).status == cn::SLP && (!sleep_usable || self.gen_ == 4) {
                break;
            }
            if targets.iter().all(|&t| self.p(t).hp == 0) {
                break;
            }
            self.mm(m).hit = hit;
            self.mm(m).last_hit = hit == hits;
            let split = darts && n > 1 && self.m(m).is(mp::SMART_TARGET);
            let c = if split { 1 } else { n };
            if split {
                copy[0] = targets[hit as usize - 1];
            } else {
                copy[..n].copy_from_slice(targets);
            }
            let t = copy[0];
            if darts {
                if hit == 1 {
                    self.retarget_last_move(t);
                } else if self.log.is_some() {
                    let line = format!("|-anim|{}|{}|{}", self.nm(p), self.name(Eff::mv(id)), self.nm(t));
                    self.add_move(line);
                }
            }
            if self.m(m).is(mp::MULTIACCURACY) && hit > 1 {
                let k = *self.m(m);
                let mut acc = k.acc.map_or(Val::T, |a| Val::N(a as f64));
                if let Val::N(mut a) = acc {
                    if !k.is(mp::IGNORE_ACCURACY) {
                        a = self.table_accuracy(a, p, ACC);
                    }
                    if !k.is(mp::IGNORE_EVASION) {
                        a = self.table_accuracy(a, t, EVA);
                    }
                    acc = Val::N(a);
                }
                acc = self.run_event(ev::MODIFY_ACCURACY, t, p, self.mfx(m), acc);
                acc = self.run_event(ev::ACCURACY, t, p, self.mfx(m), acc);
                if acc != Val::T && !self.random_chance(acc.n0(), 100) {
                    break;
                }
            }
            let at = if split { hit as usize - 1 } else { 0 };
            let mut now = [Val::U; 6];
            self.spread_move_hit(&mut copy[..c], &mut now[..c], p, m, None, false, false);
            dealt[at..at + c].copy_from_slice(&now[..c]);
            if split && at > 0 {
                // Showdown's `damage` keeps only the last hit's entry.
                damage[..at].fill(Val::U);
            }
            if dealt[..at + c].iter().all(|v| *v == Val::F) {
                break;
            }
            null_damage = false;
            for i in at..at + c {
                let d = if dealt[i] == Val::T { 0.0 } else { dealt[i].n0() };
                damage[i] = Val::N(d);
                self.mm(m).total_damage += d as i32;
            }
            self.each_event(ev::UPDATE, Fx::NONE, Val::U);
            hit += 1;
            if self.p(p).hp == 0 && n == 1 {
                break;
            }
        }
        if hit == 1 || null_damage {
            damage.fill(Val::F);
        }
        if hit == 1 {
            return true;
        }
        if self.gen_ >= 5 {
            let w = self.p(p).hp == 0;
            self.resolve_faints(false, false, w);
        }
        if multihit != Multihit::None && !darts && !(self.dex.champions && self.m(m).hit == 1 && self.m(m).parental_bond) {
            add!(self, "|-hitcount|{}|{}", self.nm(targets[0]), hit - 1);
        }
        let total = self.m(m).total_damage;
        if total != 0 || (self.m(m).is(mp::STRUGGLE_RECOIL) && (0..n).any(|i| damage[i] == Val::ZERO && is_poke(copy[i]))) {
            self.apply_recoil(total as f64, id, p);
        }
        let smart = darts && self.m(m).is(mp::SMART_TARGET);
        if smart {
            copy[..n].copy_from_slice(targets);
        }
        let times = if smart { 1 } else { hit - 1 };
        for i in 0..n {
            if is_poke(copy[i]) && copy[i] != p {
                self.got_attacked(copy[i], id, dealt[i], p);
                if matches!(dealt[i], Val::N(_)) {
                    let k = self.pm(copy[i]);
                    k.times_attacked = k.times_attacked.saturating_add(times);
                }
            }
        }
        if self.m(m).is(mp::OHKO) && self.p(targets[0]).hp == 0 {
            add!(self, "|-ohko");
        }
        if !damage.iter().any(|v| v.hit()) {
            return true;
        }
        self.each_event(ev::UPDATE, Fx::NONE, Val::U);
        if self.dex.champions || !self.suppressing_secondaries() {
            let mut left = Mons::EMPTY;
            copy[..n].iter().filter(|&&t| is_poke(t)).for_each(|&t| left.push(t));
            self.single_mv(ev::AFTER_MOVE_SECONDARY, m, left.v[0], p, Val::U);
            let mut v = [Val::T; 6];
            self.run_event_multi(ev::AFTER_MOVE_SECONDARY, left.list(), p, self.mfx(m), &mut v[..left.n], false);
            for i in 0..n {
                if n > 1 && !matches!(damage[i], Val::N(_)) {
                    continue;
                }
                let d = if n == 1 { total as f64 } else { damage[i].n0() };
                let k = self.p(targets[i]);
                if k.hp > 0 {
                    let before = k.hurt_this_turn.max(0) as f64 + d;
                    self.run_event(ev::EMERGENCY_EXIT, targets[i], p, Fx::NONE, Val::N(before));
                }
            }
        }
        true
    }
    /// Accuracy after one Pokemon's accuracy (or the target's evasion) stages, by table.
    pub fn table_accuracy(&mut self, a: f64, p: P, stat: usize) -> f64 {
        let b = Boosts::full(&self.p(p).boosts);
        let mut b = self.modified_boosts(p, b).get(stat).unwrap_or(0).clamp(-6, 6);
        if stat == EVA {
            b = -b;
        }
        // Showdown skips the no-op for evasion 0 only; x / 1 is x either way.
        if b > 0 { a * ACC_TABLE[b as usize] } else { a / ACC_TABLE[-b as usize] }
    }
    pub fn apply_recoil(&mut self, dealt: f64, id: u16, p: P) {
        let d = self.md(id);
        let round = self.dex.scripts.recoil_round;
        let (k, hp) = (*self.p(p), self.p(p).hp);
        if d.is(mp::STRUGGLE_RECOIL) {
            let x = clamp(round(k.base_maxhp as f64 / 4.0), 1.0, f64::MAX);
            self.direct_damage(x, p, p, Fx::of(Eff::cn(cn::STRUGGLERECOIL)));
        } else if d.is(mp::HALF_RECOIL) {
            // `conditions.get(move.name)`: a condition with the move's id for a name.
            let c = match id {
                mv::MINDBLOWN => cn::MINDBLOWN,
                mv::STEELBEAM => cn::STEELBEAM,
                _ => cn::RECOIL,
            };
            self.damage((k.maxhp as f64 / 2.0 + 0.5).floor(), p, p, Fx::of(Eff::cn(c)));
        } else if let Some((a, b)) = d.recoil {
            let x = clamp(round(dealt * a as f64 / b as f64), 1.0, f64::MAX);
            self.damage(x, p, p, Fx::of(Eff::cn(cn::RECOIL)));
        } else {
            return;
        }
        self.run_event(ev::EMERGENCY_EXIT, p, p, Fx::NONE, Val::N(hp as f64));
    }

    /// `moveHit` on one target: `U` (done), a number, or `F`.
    pub fn base_move_hit(&mut self, t: P, p: P, m: u8, d: Option<&'static HitFx>, secondary: bool, is_self: bool) -> Val {
        let mut ts = [t];
        let mut v = [Val::U];
        self.spread_move_hit(&mut ts, &mut v, p, m, d, secondary, is_self);
        if v[0] == Val::T { Val::U } else { v[0] }
    }

    /// `spreadMoveHit`. `data` is a `self` or secondary; `None` is the move itself. `targets` may hold
    /// `NONE` (hit a Substitute) and [`FAILED`] on return; `dmg` gets the results.
    #[allow(clippy::too_many_arguments)]
    fn spread_move_hit(&mut self, targets: &mut [P], dmg: &mut [Val], p: P, m: u8, data: Option<&'static HitFx>, secondary: bool, is_self: bool) {
        let id = self.m(m).id;
        let md = self.md(id);
        let d = data.unwrap_or(&md.hit);
        let (eff, fx) = (if data.is_some() { Eff::ANON } else { Eff::mv(id) }, self.mfx(m));
        let tg = self.m(m).tg;
        let t = targets[0];
        dmg.fill(Val::T);
        let sided = matches!(tg, Tg::FoeSide | Tg::AllySide | Tg::AllyTeam);
        let e = if tg == Tg::All && !is_self {
            ev::TRY_HIT_FIELD
        } else if sided && !is_self {
            ev::TRY_HIT_SIDE
        } else {
            ev::TRY_HIT
        };
        if t != NONE || e != ev::TRY_HIT {
            let r = self.single_on(&d.eff, e, pre::ON, eff, StRef::default(), t, p, fx, Val::U);
            if !r.truthy() {
                if r == Val::F {
                    self.fail_still(p);
                }
                dmg.fill(Val::F);
                return;
            }
        }
        if !secondary && !is_self && tg != Tg::All && !sided {
            for (i, &t) in targets.iter().enumerate() {
                if is_poke(t) {
                    dmg[i] = self.run_event(ev::TRY_PRIMARY_HIT, t, p, fx, Val::U);
                }
            }
        }
        for (i, t) in targets.iter_mut().enumerate() {
            // `HIT_SUBSTITUTE` is 0.
            if dmg[i] == Val::ZERO {
                dmg[i] = Val::T;
                *t = NONE;
            }
            if is_poke(*t) && secondary && d.self_.is_none() {
                dmg[i] = Val::T;
            }
            if !dmg[i].truthy() {
                *t = FAILED;
            }
        }
        for (i, t) in targets.iter_mut().enumerate() {
            if !is_poke(*t) {
                continue;
            }
            self.active_target = *t;
            dmg[i] = if data.is_some() { Val::U } else { self.get_damage(p, *t, m, false) };
            if matches!(dmg[i], Val::F | Val::Null) {
                dmg[i] = Val::F;
                *t = FAILED;
            }
        }
        self.spread_damage(dmg, targets, p, fx, false);
        for (i, t) in targets.iter_mut().enumerate() {
            if dmg[i] == Val::F {
                *t = FAILED;
            }
        }
        self.run_move_effects(dmg, targets, p, m, d, data.is_none(), secondary, is_self);
        let drop = |targets: &mut [P], dmg: &[Val]| {
            for (i, t) in targets.iter_mut().enumerate() {
                if !dmg[i].hit() {
                    *t = FAILED;
                }
            }
        };
        drop(targets, dmg);
        let active_target = self.active_target;
        if let Some(s) = if data.is_some() { d.self_.as_deref() } else { self.m(m).self_ } {
            self.self_drops(targets, p, m, s, secondary);
        }
        if data.is_none() {
            if let Some(l) = self.m(m).secs {
                if l.overflowed() {
                    self.stop("overflow: secondaries of a move");
                }
                self.secondaries(targets, p, m, l, is_self);
            }
        }
        self.active_target = active_target;
        if data.is_none() && self.m(m).is(mp::FORCE_SWITCH) {
            self.force_switch(dmg, targets, p, m);
        }
        drop(targets, dmg);
        if secondary || is_self {
            return;
        }
        let mut hurt = Mons::EMPTY;
        let mut by = [Val::U; 6];
        for (i, &t) in targets.iter().enumerate() {
            if matches!(dmg[i], Val::N(_)) && is_poke(t) {
                by[hurt.n] = dmg[i];
                hurt.push(t);
            }
        }
        if hurt.n > 0 {
            let hp = self.p(p).hp as f64;
            if self.gen_ >= 5 {
                self.run_event_multi(ev::DAMAGING_HIT, hurt.list(), p, fx, &mut by[..hurt.n], true);
            }
            if d.eff.has(ev::AFTER_HIT, pre::ON) && (self.dex.champions || self.p(p).hp > 0) {
                for t in hurt {
                    self.single_mv(ev::AFTER_HIT, m, t, p, Val::U);
                }
            }
            if self.gen_ < 5 {
                self.run_event_multi(ev::DAMAGING_HIT, hurt.list(), p, fx, &mut by[..hurt.n], true);
            }
            self.run_event(ev::EMERGENCY_EXIT, p, NONE, Fx::NONE, Val::N(hp));
        }
    }

    /// `runMoveEffects`.
    #[allow(clippy::too_many_arguments)]
    fn run_move_effects(&mut self, dmg: &mut [Val], targets: &[P], p: P, m: u8, d: &'static HitFx, primary: bool, secondary: bool, is_self: bool) {
        let fx = self.mfx(m);
        let id = self.m(m).id;
        let md = self.md(id);
        let eff = if primary { Eff::mv(id) } else { Eff::ANON };
        let tg = self.m(m).tg;
        let mut any = dmg[0];
        dmg[1..].iter().for_each(|&v| any = any.combine(v));
        for (i, &t) in targets.iter().enumerate() {
            if t == FAILED {
                continue;
            }
            let mut did = Val::U;
            // Read for each target: the handlers of one can change it for the next.
            let v = if primary {
                self.m(m).main
            } else {
                Main { boosts: d.boosts, heal: d.heal, status: d.status, volatile: d.volatile, side_cond: d.side_cond }
            };
            if is_poke(t) {
                if !v.boosts.is_empty() && !self.p(t).fainted {
                    did = did.combine(self.boost(v.boosts, t, p, fx, secondary, is_self));
                }
                if let Some((a, b)) = v.heal.filter(|_| !self.p(t).fainted) {
                    if self.p(t).hp >= self.p(t).maxhp {
                        add!(self, "|-fail|{}|heal", self.nm(t));
                        self.attr_last_move("[still]");
                        dmg[i] = dmg[i].combine(Val::F);
                        any = any.combine(Val::Null);
                        continue;
                    }
                    let x = self.p(t).base_maxhp as f64 * a as f64 / b as f64;
                    let r = self.heal(if self.gen_ < 5 { x.floor() } else { (x + 0.5).floor() }, t, p, fx);
                    if !r.hit() {
                        if r != Val::Null {
                            self.fail_still(p);
                        }
                        dmg[i] = dmg[i].combine(Val::F);
                        any = any.combine(Val::Null);
                        continue;
                    }
                    did = Val::T;
                }
                if v.status != 0 {
                    let by = if d.ability != 0 { Fx::of(Eff::ab(d.ability)) } else { fx };
                    let r = self.try_set_status(t, v.status, p, by);
                    if !r.truthy() && self.m(m).main.status != 0 {
                        dmg[i] = dmg[i].combine(Val::F);
                        any = any.combine(Val::Null);
                        continue;
                    }
                    did = did.combine(r);
                }
                if d.force_status != 0 {
                    did = did.combine(self.set_status(t, d.force_status, p, fx, false));
                }
                if v.volatile != 0 {
                    did = did.combine(self.add_volatile(t, v.volatile, p, fx));
                }
                let (side, pos) = (self.p(t).side, self.p(t).position);
                if v.side_cond != 0 {
                    did = did.combine(self.add_side_condition(side, v.side_cond, p, fx));
                }
                if d.slot_cond != 0 {
                    did = did.combine(self.add_slot_condition(side, pos, d.slot_cond, p, fx));
                }
                if d.weather != 0 {
                    did = did.combine(self.set_weather(d.weather, p, fx));
                }
                if d.terrain != 0 {
                    did = did.combine(self.set_terrain(d.terrain, p, fx));
                }
                if d.pseudo != 0 {
                    did = did.combine(self.add_pseudo_weather(d.pseudo, p, fx));
                }
                if primary && self.m(m).is(mp::FORCE_SWITCH) {
                    did = did.combine(Val::b(self.can_switch(side) > 0));
                }
                let (e, to) = match tg {
                    Tg::All if !is_self => (ev::HIT_FIELD, t),
                    Tg::FoeSide | Tg::AllySide if !is_self => (ev::HIT_SIDE, SIDE0 + side),
                    _ => (ev::HIT, t),
                };
                match self.m(m).on_hit {
                    OnHit::Deleted if primary && e == ev::HIT => {}
                    OnHit::Other(h) if primary && e == ev::HIT => did = did.combine(self.hit_call(h, eff, to, p, fx)),
                    _ if d.eff.has(e, pre::ON) => did = did.combine(self.single_on(&d.eff, e, pre::ON, eff, StRef::default(), to, p, fx, Val::U)),
                    _ => {}
                }
                if e == ev::HIT && !is_self && !secondary {
                    self.run_event(ev::HIT, t, p, fx, Val::U);
                }
            }
            if primary && md.selfdestruct == SelfDestruct::IfHit && dmg[i] != Val::F {
                self.faint(p, p, fx);
            }
            if primary && self.m(m).self_switch != SelfSwitch::No {
                let ok = self.can_switch(self.p(p).side) > 0 && !self.has_vol(p, cn::COMMANDED);
                did = if ok { Val::T } else { did.combine(Val::F) };
            }
            if did == Val::U {
                did = Val::T;
            }
            dmg[i] = dmg[i].combine(if did == Val::Null { Val::F } else { did });
            any = any.combine(did);
        }
        let has_self = if primary { self.m(m).self_.is_some() } else { d.self_.is_some() };
        if !any.hit() && !has_self && !(primary && md.selfdestruct != SelfDestruct::No) {
            if !is_self && !secondary && any == Val::F {
                self.fail_still(p);
            }
        } else if self.m(m).self_switch != SelfSwitch::No && self.p(p).hp > 0 && !self.has_vol(p, cn::COMMANDED) && (self.can_switch(self.p(p).side) > 0 || id == mv::REVIVALBLESSING) {
            self.pm(p).switch_flag = id;
        }
    }
    fn self_drops(&mut self, targets: &[P], p: P, m: u8, s: &'static HitFx, secondary: bool) {
        for &t in targets {
            if t == FAILED || self.m(m).self_dropped {
                continue;
            }
            if !secondary && !s.boosts.is_empty() {
                let roll = self.prng.random(100);
                let chance = self.m(m).self_chance as u32;
                if chance == 0 || roll < chance {
                    self.move_hit(p, p, m, Some(s), secondary, true);
                }
                if self.m(m).multihit == Multihit::None {
                    self.mm(m).self_dropped = true;
                }
            } else {
                self.move_hit(p, p, m, Some(s), secondary, true);
            }
        }
    }
    fn secondaries(&mut self, targets: &[P], p: P, m: u8, l: Secs, is_self: bool) {
        for &t in targets {
            if t == FAILED {
                continue;
            }
            self.secs = l;
            if self.run_event(ev::MODIFY_SECONDARIES, t, p, self.mfx(m), Val::S) != Val::S {
                continue;
            }
            let l = self.secs;
            for &Sec { fx, chance } in l.list() {
                let roll = self.prng.random(100);
                let Some(s) = fx else { continue };
                let wraps = self.gen_ <= 8 && (!s.boosts.is_empty() || s.self_.is_some());
                if chance == 0 || roll < if wraps { chance as u32 % 256 } else { chance as u32 } {
                    self.move_hit(t, p, m, Some(s), true, is_self);
                }
            }
        }
    }
    fn force_switch(&mut self, dmg: &mut [Val], targets: &[P], p: P, m: u8) {
        for (i, &t) in targets.iter().enumerate() {
            if is_poke(t) && self.p(t).hp > 0 && self.p(p).hp > 0 && self.can_switch(self.p(t).side) > 0 {
                let r = self.run_event(ev::DRAG_OUT, t, p, self.mfx(m), Val::U);
                if r.truthy() {
                    self.pm(t).force_switch_flag = true;
                } else if r == Val::F && self.m(m).cat == Cat::Status {
                    self.fail_still(p);
                    dmg[i] = Val::F;
                }
            }
        }
    }

    // ---- damage ----

    /// `getDamage(source, target, basePower)`: a typeless physical hit (confusion before gen 7).
    pub fn typeless_damage(&mut self, p: P, t: P, bp: i32) -> Val {
        let m = self.new_move(mv::NONE);
        let k = self.mm(m);
        k.bp = bp;
        k.cat = Cat::Physical;
        k.will_crit = Some(false);
        k.crit_ratio = 1;
        self.get_damage(p, t, m, false)
    }
    /// `getDamage(source, target, move)`: `U` for no damage, `F` / `Null` for a failure.
    pub fn base_get_damage(&mut self, p: P, t: P, m: u8, quiet: bool) -> Val {
        if !self.run_immunity(t, m, !quiet) {
            return Val::F;
        }
        let id = self.m(m).id;
        let d = self.md(id);
        let fx = self.mfx(m);
        if self.m(m).is(mp::OHKO) {
            return Val::N(if self.gen_ == 3 { self.p(t).hp } else { self.p(t).maxhp } as f64);
        }
        if d.hit.eff.has(ev::DAMAGE_CALLBACK, pre::ON) {
            return self.callback(Eff::mv(id), ev::DAMAGE_CALLBACK, p, t, fx);
        }
        if let Some(n) = self.m(m).damage.filter(|&n| n != 0) {
            return Val::N(n as f64);
        }
        match d.damage {
            crate::dex::FixedDamage::Level => return Val::N(self.p(p).level as f64),
            crate::dex::FixedDamage::N(n) if n > 0 => return Val::N(n as f64),
            _ => {}
        }
        let mut bp = Val::N(self.m(m).bp as f64);
        if d.hit.eff.has(ev::BASE_POWER_CALLBACK, pre::ON) {
            bp = self.callback(Eff::mv(id), ev::BASE_POWER_CALLBACK, p, t, fx);
        }
        if !bp.truthy() {
            return if bp == Val::ZERO { Val::U } else { bp };
        }
        let mut bp = clamp(bp.n0(), 1.0, f64::MAX);

        let ratio = self.run_event(ev::MODIFY_CRIT_RATIO, p, t, fx, Val::N(self.m(m).crit_ratio as f64)).n0();
        let mult: &[u32] = match self.gen_ {
            0..=5 => &[0, 16, 8, 4, 3, 2],
            6 => &[0, 16, 8, 2, 1],
            _ => &[0, 24, 8, 2, 1],
        };
        let ratio = clamp(ratio, 0.0, mult.len() as f64 - 1.0) as usize;
        let slot = self.slot_ix(t) as usize;
        let mut crit = self.m(m).will_crit.unwrap_or(false);
        if self.m(m).will_crit.is_none() && ratio > 0 {
            crit = self.random_chance(1.0, mult[ratio]);
        }
        self.mm(m).hits[slot].crit = crit;
        if crit {
            crit = self.run_event(ev::CRITICAL_HIT, t, NONE, fx, Val::U).truthy();
            self.mm(m).hits[slot].crit = crit;
        }
        let r = self.run_event_on(ev::BASE_POWER, p, t, fx, Val::N(bp));
        if !r.truthy() {
            return Val::ZERO;
        }
        bp = clamp(r.n0(), 1.0, f64::MAX);

        let k = *self.m(m);
        // A Max Move without Dynamax, or of a Max Move, does nothing.
        if k.is(mp::IS_MAX) && (!self.has_vol(p, cn::DYNAMAX) || self.md(k.base_move).is(mp::IS_MAX)) {
            bp = 0.0;
        }
        let attacker = if k.is(mp::OFF_FROM_TARGET) { t } else { p };
        let defender = if k.is(mp::DEF_FROM_SOURCE) { p } else { t };
        let phys = k.cat == Cat::Physical;
        let atk_stat = k.off_stat.map_or(if phys { ATK } else { SPA }, |s| s as usize);
        let def_stat = d.def_stat.map_or(if phys { DEF } else { SPD }, |s| s as usize);
        let mut ab_ = self.p(attacker).boosts[atk_stat];
        let mut db = self.p(defender).boosts[def_stat];
        if k.is(mp::IGNORE_OFFENSIVE) || ((k.is(mp::IGNORE_NEG_OFF) || crit) && ab_ < 0) {
            ab_ = 0;
        }
        if k.is(mp::IGNORE_DEFENSIVE) || ((k.is(mp::IGNORE_POS_DEF) || crit) && db > 0) {
            db = 0;
        }
        let atk = self.calculate_stat(attacker, atk_stat, ab_, p);
        let def = self.calculate_stat(defender, def_stat, db, t);
        let atk = self.run_event(if phys { ev::MODIFY_ATK } else { ev::MODIFY_SP_A }, p, t, fx, Val::N(atk)).n0();
        let mut def = self.run_event(crate::pokemon::MODIFY_STAT[def_stat], t, p, fx, Val::N(def)).n0();
        if self.gen_ <= 4 && matches!(id, mv::EXPLOSION | mv::SELFDESTRUCT) && def_stat == DEF {
            def = clamp((def / 2.0).floor(), 1.0, f64::MAX);
        }
        let lv = self.p(p).level as f64;
        let base = trunc(trunc(trunc(trunc(2.0 * lv / 5.0 + 2.0) * bp * atk) / def) / 50.0);
        Val::N((self.dex.scripts.modify_damage)(self, base, p, t, m, quiet))
    }
    /// The base `modifyDamage` (gens 5 and later).
    pub fn base_modify_damage(&mut self, base: f64, p: P, t: P, m: u8, quiet: bool) -> f64 {
        let k = *self.m(m);
        let fx = self.mfx(m);
        let slot = self.slot_ix(t) as usize;
        let mut d = base + 2.0;
        if k.spread_hit {
            d = modify(d, 0.75);
        } else if k.parental_bond && k.hit > 1 {
            d = modify(d, if self.gen_ > 6 { 0.25 } else { 0.5 });
        }
        d = self.priority_event(ev::WEATHER_MODIFY_DAMAGE, p, t, fx, Val::N(d)).n0();
        let crit = k.hits[slot].crit;
        if crit {
            let x = self.md(k.id).crit_mod;
            d = trunc(d * if x != 0.0 { x } else if self.gen_ >= 6 { 1.5 } else { 2.0 });
        }
        d = self.randomizer(d);
        if k.ty != ty::UNKNOWN {
            let stab = if k.is(mp::FORCE_STAB) || self.has_type(p, k.ty) { 1.5 } else { 1.0 };
            let stab = self.run_event(ev::MODIFY_STAB, p, t, fx, Val::N(stab)).n0();
            d = modify(d, stab);
        }
        d = self.type_damage(d, t, m, quiet);
        if self.p(p).status == cn::BRN && k.cat == Cat::Physical && !self.has_ability(p, ab::GUTS) && (self.gen_ < 6 || k.id != mv::FACADE) {
            d = modify(d, 0.5);
        }
        if self.gen_ == 5 && d == 0.0 {
            d = 1.0;
        }
        d = self.run_event(ev::MODIFY_DAMAGE, p, t, fx, Val::N(d)).n0();
        let k = *self.m(m);
        if k.hits[slot].bypass_protect {
            d = modify(d, 0.25);
            if k.hits[slot].bypass_by != 0 {
                add!(self, "|-ability|{}|{}", self.nm(p), self.name(Eff::ab(k.hits[slot].bypass_by)));
            }
            add!(self, "|-zbroken|{}", self.nm(t));
        }
        if self.gen_ != 5 && d == 0.0 {
            return 1.0;
        }
        trunc_bits(d, 16)
    }
    /// Champions tells 4x and 0.25x from 2x and 0.5x.
    fn strength(&self, tm: i32) -> &'static str {
        match tm.abs() {
            _ if !self.dex.champions => "",
            1 => "|1",
            _ => "|2",
        }
    }
    /// Type effectiveness and its messages, then `-crit`.
    pub fn type_damage(&mut self, d: f64, t: P, m: u8, quiet: bool) -> f64 {
        let mut d = d;
        let slot = self.slot_ix(t) as usize;
        let tm = self.run_effectiveness(t, m).clamp(-6, 6);
        self.mm(m).hits[slot].type_mod = tm as i8;
        if tm > 0 {
            if !quiet {
                add!(self, "|-supereffective|{}{}", self.nm(t), self.strength(tm));
            }
            d *= (1 << tm) as f64;
        }
        if tm < 0 {
            if !quiet {
                add!(self, "|-resisted|{}{}", self.nm(t), self.strength(tm));
            }
            for _ in 0..-tm {
                d = trunc(d / 2.0);
            }
        }
        if self.m(m).hits[slot].crit && !quiet {
            add!(self, "|-crit|{}", self.nm(t));
        }
        d
    }
}
