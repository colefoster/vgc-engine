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
//= 677073ee ability:adaptability.onModifySTAB
/// `onModifySTAB(stab, source, target, move)`: `a.target` attacks.
pub fn adaptability_modify_stab(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).is(mp::FORCE_STAB) || b.has_type(a.target, b.mt(a)) { Val::N(if a.relay == Val::N(2.0) { 2.25 } else { 2.0 }) } else { Val::U }
}
/// Aerilate and its kin. Tera Blast, which the source also names, keeps its type only for a user that Terastallized.
pub fn normal_becomes(b: &mut Battle, a: &Args, t: u8) -> Val {
    const KEEP: [u16; 7] =
        [mv::JUDGMENT, mv::MULTIATTACK, mv::NATURALGIFT, mv::REVELATIONDANCE, mv::TECHNOBLAST, mv::TERRAINPULSE, mv::WEATHERBALL];
    let k = b.m(a.fx.m);
    let max = b.active_move != NOMV && b.m(b.active_move).is(mp::IS_MAX);
    if k.ty == ty::NORMAL && (!KEEP.contains(&k.id) || max) && !(k.is(mp::IS_Z) && k.cat != Cat::Status) {
        let by = b.effect.e.id();
        let k = b.mm(a.fx.m);
        k.ty = t;
        k.type_changer = by;
    }
    Val::U
}
//= f76159ea ability:aerilate.onModifyType
pub fn aerilate_modify_type(b: &mut Battle, a: &Args) -> Val {
    normal_becomes(b, a, ty::FLYING)
}
//= b346e452 ability:aerilate.onBasePower +5
pub fn aerilate_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).type_changer == b.effect.e.id() { b.chain_modify(4915.0, 4096.0) } else { Val::U }
}
//= 74f33f0c ability:aerilate.onBasePower +2
pub fn aerilate_base_power_g6(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).type_changer == b.effect.e.id() { b.chain_modify(5325.0, 4096.0) } else { Val::U }
}
//= a22c39a3 ability:aftermath.onDamagingHit
pub fn aftermath_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).hp == 0 && b.makes_contact_aloud(a.fx.m, a.source, a.target) {
        b.damage(b.base_maxhp(a.source) / 4.0, a.source, a.target, Fx::NONE);
    }
    Val::U
}
//= c77ed4bd ability:aftermath.onDamagingHit
pub fn aftermath_damaging_hit_g6(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::CONTACT) && b.p(a.target).hp == 0 {
        let mut v = [Val::N(b.base_maxhp(a.source) / 4.0)];
        b.spread_damage(&mut v, &[a.source], a.target, b.effect, true);
    }
    Val::U
}
//= eeff99c5 ability:angerpoint.onHit
pub fn angerpoint_hit(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).hp != 0 && a.fx.m != NOMV && b.hit_data(a, a.target).crit {
        b.boost(Boosts::of(&[(ATK, 12)]), a.target, a.target, Fx::NONE, false, false);
    }
    Val::U
}
//= bfa4c4ae ability:angerpoint.onAfterSubDamage
pub fn angerpoint_after_sub_damage(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).hp != 0 && a.fx.m != NOMV && b.hit_data(a, a.target).crit {
        b.pm(a.target).boosts[ATK] = 6;
        add!(b, "|-setboost|{}|atk|12|[from] ability: Anger Point", b.nm(a.target));
    }
    Val::U
}
/// `hidden_power`: the source asks for `target.hpType`. A copied Hidden Power has its type in its name, so it counts without that too.
fn anticipate(b: &mut Battle, p: P, hidden_power: bool) -> Val {
    for t in b.foes(p, false) {
        for i in 0..b.p(t).slots().len() {
            let d = b.md(b.p(t).slots()[i].id);
            if d.cat == Cat::Status {
                continue;
            }
            let mt = if (hidden_power || b.p(t).transformed) && b.p(t).slots()[i].id == mv::HIDDENPOWER { b.p(t).hp_type } else { d.ty };
            let own = b.types(p);
            let strong = !b.dex.type_immune(mt, own) && own.list().iter().map(|&x| b.dex.effectiveness(mt, x)).sum::<i32>() > 0;
            if strong || d.is(mp::OHKO) {
                add!(b, "|-ability|{}|Anticipation", b.nm(p));
                return Val::U;
            }
        }
    }
    Val::U
}
//= 2c1341cf ability:anticipation.onStart
pub fn anticipation_start(b: &mut Battle, a: &Args) -> Val {
    anticipate(b, a.target, true)
}
//= 967a0cd5 ability:anticipation.onStart
pub fn anticipation_start_g5(b: &mut Battle, a: &Args) -> Val {
    anticipate(b, a.target, false)
}
//= 183b0acd ability:arenatrap.onFoeTrapPokemon
pub fn arenatrap_trap(b: &mut Battle, a: &Args) -> Val {
    if b.is_adjacent(a.target, b.st().target) && b.is_grounded(a.target, false).truthy() {
        b.try_trap(a.target, true);
    }
    Val::U
}
//= d645cfae ability:arenatrap.onFoeMaybeTrapPokemon
pub fn arenatrap_maybe_trap(b: &mut Battle, a: &Args) -> Val {
    let by = if is_poke(a.source) { a.source } else { b.st().target };
    if is_poke(by) && b.is_adjacent(a.target, by) && b.is_grounded(a.target, !b.p(a.target).known_type).truthy() {
        b.pm(a.target).maybe_trapped = true;
    }
    Val::U
}
//= c5984ebf ability:aromaveil.onAllyTryAddVolatile
pub fn aromaveil_try_add_volatile(b: &mut Battle, a: &Args) -> Val {
    let Val::E(e) = a.relay else { return Val::U };
    if ![cn::ATTRACT, cn::DISABLE, cn::ENCORE, cn::HEALBLOCK, cn::TAUNT, cn::TORMENT].contains(&e.id()) {
        return Val::U;
    }
    if b.is_move(a.fx) {
        add!(b, "|-block|{}|ability: Aroma Veil|[of] {}", b.nm(a.target), b.nm(b.st().target));
    }
    Val::Null
}
//= f2583489 ability:asoneglastrier.onStart +1
/// `d[0]`: `unnerved`.
pub fn asone_start(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] == 0 {
        add!(b, "|-ability|{}|As One", b.nm(a.target));
        add!(b, "|-ability|{}|Unnerve", b.nm(a.target));
        b.stm().d[0] = 1;
    }
    Val::U
}
//= 18e86872 ability:asoneglastrier.onSourceAfterFaint
pub fn asoneglastrier_after_faint(b: &mut Battle, a: &Args) -> Val {
    if b.is_move(a.fx) {
        b.boost(Boosts::of(&[(ATK, a.relay.n0() as i8)]), a.source, a.source, Fx::of(Eff::ab(ab::CHILLINGNEIGH)), false, false);
    }
    Val::U
}
//= 116859f6 ability:asonespectrier.onSourceAfterFaint
pub fn asonespectrier_after_faint(b: &mut Battle, a: &Args) -> Val {
    if b.is_move(a.fx) {
        b.boost(Boosts::of(&[(SPA, a.relay.n0() as i8)]), a.source, a.source, Fx::of(Eff::ab(ab::GRIMNEIGH)), false, false);
    }
    Val::U
}
//= 7885199b ability:aurabreak.onStart
pub fn aurabreak_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-ability|{}|Aura Break", b.nm(a.target));
    Val::U
}
//= efbef8f7 ability:aurabreak.onAnyTryPrimaryHit
pub fn aurabreak_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    if a.target != a.source && b.mc(a) != Cat::Status {
        b.mm(a.fx.m).aura_break = true;
    }
    Val::U
}
//= 2bec0f07 ability:airlock.onAfterEntryHazard +5
/// `this.effect.onStart.call(this, pokemon)`.
pub fn start_after_entry_hazard(b: &mut Battle, a: &Args) -> Val {
    b.callback(b.effect.e, ev::START, a.target, NONE, Fx::NONE);
    Val::U
}
//= 9ffb6337 ability:angershell.onDamage
//= 2409bd43 ability:berserk.onDamage
/// `d[0]`: `checkedAngerShell` / `checkedBerserk`, 0 unset, 1 false, 2 true.
pub fn angershell_damage(b: &mut Battle, a: &Args) -> Val {
    let one_hit = b.is_move(a.fx) && if a.fx.m == NOMV { b.md(a.fx.e.id()).multihit } else { b.m(a.fx.m).multihit } == Multihit::None;
    b.stm().d[0] = if one_hit { 1 } else { 2 };
    Val::U
}
//= f2db6d66 ability:angershell.onTryEatItem
pub fn angershell_try_eat_item(b: &mut Battle, a: &Args) -> Val {
    super::b::berserk_try_eat_item(b, a)
}
//= 8e89273e ability:angershell.onAfterMoveSecondary
pub fn angershell_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] = 2;
    let (t, k) = (a.target, *b.m(a.fx.m));
    if !is_poke(a.source) || a.source == t || b.p(t).hp == 0 || k.total_damage == 0 {
        return Val::U;
    }
    let Some(last) = b.last_attacked_by(t) else { return Val::U };
    let damage = if k.multihit != Multihit::None { k.total_damage } else { last.damage.max(0) as i32 };
    let (hp, half) = (b.p(t).hp as f64, b.p(t).maxhp as f64 / 2.0);
    if hp <= half && hp + damage as f64 > half {
        b.boost(Boosts::of(&[(ATK, 1), (SPA, 1), (SPE, 1), (DEF, -1), (SPD, -1)]), t, t, Fx::NONE, false, false);
    }
    Val::U
}
//= e39a080f ability:auraguard.onSourceModifyDamage
pub fn auraguard_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::CONTACT) { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= b50f24f6 ability:armortail.onFoeTryMove
pub fn armortail_try_move(b: &mut Battle, a: &Args) -> Val {
    super::d::dazzling_try_move(b, a)
}
