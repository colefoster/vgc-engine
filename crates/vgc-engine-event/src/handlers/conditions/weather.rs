//! Handlers on the weathers.

use super::super::prelude::*;

//= 099b8b70 condition:raindance.durationCallback
pub fn raindance_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.target, it::DAMPROCK)
}
//= 1301688c condition:sunnyday.durationCallback
pub fn sunnyday_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.target, it::HEATROCK)
}
//= 8d39568a condition:sandstorm.durationCallback
pub fn sandstorm_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.target, it::SMOOTHROCK)
}
//= bfd24aed condition:hail.durationCallback
pub fn hail_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.target, it::ICYROCK)
}
//= 2974903c condition:raindance.onWeatherModifyDamage
pub fn raindance_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if !weather_on(b, a.source, cn::RAINDANCE) {
        return Val::U;
    }
    match b.mt(a) {
        ty::WATER => b.chain_modify(1.5, 1.0),
        ty::FIRE => b.chain_modify(0.5, 1.0),
        _ => Val::U,
    }
}
//= 24d960f0 condition:sunnyday.onWeatherModifyDamage
pub fn sunnyday_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).id == mv::HYDROSTEAM && weather_on(b, a.target, cn::SUNNYDAY) {
        return b.chain_modify(1.5, 1.0);
    }
    if !weather_on(b, a.source, cn::SUNNYDAY) {
        return Val::U;
    }
    match b.mt(a) {
        ty::FIRE => b.chain_modify(1.5, 1.0),
        ty::WATER => b.chain_modify(0.5, 1.0),
        _ => Val::U,
    }
}
//= f53f7ae8 condition:raindance.onFieldStart
//= bcedefce condition:sunnyday.onFieldStart
//= 17f20811 condition:sandstorm.onFieldStart
//= c73e915d condition:hail.onFieldStart
pub fn weather_start(b: &mut Battle, a: &Args) -> Val {
    if b.et(a.fx.e) == Et::Ability && b.gen_ <= 5 {
        b.stm().duration = 0;
    }
    let s = by_ability(b, a);
    add!(b, "|-weather|{}{s}", weather_name(b));
    Val::U
}
//= 507a8c4c condition:raindance.onFieldResidual
//= dc752b4b condition:sunnyday.onFieldResidual
//= 5eeef6f6 condition:sandstorm.onFieldResidual
//= 43d16023 condition:hail.onFieldResidual
pub fn weather_residual(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-weather|{}|[upkeep]", weather_name(b));
    let w = b.effect.e.id();
    if matches!(w, cn::RAINDANCE | cn::SUNNYDAY) || b.effective_weather() == w {
        b.each_event(ev::WEATHER, Fx::NONE, Val::U);
    }
    Val::U
}
//= ccb4ca56 condition:raindance.onFieldEnd
pub fn weather_end(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-weather|none");
    Val::U
}
//= ddd38cab condition:sandstorm.onWeather
pub fn sixteenth_weather(b: &mut Battle, a: &Args) -> Val {
    b.dmg(b.base_maxhp(a.target) / 16.0);
    Val::U
}
//= db350d4f condition:sunnyday.onImmunity
pub fn sunnyday_immunity(b: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::FRZ)) && weather_on(b, a.target, cn::SUNNYDAY) { Val::F } else { Val::U }
}
//= c1a6d90c condition:sandstorm.onModifySpD
pub fn sandstorm_modify_spd(b: &mut Battle, a: &Args) -> Val {
    if b.has_type(a.target, ty::ROCK) && weather_on(b, a.target, cn::SANDSTORM) { Val::N(modify(a.relay.n0(), 1.5)) } else { Val::U }
}

//= 458ba78e condition:sandstorm.onWeather
pub fn eighth_weather_g2(b: &mut Battle, a: &Args) -> Val {
    b.dmg(b.base_maxhp(a.target) / 8.0);
    Val::U
}
