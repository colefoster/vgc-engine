//! Handlers on abilities, and on their conditions: B.

use super::super::prelude::*;

//= fc24c477 ability:blaze.onModifyAtk
//= 90c7811f ability:blaze.onModifySpA
pub fn pinch_fire(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::FIRE)
}
//= 7e4ca0da ability:blaze.onBasePower
pub fn blaze_base_power(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::FIRE)
}
