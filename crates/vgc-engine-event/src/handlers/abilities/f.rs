//! Handlers on abilities, and on their conditions: F.

use super::super::prelude::*;
use crate::ids::sp;

//= 1aee3966 ability:fairyaura.onAnyBasePower
pub fn fairyaura_base_power(b: &mut Battle, a: &Args) -> Val {
    super::d::aura_base_power(b, a, ty::FAIRY)
}
//= 4f1038c3 ability:fairyaura.onStart
pub fn fairyaura_start(b: &mut Battle, a: &Args) -> Val {
    super::d::aura_start(b, a)
}
//= d43c7612 ability:filter.onSourceModifyDamage
/// `onSourceModifyDamage(damage, source, target, move)`: `a.source` is hit.
pub fn filter_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.hit_data(a, a.source).type_mod > 0 { b.chain_modify(0.75, 1.0) } else { Val::U }
}
//= 2e42d40f ability:flamebody.onDamagingHit
pub fn flamebody_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) && b.random_chance(3.0, 10) {
        b.try_set_status(a.source, cn::BRN, a.target, Fx::NONE);
    }
    Val::U
}
//= ef8ca090 ability:flamebody.onDamagingHit
pub fn flamebody_damaging_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) && b.random_chance(3.0, 10) {
        b.try_set_status(a.source, cn::BRN, a.target, Fx::NONE);
    }
    Val::U
}
//= 5a366b95 ability:flamebody.onDamagingHit
pub fn flamebody_damaging_hit_g3(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) && b.random_chance(1.0, 3) {
        b.try_set_status(a.source, cn::BRN, a.target, Fx::NONE);
    }
    Val::U
}
//= 08bd9326 ability:flareboost.onBasePower
pub fn flareboost_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status == cn::BRN && b.mc(a) == Cat::Special { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 9993cc07 ability:flashfire.onEnd
pub fn flashfire_ability_end(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::FLASHFIRE);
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
//= a8da3921 ability:flashfire.onTryHit
pub fn flashfire_try_hit_g3(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    if t != a.source && b.mt(a) == ty::FIRE && b.m(a.fx.m).id == mv::WILLOWISP {
        if b.has_type(t, ty::FIRE) || b.p(t).status != 0 || b.has_vol(t, cn::SUBSTITUTE) {
            return Val::U;
        }
    }
    flashfire_try_hit_g4(b, a)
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
//= 94eae6ee ability:flowerveil.onAllySetStatus
pub fn flowerveil_set_status(b: &mut Battle, a: &Args) -> Val {
    if !b.has_type(a.target, ty::GRASS) || !is_poke(a.source) || a.target == a.source || a.fx.is_none() || a.fx.e.slug() == "yawn" {
        return Val::U;
    }
    if a.fx.e == Eff::ab(ab::SYNCHRONIZE) || (b.is_move(a.fx) && !has_secondaries(b, a)) {
        flowerveil_line(b, a);
    }
    Val::Null
}
//= ed614499 ability:flowerveil.onAllyTryAddVolatile
pub fn flowerveil_try_add_volatile(b: &mut Battle, a: &Args) -> Val {
    if b.has_type(a.target, ty::GRASS) && a.relay == Val::E(Eff::cn(cn::YAWN)) {
        flowerveil_line(b, a);
        return Val::Null;
    }
    Val::U
}
//= b4eff4c7 ability:flowerveil.onAllyTryBoost
pub fn flowerveil_try_boost(b: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    if a.target == a.source || !b.has_type(a.target, ty::GRASS) || !x.iter().any(|(_, v)| v < 0) {
        return Val::U;
    }
    x.iter().filter(|e| e.1 < 0).for_each(|(s, _)| x.delete(s));
    if !has_secondaries(b, a) {
        flowerveil_line(b, a);
    }
    Val::B(x)
}
//= fa664ce2 ability:fluffy.onSourceModifyDamage
pub fn fluffy_modify_damage(b: &mut Battle, a: &Args) -> Val {
    let mut x = 1.0;
    if b.mt(a) == ty::FIRE {
        x *= 2.0;
    }
    if b.m(a.fx.m).flag(mf::CONTACT) {
        x /= 2.0;
    }
    b.chain_modify(x, 1.0)
}
/// The foes' strongest move by its listed power, one of the ties at random: (move, its user).
fn forewarn(b: &mut Battle, p: P, ohko: u16, one_is_80: bool) -> Option<(u16, P)> {
    let (mut l, mut n, mut most) = ([(0, NONE); 8], 0, 1);
    for t in b.foes(p, false) {
        for s in b.p(t).slots() {
            let d = b.md(s.id);
            let mut bp = if d.is(mp::OHKO) { ohko } else { d.bp };
            if matches!(s.id, mv::COUNTER | mv::METALBURST | mv::MIRRORCOAT) {
                bp = 120;
            }
            // `moves.get('Hidden Power Fire')`, the name Transform gives a copy, lists a power in gens 4 and 5 too.
            if s.id == mv::HIDDENPOWER && b.gen_ <= 5 && b.p(t).transformed {
                bp = 70;
            }
            if (bp == 1 && one_is_80) || (bp == 0 && d.cat != Cat::Status) {
                bp = 80;
            }
            if bp > most {
                (n, most) = (0, bp);
            }
            if bp == most {
                l[n] = (s.id, t);
                n += 1;
            }
        }
    }
    (n > 0).then(|| l[b.prng.random(n as u32) as usize])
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
        cn::HAIL | cn::SNOWSCAPE => sp::CASTFORMSNOWY,
        _ => sp::CASTFORM,
    };
    if b.p(p).is_active && b.p(p).species != to {
        b.forme_change(p, to, b.effect, false, "[msg]");
    }
    Val::U
}
//= e31314be ability:forewarn.onStart
pub fn forewarn_start(b: &mut Battle, a: &Args) -> Val {
    if let Some((m, t)) = forewarn(b, a.target, 150, true) {
        add!(b, "|-activate|{}|ability: Forewarn|{}|[of] {}", b.nm(a.target), b.slot_name(t, m), b.nm(t));
    }
    Val::U
}
//= f583c45e ability:forewarn.onStart
pub fn forewarn_start_g4(b: &mut Battle, a: &Args) -> Val {
    if let Some((m, t)) = forewarn(b, a.target, 160, false) {
        add!(b, "|-activate|{}|ability: Forewarn|{}", b.nm(a.target), b.slot_name(t, m));
    }
    Val::U
}
//= f4067f39 ability:friendguard.onAnyModifyDamage
pub fn friendguard_modify_damage(b: &mut Battle, a: &Args) -> Val {
    let me = b.st().target;
    if a.source != me && b.is_ally(a.source, me) { b.chain_modify(0.75, 1.0) } else { Val::U }
}
//= 7bd915e4 ability:frisk.onStart
pub fn frisk_start(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        let i = b.p(t).item;
        if i != 0 {
            add!(b, "|-item|{}|{}|[from] ability: Frisk|[of] {}", b.nm(t), b.name(Eff::it(i)), b.nm(a.target));
        }
    }
    Val::U
}
//= 02d2d34a ability:frisk.onStart
pub fn frisk_start_g5(b: &mut Battle, a: &Args) -> Val {
    let l = b.foes(a.target, false);
    if l.n == 0 {
        return Val::U;
    }
    let t = l.v[b.prng.random(l.n as u32) as usize];
    let i = b.p(t).item;
    if i != 0 {
        add!(b, "|-item||{}|[from] ability: Frisk|[of] {}", b.name(Eff::it(i)), b.nm(a.target));
    }
    Val::U
}
//= 34a508df ability:fullmetalbody.onTryBoost
pub fn fullmetalbody_try_boost(b: &mut Battle, a: &Args) -> Val {
    stat_guard(b, a, None, true, "Full Metal Body")
}
//= d0464b11 ability:furcoat.onModifyDef
pub fn furcoat_modify_def(b: &mut Battle, _: &Args) -> Val {
    b.chain_modify(2.0, 1.0)
}
//= 51f65f21 condition:flashfire.onEnd
pub fn flashfire_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|ability: Flash Fire|[silent]", b.nm(a.target));
    Val::U
}
//= 8c69574e condition:flashfire.onModifyAtk
//= fb2a14e4 condition:flashfire.onModifySpA
pub fn flashfire_boost(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE && b.has_ability(a.target, ab::FLASHFIRE) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 664ccbdc condition:flashfire.onModifyDamagePhase1
pub fn flashfire_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 6b72b63a condition:flashfire.onStart
pub fn flashfire_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|ability: Flash Fire", b.nm(a.target));
    Val::U
}
fn flowerveil_line(b: &mut Battle, a: &Args) {
    add!(b, "|-block|{}|ability: Flower Veil|[of] {}", b.nm(a.target), b.nm(b.st().target));
}
//= db5c4687 ability:firemane.onModifyAtk
//= 17f20643 ability:firemane.onModifySpA
//= 5938233f condition:flashfire.onModifyAtk
//= 0918c936 condition:flashfire.onModifySpA
pub fn firemane_modify(b: &mut Battle, a: &Args) -> Val {
    of_type(b, a, ty::FIRE, 1.5, 1.0)
}
