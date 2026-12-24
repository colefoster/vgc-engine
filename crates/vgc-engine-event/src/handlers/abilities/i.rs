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
