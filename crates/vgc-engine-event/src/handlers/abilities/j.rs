//! Handlers on abilities, and on their conditions: J.

use super::super::prelude::*;

//= fb344b1d ability:justified.onDamagingHit
pub fn justified_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::DARK {
        b.boost(Boosts::of(&[(ATK, 1)]), NONE, NONE, Fx::NONE, false, false);
    }
    Val::U
}
