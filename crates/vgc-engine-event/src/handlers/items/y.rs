//! Handlers on items, and on their conditions: Y.

use super::super::prelude::*;

//= 01eadf40 item:yacheberry.onSourceModifyDamage
pub fn yacheberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::ICE)
}
