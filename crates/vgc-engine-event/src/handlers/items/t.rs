//! Handlers on items, and on their conditions: T.

use super::super::prelude::*;

//= 8a569e07 item:toxicorb.onResidual
pub fn toxicorb_residual(b: &mut Battle, a: &Args) -> Val {
    b.try_set_status(a.target, cn::TOX, a.target, Fx::NONE);
    Val::U
}
//= 17050357 item:twistedspoon.onModifySpA
pub fn twistedspoon_modify_spa(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::PSYCHIC)
}
