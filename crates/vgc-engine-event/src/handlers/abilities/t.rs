//! Handlers on abilities, and on their conditions: T.

use super::super::prelude::*;

//= cadc4b99 ability:technician.onBasePower
pub fn technician_base_power(b: &mut Battle, a: &Args) -> Val {
    if modify4096(a.relay.n0(), b.event.modifier as f64) <= 60.0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 60f3c8c6 ability:torrent.onModifyAtk
//= ae60db4a ability:torrent.onModifySpA
pub fn pinch_water(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::WATER)
}
//= a6a385ed ability:torrent.onBasePower
pub fn torrent_base_power(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::WATER)
}
