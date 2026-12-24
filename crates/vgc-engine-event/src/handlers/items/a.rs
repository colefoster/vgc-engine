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

//= dd34701a item:aspearberry.onUpdate
pub fn aspearberry_update(b: &mut Battle, a: &Args) -> Val {
    eat_for_status(b, a, &[cn::FRZ])
}
//= 1eeab3b4 item:aspearberry.onEat
pub fn aspearberry_eat(b: &mut Battle, a: &Args) -> Val {
    cure_of_status(b, a, &[cn::FRZ])
}
