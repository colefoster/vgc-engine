//! Handlers on items, and on their conditions: R.

use super::super::prelude::*;

//= 8b2d8593 item:rawstberry.onUpdate
pub fn rawstberry_update(b: &mut Battle, a: &Args) -> Val {
    eat_for_status(b, a, &[cn::BRN])
}
//= 0b8661e8 item:rawstberry.onEat
pub fn rawstberry_eat(b: &mut Battle, a: &Args) -> Val {
    cure_of_status(b, a, &[cn::BRN])
}
