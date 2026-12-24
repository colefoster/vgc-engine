//! Handlers on abilities, and on their conditions: I.

use super::super::prelude::*;
use crate::ids::sp;

//= 3e809eba ability:ironbarbs.onDamagingHit
pub fn roughskin_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::CONTACT) {
        let mut v = [Val::N(b.base_maxhp(a.source) / 8.0)];
        b.spread_damage(&mut v, &[a.source], a.target, b.effect, true);
    }
    Val::U
}
//= c3d93fd0 ability:intimidate.onStart
pub fn intimidate_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let foes = b.foes(p, false);
    if foes.n > 0 {
        add!(b, "|-ability|{}|Intimidate|boost", b.nm(p));
    }
    for t in foes {
        if b.has_vol(t, cn::SUBSTITUTE) {
            add!(b, "|-immune|{}", b.nm(t));
        } else {
            b.boost(Boosts::of(&[(ATK, -1)]), t, p, Fx::NONE, true, false);
        }
    }
    Val::U
}
//= 0c98043f ability:ironfist.onBasePower
pub fn ironfist_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PUNCH) { b.chain_modify(4915.0, 4096.0) } else { Val::U }
}
//= cf5b302a ability:intimidate.onStart
pub fn intimidate_start_g4(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let uturned = |b: &Battle, t: P| b.vol(t, cn::SUBSTITUTEBROKEN).is_some_and(|s| s.mv == mv::UTURN);
    if !b.foes(p, false).into_iter().any(|t| !b.has_vol(t, cn::SUBSTITUTE) && !uturned(b, t)) {
        let s = b.p(p).side;
        b.hint("In Gen 4, Intimidate does not activate if every target has a Substitute (or the Substitute was just broken by U-turn).", false, s);
        return Val::U;
    }
    add!(b, "|-ability|{}|Intimidate|boost", b.nm(p));
    for t in b.foes(p, false) {
        if b.has_vol(t, cn::SUBSTITUTE) {
            add!(b, "|-immune|{}", b.nm(t));
        } else if uturned(b, t) {
            b.hint("In Gen 4, if U-turn breaks Substitute the incoming Intimidate does nothing.", false, NONE);
        } else {
            b.boost(Boosts::of(&[(ATK, -1)]), t, p, Fx::NONE, true, false);
        }
    }
    Val::U
}
//= 007fb85b ability:innerfocus.onTryAddVolatile
pub fn focuspunch_try_add_volatile(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::FLINCH)) { Val::Null } else { Val::U }
}
//= d80672c5 ability:imposter.onSwitchIn
pub fn imposter_switch_in(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    let t = b.sides[k.side as usize ^ 1].active[(b.per_half - 1 - k.position) as usize];
    if t != NONE {
        b.transform_into(a.target, t, Fx::of(Eff::ab(ab::IMPOSTER)));
    }
    Val::U
}
//= f0e5a40c ability:iceface.onStart
/// `d[0]`: busted.
pub fn iceface_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.effective_weather() == cn::HAIL && b.p(p).species == sp::EISCUENOICE {
        add!(b, "|-activate|{}|ability: Ice Face", b.nm(p));
        b.stm().d[0] = 0;
        b.forme_change(p, sp::EISCUE, b.effect, true, "");
    }
    Val::U
}
//= 0c470b8d ability:iceface.onWeatherChange
pub fn iceface_weather_change(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if matches!(a.fx.e, e if e == Eff::ab(ab::AIRLOCK) || e == Eff::ab(ab::CLOUDNINE)) || b.p(p).hp == 0 {
        return Val::U;
    }
    if b.effective_weather() == cn::HAIL && b.p(p).species == sp::EISCUENOICE {
        add!(b, "|-activate|{}|ability: Ice Face", b.nm(p));
        b.stm().d[0] = 0;
        b.forme_change(p, sp::EISCUE, b.effect, true, "");
    }
    Val::U
}
//= bf24e328 ability:iceface.onDamage
pub fn iceface_damage(b: &mut Battle, a: &Args) -> Val {
    if b.et(a.fx.e) != Et::Move || a.fx.m == NOMV || !(b.mc(a) == Cat::Physical && b.p(a.target).species == sp::EISCUE) {
        return Val::U;
    }
    add!(b, "|-activate|{}|ability: Ice Face", b.nm(a.target));
    b.stm().d[0] = 1;
    Val::ZERO
}
//= 89779ceb ability:iceface.onCriticalHit
pub fn iceface_critical_hit(b: &mut Battle, a: &Args) -> Val {
    if !(b.mc(a) == Cat::Physical && b.p(a.target).species == sp::EISCUE) {
        return Val::U;
    }
    let k = b.m(a.fx.m);
    let sub = b.has_vol(a.target, cn::SUBSTITUTE) && !k.flag(mf::BYPASSSUB) && !k.infiltrates;
    if sub || !b.run_immunity(a.target, a.fx.m, false) { Val::U } else { Val::F }
}
//= 24ec6851 ability:iceface.onEffectiveness
pub fn iceface_effectiveness(b: &mut Battle, a: &Args) -> Val {
    if !(b.mc(a) == Cat::Physical && b.p(a.target).species == sp::EISCUE) {
        return Val::U;
    }
    let k = b.m(a.fx.m);
    let sub = b.has_vol(a.target, cn::SUBSTITUTE) && !k.flag(mf::BYPASSSUB) && !k.infiltrates;
    if sub || !b.run_immunity(a.target, a.fx.m, false) { Val::U } else { Val::ZERO }
}
//= 0f14bd31 ability:iceface.onUpdate
pub fn iceface_update(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species == sp::EISCUE && b.st().d[0] != 0 {
        b.forme_change(a.target, sp::EISCUENOICE, b.effect, true, "");
    }
    Val::U
}
//= 1a2cad45 ability:illusion.onBeforeSwitchIn
pub fn illusion_before_switch_in(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    let l = b.party(k.side);
    let last = l.list()[k.position as usize + 1..].iter().rev().find(|&&q| !b.p(q).fainted).copied();
    if let Some(q) = last {
        b.pm(a.target).illusion = q;
    }
    Val::U
}
//= b7b6110f ability:illusion.onDamagingHit
pub fn illusion_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).illusion != NONE {
        b.single(ev::END, crate::dex::pre::ON, Eff::ab(ab::ILLUSION), b.aref(a.target), a.target, a.source, a.fx, Val::U);
    }
    Val::U
}
//= a6fa5327 ability:illusion.onEnd
pub fn illusion_end(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.p(p).illusion != NONE && !b.p(p).being_called_back {
        b.pm(p).illusion = NONE;
        add!(b, "|replace|{}|{}", b.nm(p), b.details(p));
        add!(b, "|-end|{}|Illusion", b.nm(p));
    }
    Val::U
}
//= ea7b535f ability:illusion.onFaint
pub fn illusion_faint(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).illusion = NONE;
    Val::U
}
