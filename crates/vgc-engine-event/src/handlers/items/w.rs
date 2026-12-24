//! Handlers on items, and on their conditions: W.

use super::super::prelude::*;

//= 61c83e37 item:watergem.onSourceTryPrimaryHit
pub fn watergem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PLEDGECOMBO) { Val::U } else { use_gem(b, a, ty::WATER) }
}
//= 2fb5ca58 item:wiseglasses.onBasePower
pub fn wiseglasses_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Special { b.chain_modify(4505.0, 4096.0) } else { Val::U }
}
