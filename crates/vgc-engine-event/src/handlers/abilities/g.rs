//! Handlers on abilities, and on their conditions: G.

use super::super::prelude::*;

//= 7b100e5b ability:guts.onModifyAtk
pub fn guts_modify_atk(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
