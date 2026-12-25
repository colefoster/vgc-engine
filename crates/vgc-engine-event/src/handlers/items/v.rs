//! Handlers on items, and on their conditions: V.

use super::super::prelude::*;

//= ab8d92a5 item:vilevial.onBasePower
/// `user.baseSpecies.num === -66`: Venomicon, a CAP species that no generation's data here has (ids.rs).
pub fn vilevial_base_power(_: &mut Battle, _: &Args) -> Val {
    Val::U
}
//= a11c708f item:vilevial.onTakeItem
pub fn vilevial_take(_: &mut Battle, _: &Args) -> Val {
    Val::T
}
