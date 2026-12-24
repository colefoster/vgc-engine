//! Handlers on items, and on their conditions: T.

use super::super::prelude::*;

//= 8a569e07 item:toxicorb.onResidual
pub fn toxicorb_residual(b: &mut Battle, a: &Args) -> Val {
    b.try_set_status(a.target, cn::TOX, a.target, Fx::NONE);
    Val::U
}
