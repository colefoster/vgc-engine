//! The effects' handlers, one Rust function per distinct Showdown source function. Each is listed with
//! the hash the generator gives that source (`gen-data.cjs --sources GEN OUT` prints them), so every
//! generation and effect whose source is the same shares it.

mod abilities;
mod conditions;
mod gen5;
mod items;
mod moves;
mod rules;

use crate::dex::HFn;
use std::collections::HashMap;

pub type List = &'static [(u32, HFn)];

pub const FILES: [(&str, List); 6] =
    [("moves", moves::H), ("abilities", abilities::H), ("items", items::H), ("conditions", conditions::H), ("rules", rules::H), ("gen5", gen5::H)];

pub fn registry() -> HashMap<u32, HFn> {
    let mut m = HashMap::new();
    for (file, l) in FILES {
        for (h, f) in l {
            assert!(m.insert(*h, *f).is_none(), "{file}: {h:08x} is registered twice");
        }
    }
    m
}

/// What most handler files need.
pub mod prelude {
    pub use crate::add;
    pub use crate::battle::Battle;
    pub use crate::dex::{Args, Cat, Et, mp};
    pub use crate::ids::{ab, cn, ev, it, mf, mv};
    pub use crate::state::*;
    pub use crate::val::*;

    impl Battle {
        /// `this.damage(amount)` on the event's target.
        pub fn dmg(&mut self, x: f64) -> Val {
            self.damage(x, NONE, NONE, Fx::NONE)
        }
        /// `this.heal(amount)` on the event's target.
        pub fn heal_t(&mut self, x: f64) -> Val {
            self.heal(x, NONE, NONE, Fx::NONE)
        }
        pub fn base_maxhp(&self, p: P) -> f64 {
            self.p(p).base_maxhp as f64
        }
        /// `move.type`, `move.category` of an event's active move.
        pub fn mt(&self, a: &Args) -> u8 {
            self.m(a.fx.m).ty
        }
        pub fn mc(&self, a: &Args) -> Cat {
            self.m(a.fx.m).cat
        }
        /// `target.getMoveHitData(move)`.
        pub fn hit_data(&self, a: &Args, t: P) -> HitData {
            self.m(a.fx.m).hits[self.slot_ix(t) as usize]
        }
    }
}
