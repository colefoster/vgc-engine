//! Handlers on moves, and on the conditions Showdown defines with them: O.

use super::super::prelude::*;

//= 4d7f0964 move:outrage.onMoveFail
pub fn outrage_move_fail_g2(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.source, cn::LOCKEDMOVE, NONE, Fx::NONE);
    Val::U
}
