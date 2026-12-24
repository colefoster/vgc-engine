//! Handlers on items, and on their conditions: B.

use super::super::prelude::*;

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
