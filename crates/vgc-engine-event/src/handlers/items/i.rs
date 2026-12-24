//! Handlers on items, and on their conditions: I.

use super::super::prelude::*;

//= 5d3e002e item:icicleplate.onBasePower item:nevermeltice.onBasePower
pub fn icicleplate_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::ICE)
}
//= c844d820 item:insectplate.onBasePower item:silverpowder.onBasePower
pub fn insectplate_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::BUG)
}
//= fee1341e item:ironplate.onBasePower item:metalcoat.onBasePower
pub fn ironplate_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::STEEL)
}
