//! Handlers on abilities, and on their conditions: W.

use super::super::prelude::*;

//= 9f0e6a5b ability:weakarmor.onDamagingHit
pub fn weakarmor_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Physical {
        b.boost(Boosts::of(&[(DEF, -1), (SPE, 1)]), a.target, a.target, Fx::NONE, false, false);
    }
    Val::U
}
//= e7b09765 ability:waterabsorb.onTryHit
pub fn waterabsorb_try_hit(b: &mut Battle, a: &Args) -> Val {
    absorb(b, a, ty::WATER)
}
