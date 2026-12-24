//! Handlers on abilities, and on their conditions: I.

use super::super::prelude::*;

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
//= ecd2b3f1 ability:icebody.onWeather
pub fn icebody_weather(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.fx.e.slug(), "hail" | "snowscape") {
        b.heal_t(b.base_maxhp(a.target) / 16.0);
    }
    Val::U
}
//= 74887250 ability:icebody.onImmunity +1
pub fn icebody_immunity(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::HAIL)) { Val::F } else { Val::U }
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
//= 8b9a92b0 ability:immunity.onUpdate
pub fn immunity_update(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.p(a.target).status, cn::PSN | cn::TOX) {
        add!(b, "|-activate|{}|ability: Immunity", b.nm(a.target));
        b.cure_status(a.target, false);
    }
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
    if !k.is(mp::SMART_TARGET) {
        d += k.total_damage as f64;
    }
    if b.has_vol(t, cn::DYNAMAX) {
        d = (d * b.base_maxhp(t) / b.p(t).maxhp as f64).ceil();
    }
    b.damage(d, a.source, t, Fx::NONE);
    Val::U
}
//= 0398d771 ability:innerfocus.onTryBoost
pub fn innerfocus_try_boost(b: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    if a.fx.e != Eff::ab(ab::INTIMIDATE) || x.get(ATK).unwrap_or(0) == 0 {
        return Val::U;
    }
    x.delete(ATK);
    let n = b.nm(a.target);
    add!(b, "|-fail|{n}|unboost|atk|[from] ability: Inner Focus|[of] {n}");
    Val::B(x)
}
//= 7522d257 ability:insomnia.onUpdate
pub fn insomnia_update(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status == cn::SLP {
        add!(b, "|-activate|{}|ability: Insomnia", b.nm(a.target));
        b.cure_status(a.target, false);
    }
    Val::U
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
//= fee93218 ability:intrepidsword.onStart
pub fn intrepidsword_start_g8(b: &mut Battle, a: &Args) -> Val {
    b.boost(Boosts::of(&[(ATK, 1)]), a.target, NONE, Fx::NONE, false, false);
    Val::U
}
//= f9fc0111 ability:ironbarbs.onDamagingHit +1
pub fn ironbarbs_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact_aloud(a.fx.m, a.source, a.target) {
        b.damage(b.base_maxhp(a.source) / 8.0, a.source, a.target, Fx::NONE);
    }
    Val::U
}
