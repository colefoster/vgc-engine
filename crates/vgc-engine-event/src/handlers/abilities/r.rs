//! Handlers on abilities, and on their conditions: R.

use super::super::prelude::*;

//= 3921b7e7 ability:raindish.onWeather
pub fn raindish_weather(b: &mut Battle, a: &Args) -> Val {
    let w = a.fx.e.id();
    if matches!(w, cn::RAINDANCE | cn::PRIMORDIALSEA) && weather_on(b, a.target, w) {
        b.heal_t(b.base_maxhp(a.target) / 16.0);
    }
    Val::U
}
//= f44901bf ability:raindish.onResidual
pub fn raindish_residual_g3(b: &mut Battle, a: &Args) -> Val {
    if weather_on(b, a.target, cn::RAINDANCE) || weather_on(b, a.target, cn::PRIMORDIALSEA) {
        b.heal_t(b.base_maxhp(a.target) / 16.0);
    }
    Val::U
}
fn faster(b: &mut Battle) -> Val {
    b.boost(Boosts::of(&[(SPE, 1)]), NONE, NONE, Fx::NONE, false, false);
    Val::U
}
//= 4dadf6a0 ability:rattled.onDamagingHit
pub fn rattled_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.mt(a), ty::DARK | ty::BUG | ty::GHOST) { faster(b) } else { Val::U }
}
//= 4cd82cc0 ability:rattled.onAfterBoost
pub fn rattled_after_boost(b: &mut Battle, a: &Args) -> Val {
    let atk = if let Val::B(x) = a.relay { x.get(ATK).unwrap_or(0) } else { 0 };
    if a.fx.e == Eff::ab(ab::INTIMIDATE) && atk != 0 { faster(b) } else { Val::U }
}
//= 75126d85 ability:rebound.onTryHit
pub fn rebound_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.p(b.st().target).active_turns != 0 { Val::U } else { super::m::magicbounce_try_hit(b, a) }
}
//= ed40c194 ability:rebound.onAllyTryHitSide
pub fn rebound_try_hit_side(b: &mut Battle, a: &Args) -> Val {
    if b.p(b.st().target).active_turns != 0 { Val::U } else { super::m::magicbounce_try_hit_side(b, a) }
}
//= 48400b30 ability:rebound.onAllyTryHitSide
pub fn rebound_try_hit_side_g5(b: &mut Battle, a: &Args) -> Val {
    if b.p(b.st().target).active_turns != 0 { Val::U } else { super::m::magicbounce_try_hit_side_g5(b, a) }
}
//= 0ad3d1f6 ability:reckless.onBasePower
pub fn reckless_base_power(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if b.md(k.id).recoil.is_some() || k.is(mp::HAS_CRASH_DAMAGE) { b.chain_modify(4915.0, 4096.0) } else { Val::U }
}
//= c89359c6 ability:refrigerate.onModifyType
pub fn refrigerate_modify_type(b: &mut Battle, a: &Args) -> Val {
    super::p::normal_becomes(b, a, ty::ICE)
}
//= 1a612c7e ability:regenerator.onSwitchOut
pub fn regenerator_switch_out(b: &mut Battle, a: &Args) -> Val {
    b.heal_hp(a.target, b.base_maxhp(a.target) / 3.0);
    Val::U
}
fn is_berry(b: &Battle, e: Eff) -> bool {
    e.kind() == Kind::Item && b.dex.items[e.id() as usize].is_berry
}
//= fdfe591a ability:ripen.onTryHeal
pub fn ripen_try_heal(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::it(it::BERRYJUICE) || a.fx.e == Eff::it(it::LEFTOVERS) {
        add!(b, "|-activate|{}|ability: Ripen", b.nm(a.target));
    }
    if is_berry(b, a.fx.e) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 764cab3d ability:ripen.onChangeBoost
pub fn ripen_change_boost(b: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    if !is_berry(b, a.fx.e) {
        return Val::U;
    }
    x.iter().for_each(|(s, v)| x.set(s, v * 2));
    Val::B(x)
}
/// `abilityState.berryWeaken` is `d[0]`.
//= 767e38ae ability:ripen.onSourceModifyDamage
pub fn ripen_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if std::mem::take(&mut b.pm(a.source).ability_state.d[0]) != 0 { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= 9be1d575 ability:ripen.onTryEatItem
pub fn ripen_try_eat_item(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|ability: Ripen", b.nm(a.target));
    Val::U
}
//= 44fc00fe ability:ripen.onEatItem
pub fn ripen_eat_item(b: &mut Battle, a: &Args) -> Val {
    const WEAKEN: [u16; 18] = [
        it::BABIRIBERRY, it::CHARTIBERRY, it::CHILANBERRY, it::CHOPLEBERRY, it::COBABERRY, it::COLBURBERRY, it::HABANBERRY, it::KASIBBERRY,
        it::KEBIABERRY, it::OCCABERRY, it::PASSHOBERRY, it::PAYAPABERRY, it::RINDOBERRY, it::ROSELIBERRY, it::SHUCABERRY, it::TANGABERRY,
        it::WACANBERRY, it::YACHEBERRY,
    ];
    let Val::E(i) = a.relay else { return Val::U };
    b.pm(a.target).ability_state.d[0] = WEAKEN.contains(&i.id()) as i16;
    Val::U
}
//= d69401af ability:rivalry.onBasePower
pub fn rivalry_base_power(b: &mut Battle, a: &Args) -> Val {
    use crate::dex::Gender;
    let (x, y) = (b.p(a.target).gender, b.p(a.source).gender);
    if x == Gender::None || y == Gender::None {
        return Val::U;
    }
    b.chain_modify(if x == y { 1.25 } else { 0.75 }, 1.0)
}
//= 7ef556b7 ability:rockhead.onDamage
pub fn rockhead_damage(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e != Eff::cn(cn::RECOIL) {
        return Val::U;
    }
    if b.active_move == NOMV {
        b.stop("Battle.activeMove is null: ability:rockhead.onDamage");
        return Val::U;
    }
    if b.m(b.active_move).id != mv::STRUGGLE { Val::Null } else { Val::U }
}
fn rough(b: &mut Battle, a: &Args, part: f64) -> Val {
    if touched(b, a) {
        b.damage(b.base_maxhp(a.source) / part, a.source, a.target, Fx::NONE);
    }
    Val::U
}
//= d56c7259 ability:roughskin.onDamagingHit
pub fn roughskin_damaging_hit_g4(b: &mut Battle, a: &Args) -> Val {
    rough(b, a, 8.0)
}
//= 2b7fe66b ability:roughskin.onDamagingHit
pub fn roughskin_damaging_hit_g3(b: &mut Battle, a: &Args) -> Val {
    rough(b, a, 16.0)
}
//= 0fbdddcf ability:regenerator.onSwitchOut
pub fn regenerator_switch_out_champions(b: &mut Battle, a: &Args) -> Val {
    if b.heal_hp(a.target, b.base_maxhp(a.target) / 3.0).is_some_and(|n| n != 0) {
        b.add_hp("|-heal", a.target, "|[from] ability: Regenerator|[silent]");
    }
    Val::U
}
//= 6e4c33a2 ability:rockypayload.onModifyAtk
//= d22ec2ac ability:rockypayload.onModifySpA
pub fn rockypayload_modify(b: &mut Battle, a: &Args) -> Val {
    of_type(b, a, ty::ROCK, 1.5, 1.0)
}
