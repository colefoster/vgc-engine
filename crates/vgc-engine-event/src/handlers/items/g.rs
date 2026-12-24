//! Handlers on items, and on their conditions: G.

use super::super::prelude::*;

//= c8ec7840 item:goldberry.onTryEatItem
pub fn goldberry_try_eat(b: &mut Battle, a: &Args) -> Val {
    if b.run_event(ev::TRY_HEAL, a.target, NONE, b.effect, Val::N(30.0)).truthy() { Val::U } else { Val::F }
}
//= f5944bec item:goldberry.onEat
pub fn goldberry_eat(b: &mut Battle, _: &Args) -> Val {
    b.heal_t(30.0);
    Val::U
}
