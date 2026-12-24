//! Handlers on abilities, and on their conditions: L.

use super::super::prelude::*;

//= 3f9bee10 ability:lightmetal.onModifyWeight
pub fn lightmetal_modify_weight(_: &mut Battle, a: &Args) -> Val {
    Val::N(trunc(a.relay.n0() / 2.0))
}
