//! `sim/battle-queue.ts`.

use crate::battle::Battle;
use crate::dex::{mp, pre};
use crate::ids::{cn, ev, mv};
use crate::state::*;
use crate::val::*;

fn cmp(a: &Action, b: &Action) -> f64 {
    if a.order != b.order {
        a.order as f64 - b.order as f64
    } else if a.priority != b.priority {
        (b.priority - a.priority) as f64
    } else {
        (b.speed - a.speed) as f64
    }
}

/// An action and what comes before it. At most: a forme change (one a turn), Dynamax, and one of the two callbacks.
struct Resolved {
    v: [Action; 4],
    n: usize,
}
impl Resolved {
    fn unshift(&mut self, a: Action) {
        self.v.copy_within(0..self.n, 1);
        self.v[0] = a;
        self.n += 1;
    }
    fn last(&self) -> Action {
        self.v[self.n - 1]
    }
}

impl Battle {
    /// `getActionSpeed(action)`.
    pub fn action_speed(&mut self, a: &mut Action) {
        if a.ch == Ch::Move {
            let d = self.md(a.mv);
            // Nothing can change the priority: the same without making the active moves.
            if a.max_move == 0 && a.zmove == 0 && d.hit.eff.mask >> ev::MODIFY_PRIORITY & 1 == 0 {
                let t = self.get_target(a.pokemon, a.mv, d.tg, a.target_loc, NONE);
                if self.no_handlers(ev::MODIFY_PRIORITY, a.pokemon, t) {
                    a.prio = d.prio;
                    a.priority = d.prio as f32 + a.fractional;
                } else {
                    self.modified_priority(a, Some(t));
                }
            } else {
                self.modified_priority(a, None);
            }
        }
        a.speed = if a.pokemon == NONE {
            1.0
        } else if self.gen_ <= 4 && a.ch == Ch::Move && a.fractional < 0.0 {
            -self.get_stat(a.pokemon, SPE, false, false) as f32
        } else {
            self.pokemon_action_speed(a.pokemon) as f32
        };
    }
    /// `target`: the move's target, when it was already picked.
    fn modified_priority(&mut self, a: &mut Action, target: Option<P>) {
        {
            let d = self.md(a.mv);
            // The queued move is an active move; Prankster marks it.
            let base = self.new_move(a.mv);
            self.mm(base).prankster = a.prankster;
            self.mm(base).prio = a.prio;
            let mut m = base;
            if a.zmove != 0 {
                let z = self.z_move(a.mv, a.pokemon, true);
                if z != 0 && self.md(z).is(mp::IS_Z) {
                    m = self.new_move(z);
                }
            }
            if a.max_move != 0 && a.mv != mv::STRUGGLE {
                m = self.active_max_move(base, a.pokemon);
            }
            let held = self.hold(m);
            let _ = self.hold(base);
            let id = self.m(m).id;
            let mut p = Val::N(self.md(id).prio as f64);
            let t = target.unwrap_or_else(|| self.get_target(a.pokemon, a.mv, d.tg, a.target_loc, NONE));
            p = self.single(ev::MODIFY_PRIORITY, pre::ON, Eff::mv(id), StRef::default(), a.pokemon, t, Fx::NONE, p);
            p = self.run_event(ev::MODIFY_PRIORITY, a.pokemon, t, self.mfx(m), p);
            a.prankster = self.m(base).prankster;
            self.held = held;
            a.prio = if self.gen_ > 5 { p.n0() as i8 } else { d.prio };
            a.priority = p.n0() as f32 + a.fractional;
        }
    }
    /// `resolveAction`: the action filled out, after the actions that come before it (a Mega Evolution and a move's
    /// `beforeTurnCallback` can both do).
    fn resolve_action(&mut self, mut a: Action, mid_turn: bool) -> Resolved {
        if a.order == 0 {
            a.order = match a.ch {
                Ch::Team => 1,
                Ch::Start => 2,
                Ch::Instaswitch => 3,
                Ch::BeforeTurn => 4,
                Ch::BeforeTurnMove => 5,
                Ch::Revive => 6,
                Ch::RunSwitch => 101,
                Ch::Switch => 103,
                Ch::MegaEvo => 104,
                Ch::Dynamax => 105,
                Ch::PriorityCharge => 107,
                Ch::Residual => 300,
                Ch::Move | Ch::Event | Ch::Pass => 200,
            };
        }
        let mut out = Resolved { v: [a; 4], n: 0 };
        if !mid_turn {
            if a.ch == Ch::Move {
                let plain = a.max_move == 0 && a.zmove == 0;
                if plain && self.md(a.mv).hit.eff.has(ev::BEFORE_TURN_CALLBACK, pre::ON) {
                    let b = Action { mv: a.mv, target_loc: a.target_loc, ..Action::new(Ch::BeforeTurnMove, a.pokemon) };
                    out.unshift(self.resolve_action(b, false).last());
                }
                if a.mega == Mega::Yes && !self.is_sky_dropped(a.pokemon) {
                    out.unshift(self.resolve_action(Action::new(Ch::MegaEvo, a.pokemon), false).last());
                }
                if a.max_move != 0 && !self.has_vol(a.pokemon, cn::DYNAMAX) {
                    out.unshift(self.resolve_action(Action::new(Ch::Dynamax, a.pokemon), false).last());
                }
                if plain && self.md(a.mv).hit.eff.has(ev::PRIORITY_CHARGE_CALLBACK, pre::ON) {
                    out.unshift(self.resolve_action(Action { mv: a.mv, ..Action::new(Ch::PriorityCharge, a.pokemon) }, false).last());
                }
                a.fractional = 0.0;
                if !self.no_handlers(ev::FRACTIONAL_PRIORITY, a.pokemon, NONE) {
                    let m = self.new_move(a.mv);
                    a.fractional = self.run_event(ev::FRACTIONAL_PRIORITY, a.pokemon, NONE, self.mfx(m), Val::ZERO).n0() as f32;
                }
            } else if matches!(a.ch, Ch::Switch | Ch::Instaswitch) {
                let f = self.p(a.pokemon).switch_flag;
                if !matches!(f, SW_NO | SW_YES) {
                    a.source_effect = Eff::mv(f);
                }
                self.pm(a.pokemon).switch_flag = SW_NO;
            }
        }
        // A move without an id is Recharge.
        if a.mv != mv::NONE || a.ch == Ch::Move {
            if a.target_loc == 0 {
                let t = self.random_target(a.pokemon, self.md(a.mv).tg);
                if t != NONE {
                    a.target_loc = self.loc_of(a.pokemon, t);
                }
            }
            a.original_target = self.at_loc(a.pokemon, a.target_loc);
        }
        // Gen 7 sorts the move of a Pokemon that Mega Evolves only after it has.
        if !(self.gen_ == 7 && a.mega == Mega::Yes) {
            self.action_speed(&mut a);
        }
        out.v[out.n] = a;
        out.n += 1;
        out
    }
    /// `addChoice`.
    pub fn add_choice(&mut self, a: Action) {
        let r = self.resolve_action(a, false);
        r.v[..r.n].iter().for_each(|&x| self.queue.push(x));
    }
    /// `prioritizeAction(resolveAction(choice)[0])`: only what comes first of the action is queued (Instruct).
    pub fn prioritize_choice(&mut self, a: Action) {
        let first = self.resolve_action(a, false).v[0];
        self.queue.insert(0, Action { order: 3, source_effect: Eff::NONE, ..first });
    }
    /// `prioritizeAction(action, move)` on the queue's action `i`.
    pub fn prioritize_action(&mut self, i: usize, by: u8) {
        let k = *self.m(by);
        let a = self.queue.remove(i);
        self.queue.insert(0, Action { order: 3, source_effect: Eff::mv(k.id), source_ignores_ability: k.is(mp::IGNORE_ABILITY), ..a });
    }
    /// `insertChoice`.
    pub fn insert_choice(&mut self, a: Action) {
        self.insert_action(a, false);
    }
    /// `insertChoice(choice, midTurn)`.
    pub fn insert_action(&mut self, a: Action, mid_turn: bool) {
        if a.pokemon != NONE {
            self.pm(a.pokemon).speed = self.pokemon_action_speed(a.pokemon) as f32;
        }
        let r = self.resolve_action(a, mid_turn);
        let head = r.v[0];
        let mut lo = None;
        let mut hi = None;
        for (i, x) in self.queue.list().iter().enumerate() {
            let c = cmp(&head, x);
            if c <= 0.0 && lo.is_none() {
                lo = Some(i);
            }
            if c < 0.0 {
                hi = Some(i);
                break;
            }
        }
        let at = match lo {
            None => self.queue.n as usize,
            Some(lo) => {
                let hi = hi.unwrap_or(self.queue.n as usize);
                if lo == hi { lo } else { self.prng.range(lo as u32, hi as u32 + 1) as usize }
            }
        };
        r.v[..r.n].iter().rev().for_each(|&x| self.queue.insert(at, x));
    }
    /// `changeAction`.
    pub fn change_action(&mut self, p: P, a: Action) {
        self.cancel_action(p);
        self.insert_choice(a);
    }
    pub fn sort_queue(&mut self) {
        let q = &mut self.queue;
        crate::battle::speed_sort(&mut self.prng, q.list_mut(), cmp);
    }
    pub fn will_act(&self) -> bool {
        self.queue.list().iter().any(|a| matches!(a.ch, Ch::Move | Ch::Switch | Ch::Instaswitch))
    }
    /// `willMove`: the queued move's index.
    pub fn will_move(&self, p: P) -> Option<usize> {
        if self.p(p).fainted {
            return None;
        }
        self.queue.list().iter().position(|a| a.ch == Ch::Move && a.pokemon == p)
    }
    pub fn cancel_action(&mut self, p: P) {
        let mut i = 0;
        while i < self.queue.n as usize {
            if self.queue[i].pokemon == p && self.queue[i].ch != Ch::RunSwitch {
                self.queue.remove(i);
            } else {
                i += 1;
            }
        }
    }
    pub fn cancel_move(&mut self, p: P) -> bool {
        let i = self.queue.list().iter().position(|a| a.ch == Ch::Move && a.pokemon == p);
        i.map(|i| self.queue.remove(i)).is_some()
    }
}
