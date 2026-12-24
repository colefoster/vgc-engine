//! Handlers on moves, and on the conditions Showdown defines with them: F.

use super::super::prelude::*;

//= a01764b6 move:focuspunch.priorityChargeCallback
pub fn focuspunch_priority_charge(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::FOCUSPUNCH, NONE, Fx::NONE);
    Val::U
}
//= 8bf07dab move:focuspunch.beforeMoveCallback
pub fn focuspunch_before_move(b: &mut Battle, a: &Args) -> Val {
    if b.vol(a.target, cn::FOCUSPUNCH).is_some_and(|s| s.d[0] != 0) {
        add!(b, "|cant|{}|Focus Punch|Focus Punch", b.nm(a.target));
        return Val::T;
    }
    Val::U
}
//= d67d07ec move:fakeout.onTry
pub fn fakeout_try(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).active_move_actions > 1 {
        b.hint("Fake Out only works on your first turn out.", false, NONE);
        return Val::F;
    }
    Val::U
}
//= 8669a33c move:focuspunch.beforeTurnCallback
pub fn focuspunch_before_turn(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::FOCUSPUNCH, NONE, Fx::NONE);
    Val::U
}
//= 5c791feb move:focuspunch.onTry
pub fn focuspunch_try(b: &mut Battle, a: &Args) -> Val {
    if b.vol(a.target, cn::FOCUSPUNCH).is_some_and(|s| s.d[0] != 0) {
        b.attr_last_move("[still]");
        add!(b, "|cant|{}|Focus Punch|Focus Punch", b.nm(a.target));
        return Val::Null;
    }
    Val::U
}
//= c39b8d82 condition:focuspunch.onStart
pub fn focuspunch_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Focus Punch", b.nm(a.target));
    Val::U
}
//= 4cff32db condition:focuspunch.onHit
/// `d[0]`: lostFocus.
pub fn focuspunch_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) != Cat::Status {
        b.stm().d[0] = 1;
    }
    Val::U
}
//= e49b69bd move:frustration.basePowerCallback
pub fn frustration_base_power(b: &mut Battle, a: &Args) -> Val {
    Val::N(crate::pokemon::happiness_power(255 - b.p(a.target).happiness) as f64)
}
