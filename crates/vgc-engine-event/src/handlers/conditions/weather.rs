//! Handlers on the weathers.

use super::super::prelude::*;

//= 1b51acf3 condition:deltastream.onEffectiveness
pub fn deltastream_effectiveness(b: &mut Battle, a: &Args) -> Val {
    if a.fx.m != NOMV && b.mc(a) != Cat::Status && a.source == TYPE0 + ty::FLYING && a.relay.n0() > 0.0 {
        add!(b, "|-fieldactivate|Delta Stream");
        return Val::ZERO;
    }
    Val::U
}
//= 71a340b7 condition:desolateland.onImmunity
pub fn desolateland_immunity(b: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::FRZ)) && weather_on(b, a.target, cn::DESOLATELAND) { Val::F } else { Val::U }
}
//= 64e1f4fc condition:desolateland.onTryMove
pub fn desolateland_try_move(b: &mut Battle, a: &Args) -> Val {
    suppress(b, a, ty::WATER, "Desolate Land")
}
//= 6e81e155 condition:desolateland.onWeatherModifyDamage
pub fn desolateland_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if weather_on(b, a.source, cn::DESOLATELAND) && b.mt(a) == ty::FIRE { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= bfd24aed condition:hail.durationCallback
pub fn hail_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.target, it::ICYROCK)
}
//= 09fdc71d condition:primordialsea.onFieldResidual
//= dd93168a condition:desolateland.onFieldResidual
//= 01caef7e condition:deltastream.onFieldResidual
pub fn strong_weather_residual(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-weather|{}|[upkeep]", weather_name(b));
    b.each_event(ev::WEATHER, Fx::NONE, Val::U);
    Val::U
}
fn suppress(b: &mut Battle, a: &Args, t: u8, by: &str) -> Val {
    if b.mt(a) != t || b.mc(a) == Cat::Status {
        return Val::U;
    }
    add!(b, "|-fail|{}|{}|[from] {by}", b.nm(a.target), b.name(a.fx.e));
    b.attr_last_move("[still]");
    Val::Null
}
//= 240a12a8 condition:primordialsea.onFieldStart
//= 61b00d92 condition:desolateland.onFieldStart
//= f0c39a31 condition:deltastream.onFieldStart
pub fn strong_weather_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-weather|{}|[from] ability: {}|[of] {}", weather_name(b), b.name(a.fx.e), b.nm(a.source));
    Val::U
}
//= 0de79064 condition:primordialsea.onTryMove
pub fn primordialsea_try_move(b: &mut Battle, a: &Args) -> Val {
    suppress(b, a, ty::FIRE, "Primordial Sea")
}
//= 73c01ac6 condition:primordialsea.onWeatherModifyDamage
pub fn primordialsea_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if weather_on(b, a.source, cn::PRIMORDIALSEA) && b.mt(a) == ty::WATER { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 099b8b70 condition:raindance.durationCallback
pub fn raindance_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.target, it::DAMPROCK)
}
//= ccb4ca56 condition:raindance.onFieldEnd
pub fn weather_end(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-weather|none");
    Val::U
}
//= 507a8c4c condition:raindance.onFieldResidual
//= dc752b4b condition:sunnyday.onFieldResidual
//= 5eeef6f6 condition:sandstorm.onFieldResidual
//= 43d16023 condition:hail.onFieldResidual
//= d83b476b condition:snowscape.onFieldResidual
pub fn weather_residual(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-weather|{}|[upkeep]", weather_name(b));
    let w = b.effect.e.id();
    if matches!(w, cn::RAINDANCE | cn::SUNNYDAY) || b.effective_weather() == w {
        b.each_event(ev::WEATHER, Fx::NONE, Val::U);
    }
    Val::U
}
//= f53f7ae8 condition:raindance.onFieldStart
//= bcedefce condition:sunnyday.onFieldStart
//= 17f20811 condition:sandstorm.onFieldStart
//= c73e915d condition:hail.onFieldStart
//= def8fc0c condition:snowscape.onFieldStart
pub fn weather_start(b: &mut Battle, a: &Args) -> Val {
    if b.et(a.fx.e) == Et::Ability && b.gen_ <= 5 {
        b.stm().duration = 0;
    }
    let s = by_ability(b, a);
    add!(b, "|-weather|{}{s}", weather_name(b));
    Val::U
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
//= 8d39568a condition:sandstorm.durationCallback
pub fn sandstorm_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.target, it::SMOOTHROCK)
}
//= c1a6d90c condition:sandstorm.onModifySpD
pub fn sandstorm_modify_spd(b: &mut Battle, a: &Args) -> Val {
    if b.has_type(a.target, ty::ROCK) && weather_on(b, a.target, cn::SANDSTORM) { Val::N(modify(a.relay.n0(), 1.5)) } else { Val::U }
}
//= ddd38cab condition:sandstorm.onWeather
pub fn sixteenth_weather(b: &mut Battle, a: &Args) -> Val {
    b.dmg(b.base_maxhp(a.target) / 16.0);
    Val::U
}
//= 458ba78e condition:sandstorm.onWeather
pub fn eighth_weather_g2(b: &mut Battle, a: &Args) -> Val {
    b.dmg(b.base_maxhp(a.target) / 8.0);
    Val::U
}
//= 1301688c condition:sunnyday.durationCallback
pub fn sunnyday_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.target, it::HEATROCK)
}
//= db350d4f condition:sunnyday.onImmunity
pub fn sunnyday_immunity(b: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::FRZ)) && weather_on(b, a.target, cn::SUNNYDAY) { Val::F } else { Val::U }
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
//= 72c1c953 condition:snowscape.onModifyDef
pub fn snowscape_modify_def(b: &mut Battle, a: &Args) -> Val {
    if b.has_type(a.target, ty::ICE) && weather_on(b, a.target, cn::SNOWSCAPE) { Val::N(modify(a.relay.n0(), 1.5)) } else { Val::U }
}
