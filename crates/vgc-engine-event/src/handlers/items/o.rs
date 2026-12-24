//! Handlers on items, and on their conditions: O.

use super::super::prelude::*;

//= c211f7fc item:oranberry.onUpdate
pub fn sitrusberry_update(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.hp as f64 <= k.maxhp as f64 / 2.0 {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
