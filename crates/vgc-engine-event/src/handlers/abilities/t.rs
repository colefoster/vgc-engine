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
//= 8b0caf82 ability:tangledfeet.onModifyAccuracy
pub fn tangledfeet_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) && is_poke(a.target) && b.has_vol(a.target, cn::CONFUSION) { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= 0cdf5e97 ability:tanglinghair.onDamagingHit
pub fn tanglinghair_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    super::g::gooey_damaging_hit(b, a)
}
//= 1ab1624b ability:telepathy.onTryHit
pub fn telepathy_try_hit(b: &mut Battle, a: &Args) -> Val {
    if a.target == a.source || !b.is_ally(a.target, a.source) || b.mc(a) == Cat::Status {
        return Val::U;
    }
    add!(b, "|-activate|{}|ability: Telepathy", b.nm(a.target));
    Val::Null
}
//= 60fb578f ability:teravolt.onStart
//= 91eb8645 ability:turboblaze.onStart
pub fn teravolt_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-ability|{}|{}", b.nm(a.target), b.name(b.effect.e));
    Val::U
}
//= cde7d29e ability:thickfat.onSourceModifyAtk
//= 8e941869 ability:thickfat.onSourceModifySpA
//= 1375720f ability:thickfat.onSourceBasePower
pub fn thickfat_weaken(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.mt(a), ty::ICE | ty::FIRE) { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= aa99adeb ability:tintedlens.onModifyDamage
pub fn tintedlens_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.hit_data(a, a.source).type_mod < 0 { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= ce134374 ability:toughclaws.onBasePower
pub fn toughclaws_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::CONTACT) { b.chain_modify(5325.0, 4096.0) } else { Val::U }
}
//= 765f3d9e ability:toxicboost.onBasePower
pub fn toxicboost_base_power(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.p(a.target).status, cn::PSN | cn::TOX) && b.mc(a) == Cat::Physical { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 559774f7 ability:trace.onStart
/// `d[0]`: seek.
pub fn trace_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let mut seek = !b.foes(p, false).into_iter().any(|t| b.p(t).ability == ab::NOABILITY);
    if b.has_item(p, it::ABILITYSHIELD) {
        add!(b, "|-block|{}|item: Ability Shield", b.nm(p));
        seek = false;
    }
    b.stm().d[0] = seek as i16;
    if seek {
        b.single(ev::UPDATE, crate::dex::pre::ON, b.effect.e, b.state, p, NONE, Fx::NONE, Val::U);
    }
    Val::U
}
fn untraceable(b: &Battle, t: P) -> bool {
    b.dex.abilities[b.p(t).ability as usize].flags & crate::ids::af::NOTRACE != 0
}
/// The holder takes the ability of one of `l`.
fn trace_one(b: &mut Battle, p: P, l: crate::battle::Mons) -> Val {
    if l.n > 0 {
        let t = l.v[b.prng.random(l.n as u32) as usize];
        b.set_ability(p, b.p(t).ability, t, Fx::NONE, false, false);
    }
    Val::U
}
//= f16a11be ability:trace.onUpdate
pub fn trace_update(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] == 0 {
        return Val::U;
    }
    let mut l = crate::battle::Mons::EMPTY;
    b.foes(a.target, false).into_iter().filter(|&t| !untraceable(b, t) && b.p(t).ability != ab::NOABILITY).for_each(|t| l.push(t));
    trace_one(b, a.target, l)
}
//= 2696d39b ability:trace.onUpdate
pub fn trace_update_g4(b: &mut Battle, a: &Args) -> Val {
    let l = b.foes(a.target, false);
    if b.st().d[0] == 0 || l.n == 0 {
        return Val::U;
    }
    let t = l.v[b.prng.random(l.n as u32) as usize];
    if !untraceable(b, t) {
        b.set_ability(a.target, b.p(t).ability, t, Fx::NONE, false, false);
    }
    Val::U
}
//= ec8fd8c1 ability:trace.onStart
pub fn trace_start_g3(b: &mut Battle, a: &Args) -> Val {
    trace_one(b, a.target, b.foes(a.target, false))
}
//= 16e73558 ability:transistor.onModifyAtk
//= bd52fd56 ability:transistor.onModifySpA
pub fn transistor_boost_g8(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::ELECTRIC { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= e5a697e9 ability:triage.onModifyPriority
pub fn triage_modify_priority(b: &mut Battle, a: &Args) -> Val {
    if a.fx.m != NOMV && b.m(a.fx.m).flag(mf::HEAL) { Val::N(a.relay.n0() + 3.0) } else { Val::U }
}
//= d39d5b28 ability:truant.onStart
pub fn truant_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    b.remove_volatile(p, cn::TRUANT);
    if b.p(p).active_turns != 0 && (b.p(p).move_this_turn_result != Tri::U || b.will_move(p).is_none()) {
        b.add_volatile(p, cn::TRUANT, NONE, Fx::NONE);
    }
    Val::U
}
//= b8d1787b ability:truant.onBeforeMove
pub fn truant_before_move(b: &mut Battle, a: &Args) -> Val {
    if b.remove_volatile(a.target, cn::TRUANT) {
        add!(b, "|cant|{}|ability: Truant", b.nm(a.target));
        return Val::F;
    }
    b.add_volatile(a.target, cn::TRUANT, NONE, Fx::NONE);
    Val::U
}
//= 55a463ce ability:truant.onBeforeMove
pub fn truant_before_move_g4(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::TRUANT) {
        add!(b, "|cant|{}|ability: Truant", b.nm(a.target));
        return Val::F;
    }
    Val::U
}
//= 2c3e2144 ability:truant.onResidual
pub fn truant_residual_g4(b: &mut Battle, a: &Args) -> Val {
    if !b.remove_volatile(a.target, cn::TRUANT) && b.p(a.target).active_turns != 0 {
        b.add_volatile(a.target, cn::TRUANT, NONE, Fx::NONE);
    }
    Val::U
}
fn set_truant_turn(b: &mut Battle, p: P, loafs: bool) -> Val {
    b.pm(p).truant_turn = loafs;
    if loafs {
        b.add_volatile(p, cn::TRUANT, NONE, Fx::NONE);
    } else {
        b.remove_volatile(p, cn::TRUANT);
    }
    Val::U
}
//= bdd2f5cc ability:truant.onResidual
pub fn truant_residual_g3(b: &mut Battle, a: &Args) -> Val {
    set_truant_turn(b, a.target, !b.p(a.target).truant_turn)
}
//= 7145b952 ability:truant.onSwitchIn
pub fn truant_switch_in_g3(b: &mut Battle, a: &Args) -> Val {
    set_truant_turn(b, a.target, b.turn != 0)
}
