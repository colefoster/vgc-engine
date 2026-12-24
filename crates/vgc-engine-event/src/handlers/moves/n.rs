//! Handlers on moves, and on the conditions Showdown defines with them: N.

use super::super::prelude::*;

//= 4a430185 condition:nightmare.onStart
pub fn nightmare_start(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != cn::SLP && !b.has_ability(a.target, ab::COMATOSE) {
        return Val::F;
    }
    add!(b, "|-start|{}|Nightmare", b.nm(a.target));
    Val::U
}
//= 6454c59a condition:nightmare.onAfterMoveSelf
pub fn nightmare_after_move_self_g2(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status == cn::SLP {
        b.dmg(b.base_maxhp(a.target) / 4.0);
    }
    Val::U
}
