//! Handlers on abilities, and on their conditions: H.

use super::super::prelude::*;
use crate::ids::sp;

//= 650b032e ability:healer.onResidual
pub fn healer_residual(b: &mut Battle, a: &Args) -> Val {
    for q in b.allies(b.p(a.target).side, false) {
        if q != a.target && b.p(q).status != 0 && b.random_chance(3.0, 10) {
            add!(b, "|-activate|{}|ability: Healer", b.nm(a.target));
            b.cure_status(q, false);
        }
    }
    Val::U
}
//= f90a79de ability:heavymetal.onModifyWeight
pub fn heavymetal_modify_weight(_: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() * 2.0)
}
//= 5266f183 ability:hustle.onSourceModifyAccuracy
pub fn hustle_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Physical && matches!(a.relay, Val::N(_)) { b.chain_modify(3277.0, 4096.0) } else { Val::U }
}
//= e81cf420 ability:hydration.onResidual
pub fn hydration_residual(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 && (weather_on(b, a.target, cn::RAINDANCE) || weather_on(b, a.target, cn::PRIMORDIALSEA)) {
        add!(b, "|-activate|{}|ability: Hydration", b.nm(a.target));
        b.cure_status(a.target, false);
    }
    Val::U
}
//= 7d6d1dd4 ability:hustle.onModifyAtk
pub fn hustle_modify_atk(_: &mut Battle, a: &Args) -> Val {
    Val::N(modify(a.relay.n0(), 1.5))
}
//= 6c77583a ability:hustle.onSourceModifyAccuracy
pub fn hustle_modify_accuracy_g4(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Physical && matches!(a.relay, Val::N(_)) { b.chain_modify(0.8, 1.0) } else { Val::U }
}
//= ff213b8b ability:heatproof.onDamage
pub fn heatproof_damage(_: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::BRN) { Val::N(a.relay.n0() / 2.0) } else { Val::U }
}
//= 0de09925 ability:heatproof.onSourceBasePower
pub fn heatproof_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= 9f2ad768 ability:hungerswitch.onResidual
pub fn hungerswitch_residual(b: &mut Battle, a: &Args) -> Val {
    if b.species(a.target).base_id == sp::MORPEKO {
        let to = if b.p(a.target).species == sp::MORPEKO { sp::MORPEKOHANGRY } else { sp::MORPEKO };
        b.forme_change(a.target, to, Fx::NONE, false, "");
    }
    Val::U
}
