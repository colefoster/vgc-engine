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

//= e1c0c672 item:oranberry.onTryEatItem
pub fn oranberry_try_eat(b: &mut Battle, a: &Args) -> Val {
    if b.run_event(ev::TRY_HEAL, a.target, NONE, b.effect, Val::N(10.0)).truthy() { Val::U } else { Val::F }
}
//= 78a1db9c item:oranberry.onEat
pub fn oranberry_eat(b: &mut Battle, _: &Args) -> Val {
    b.heal_t(10.0);
    Val::U
}
//= 3611bc30 item:occaberry.onSourceModifyDamage
pub fn occaberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::FIRE)
}
