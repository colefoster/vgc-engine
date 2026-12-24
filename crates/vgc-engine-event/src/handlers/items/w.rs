//! Handlers on items, and on their conditions: W.

use super::super::prelude::*;

//= 2fb5ca58 item:wiseglasses.onBasePower
pub fn wiseglasses_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Special { b.chain_modify(4505.0, 4096.0) } else { Val::U }
}
