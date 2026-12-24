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
