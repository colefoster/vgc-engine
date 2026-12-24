//! Handlers on items, and on their conditions: W.

use super::super::prelude::*;

//= 9e28abd8 item:wacanberry.onSourceModifyDamage
pub fn wacanberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::ELECTRIC)
}
//= 61c83e37 item:watergem.onSourceTryPrimaryHit
pub fn watergem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PLEDGECOMBO) { Val::U } else { use_gem(b, a, ty::WATER) }
}
//= ce15c930 item:widelens.onSourceModifyAccuracy
pub fn widelens_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) { b.chain_modify(4505.0, 4096.0) } else { Val::U }
}
//= 9e2f3290 item:widelens.onSourceModifyAccuracy
pub fn widelens_modify_accuracy_g4(_: &mut Battle, a: &Args) -> Val {
    if let Val::N(x) = a.relay { Val::N(x * 1.1) } else { Val::U }
}
//= 056733ed item:wikiberry.onEat
pub fn wikiberry_eat(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 3.0, SPA)
}
//= db174da2 item:wikiberry.onEat
pub fn wikiberry_eat_g7(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 2.0, SPA)
}
//= 5b72c4a6 item:wikiberry.onEat
pub fn wikiberry_eat_g6(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 8.0, SPA)
}
//= 2fb5ca58 item:wiseglasses.onBasePower
pub fn wiseglasses_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Special { b.chain_modify(4505.0, 4096.0) } else { Val::U }
}
