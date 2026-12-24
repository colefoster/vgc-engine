//! Handlers on moves, and on the conditions Showdown defines with them: Q.

#[allow(unused_imports)]
use super::super::prelude::*;
//= 5cf4292d move:quash.onHit
pub fn quash_hit(b: &mut Battle, a: &Args) -> Val {
    if b.per_half == 1 {
        return Val::F;
    }
    let Some(i) = b.will_move(a.target) else { return Val::F };
    b.queue[i].order = 201;
    add!(b, "|-activate|{}|move: Quash", b.nm(a.target));
    Val::U
}
//= d110c024 move:quash.onHit
pub fn quash_hit_g7(b: &mut Battle, a: &Args) -> Val {
    if b.per_half == 1 {
        return Val::F;
    }
    let Some(i) = b.will_move(a.target) else { return Val::F };
    let x = b.queue.remove(i);
    if let Some(at) = b.queue.list().iter().rposition(|y| y.ch == Ch::Residual) {
        b.queue.insert(at, Action { priority: -7.1, ..x });
    }
    add!(b, "|-activate|{}|move: Quash", b.nm(a.target));
    Val::U
}
//= d329c45f move:quickguard.onHitSide +1
pub fn quickguard_hit_side(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.source, cn::STALL, NONE, Fx::NONE);
    Val::U
}
//= 052ae15f move:quickguard.onTry +1
pub fn quickguard_try_g5(b: &mut Battle, a: &Args) -> Val {
    if b.will_act() { b.run_event(ev::STALL_MOVE, a.target, NONE, Fx::NONE, Val::U) } else { Val::Null }
}
//= 52e71be9 condition:quickguard.onSideStart
pub fn quickguard_side_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|Quick Guard", b.nm(a.source));
    Val::U
}
//= 9ea8e3cf condition:quickguard.onTryHit
pub fn quickguard_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).prio <= 0 || b.bypasses_protect(a.fx, a.source, a.target) {
        return Val::U;
    }
    add!(b, "|-activate|{}|move: Quick Guard", b.nm(a.target));
    super::p::end_rampage(b, a.source);
    Val::NotFail
}
//= ad6419ab condition:quickguard.onTryHit
pub fn quickguard_try_hit_g5(b: &mut Battle, a: &Args) -> Val {
    let id = b.m(a.fx.m).id;
    if id == mv::FEINT || b.md(id).prio <= 0 || b.bypasses_protect(a.fx, a.source, a.target) {
        return Val::U;
    }
    add!(b, "|-activate|{}|Quick Guard", b.nm(a.target));
    super::p::end_rampage(b, a.source);
    Val::Null
}
