//! Handlers on moves, and on the conditions Showdown defines with them: L.

use super::super::prelude::*;

//= 76ac336a move:leechseed.onTryImmunity
pub fn leechseed_try_immunity(b: &mut Battle, a: &Args) -> Val {
    Val::b(!b.has_type(a.target, ty::GRASS))
}
//= ba3c24a6 condition:leechseed.onStart
pub fn leechseed_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|move: Leech Seed", b.nm(a.target));
    Val::U
}
//= aad5ff33 condition:leechseed.onResidual
pub fn leechseed_residual(b: &mut Battle, a: &Args) -> Val {
    let to = b.at_slot(b.st().source_slot);
    if to == NONE || b.p(to).fainted || b.p(to).hp == 0 {
        return Val::U;
    }
    let d = b.damage(b.base_maxhp(a.target) / 8.0, a.target, to, Fx::NONE);
    if d.truthy() {
        b.heal(d.n0(), to, a.target, Fx::NONE);
    }
    Val::U
}
//= 322d5144 move:lightthatburnsthesky.onModifyMove
pub fn photongeyser_modify_move(b: &mut Battle, a: &Args) -> Val {
    if b.get_stat(a.target, ATK, false, true) > b.get_stat(a.target, SPA, false, true) {
        b.mm(a.fx.m).cat = Cat::Physical;
    }
    Val::U
}
