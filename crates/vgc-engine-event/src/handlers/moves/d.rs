//! Handlers on moves, and on the conditions Showdown defines with them: D.

use super::super::prelude::*;

//= e3601909 condition:defensecurl.onRestart
pub fn defensecurl_restart(_: &mut Battle, _: &Args) -> Val {
    Val::Null
}
//= 60d2e451 condition:destinybond.onBeforeMove
pub fn destinybond_before_move(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).id != mv::DESTINYBOND {
        b.remove_volatile(a.target, cn::DESTINYBOND);
    }
    Val::U
}
//= 10d0b320 condition:destinybond.onFaint
pub fn destinybond_faint_g2(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    if p == NONE || a.fx.is_none() || b.is_ally(t, p) {
        return Val::U;
    }
    let future = a.fx.m != NOMV && b.m(a.fx.m).flag(mf::FUTUREMOVE);
    if b.is_move(a.fx) && !future {
        if b.has_vol(p, cn::DYNAMAX) {
            add!(b, "|-hint|Dynamaxed Pok\u{e9}mon are immune to Destiny Bond.");
            return Val::U;
        }
        add!(b, "|-activate|{}|move: Destiny Bond", b.nm(t));
        b.faint(p, NONE, Fx::NONE);
    }
    Val::U
}
//= 3548c3dd condition:destinybond.onMoveAborted
//= ee97a98c move:destinybond.onPrepareHit
pub fn destinybond_drop(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::DESTINYBOND);
    Val::U
}
//= b5572151 condition:destinybond.onStart
pub fn destinybond_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singlemove|{}|Destiny Bond", b.nm(a.target));
    Val::U
}
//= c7a2d42f condition:dig.onImmunity
pub fn dig_immunity(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::SANDSTORM)) || a.relay == Val::E(Eff::cn(cn::HAIL)) { Val::F } else { Val::U }
}
//= dc02115e condition:dig.onInvulnerability
pub fn dig_invulnerability_g2(b: &mut Battle, a: &Args) -> Val {
    hidden_g2(b, a, &[mv::EARTHQUAKE, mv::MAGNITUDE, mv::FISSURE])
}
//= 21eda5c8 condition:dig.onSourceBasePower
pub fn dig_source_base_power_g2(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.m(a.fx.m).id, mv::EARTHQUAKE | mv::MAGNITUDE) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= ff671e95 condition:disable.durationCallback
pub fn disable_duration_g3(b: &mut Battle, _: &Args) -> Val {
    Val::N(b.prng.range(2, 6) as f64)
}
//= 3dc10e12 condition:disable.onBeforeMove
pub fn disable_before_move(b: &mut Battle, a: &Args) -> Val {
    let k = *b.m(a.fx.m);
    if !(k.is(mp::IS_Z) && k.z_or_max) && k.id == b.st().mv {
        add!(b, "|cant|{}|Disable|{}", b.nm(a.target), b.name(a.fx.e));
        return Val::F;
    }
    Val::U
}
//= 38ba4d68 condition:disable.onBeforeMove
pub fn disable_before_move_g1(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let s = b.stm();
    s.d[1] -= 1;
    let (time, id) = (s.d[1], s.mv);
    if time == 0 {
        b.remove_volatile(p, cn::DISABLE);
        return Val::U;
    }
    let now = if b.has_vol(p, cn::BIDE) { mv::BIDE } else { b.m(a.fx.m).id };
    if now == id {
        add!(b, "|cant|{}|Disable|{}", b.nm(p), b.name(Eff::mv(now)));
        b.remove_volatile(p, cn::TWOTURNMOVE);
        return Val::F;
    }
    Val::U
}
//= 4d675f45 condition:disable.onDisableMove
pub fn disable_disable_move(b: &mut Battle, a: &Args) -> Val {
    let id = b.st().mv;
    if b.p(a.target).has_move(id) {
        b.disable_move(a.target, id, false, Fx::NONE);
    }
    Val::U
}
//= fd7ed43f condition:disable.onDisableMove
pub fn disable_disable_move_g1(b: &mut Battle, a: &Args) -> Val {
    let (i, by) = (b.st().d[0] as usize, b.effect.e);
    if let Some(s) = b.pm(a.target).slots_mut().get_mut(i) {
        s.disabled = 2;
        s.disabled_source = by;
    }
    Val::U
}
//= 6d83f38e condition:disable.onEnd
pub fn disable_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Disable", b.nm(a.target));
    Val::U
}
//= 44c7239b condition:disable.onStart
pub fn disable_start_g4(b: &mut Battle, a: &Args) -> Val {
    if b.will_move(a.target).is_none() {
        b.stm().duration += 1;
    }
    let id = b.p(a.target).last_move;
    if id == 0 || b.p(a.target).slot(id).is_none_or(|s| s.pp == 0) {
        return Val::F;
    }
    add!(b, "|-start|{}|Disable|{}", b.nm(a.target), b.slot_name(a.target, id));
    b.stm().mv = id;
    Val::U
}
//= 2afa5a9c condition:disable.onStart
/// `d[0]`: slotIndex; `d[1]`: time.
pub fn disable_start_g1(b: &mut Battle, a: &Args) -> Val {
    let mut l = [0usize; 4];
    let mut n = 0;
    for (i, _) in b.p(a.target).slots().iter().enumerate().filter(|x| x.1.pp > 0) {
        l[n] = i;
        n += 1;
    }
    let i = l[b.prng.random(n as u32) as usize];
    let id = b.p(a.target).slots()[i].id;
    add!(b, "|-start|{}|Disable|{}", b.nm(a.target), b.name(Eff::mv(id)));
    let time = b.prng.range(1, 9) as i16;
    let s = b.stm();
    s.mv = id;
    s.d = [i as i16, time, 0, 0];
    Val::U
}
//= 802bd3aa condition:fly.onInvulnerability
pub fn fly_invulnerability_g2(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.m(a.fx.m).id, mv::EARTHQUAKE | mv::MAGNITUDE | mv::FISSURE) {
        return Val::F;
    }
    hidden_g2(b, a, &[mv::GUST, mv::TWISTER, mv::THUNDER, mv::WHIRLWIND])
}
fn hidden_g2(b: &Battle, a: &Args, through: &[u16]) -> Val {
    let id = b.m(a.fx.m).id;
    if through.contains(&id) {
        return Val::U;
    }
    let never = matches!(id, mv::ATTRACT | mv::CURSE | mv::FORESIGHT | mv::MEANLOOK | mv::MIMIC | mv::NIGHTMARE | mv::SPIDERWEB | mv::TRANSFORM);
    if !never && b.vol(a.source, cn::LOCKON).is_some_and(|s| s.source == a.target) { Val::U } else { Val::F }
}
//= 5810352d move:dig.onPrepareHit
pub fn awake_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.p(a.source).status != cn::SLP)
}
//= 1f2135b8 move:dig.onTryMove
pub fn dig_try_move_g1(b: &mut Battle, a: &Args) -> Val {
    charge_g1(b, a, true)
}
/// Gen 1's two-turn moves; Dig and Fly also hide their user.
pub fn charge_g1(b: &mut Battle, a: &Args, hides: bool) -> Val {
    let p = a.target;
    if b.remove_volatile(p, cn::TWOTURNMOVE) {
        b.remove_volatile(p, cn::INVULNERABILITY);
        return Val::U;
    }
    add!(b, "|-prepare|{}|{}", b.nm(p), b.name(a.fx.e));
    b.add_volatile(p, cn::TWOTURNMOVE, a.source, Fx::NONE);
    if hides {
        b.add_volatile(p, cn::INVULNERABILITY, a.source, Fx::NONE);
    }
    Val::Null
}
//= b419ae8f move:disable.onTryHit
pub fn disable_try_hit(b: &mut Battle, a: &Args) -> Val {
    let id = b.p(a.target).last_move;
    let d = b.md(id);
    if id == 0 || d.is(mp::IS_Z) || d.is(mp::IS_MAX) || id == mv::STRUGGLE { Val::F } else { Val::U }
}
//= aba4159b move:disable.onTryHit
pub fn disable_try_hit_g1(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.p(a.target).slots().iter().any(|s| s.pp > 0))
}
//= b6115875 move:dreameater.onTryImmunity
pub fn dreameater_try_immunity_g4(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.p(a.target).status == cn::SLP && !b.has_vol(a.target, cn::SUBSTITUTE))
}
