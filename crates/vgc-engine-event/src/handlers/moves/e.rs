//! Handlers on moves, and on the conditions Showdown defines with them: E.

use super::super::prelude::*;

//= e6f4e588 condition:encore.onStart
pub fn encore_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let id = b.p(p).last_move;
    // `move.baseMove` of a Max Move is run-time state that `lastMove` would have to keep: part of Dynamax.
    if b.md(id).is(mp::IS_MAX) {
        b.stop("not ported: condition:encore.onStart after a Max Move");
    }
    if id == 0 || b.has_vol(p, cn::DYNAMAX) || b.md(id).is(mp::IS_Z) || b.md(id).flag(mf::FAILENCORE) || b.p(p).slot(id).is_none_or(|s| s.pp == 0) {
        return Val::F;
    }
    b.stm().mv = id;
    add!(b, "|-start|{}|Encore", b.nm(p));
    if b.will_move(p).is_none() {
        b.stm().duration += 1;
    }
    Val::U
}
//= f8cace6f condition:encore.onStart
pub fn encore_start_g4(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let id = b.p(p).last_move;
    if id == 0 || b.md(id).flag(mf::FAILENCORE) || b.p(p).slot(id).is_none_or(|s| s.pp == 0) {
        return Val::F;
    }
    b.stm().mv = id;
    add!(b, "|-start|{}|Encore", b.nm(p));
    if id == mv::PURSUIT {
        b.add_volatile(p, cn::PURSUIT, p, Fx::of(Eff::mv(mv::PURSUIT)));
    }
    Val::U
}
//= ac0a3433 condition:encore.onOverrideAction
pub fn encore_override_action(b: &mut Battle, a: &Args) -> Val {
    let id = b.st().mv;
    if a.fx.e == Eff::mv(id) { Val::U } else { Val::E(Eff::mv(id)) }
}
//= 6fe02e6f condition:encore.onResidual
pub fn encore_residual(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).slot(b.st().mv).is_none_or(|s| s.pp == 0) {
        b.remove_volatile(a.target, cn::ENCORE);
    }
    Val::U
}
//= 36622c5c condition:encore.onEnd
pub fn encore_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Encore", b.nm(a.target));
    Val::U
}
//= 8eeaf70e condition:encore.onDisableMove
pub fn encore_disable_move(b: &mut Battle, a: &Args) -> Val {
    let id = b.st().mv;
    if b.p(a.target).has_move(id) {
        disable_others(b, a.target, id, Fx::NONE);
    }
    Val::U
}
//= 84922338 condition:encore.durationCallback
pub fn encore_duration(b: &mut Battle, _: &Args) -> Val {
    Val::N(b.prng.range(4, 9) as f64)
}
