//! Handlers on moves, and on the conditions Showdown defines with them: P.

use super::super::prelude::*;

//= 65a6e9d0 condition:pursuit.onFoeBeforeSwitchOut
pub fn pursuit_before_switch_out(b: &mut Battle, a: &Args) -> Val {
    let st = b.st();
    let (p, t) = (st.source, a.target);
    if !b.is_adjacent(p, t) || b.p(p).hp == 0 || b.vol(p, cn::ENCORE).is_some_and(|s| s.mv != mv::PURSUIT) || !b.cancel_move(p) {
        return Val::U;
    }
    if !b.p(t).pursuit_activated {
        add!(b, "|-activate|{}|move: Pursuit", b.nm(t));
        b.pm(t).pursuit_activated = true;
    }
    b.forme_before_pursuit(p);
    b.remove_volatile(t, cn::DESTINYBOND);
    let loc = b.loc_of(p, t);
    b.run_move(mv::PURSUIT, p, loc, Fx::of(st.source_effect), false, NONE);
    Val::U
}
//= a4639af4 condition:protect.onTryHit
pub fn protect_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.bypasses_protect(a.fx, a.source, a.target) {
        return Val::U;
    }
    if b.m(a.fx.m).is(mp::SMART_TARGET) {
        b.mm(a.fx.m).props &= !mp::SMART_TARGET;
    } else {
        add!(b, "|-activate|{}|move: Protect", b.nm(a.target));
    }
    if b.vol(a.source, cn::LOCKEDMOVE).is_some_and(|s| s.duration == 2) {
        b.delete_vol(a.source, cn::LOCKEDMOVE);
    }
    Val::NotFail
}
//= c41d0b08 move:pursuit.basePowerCallback
pub fn pursuit_base_power(b: &mut Battle, a: &Args) -> Val {
    let bp = b.m(a.fx.m).bp as f64;
    Val::N(if leaving(b, a.source) { bp * 2.0 } else { bp })
}
//= b3f75592 move:pursuit.beforeTurnCallback
pub fn pursuit_before_turn(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::PURSUIT, a.target, Fx::of(Eff::mv(mv::PURSUIT)));
    Val::U
}
//= 1b64e952 move:pursuit.onModifyMove
/// `onModifyMove(move, source, target)`
pub fn pursuit_modify_move(b: &mut Battle, a: &Args) -> Val {
    if leaving(b, a.source) {
        let k = b.mm(a.fx.m);
        k.acc = None;
        k.props |= mp::TRACKS_TARGET;
    }
    Val::U
}
//= f77e3bc9 condition:protect.onTryHit
pub fn protect_try_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if b.bypasses_protect(a.fx, a.source, a.target) {
        return Val::U;
    }
    add!(b, "|-activate|{}|Protect", b.nm(a.target));
    if let Some(s) = b.vol_mut(a.source, cn::LOCKEDMOVE).filter(|s| s.d[0] >= 2) {
        s.duration = 2;
    }
    Val::Null
}
//= fd92c8b3 condition:pursuit.onFoeBeforeSwitchOut
pub fn pursuit_before_switch_out_g4(b: &mut Battle, a: &Args) -> Val {
    let st = b.st();
    let (p, t) = (st.source, a.target);
    let truant = b.has_ability(p, ab::TRUANT) && b.has_vol(p, cn::TRUANT);
    if matches!(b.p(p).status, cn::FRZ | cn::SLP)
        || truant
        || !b.is_adjacent(p, t)
        || b.p(p).hp == 0
        || b.vol(p, cn::ENCORE).is_some_and(|s| s.mv != mv::PURSUIT)
        || !b.cancel_move(p)
    {
        return Val::U;
    }
    if !b.p(t).pursuit_activated {
        add!(b, "|-activate|{}|move: Pursuit", b.nm(t));
        b.pm(t).pursuit_activated = true;
    }
    b.forme_before_pursuit(p);
    b.deduct_pp(p, mv::PURSUIT, 1);
    let m = b.new_move(mv::PURSUIT);
    b.move_used(p, m, b.p(t).position as i8);
    if b.use_move_id(mv::PURSUIT, p, Some(t), Fx::of(st.source_effect)).truthy() && b.dex.items[b.p(p).item as usize].is_choice {
        b.add_volatile(p, cn::CHOICELOCK, NONE, Fx::NONE);
    }
    Val::U
}
