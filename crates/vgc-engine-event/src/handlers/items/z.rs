//! Handlers on items, and on their conditions: Z.

use super::super::prelude::*;
use crate::ids::sp;

//= 23a34de7 item:zoomlens.onSourceModifyAccuracy
/// `onSourceModifyAccuracy(accuracy, target)`
pub fn zoomlens_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) && b.will_move(a.target).is_none() { b.chain_modify(4915.0, 4096.0) } else { Val::U }
}
//= d71552c0 item:zoomlens.onSourceModifyAccuracy
pub fn zoomlens_modify_accuracy_g4(b: &mut Battle, a: &Args) -> Val {
    match a.relay {
        Val::N(x) if b.will_move(a.target).is_none() => Val::N(x * 1.2),
        _ => Val::U,
    }
}
//= ab3770d0 item:zygardite.onTakeItem
pub fn zygardite_take_item(b: &mut Battle, a: &Args) -> Val {
    stays_with(b, a, sp::ZYGARDE)
}
