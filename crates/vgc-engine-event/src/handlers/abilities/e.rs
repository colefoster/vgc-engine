//! Handlers on abilities, and on their conditions: E.

use super::super::prelude::*;

//= baa24bde ability:effectspore.onDamagingHit
pub fn effectspore_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) && b.run_status_immunity(a.source, cn::POWDER, false) {
        let s = match b.prng.random(100) {
            0..11 => cn::SLP,
            11..21 => cn::PAR,
            21..30 => cn::PSN,
            _ => return Val::U,
        };
        b.try_set_status(a.source, s, a.target, Fx::NONE);
    }
    Val::U
}
//= 47ceeed9 ability:effectspore.onDamagingHit
pub fn effectspore_damaging_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) && b.random_chance(3.0, 10) {
        let s = [cn::SLP, cn::PAR, cn::PSN][b.prng.random(3) as usize];
        b.try_set_status(a.source, s, a.target, Fx::NONE);
    }
    Val::U
}
//= 246ec92a ability:effectspore.onDamagingHit
pub fn effectspore_damaging_hit_g3(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) && b.random_chance(1.0, 10) {
        let s = [cn::SLP, cn::PAR, cn::PSN][b.prng.random(3) as usize];
        b.try_set_status(a.source, s, a.target, Fx::NONE);
    }
    Val::U
}
//= 4ecad931 ability:electricsurge.onStart
pub fn electricsurge_start(b: &mut Battle, _: &Args) -> Val {
    b.set_terrain(cn::ELECTRICTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= 727dbc42 ability:emergencyexit.onEmergencyExit
/// `onEmergencyExit(originalHp, target)`. Wimp Out too.
pub fn emergencyexit_exit(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    let half = k.maxhp as f64 / 2.0;
    if k.hp == 0 || k.hp as f64 > half || a.relay.n0() <= half || k.force_switch_flag || k.switch_flag != SW_NO || b.can_switch(k.side) == 0 {
        return Val::U;
    }
    for p in b.all_active(true) {
        b.pm(p).switch_flag = SW_NO;
    }
    b.pm(a.target).switch_flag = SW_YES;
    add!(b, "|-activate|{}|ability: {}", b.nm(a.target), b.name(b.effect.e));
    Val::U
}
//= cabc5a23 ability:embodyaspectcornerstone.onStart
//= d33cd508 ability:embodyaspecthearthflame.onStart
//= 2308e67f ability:embodyaspectteal.onStart
//= 3c5758d6 ability:embodyaspectwellspring.onStart
pub fn embodyaspect_start(b: &mut Battle, a: &Args) -> Val {
    needs_tera(b, a)
}
//= f832cae1 ability:emergencyexit.onEmergencyExit
//= c9ac33ab ability:wimpout.onEmergencyExit
/// Champions: the other Pokemon keep their `switchFlag`.
pub fn emergencyexit_exit_champions(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    let half = k.maxhp as f64 / 2.0;
    if k.hp == 0 || k.hp as f64 > half || a.relay.n0() <= half || k.force_switch_flag || k.switch_flag != SW_NO || b.can_switch(k.side) == 0 {
        return Val::U;
    }
    b.pm(a.target).switch_flag = SW_YES;
    add!(b, "|-activate|{}|ability: {}", b.nm(a.target), b.name(b.effect.e));
    Val::U
}
//= 2ce9625a ability:eartheater.onTryHit
pub fn eartheater_try_hit(b: &mut Battle, a: &Args) -> Val {
    absorb(b, a, ty::GROUND)
}
//= 2a6cf98d ability:electromorphosis.onDamagingHit
pub fn electromorphosis_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::CHARGE, NONE, Fx::NONE);
    Val::U
}
