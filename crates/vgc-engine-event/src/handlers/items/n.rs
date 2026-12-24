//! Handlers on items, and on their conditions: N.

use super::super::prelude::*;

//= d473bbbe item:normalgem.onSourceTryPrimaryHit
pub fn normalgem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PLEDGECOMBO) { Val::U } else { use_gem(b, a, ty::NORMAL) }
}
//= 81122df9 item:nevermeltice.onModifySpA
pub fn nevermeltice_modify_spa(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::ICE)
}
