//! Handlers on abilities, and on their conditions: M.

use super::super::prelude::*;

//= 285dd014 ability:magicguard.onDamage
pub fn magicguard_damage(b: &mut Battle, a: &Args) -> Val {
    if b.is_move(a.fx) { Val::U } else { Val::F }
}
//= 046e6dab ability:magicguard.onSetStatus
pub fn magicguard_set_status(_: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::TOXICSPIKES) || a.fx.e == Eff::mv(mv::TOXICSPIKES) { Val::F } else { Val::U }
}
