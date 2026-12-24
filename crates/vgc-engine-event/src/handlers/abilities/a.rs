//! Handlers on abilities, and on their conditions: A.

use super::super::prelude::*;

//= d7e10cdd ability:analytic.onBasePower
pub fn analytic_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.all_active(false).into_iter().any(|t| t != a.target && b.will_move(t).is_some()) { Val::U } else { b.chain_modify(5325.0, 4096.0) }
}
//= aa7de9e2 ability:asoneglastrier.onEnd
pub fn unnerve_end(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 0;
    Val::U
}
//= 9fa3b3d3 ability:asoneglastrier.onFoeTryEatItem
pub fn unnerve_try_eat_item(b: &mut Battle, _: &Args) -> Val {
    Val::b(b.st().d[0] == 0)
}

/// Air Lock and Cloud Nine share all but their names. `Battle::suppressing_weather` reads `ending`.
//= 56cf5b1c ability:airlock.onStart +1
pub fn airlock_start(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).ability_state.ending = false;
    b.each_event(ev::WEATHER_CHANGE, b.effect, Val::U);
    Val::U
}
//= ddfd4288 ability:airlock.onEnd +1
pub fn airlock_end(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).ability_state.ending = true;
    b.each_event(ev::WEATHER_CHANGE, b.effect, Val::U);
    Val::U
}
//= 7d63ef35 ability:airlock.onSwitchIn
pub fn airlock_switch_in(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-ability|{}|Air Lock", b.nm(a.target));
    airlock_start(b, a)
}
//= 1046c12e ability:airlock.onSwitchIn +1
pub fn airlock_switch_in_g4(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).ability_state.ending = false;
    Val::U
}
//= 4b04d56e ability:airlock.onStart +1
pub fn airlock_start_g4(b: &mut Battle, a: &Args) -> Val {
    airlock_switch_in_g4(b, a)
}
