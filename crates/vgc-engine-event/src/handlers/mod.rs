//! The effects' handlers: one Rust function per distinct Showdown source function, filed by what it is written on.
//! See docs/all-gens/HANDLERS.md.
//!
//! A mark names the source a function ports:
//! ```text
//! //= c3d93fd0 ability:intimidate.onStart
//! pub fn intimidate_start(b: &mut Battle, a: &Args) -> Val {
//! ```
//! The hash is of the source text (`gen-data.cjs --show`), so every generation and effect with that source gets the
//! function. build.rs collects the marks; there is no list to edit.

pub mod abilities;
pub mod conditions;
pub mod items;
pub mod moves;
pub mod rules;
pub mod util;

use crate::dex::HFn;

/// (source hash, function), sorted.
pub static REGISTRY: &[(u32, HFn)] = include!(concat!(env!("OUT_DIR"), "/registry.rs"));

pub fn find(hash: u32) -> Option<HFn> {
    REGISTRY.binary_search_by_key(&hash, |x| x.0).ok().map(|i| REGISTRY[i].1)
}

/// What most handler files need.
pub mod prelude {
    pub use crate::add;
    pub use crate::battle::Battle;
    pub use crate::dex::{Args, Cat, Et, HitFx, Multihit, mp};
    pub use crate::ids::{ab, cn, ev, it, mf, mv};
    pub use crate::state::*;
    pub use crate::val::*;
    pub use super::util::*;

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
