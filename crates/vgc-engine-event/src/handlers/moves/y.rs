//! Handlers on moves, and on the conditions Showdown defines with them: Y.

use super::super::prelude::*;
//= 0d867456 move:yawn.onTryHit
pub fn yawn_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 || !b.run_status_immunity(a.target, cn::SLP, false) { Val::F } else { Val::U }
}
//= 39972974 condition:yawn.onStart
pub fn yawn_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|move: Yawn|[of] {}", b.nm(a.target), b.nm(a.source));
    Val::U
}
//= 8be30105 condition:yawn.onEnd
pub fn yawn_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|move: Yawn|[silent]", b.nm(a.target));
    let by = b.st().source;
    b.try_set_status(a.target, cn::SLP, by, Fx::NONE);
    Val::U
}
