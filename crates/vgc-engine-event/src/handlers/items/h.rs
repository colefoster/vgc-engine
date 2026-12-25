//! Handlers on items, and on their conditions: H.

use super::super::prelude::*;

//= d6c4cbc2 item:habanberry.onSourceModifyDamage
pub fn habanberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::DRAGON)
}
//= 3b8c1400 item:hardstone.onBasePower
pub fn hardstone_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::ROCK)
}
//= 40efe9b4 item:hardstone.onModifyAtk
pub fn hardstone_modify_atk(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::ROCK)
}
