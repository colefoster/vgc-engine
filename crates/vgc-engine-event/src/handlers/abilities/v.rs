//! Handlers on abilities, and on their conditions: V.

use super::super::prelude::*;

//= 1da72da4 ability:voltabsorb.onTryHit
pub fn voltabsorb_try_hit(b: &mut Battle, a: &Args) -> Val {
    absorb(b, a, ty::ELECTRIC)
}
