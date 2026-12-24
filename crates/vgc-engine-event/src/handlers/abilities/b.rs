//! Handlers on abilities, and on their conditions: B.

use super::super::prelude::*;
use crate::ids::sp;

//= fc24c477 ability:blaze.onModifyAtk
//= 90c7811f ability:blaze.onModifySpA
pub fn pinch_fire(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::FIRE)
}
//= 7e4ca0da ability:blaze.onBasePower
pub fn blaze_base_power(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::FIRE)
}
//= d7dd59bc ability:battlebond.onModifyMove
pub fn battlebond_modify_move(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).id == mv::WATERSHURIKEN && b.p(a.target).species == sp::GRENINJAASH && !b.p(a.target).transformed {
        b.mm(a.fx.m).multihit = Multihit::Fixed(3);
    }
    Val::U
}
//= e25f4b3a ability:battlebond.onSourceAfterFaint
pub fn battlebond_after_faint(b: &mut Battle, a: &Args) -> Val {
    let p = a.source;
    if !is_poke(p) || b.p(p).bond_triggered || b.et(a.fx.e) != Et::Move {
        return Val::U;
    }
    let k = b.p(p);
    if k.species == sp::GRENINJABOND && k.hp > 0 && !k.transformed && b.sides[k.side as usize ^ 1].pokemon_left > 0 {
        add!(b, "|-activate|{}|ability: Battle Bond", b.nm(p));
        b.forme_change(p, sp::GRENINJAASH, b.effect, true, "");
        let k = b.pm(p);
        k.forme_regression = true;
        k.bond_triggered = true;
    }
    Val::U
}
