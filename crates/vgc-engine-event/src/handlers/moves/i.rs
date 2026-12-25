//! Handlers on moves, and on the conditions Showdown defines with them: I.

use super::super::prelude::*;
use crate::ids::sp;

//= 8811cded condition:iceball.onStart
/// `d[0]`: hitCount; `d[1]`: contactHitCount.
pub fn rollout_start(b: &mut Battle, _: &Args) -> Val {
    b.stm().d = [0; 4];
    Val::U
}
//= ebf9baf8 move:iceball.basePowerCallback
pub fn iceball_base_power(b: &mut Battle, a: &Args) -> Val {
    super::r::rolling_base_power(b, a, cn::ICEBALL)
}
//= 946ae114 move:iceball.onModifyMove
pub fn iceball_modify_move(b: &mut Battle, a: &Args) -> Val {
    super::r::rolling_modify_move(b, a, cn::ICEBALL)
}
//= 29dd291f move:iceball.onAfterMove
pub fn iceball_after_move(b: &mut Battle, a: &Args) -> Val {
    super::r::rolling_after_move(b, a, cn::ICEBALL)
}
//= 04a96873 condition:iceball.onResidual
pub fn iceball_residual(b: &mut Battle, a: &Args) -> Val {
    super::r::rolling_residual(b, a, cn::ICEBALL)
}
//= 3c702c63 move:imprison.onTryHit
pub fn imprison_try_hit_g4(b: &mut Battle, a: &Args) -> Val {
    let own = *b.p(a.target);
    let shared = b.foes(a.target, false).into_iter().any(|t| own.slots().iter().any(|s| b.p(t).has_move(s.id)));
    if shared { Val::U } else { Val::F }
}
//= 3393acfc condition:imprison.onStart
pub fn imprison_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|move: Imprison", b.nm(a.target));
    Val::U
}
//= 34918506 condition:imprison.onFoeDisableMove
pub fn imprison_foe_disable_move(b: &mut Battle, a: &Args) -> Val {
    let by = b.st().source;
    for i in 0..b.p(by).slots().len() {
        let id = b.p(by).slots()[i].id;
        if id != mv::STRUGGLE {
            b.disable_move(a.target, id, true, Fx::NONE);
        }
    }
    b.pm(a.target).maybe_disabled = true;
    Val::U
}
//= 73fcc7a1 condition:imprison.onFoeBeforeMove
pub fn imprison_foe_before_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if k.id == mv::STRUGGLE || k.z_or_max || !b.p(b.st().source).has_move(k.id) {
        return Val::U;
    }
    add!(b, "|cant|{}|move: Imprison|{}", b.nm(a.target), b.name(a.fx.e));
    Val::F
}
fn incinerate(b: &mut Battle, a: &Args, burns: bool) -> Val {
    let item = b.p(a.target).item;
    if burns && b.take_item(a.target, a.source) != 0 {
        add!(b, "|-enditem|{}|{}|[from] move: Incinerate", b.nm(a.target), b.name(Eff::it(item)));
    }
    Val::U
}
//= 5ebfb4f3 move:incinerate.onHit
pub fn incinerate_hit(b: &mut Battle, a: &Args) -> Val {
    let d = &b.dex.items[b.p(a.target).item as usize];
    incinerate(b, a, d.is_berry || d.is_gem)
}
//= 3f03889a move:incinerate.onHit
pub fn incinerate_hit_g5(b: &mut Battle, a: &Args) -> Val {
    incinerate(b, a, b.dex.items[b.p(a.target).item as usize].is_berry)
}
//= 23d87a87 condition:ingrain.onStart
pub fn ingrain_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|move: Ingrain", b.nm(a.target));
    Val::U
}
//= f808099e condition:ingrain.onDragOut
pub fn ingrain_drag_out(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Ingrain", b.nm(a.target));
    Val::Null
}
//= 9c7d1235 move:instruct.onHit
pub fn instruct_hit(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    let k = b.p(t);
    let id = k.last_move;
    let d = b.md(id);
    let fails = id == 0
        || b.has_vol(t, cn::DYNAMAX)
        || d.flag(mf::FAILINSTRUCT | mf::CHARGE | mf::RECHARGE)
        || k.last_move_z
        || d.is(mp::IS_Z | mp::IS_MAX)
        || [cn::BEAKBLAST, cn::FOCUSPUNCH, cn::SHELLTRAP].iter().any(|&v| b.has_vol(t, v))
        || k.slot(id).is_some_and(|s| s.pp == 0);
    if fails {
        return Val::F;
    }
    add!(b, "|-singleturn|{}|move: Instruct|[of] {}", b.nm(t), b.nm(a.source));
    let loc = b.p(t).last_move_target_loc;
    b.prioritize_choice(Action { mv: id, target_loc: loc, ..Action::new(Ch::Move, t) });
    Val::U
}
//= b8244f89 condition:iondeluge.onFieldStart
pub fn iondeluge_field_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-fieldactivate|move: Ion Deluge");
    match a.fx.e {
        e if e == Eff::mv(mv::IONDELUGE) => b.hint("Normal-type moves become Electric-type after using Ion Deluge.", false, NONE),
        e if e == Eff::mv(mv::PLASMAFISTS) => b.hint("Normal-type moves become Electric-type after using Plasma Fists.", false, NONE),
        _ => b.stop("only Ion Deluge and Plasma Fists start it: condition:iondeluge.onFieldStart"),
    }
    Val::U
}
//= 2d419ce0 condition:iondeluge.onModifyType
pub fn iondeluge_modify_type(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::NORMAL {
        b.mm(a.fx.m).ty = ty::ELECTRIC;
    }
    Val::U
}
//= 7a40d4ca move:infernalparade.basePowerCallback
pub fn infernalparade_base_power(b: &mut Battle, a: &Args) -> Val {
    super::h::hex_base_power(b, a)
}
//= 74a14aa9 move:ivycudgel.onPrepareHit
pub fn ivycudgel_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    let t = b.mt(a);
    if t != ty::GRASS && b.log.is_some() {
        b.attr_last_move(&["[anim] Ivy Cudgel ", ty::NAMES[t as usize]].concat());
    }
    Val::U
}
//= 763ceb73 move:ivycudgel.onModifyType
pub fn ivycudgel_modify_type(b: &mut Battle, a: &Args) -> Val {
    let t = match b.p(a.target).species {
        sp::OGERPONWELLSPRING | sp::OGERPONWELLSPRINGTERA => ty::WATER,
        sp::OGERPONHEARTHFLAME | sp::OGERPONHEARTHFLAMETERA => ty::FIRE,
        sp::OGERPONCORNERSTONE | sp::OGERPONCORNERSTONETERA => ty::ROCK,
        _ => return Val::U,
    };
    b.mm(a.fx.m).ty = t;
    Val::U
}
//= 2e624ec9 move:icespinner.onAfterHit
pub fn icespinner_after_hit(b: &mut Battle, _: &Args) -> Val {
    b.clear_terrain();
    Val::U
}
//= 260d7581 move:icespinner.onAfterSubDamage
pub fn icespinner_after_sub_damage(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.source).hp > 0 {
        b.clear_terrain();
    }
    Val::U
}
