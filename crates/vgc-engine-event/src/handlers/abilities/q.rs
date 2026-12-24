//! Handlers on abilities, and on their conditions: Q.

use super::super::prelude::*;

//= 5c6bd845 ability:quickfeet.onModifySpe
pub fn quickfeet_modify_spe(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
