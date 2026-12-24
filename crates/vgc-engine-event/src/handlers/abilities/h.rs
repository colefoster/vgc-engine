//! Handlers on abilities, and on their conditions: H.

use super::super::prelude::*;
use crate::ids::sp;

//= f9eb2156 ability:harvest.onResidual
pub fn harvest_residual(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if matches!(b.effective_weather(), cn::SUNNYDAY | cn::DESOLATELAND) || b.random_chance(1.0, 2) {
        let k = b.p(p);
        let last = k.last_item;
        if k.hp != 0 && k.item == 0 && b.dex.items[last as usize].is_berry {
            b.set_item(p, last, NONE, Fx::NONE);
            b.pm(p).last_item = 0;
            add!(b, "|-item|{}|{}|[from] ability: Harvest", b.nm(p), b.name(Eff::it(b.p(p).item)));
        }
    }
    Val::U
}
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
//= ff213b8b ability:heatproof.onDamage
pub fn heatproof_damage(_: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::BRN) { Val::N(a.relay.n0() / 2.0) } else { Val::U }
}
//= 0de09925 ability:heatproof.onSourceBasePower
pub fn heatproof_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= f90a79de ability:heavymetal.onModifyWeight
pub fn heavymetal_modify_weight(_: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() * 2.0)
}
//= 3a1094d8 ability:hugepower.onModifyAtk +1
pub fn hugepower_modify_atk(b: &mut Battle, _: &Args) -> Val {
    b.chain_modify(2.0, 1.0)
}
//= 9f2ad768 ability:hungerswitch.onResidual
pub fn hungerswitch_residual(b: &mut Battle, a: &Args) -> Val {
    if b.species(a.target).base_id == sp::MORPEKO {
        let to = if b.p(a.target).species == sp::MORPEKO { sp::MORPEKOHANGRY } else { sp::MORPEKO };
        b.forme_change(a.target, to, Fx::NONE, false, "");
    }
    Val::U
}
//= 7d6d1dd4 ability:hustle.onModifyAtk
pub fn hustle_modify_atk(_: &mut Battle, a: &Args) -> Val {
    Val::N(modify(a.relay.n0(), 1.5))
}
//= 5266f183 ability:hustle.onSourceModifyAccuracy
pub fn hustle_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Physical && matches!(a.relay, Val::N(_)) { b.chain_modify(3277.0, 4096.0) } else { Val::U }
}
//= 6c77583a ability:hustle.onSourceModifyAccuracy
pub fn hustle_modify_accuracy_g4(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Physical && matches!(a.relay, Val::N(_)) { b.chain_modify(0.8, 1.0) } else { Val::U }
}
//= 35674b08 ability:hustle.onSourceModifyAccuracy
pub fn hustle_modify_accuracy_g3(b: &mut Battle, a: &Args) -> Val {
    let physical = matches!(
        b.mt(a),
        ty::NORMAL | ty::FIGHTING | ty::FLYING | ty::POISON | ty::GROUND | ty::ROCK | ty::BUG | ty::GHOST | ty::STEEL
    );
    if physical && matches!(a.relay, Val::N(_)) { b.chain_modify(3277.0, 4096.0) } else { Val::U }
}
//= e81cf420 ability:hydration.onResidual
pub fn hydration_residual(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 && (weather_on(b, a.target, cn::RAINDANCE) || weather_on(b, a.target, cn::PRIMORDIALSEA)) {
        add!(b, "|-activate|{}|ability: Hydration", b.nm(a.target));
        b.cure_status(a.target, false);
    }
    Val::U
}
//= 1432f205 ability:hydration.onWeather
pub fn hydration_weather_g4(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::RAINDANCE) && b.p(a.target).status != 0 {
        add!(b, "|-activate|{}|ability: Hydration", b.nm(a.target));
        b.cure_status(a.target, false);
    }
    Val::U
}
//= 70695031 ability:hypercutter.onTryBoost
pub fn hypercutter_try_boost(b: &mut Battle, a: &Args) -> Val {
    stat_guard(b, a, Some(ATK), false, "Hyper Cutter")
}
//= 816a8c52 ability:hadronengine.onStart
pub fn hadronengine_start(b: &mut Battle, a: &Args) -> Val {
    if !b.set_terrain(cn::ELECTRICTERRAIN, NONE, Fx::NONE).truthy() && b.is_terrain(cn::ELECTRICTERRAIN) {
        add!(b, "|-activate|{}|ability: Hadron Engine", b.nm(a.target));
    }
    Val::U
}
//= 793d1464 ability:hadronengine.onModifySpA
pub fn hadronengine_modify_sp_a(b: &mut Battle, _: &Args) -> Val {
    if b.is_terrain(cn::ELECTRICTERRAIN) { b.chain_modify(5461.0, 4096.0) } else { Val::U }
}
//= 3d1a38fe ability:healer.onResidual
pub fn healer_residual_champions(b: &mut Battle, a: &Args) -> Val {
    for q in b.allies(b.p(a.target).side, false) {
        if q != a.target && b.p(q).status != 0 && b.random_chance(1.0, 2) {
            add!(b, "|-activate|{}|ability: Healer", b.nm(a.target));
            b.cure_status(q, false);
        }
    }
    Val::U
}
//= 8c447bed ability:heatproof.onSourceModifyAtk
//= b875fc77 ability:heatproof.onSourceModifySpA
pub fn heatproof_modify(b: &mut Battle, a: &Args) -> Val {
    of_type(b, a, ty::FIRE, 0.5, 1.0)
}
//= 0e84a507 ability:hospitality.onStart
pub fn hospitality_start(b: &mut Battle, a: &Args) -> Val {
    for q in b.allies(b.p(a.target).side, false) {
        if q != a.target {
            b.heal(b.base_maxhp(q) / 4.0, q, a.target, Fx::NONE);
        }
    }
    Val::U
}
