//! Handlers on items, and on their conditions: P.

use super::super::prelude::*;

//= 94f90ccc item:pechaberry.onUpdate
pub fn pechaberry_update(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.p(a.target).status, cn::PSN | cn::TOX) {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
//= 7d03acfc item:pechaberry.onEat
pub fn pechaberry_eat(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.p(a.target).status, cn::PSN | cn::TOX) {
        b.cure_status(a.target, false);
    }
    Val::U
}
//= 474792a0 item:persimberry.onUpdate
pub fn persimberry_update(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::CONFUSION) {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
//= 2ffcdd8a item:persimberry.onEat
pub fn persimberry_eat(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::CONFUSION);
    Val::U
}
