//! Handlers on moves, and on the conditions Showdown defines with them: J.

use super::super::prelude::*;

//= 17f75816 move:jawlock.onHit
pub fn jawlock_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    if !b.run_trapping_immunity(p) || !b.run_trapping_immunity(t) || b.has_vol(p, cn::TRAPPED) || b.has_vol(t, cn::TRAPPED) {
        return Val::F;
    }
    b.add_linked_volatile(p, cn::TRAPPED, t, a.fx, cn::TRAPPER);
    b.add_linked_volatile(t, cn::TRAPPED, p, a.fx, cn::TRAPPER);
    Val::U
}
//= 8dc6c7f5 move:judgment.onModifyType
pub fn judgment_modify_type(b: &mut Battle, a: &Args) -> Val {
    if b.ignoring_item(a.target) {
        return Val::U;
    }
    let d = &b.dex.items[b.p(a.target).item as usize];
    if d.plate != 0 && !d.z_crystal {
        b.mm(a.fx.m).ty = d.plate;
    }
    Val::U
}
//= eb6756fe move:jumpkick.onMoveFail
pub fn jumpkick_move_fail(b: &mut Battle, a: &Args) -> Val {
    super::h::crash(b, a, mv::JUMPKICK)
}
//= cecff4a2 move:junglehealing.onHit
pub fn junglehealing_hit(b: &mut Battle, a: &Args) -> Val {
    let healed = b.heal_t(modify(b.p(a.target).maxhp as f64, 0.25)).truthy();
    Val::b(b.cure_status(a.target, false) || healed)
}
