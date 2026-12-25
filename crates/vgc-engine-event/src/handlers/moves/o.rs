//! Handlers on moves, and on the conditions Showdown defines with them: O.

use super::super::prelude::*;

//= 4d7f0964 move:outrage.onMoveFail
pub fn outrage_move_fail_g2(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.source, cn::LOCKEDMOVE, NONE, Fx::NONE);
    Val::U
}
fn obstruct_contact(b: &mut Battle, a: &Args) {
    if b.makes_contact(a.fx.m, a.source) {
        let m = b.new_move(mv::OBSTRUCT);
        b.boost(Boosts::of(&[(DEF, -2)]), a.source, a.target, b.mfx(m), false, false);
    }
}
//= 137c5d4d condition:obstruct.onTryHit
pub fn obstruct_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.bypasses(a.fx, a.source, a.target, false) {
        return Val::U;
    }
    if !b.no_longer_smart(a.fx.m) {
        add!(b, "|-activate|{}|move: Protect", b.nm(a.target));
    }
    super::p::end_rampage(b, a.source);
    obstruct_contact(b, a);
    Val::NotFail
}
//= 70faa9ab condition:obstruct.onHit
pub fn obstruct_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).z_or_max {
        obstruct_contact(b, a);
    }
    Val::U
}
//= 5006bf02 condition:octolock.onStart
pub fn octolock_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|move: Octolock|[of] {}", b.nm(a.target), b.nm(a.source));
    Val::U
}
//= 6b26ba3d condition:octolock.onResidual
pub fn octolock_residual(b: &mut Battle, a: &Args) -> Val {
    let (t, s) = (a.target, b.st().source);
    if is_poke(s) && (!b.p(s).is_active || b.p(s).hp == 0 || b.p(s).active_turns == 0) {
        b.delete_vol(t, cn::OCTOLOCK);
        add!(b, "|-end|{}|Octolock|[partiallytrapped]|[silent]", b.nm(t));
        return Val::U;
    }
    let m = b.new_move(mv::OCTOLOCK);
    b.boost(Boosts::of(&[(DEF, -1), (SPD, -1)]), t, s, b.mfx(m), false, false);
    Val::U
}
//= b733130b condition:octolock.onTrapPokemon
pub fn octolock_trap(b: &mut Battle, a: &Args) -> Val {
    let s = b.st().source;
    if is_poke(s) && b.p(s).is_active {
        b.try_trap(a.target, false);
    }
    Val::U
}
//= 0c567e12 move:orderup.onAfterMoveSecondarySelf
/// With a Tatsugiri inside: doubles only.
pub fn orderup_after_move_secondary_self(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::COMMANDED) {
        b.stop("not ported: move:orderup.onAfterMoveSecondarySelf (doubles)");
    }
    Val::U
}
