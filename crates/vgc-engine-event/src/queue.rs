//! `sim/battle-queue.ts`.

use crate::battle::Battle;
use crate::dex::pre;
use crate::ids::{ev, mv};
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

impl Battle {
    /// `getActionSpeed(action)`.
    pub fn action_speed(&mut self, a: &mut Action) {
        if a.ch == Ch::Move {
            let d = self.md(a.mv);
            let t = self.get_target(a.pokemon, a.mv, d.tg, a.target_loc, NONE);
            let e = Eff::mv(a.mv);
            let mut p = Val::N(d.prio as f64);
            p = self.single(ev::MODIFY_PRIORITY, pre::ON, e, StRef::default(), a.pokemon, t, Fx::NONE, p);
            // The queued move is an active move; Prankster marks it.
            let m = self.new_move(a.mv);
            self.mm(m).prankster = a.prankster;
            p = self.run_event(ev::MODIFY_PRIORITY, a.pokemon, t, self.mfx(m), p);
            a.prankster = self.m(m).prankster;
            a.prio = if self.gen_ > 5 { p.n0() as i8 } else { d.prio };
            a.priority = p.n0() as f32 + a.fractional;
        }
        a.speed = if a.pokemon == NONE {
            1.0
        } else if self.gen_ <= 4 && a.ch == Ch::Move && a.fractional < 0.0 {
            -self.get_stat(a.pokemon, SPE, false, false) as f32
        } else {
            self.pokemon_action_speed(a.pokemon) as f32
        };
    }
    /// `resolveAction`: the action filled out, after the action that comes before it, if any.
    fn resolve_action(&mut self, mut a: Action, mid_turn: bool) -> (Option<Action>, Action) {
        if a.order == 0 {
            a.order = match a.ch {
                Ch::Team => 1,
                Ch::Start => 2,
                Ch::Instaswitch => 3,
                Ch::BeforeTurn => 4,
                Ch::BeforeTurnMove => 5,
                Ch::RunSwitch => 101,
                Ch::Switch => 103,
                Ch::PriorityCharge => 107,
                Ch::Residual => 300,
                Ch::Move | Ch::Event | Ch::Pass => 200,
            };
        }
        let mut first = None;
        if !mid_turn {
            if a.ch == Ch::Move {
                if self.md(a.mv).hit.eff.has(ev::BEFORE_TURN_CALLBACK, pre::ON) {
                    let b = Action { mv: a.mv, target_loc: a.target_loc, ..Action::new(Ch::BeforeTurnMove, a.pokemon) };
                    first = Some(self.resolve_action(b, false).1);
                }
                if self.md(a.mv).hit.eff.has(ev::PRIORITY_CHARGE_CALLBACK, pre::ON) {
                    first = Some(self.resolve_action(Action { mv: a.mv, ..Action::new(Ch::PriorityCharge, a.pokemon) }, false).1);
                }
                a.fractional = self.run_event(ev::FRACTIONAL_PRIORITY, a.pokemon, NONE, Fx::of(Eff::mv(a.mv)), Val::ZERO).n0() as f32;
            } else if matches!(a.ch, Ch::Switch | Ch::Instaswitch) {
                let f = self.p(a.pokemon).switch_flag;
                if !matches!(f, SW_NO | SW_YES) {
                    a.source_effect = Eff::mv(f);
                }
                self.pm(a.pokemon).switch_flag = SW_NO;
            }
        }
        if a.mv != mv::NONE {
            if a.target_loc == 0 {
                let t = self.random_target(a.pokemon, self.md(a.mv).tg);
                if t != NONE {
                    a.target_loc = self.loc_of(a.pokemon, t);
                }
            }
            a.original_target = self.at_loc(a.pokemon, a.target_loc);
        }
        self.action_speed(&mut a);
        (first, a)
    }
    /// `addChoice`.
    pub fn add_choice(&mut self, a: Action) {
        let (first, a) = self.resolve_action(a, false);
        if let Some(f) = first {
            self.queue.push(f);
        }
        self.queue.push(a);
    }
    /// `insertChoice`.
    pub fn insert_choice(&mut self, a: Action) {
        if a.pokemon != NONE {
            self.pm(a.pokemon).speed = self.pokemon_action_speed(a.pokemon) as f32;
        }
        let (first, a) = self.resolve_action(a, false);
        let head = first.unwrap_or(a);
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
        self.queue.insert(at, a);
        if let Some(f) = first {
            self.queue.insert(at, f);
        }
    }
    pub fn sort_queue(&mut self) {
        let mut q = self.queue;
        self.speed_sort(&mut q.v[..q.n as usize], cmp);
        self.queue = q;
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
            if self.queue.v[i].pokemon == p && self.queue.v[i].ch != Ch::RunSwitch {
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
