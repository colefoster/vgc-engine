//! Handlers on abilities, and on their conditions: G.

use super::super::prelude::*;

//= 7b100e5b ability:guts.onModifyAtk
pub fn guts_modify_atk(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= a4bd9ff1 ability:gluttony.onStart
//= 12a1a796 ability:gluttony.onDamage
/// `pokemon.abilityState.gluttony`.
pub fn gluttony_set(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).ability_state.d[0] = 1;
    Val::U
}
