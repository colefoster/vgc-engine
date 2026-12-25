//! Handlers on items, and on their conditions: T.

use super::super::prelude::*;
use crate::ids::sp;

//= 8a569e07 item:toxicorb.onResidual
pub fn toxicorb_residual(b: &mut Battle, a: &Args) -> Val {
    b.try_set_status(a.target, cn::TOX, a.target, Fx::NONE);
    Val::U
}
//= b2f858b2 item:tangaberry.onSourceModifyDamage
pub fn tangaberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::BUG)
}
//= 17050357 item:twistedspoon.onModifySpA
pub fn twistedspoon_modify_spa(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::PSYCHIC)
}
//= e3926032 item:thickclub.onModifyAtk
pub fn thickclub_modify_atk(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.base_base(a.target), sp::CUBONE | sp::MAROWAK) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 5b258d38 item:thickclub.onModifyAtk
pub fn thickclub_modify_atk_g4(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.p(a.target).species, sp::CUBONE | sp::MAROWAK) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= d7aa32ec item:throatspray.onAfterMoveSecondarySelf
pub fn throatspray_after_move_secondary_self(b: &mut Battle, a: &Args) -> Val {
    if a.fx.m != NOMV && b.m(a.fx.m).flag(mf::SOUND) {
        b.use_item(a.target, NONE, Fx::NONE);
    }
    Val::U
}
