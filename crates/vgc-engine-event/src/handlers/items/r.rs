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
//= bcf8c8b0 item:rockgem.onSourceTryPrimaryHit
pub fn rockgem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::ROCK)
}
//= 376f1ba9 item:rockincense.onBasePower item:stoneplate.onBasePower
pub fn rockincense_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::ROCK)
}
//= a9164fb8 item:rustedshield.onTakeItem
pub fn rustedshield_take(b: &mut Battle, a: &Args) -> Val {
    bound_to(b, a, 889)
}
//= 3645b4bd item:rustedsword.onTakeItem
pub fn rustedsword_take(b: &mut Battle, a: &Args) -> Val {
    bound_to(b, a, 888)
}
