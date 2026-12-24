//! Handlers on items, and on their conditions: B.

use super::super::prelude::*;
use crate::ids::sp;

//= 9d1cca24 item:blacksludge.onResidual
pub fn blacksludge_residual(b: &mut Battle, a: &Args) -> Val {
    let hp = b.base_maxhp(a.target);
    if b.has_type(a.target, ty::POISON) {
        b.heal_t(hp / 16.0);
    } else {
        b.dmg(hp / 8.0);
    }
    Val::U
}
//= e8c92691 item:babiriberry.onEat
pub fn eat_nothing(_: &mut Battle, _: &Args) -> Val {
    Val::U
}
//= 91743acf item:blueorb.onSwitchIn
pub fn blueorb_switch_in(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.is_active && k.base_species == sp::KYOGRE && !k.transformed {
        b.forme_change(a.target, sp::KYOGREPRIMAL, b.effect, true, "");
    }
    Val::U
}
//= a6eb2ac7 item:blueorb.onTakeItem
pub fn blueorb_take_item(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.base_base(a.target) != sp::KYOGRE)
}
