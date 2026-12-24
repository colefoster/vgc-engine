//! Handlers on abilities, and on their conditions: I.

use super::super::prelude::*;
use crate::ids::sp;

//= 74887250 ability:icebody.onImmunity +1
pub fn icebody_immunity(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::HAIL)) { Val::F } else { Val::U }
}
//= ecd2b3f1 ability:icebody.onWeather
pub fn icebody_weather(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.fx.e.slug(), "hail" | "snowscape") {
        b.heal_t(b.base_maxhp(a.target) / 16.0);
    }
    Val::U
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
//= bf24e328 ability:iceface.onDamage
pub fn iceface_damage(b: &mut Battle, a: &Args) -> Val {
    if b.et(a.fx.e) != Et::Move || a.fx.m == NOMV || !(b.mc(a) == Cat::Physical && b.p(a.target).species == sp::EISCUE) {
        return Val::U;
    }
    add!(b, "|-activate|{}|ability: Ice Face", b.nm(a.target));
    b.stm().d[0] = 1;
    Val::ZERO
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
//= f0e5a40c ability:iceface.onStart
/// `d[0]`: busted.
pub fn iceface_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if matches!(b.effective_weather(), cn::HAIL | cn::SNOWSCAPE) && b.p(p).species == sp::EISCUENOICE {
        add!(b, "|-activate|{}|ability: Ice Face", b.nm(p));
        b.stm().d[0] = 0;
        b.forme_change(p, sp::EISCUE, b.effect, true, "");
    }
    Val::U
}
//= 0f14bd31 ability:iceface.onUpdate
pub fn iceface_update(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species == sp::EISCUE && b.st().d[0] != 0 {
        b.forme_change(a.target, sp::EISCUENOICE, b.effect, true, "");
    }
    Val::U
}
//= 0c470b8d ability:iceface.onWeatherChange
pub fn iceface_weather_change(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if matches!(a.fx.e, e if e == Eff::ab(ab::AIRLOCK) || e == Eff::ab(ab::CLOUDNINE)) || b.p(p).hp == 0 {
        return Val::U;
    }
    if matches!(b.effective_weather(), cn::HAIL | cn::SNOWSCAPE) && b.p(p).species == sp::EISCUENOICE {
        add!(b, "|-activate|{}|ability: Ice Face", b.nm(p));
        b.stm().d[0] = 0;
        b.forme_change(p, sp::EISCUE, b.effect, true, "");
    }
    Val::U
}
//= be6fcf7c ability:icescales.onSourceModifyDamage
pub fn icescales_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Special { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= cf1b8f16 ability:illuminate.onModifyMove +1
pub fn keeneye_modify_move(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).props |= mp::IGNORE_EVASION;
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
        add!(b, "|replace|{}|{}", b.nm(p), b.updated_details(p, b.p(p).level));
        add!(b, "|-end|{}|Illusion", b.nm(p));
        if b.format.illusion_level {
            b.hint("Illusion Level Mod is active, so this Pok\u{e9}mon's true level was hidden.", true, NONE);
        }
    }
    Val::U
}
//= ea7b535f ability:illusion.onFaint
pub fn illusion_faint(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).illusion = NONE;
    Val::U
}
//= 1323bdb2 ability:immunity.onSetStatus
pub fn immunity_set_status(b: &mut Battle, a: &Args) -> Val {
    if !matches!(a.relay, Val::E(e) if e == Eff::cn(cn::PSN) || e == Eff::cn(cn::TOX)) {
        return Val::U;
    }
    if gives_status(b, a) {
        add!(b, "|-immune|{}|[from] ability: Immunity", b.nm(a.target));
    }
    Val::F
}
//= 8b9a92b0 ability:immunity.onUpdate
pub fn immunity_update(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.p(a.target).status, cn::PSN | cn::TOX) {
        add!(b, "|-activate|{}|ability: Immunity", b.nm(a.target));
        b.cure_status(a.target, false);
    }
    Val::U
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
//= e23a2ab7 ability:infiltrator.onModifyMove
pub fn infiltrator_modify_move(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).infiltrates = true;
    Val::U
}
//= dc30807d ability:innardsout.onDamagingHit
pub fn innardsout_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, k) = (a.target, b.m(a.fx.m));
    if b.p(t).hp != 0 {
        return Val::U;
    }
    let mut d = a.relay.n0();
    if k.id == mv::BIDE {
        // Bide hits with an object that has no `totalDamage`: NaN, for which `getUndynamaxedHP` takes the holder's HP, 0.
        d = 0.0;
    } else if !k.is(mp::SMART_TARGET) {
        d += k.total_damage as f64;
    }
    if b.has_vol(t, cn::DYNAMAX) {
        d = (d * b.base_maxhp(t) / b.p(t).maxhp as f64).ceil();
    }
    b.damage(d, a.source, t, Fx::NONE);
    Val::U
}
//= 007fb85b ability:innerfocus.onTryAddVolatile
pub fn focuspunch_try_add_volatile(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::FLINCH)) { Val::Null } else { Val::U }
}
//= 0398d771 ability:innerfocus.onTryBoost
pub fn innerfocus_try_boost(b: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    if a.fx.e != Eff::ab(ab::INTIMIDATE) || x.get(ATK).unwrap_or(0) == 0 {
        return Val::U;
    }
    x.delete(ATK);
    let n = b.nm(a.target);
    add!(b, "|-fail|{n}|unboost|atk|[from] ability: {}|[of] {n}", b.name(b.effect.e));
    Val::B(x)
}
//= 0a142c55 ability:insomnia.onSetStatus
pub fn insomnia_set_status(b: &mut Battle, a: &Args) -> Val {
    if a.relay != Val::E(Eff::cn(cn::SLP)) {
        return Val::U;
    }
    if gives_status(b, a) {
        add!(b, "|-immune|{}|[from] ability: Insomnia", b.nm(a.target));
    }
    Val::F
}
//= fb3e219e ability:insomnia.onTryAddVolatile
pub fn insomnia_try_add_volatile(b: &mut Battle, a: &Args) -> Val {
    if a.relay != Val::E(Eff::cn(cn::YAWN)) {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] ability: Insomnia", b.nm(a.target));
    Val::Null
}
//= 7522d257 ability:insomnia.onUpdate
pub fn insomnia_update(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status == cn::SLP {
        add!(b, "|-activate|{}|ability: Insomnia", b.nm(a.target));
        b.cure_status(a.target, false);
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
//= f8dd5bc3 ability:intimidate.onStart
pub fn intimidate_start_g3(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.foes(p, false).into_iter().all(|t| b.has_vol(t, cn::SUBSTITUTE)) {
        let s = b.p(p).side;
        b.hint("In Gen 3, Intimidate does not activate if every target has a Substitute.", false, s);
        return Val::U;
    }
    // From here on it is the later source, line for line.
    intimidate_start(b, a)
}
//= fee93218 ability:intrepidsword.onStart
pub fn intrepidsword_start_g8(b: &mut Battle, a: &Args) -> Val {
    b.boost(Boosts::of(&[(ATK, 1)]), a.target, NONE, Fx::NONE, false, false);
    Val::U
}
//= 3e809eba ability:ironbarbs.onDamagingHit
pub fn roughskin_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::CONTACT) {
        let mut v = [Val::N(b.base_maxhp(a.source) / 8.0)];
        b.spread_damage(&mut v, &[a.source], a.target, b.effect, true);
    }
    Val::U
}
//= f9fc0111 ability:ironbarbs.onDamagingHit +1
pub fn ironbarbs_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact_aloud(a.fx.m, a.source, a.target) {
        b.damage(b.base_maxhp(a.source) / 8.0, a.source, a.target, Fx::NONE);
    }
    Val::U
}
//= 0c98043f ability:ironfist.onBasePower
pub fn ironfist_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PUNCH) { b.chain_modify(4915.0, 4096.0) } else { Val::U }
}
//= 45cd956c ability:intrepidsword.onStart
pub fn intrepidsword_start(b: &mut Battle, a: &Args) -> Val {
    if !b.p(a.target).sword_boost {
        b.pm(a.target).sword_boost = true;
        raise(b, ATK);
    }
    Val::U
}
//= f6a7ff92 ability:illuminate.onTryBoost
pub fn illuminate_try_boost(b: &mut Battle, a: &Args) -> Val {
    stat_guard(b, a, Some(ACC), false, "Illuminate")
}
