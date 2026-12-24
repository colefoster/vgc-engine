//! Handlers on moves, and on the conditions Showdown defines with them: H.

#[allow(unused_imports)]
use super::super::prelude::*;

//= 61663fcc move:hiddenpower.onModifyType
pub fn hiddenpower_modify_type(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).ty = b.p(a.target).hp_type;
    Val::U
}
//= a0b962de move:hiddenpower.basePowerCallback
pub fn hiddenpower_base_power_g5(b: &mut Battle, a: &Args) -> Val {
    Val::N(b.p(a.target).hp_power as f64)
}
//= ec11d102 move:hiddenpower.onModifyMove
pub fn hiddenpower_modify_move_g3(b: &mut Battle, a: &Args) -> Val {
    let t = b.p(a.target).hp_type;
    let special = matches!(t, ty::FIRE | ty::WATER | ty::GRASS | ty::ICE | ty::ELECTRIC | ty::DARK | ty::PSYCHIC | ty::DRAGON);
    let k = b.mm(a.fx.m);
    k.ty = t;
    k.cat = if special { Cat::Special } else { Cat::Physical };
    Val::U
}
