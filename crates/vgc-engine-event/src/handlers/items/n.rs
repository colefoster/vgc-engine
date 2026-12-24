//! Handlers on items, and on their conditions: N.

use super::super::prelude::*;

//= 81122df9 item:nevermeltice.onModifySpA
pub fn nevermeltice_modify_spa(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::ICE)
}
