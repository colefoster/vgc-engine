//! Handlers on items, and on their conditions: R.

use super::super::prelude::*;
use crate::ids::sp;

//= 8b2d8593 item:rawstberry.onUpdate
pub fn rawstberry_update(b: &mut Battle, a: &Args) -> Val {
    eat_for_status(b, a, &[cn::BRN])
}
//= 0b8661e8 item:rawstberry.onEat
pub fn rawstberry_eat(b: &mut Battle, a: &Args) -> Val {
    cure_of_status(b, a, &[cn::BRN])
}
//= 24a0c4cb item:redorb.onSwitchIn
pub fn redorb_switch_in(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.is_active && k.base_species == sp::GROUDON && !k.transformed {
        b.forme_change(a.target, sp::GROUDONPRIMAL, b.effect, true, "");
    }
    Val::U
}
//= f55159b7 item:redorb.onTakeItem
pub fn redorb_take_item(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.base_base(a.target) != sp::GROUDON)
}
