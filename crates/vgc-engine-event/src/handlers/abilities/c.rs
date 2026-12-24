//! Handlers on abilities, and on their conditions: C.

use super::super::prelude::*;

//= 60e7b35e ability:cutecharm.onDamagingHit
pub fn cutecharm_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) && b.random_chance(3.0, 10) {
        b.add_volatile(a.source, cn::ATTRACT, b.st().target, Fx::NONE);
    }
    Val::U
}
//= 19229b91 ability:chillingneigh.onSourceAfterFaint
/// `onSourceAfterFaint(length, target, source, effect)`
pub fn moxie_after_faint(b: &mut Battle, a: &Args) -> Val {
    if b.is_move(a.fx) {
        b.boost(Boosts::of(&[(ATK, a.relay.n0() as i8)]), a.source, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 9bd72935 ability:cutecharm.onDamagingHit
pub fn cutecharm_damaging_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) && b.random_chance(3.0, 10) {
        b.add_volatile(a.source, cn::ATTRACT, b.st().target, Fx::NONE);
    }
    Val::U
}
//= 1b8a710b ability:clearbody.onTryBoost
pub fn clearbody_try_boost(b: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    if a.source == a.target || !x.iter().any(|(_, v)| v < 0) {
        return Val::U;
    }
    x.iter().filter(|e| e.1 < 0).for_each(|(s, _)| x.delete(s));
    if !has_secondaries(b, a) && a.fx.e != Eff::cn(cn::OCTOLOCK) {
        let n = b.nm(a.target);
        add!(b, "|-fail|{n}|unboost|[from] ability: Clear Body|[of] {n}");
    }
    Val::B(x)
}
//= d390703f ability:cloudnine.onSwitchIn
pub fn cloudnine_switch_in(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-ability|{}|Cloud Nine", b.nm(a.target));
    super::a::airlock_start(b, a)
}
