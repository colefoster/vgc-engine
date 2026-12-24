//! Handlers on abilities, and on their conditions: F.

use super::super::prelude::*;
use crate::ids::sp;

//= 2e42d40f ability:flamebody.onDamagingHit
pub fn flamebody_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) && b.random_chance(3.0, 10) {
        b.try_set_status(a.source, cn::BRN, a.target, Fx::NONE);
    }
    Val::U
}
//= 8b2820d7 ability:flashfire.onTryHit
pub fn flashfire_try_hit(b: &mut Battle, a: &Args) -> Val {
    if a.target == a.source || b.mt(a) != ty::FIRE {
        return Val::U;
    }
    b.mm(a.fx.m).acc = None;
    if !b.add_volatile(a.target, cn::FLASHFIRE, NONE, Fx::NONE).truthy() {
        add!(b, "|-immune|{}|[from] ability: Flash Fire", b.nm(a.target));
    }
    Val::Null
}
//= 8c69574e condition:flashfire.onModifyAtk
//= fb2a14e4 condition:flashfire.onModifySpA
pub fn flashfire_boost(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE && b.has_ability(a.target, ab::FLASHFIRE) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= d7852488 ability:flashfire.onTryHit
pub fn flashfire_try_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if a.target == a.source || b.mt(a) != ty::FIRE || b.p(a.target).status == cn::FRZ {
        return Val::U;
    }
    if !b.add_volatile(a.target, cn::FLASHFIRE, NONE, Fx::NONE).truthy() {
        add!(b, "|-immune|{}|[from] ability: Flash Fire", b.nm(a.target));
    }
    Val::Null
}
//= 9993cc07 ability:flashfire.onEnd
pub fn flashfire_ability_end(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::FLASHFIRE);
    Val::U
}
//= 6b72b63a condition:flashfire.onStart
pub fn flashfire_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|ability: Flash Fire", b.nm(a.target));
    Val::U
}
//= 51f65f21 condition:flashfire.onEnd
pub fn flashfire_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|ability: Flash Fire|[silent]", b.nm(a.target));
    Val::U
}
//= 664ccbdc condition:flashfire.onModifyDamagePhase1
pub fn flashfire_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= e747e277 ability:flowergift.onStart
pub fn weather_forme_start(b: &mut Battle, a: &Args) -> Val {
    b.single(ev::WEATHER_CHANGE, crate::dex::pre::ON, b.effect.e, b.state, a.target, NONE, Fx::NONE, Val::U);
    Val::U
}
//= 079c0675 ability:flowergift.onWeatherChange
pub fn flowergift_weather_change(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = b.p(p);
    if !k.is_active || b.base_base(p) != sp::CHERRIM || k.transformed || k.hp == 0 {
        return Val::U;
    }
    let sunny = k.species == sp::CHERRIMSUNSHINE;
    let sun = matches!(b.weather_of(p), cn::SUNNYDAY | cn::DESOLATELAND);
    if sun != sunny {
        b.forme_change(p, if sun { sp::CHERRIMSUNSHINE } else { sp::CHERRIM }, b.effect, false, "[msg]");
    }
    Val::U
}
//= 37f8cdb1 ability:flowergift.onAllyModifyAtk
//= e8dce1e4 ability:flowergift.onAllyModifySpD
pub fn flowergift_boost(b: &mut Battle, a: &Args) -> Val {
    if b.base_base(b.st().target) == sp::CHERRIM && matches!(b.weather_of(a.target), cn::SUNNYDAY | cn::DESOLATELAND) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 59b2e636 ability:flowergift.onAllyModifyAtk
//= 7c77e25c ability:flowergift.onAllyModifySpD
pub fn flowergift_boost_g4(b: &mut Battle, _: &Args) -> Val {
    if b.effective_weather() == cn::SUNNYDAY { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 613d6b2d ability:forecast.onWeatherChange
pub fn forecast_weather_change(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.base_base(p) != sp::CASTFORM || b.p(p).transformed {
        return Val::U;
    }
    let to = match b.weather_of(p) {
        cn::SUNNYDAY | cn::DESOLATELAND => sp::CASTFORMSUNNY,
        cn::RAINDANCE | cn::PRIMORDIALSEA => sp::CASTFORMRAINY,
        cn::HAIL => sp::CASTFORMSNOWY,
        _ => sp::CASTFORM,
    };
    if b.p(p).is_active && b.p(p).species != to {
        b.forme_change(p, to, b.effect, false, "[msg]");
    }
    Val::U
}
