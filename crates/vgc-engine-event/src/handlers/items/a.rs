//! Handlers on items, and on their conditions: A.

use super::super::prelude::*;

//= 9cb1439c item:assaultvest.onDisableMove
pub fn taunt_disable_move(b: &mut Battle, a: &Args) -> Val {
    for i in 0..b.p(a.target).slots().len() {
        let id = b.p(a.target).slots()[i].id;
        if taunted(b, id) {
            b.disable_move(a.target, id, false, Fx::NONE);
        }
    }
    Val::U
}
