//! Handlers on moves, and on the conditions Showdown defines with them: V.

use super::super::prelude::*;
//= 0d1ce601 move:venomdrench.onHit
pub fn venomdrench_hit(b: &mut Battle, a: &Args) -> Val {
    if !matches!(b.p(a.target).status, cn::PSN | cn::TOX) {
        return Val::F;
    }
    Val::b(b.boost(Boosts::of(&[(ATK, -1), (SPA, -1), (SPE, -1)]), a.target, a.source, a.fx, false, false).truthy())
}
