//! Handlers on abilities, and on their conditions: S.

use super::super::prelude::*;

//= cc7b381f ability:serenegrace.onModifyMove
pub fn serenegrace_modify_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if k.id != mv::SECRETPOWER {
        if let Some(s) = k.secs.as_mut() {
            s.e.iter_mut().for_each(|x| x.chance *= 2);
        }
    }
    Val::U
}
//= e5238144 ability:sandforce.onBasePower
pub fn sandforce_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.effective_weather() == cn::SANDSTORM && matches!(b.mt(a), ty::ROCK | ty::GROUND | ty::STEEL) { b.chain_modify(5325.0, 4096.0) } else { Val::U }
}
//= d80a5c3d ability:sandveil.onModifyAccuracy
pub fn sandveil_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) && b.effective_weather() == cn::SANDSTORM { b.chain_modify(3277.0, 4096.0) } else { Val::U }
}
//= 52925a81 ability:steadfast.onFlinch
pub fn steadfast_flinch(b: &mut Battle, _: &Args) -> Val {
    b.boost(Boosts::of(&[(SPE, 1)]), NONE, NONE, Fx::NONE, false, false);
    Val::U
}
//= 601791a0 ability:sturdy.onDamage
pub fn sturdy_damage(b: &mut Battle, a: &Args) -> Val {
    if !would_ko(b, a) {
        return Val::U;
    }
    add!(b, "|-ability|{}|Sturdy", b.nm(a.target));
    Val::N(b.p(a.target).hp as f64 - 1.0)
}
//= 85967e2e ability:superluck.onModifyCritRatio
pub fn superluck_modify_crit_ratio(_: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() + 1.0)
}
//= 02203c3d ability:sandstream.onStart
pub fn sandstream_start(b: &mut Battle, _: &Args) -> Val {
    b.set_weather(cn::SANDSTORM, NONE, Fx::NONE);
    Val::U
}
//= ce6fe79b ability:sandforce.onImmunity
pub fn sandveil_immunity(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::SANDSTORM)) { Val::F } else { Val::U }
}
//= a2c7e76c ability:sandveil.onModifyAccuracy
pub fn sandveil_modify_accuracy_g4(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) && b.effective_weather() == cn::SANDSTORM { b.chain_modify(0.8, 1.0) } else { Val::U }
}
//= b6d971a4 ability:serenegrace.onModifyMove
pub fn serenegrace_modify_move_g4(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if k.id != mv::CHATTER {
        if let Some(s) = k.secs.as_mut() {
            s.e.iter_mut().for_each(|x| x.chance *= 2);
        }
    }
    Val::U
}
//= f489e189 ability:stall.onFractionalPriority
pub fn stall_fractional_priority(_: &mut Battle, a: &Args) -> Val {
    if a.relay.n0() >= 0.0 { Val::N(-0.1) } else { Val::U }
}
//= 8b3d85eb ability:sturdy.onTryHit
pub fn sturdy_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).is(mp::OHKO) {
        add!(b, "|-immune|{}|[from] ability: Sturdy", b.nm(a.target));
        return Val::Null;
    }
    Val::U
}
