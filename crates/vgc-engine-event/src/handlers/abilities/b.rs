//! Handlers on abilities, and on their conditions: B.

use super::super::prelude::*;
use crate::ids::sp;
use crate::dex::Multihit;

//= 92c4278e ability:baddreams.onResidual
pub fn baddreams_residual(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).hp == 0 {
        return Val::U;
    }
    for t in b.foes(a.target, false) {
        if b.p(t).status == cn::SLP || b.has_ability(t, ab::COMATOSE) {
            b.damage(b.base_maxhp(t) / 8.0, t, a.target, Fx::NONE);
        }
    }
    Val::U
}
//= 120f0f8f ability:battery.onAllyBasePower
pub fn battery_base_power(b: &mut Battle, a: &Args) -> Val {
    if a.target != b.st().target && b.mc(a) == Cat::Special { b.chain_modify(5325.0, 4096.0) } else { Val::U }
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
//= ce62b1d2 ability:beastboost.onSourceAfterFaint +1
pub fn beastboost_after_faint(b: &mut Battle, a: &Args) -> Val {
    if b.is_move(a.fx) {
        let s = b.best_stat(a.source);
        b.boost(Boosts::of(&[(s, a.relay.n0() as i8)]), a.source, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 6ea54902 ability:berserk.onAfterMoveSecondary
pub fn berserk_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] = 2;
    let (t, k) = (a.target, *b.m(a.fx.m));
    if !is_poke(a.source) || a.source == t || b.p(t).hp == 0 || k.total_damage == 0 {
        return Val::U;
    }
    let Some(last) = b.last_attacked_by(t) else { return Val::U };
    let damage = if k.multihit != Multihit::None && !k.is(mp::SMART_TARGET) { k.total_damage } else { last.damage.max(0) as i32 };
    let (hp, half) = (b.p(t).hp as f64, b.p(t).maxhp as f64 / 2.0);
    if hp <= half && hp + damage as f64 > half {
        b.boost(Boosts::of(&[(SPA, 1)]), t, t, Fx::NONE, false, false);
    }
    Val::U
}
//= f9b32c45 ability:berserk.onDamage
/// `d[0]`: `checkedBerserk`, 0 unset, 1 false, 2 true.
pub fn berserk_damage(b: &mut Battle, a: &Args) -> Val {
    let one_hit = b.is_move(a.fx) && if a.fx.m == NOMV { b.md(a.fx.e.id()).multihit } else { b.m(a.fx.m).multihit } == Multihit::None;
    b.stm().d[0] = if one_hit && !b.suppressing_secondaries() { 1 } else { 2 };
    Val::U
}
//= 543fed51 ability:berserk.onTryEatItem
pub fn berserk_try_eat_item(b: &mut Battle, a: &Args) -> Val {
    const HEALING: [u16; 9] = [
        it::AGUAVBERRY, it::ENIGMABERRY, it::FIGYBERRY, it::IAPAPABERRY, it::MAGOBERRY, it::SITRUSBERRY, it::WIKIBERRY, it::ORANBERRY,
        it::BERRYJUICE,
    ];
    if !matches!(a.relay, Val::E(e) if HEALING.contains(&e.id())) {
        return Val::T;
    }
    match b.st().d[0] {
        0 => Val::U,
        x => Val::b(x == 2),
    }
}
//= 6df7752f ability:bigpecks.onTryBoost
pub fn bigpecks_try_boost(b: &mut Battle, a: &Args) -> Val {
    stat_guard(b, a, Some(DEF), true, "Big Pecks")
}
//= 7e4ca0da ability:blaze.onBasePower
pub fn blaze_base_power(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::FIRE)
}
//= fc24c477 ability:blaze.onModifyAtk
//= 90c7811f ability:blaze.onModifySpA
pub fn pinch_fire(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::FIRE)
}
//= 287efa52 ability:bulletproof.onTryHit
pub fn bulletproof_try_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.m(a.fx.m).flag(mf::BULLET) {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] ability: Bulletproof", b.nm(a.target));
    Val::Null
}
//= 3ad00057 ability:beadsofruin.onStart
pub fn beadsofruin_start(b: &mut Battle, a: &Args) -> Val {
    ruin_start(b, a)
}
//= 70a613c6 ability:beadsofruin.onAnyModifySpD
pub fn beadsofruin_modify_sp_d(b: &mut Battle, a: &Args) -> Val {
    ruin(b, a, 3, true)
}
//= fde5f104 ability:battlebond.onSourceAfterFaint
pub fn battlebond_after_faint_g9(b: &mut Battle, a: &Args) -> Val {
    let p = a.source;
    if !is_poke(p) || b.p(p).bond_triggered || b.et(a.fx.e) != Et::Move {
        return Val::U;
    }
    let k = b.p(p);
    if k.species == sp::GRENINJABOND && k.hp > 0 && !k.transformed && b.sides[k.side as usize ^ 1].pokemon_left > 0 {
        b.boost(Boosts::of(&[(ATK, 1), (SPA, 1), (SPE, 1)]), p, p, b.effect, false, false);
        add!(b, "|-activate|{}|ability: Battle Bond", b.nm(p));
        b.pm(p).bond_triggered = true;
    }
    Val::U
}
