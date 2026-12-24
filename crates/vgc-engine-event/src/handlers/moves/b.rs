//! Handlers on moves, and on the conditions Showdown defines with them: B.

use super::super::prelude::*;

//= 03b71e59 move:banefulbunker.onPrepareHit
pub fn protect_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.will_act() && b.run_event(ev::STALL_MOVE, a.target, NONE, Fx::NONE, Val::U).truthy())
}
//= 7a37fe7d move:banefulbunker.onHit
pub fn protect_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::STALL, NONE, Fx::NONE);
    Val::U
}
//= 6efa939e move:batonpass.onHit
pub fn batonpass_hit(b: &mut Battle, a: &Args) -> Val {
    if b.can_switch(b.p(a.target).side) == 0 || b.has_vol(a.target, cn::COMMANDED) {
        b.attr_last_move("[still]");
        add!(b, "|-fail|{}", b.nm(a.target));
        return Val::NotFail;
    }
    Val::U
}
//= 5b427bf9 move:batonpass.self.onHit
pub fn batonpass_self_hit(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).skip_pursuit = true;
    Val::U
}
