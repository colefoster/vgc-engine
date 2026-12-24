//! Handlers on items, and on their conditions: S.

use super::super::prelude::*;

//= 8de95f03 item:sitrusberry.onEat
pub fn sitrusberry_eat(b: &mut Battle, a: &Args) -> Val {
    b.heal_t(b.base_maxhp(a.target) / 4.0);
    Val::U
}
//= ba022485 item:shucaberry.onSourceModifyDamage
/// `onSourceModifyDamage(damage, source, target, move)`: `a.target` attacks, `a.source` holds the berry.
pub fn shucaberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    if b.mt(a) != ty::GROUND || b.hit_data(a, t).type_mod <= 0 {
        return Val::U;
    }
    let k = b.m(a.fx.m);
    if b.has_vol(t, cn::SUBSTITUTE) && !k.flag(mf::BYPASSSUB) && !(k.infiltrates && b.gen_ >= 6) {
        return Val::U;
    }
    if !b.eat_item(t, false, NONE, Fx::NONE) {
        return Val::U;
    }
    add!(b, "|-enditem|{}|{}|[weaken]", b.nm(t), b.name(b.effect.e));
    b.chain_modify(0.5, 1.0)
}
//= 32005b2d item:stickybarb.onResidual
pub fn eighth_residual(b: &mut Battle, a: &Args) -> Val {
    b.dmg(b.base_maxhp(a.target) / 8.0);
    Val::U
}

//= 8035ebe5 item:stick.onModifyCritRatio
pub fn stick_modify_crit_ratio_g2(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species == crate::ids::sp::FARFETCHD { Val::N(3.0) } else { Val::U }
}
