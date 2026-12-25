//! Handlers on abilities, and on their conditions: Q.

use super::super::prelude::*;
use crate::dex::Tg;

//= 5c6bd845 ability:quickfeet.onModifySpe
pub fn quickfeet_modify_spe(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 9ca36923 ability:queenlymajesty.onFoeTryMove
pub fn queenlymajesty_try_move(b: &mut Battle, a: &Args) -> Val {
    let (me, k) = (b.st().target, *b.m(a.fx.m));
    let all = k.tg == Tg::All;
    if k.tg == Tg::FoeSide || (all && !matches!(k.id, mv::PERISHSONG | mv::FLOWERSHIELD | mv::ROTOTILLER)) {
        return Val::U;
    }
    if !(b.is_ally(a.source, me) || all) || k.prio <= 0 {
        return Val::U;
    }
    b.attr_last_move("[still]");
    add!(b, "|cant|{}|ability: Queenly Majesty|{}|[of] {}", b.nm(me), b.name(a.fx.e), b.nm(a.target));
    Val::F
}
//= 3498e136 ability:quickdraw.onFractionalPriority
pub fn quickdraw_fractional_priority(b: &mut Battle, a: &Args) -> Val {
    if super::p::is_status(b, a) || !b.random_chance(3.0, 10) {
        return Val::U;
    }
    add!(b, "|-activate|{}|ability: Quick Draw", b.nm(a.target));
    Val::N(0.1)
}
//= 7513f1fe ability:quarkdrive.onTerrainChange
pub fn quarkdrive_terrain_change(b: &mut Battle, a: &Args) -> Val {
    if b.is_terrain(cn::ELECTRICTERRAIN) {
        b.add_volatile(a.target, cn::QUARKDRIVE, NONE, Fx::NONE);
    } else if b.vol(a.target, cn::QUARKDRIVE).is_none_or(|s| s.d[1] == 0) {
        b.remove_volatile(a.target, cn::QUARKDRIVE);
    }
    Val::U
}
//= 63982fa1 ability:quarkdrive.onEnd
pub fn quarkdrive_end(b: &mut Battle, a: &Args) -> Val {
    b.delete_vol(a.target, cn::QUARKDRIVE);
    add!(b, "|-end|{}|Quark Drive|[silent]", b.nm(a.target));
    Val::U
}
