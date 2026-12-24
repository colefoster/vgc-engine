//! Handlers on moves, and on the conditions Showdown defines with them: I.

use super::super::prelude::*;

//= 8811cded condition:iceball.onStart
/// `d[0]`: hitCount; `d[1]`: contactHitCount.
pub fn rollout_start(b: &mut Battle, _: &Args) -> Val {
    b.stm().d = [0; 4];
    Val::U
}
