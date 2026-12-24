//! Handlers on items, and on their conditions: I.

use super::super::prelude::*;

//= 3e433fba item:icegem.onSourceTryPrimaryHit
pub fn icegem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::ICE)
}
//= 5d3e002e item:icicleplate.onBasePower item:nevermeltice.onBasePower
pub fn icicleplate_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::ICE)
}
//= c844d820 item:insectplate.onBasePower item:silverpowder.onBasePower
pub fn insectplate_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::BUG)
}
//= fee1341e item:ironplate.onBasePower item:metalcoat.onBasePower
pub fn ironplate_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::STEEL)
}
//= c42248f9 item:ironball.onEffectiveness
/// `onEffectiveness(typeMod, target, type, move)`
pub fn ironball_effectiveness(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    if !is_poke(t) || b.has_vol(t, cn::INGRAIN) || b.has_vol(t, cn::SMACKDOWN) || b.field.pseudo.get(cn::GRAVITY).is_some() {
        return Val::U;
    }
    if b.mt(a) == ty::GROUND && b.has_type(t, ty::FLYING) { Val::ZERO } else { Val::U }
}
//= 16d508e9 item:ironball.onModifySpe item:machobrace.onModifySpe item:poweranklet.onModifySpe item:powerband.onModifySpe item:powerbelt.onModifySpe item:powerbracer.onModifySpe item:powerlens.onModifySpe item:powerweight.onModifySpe
pub fn half_speed(b: &mut Battle, _: &Args) -> Val {
    b.chain_modify(0.5, 1.0)
}
//= e621e7b1 item:iapapaberry.onEat
pub fn iapapaberry_eat(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 3.0, DEF)
}
//= 7e8bd229 item:iapapaberry.onEat
pub fn iapapaberry_eat_g7(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 2.0, DEF)
}
//= 2e241b52 item:iapapaberry.onEat
pub fn iapapaberry_eat_g6(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 8.0, DEF)
}
