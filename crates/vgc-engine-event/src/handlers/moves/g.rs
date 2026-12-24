//! Handlers on moves, and on the conditions Showdown defines with them: G.

use super::super::prelude::*;

//= 3ce6fbda move:gyroball.basePowerCallback
pub fn gyroball_base_power(b: &mut Battle, a: &Args) -> Val {
    let foe = b.get_stat(a.source, SPE, false, false);
    let own = b.get_stat(a.target, SPE, false, false);
    Val::N(((25.0 * foe / own.max(1.0)).floor() + 1.0).min(150.0))
}
