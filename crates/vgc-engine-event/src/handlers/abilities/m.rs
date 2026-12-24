//! Handlers on abilities, and on their conditions: M.

use super::super::prelude::*;
use crate::battle::Mons;
use crate::dex::pre;
use crate::ids::af;

//= 285dd014 ability:magicguard.onDamage
pub fn magicguard_damage(b: &mut Battle, a: &Args) -> Val {
    if b.is_move(a.fx) { Val::U } else { Val::F }
}
//= 046e6dab ability:magicguard.onSetStatus
pub fn magicguard_set_status(_: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::TOXICSPIKES) || a.fx.e == Eff::mv(mv::TOXICSPIKES) { Val::F } else { Val::U }
}
//= b288e32d ability:magicguard.onDamage
pub fn magicguard_damage_g7(b: &mut Battle, a: &Args) -> Val {
    if b.is_move(a.fx) {
        return Val::U;
    }
    if b.et(a.fx.e) == Et::Ability {
        add!(b, "|-activate|{}|ability: {}", b.nm(a.source), b.name(a.fx.e));
    }
    Val::F
}
/// The move used again by `me` against the one who used it.
fn bounce(b: &mut Battle, a: &Args, me: P) {
    let n = b.new_move(b.m(a.fx.m).id);
    b.mm(n).has_bounced = true;
    b.mm(n).prankster = false;
    b.use_move(n, me, Some(a.source), Fx::NONE);
}
//= 431c8d54 ability:magicbounce.onTryHit
pub fn magicbounce_try_hit(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if a.target == a.source || k.has_bounced || !k.flag(mf::REFLECTABLE) || b.is_semi_invulnerable(a.target) {
        return Val::U;
    }
    bounce(b, a, a.target);
    Val::Null
}
//= 91227b74 ability:magicbounce.onAllyTryHitSide +1
pub fn magicbounce_try_hit_side(b: &mut Battle, a: &Args) -> Val {
    if b.is_semi_invulnerable(a.target) { Val::U } else { magicbounce_try_hit_side_g5(b, a) }
}
//= 7bf1c79b ability:magicbounce.onAllyTryHitSide +1
pub fn magicbounce_try_hit_side_g5(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if b.is_ally(a.target, a.source) || k.has_bounced || !k.flag(mf::REFLECTABLE) {
        return Val::U;
    }
    bounce(b, a, b.st().target);
    b.mm(a.fx.m).has_bounced = true;
    Val::Null
}
//= b635213b ability:magician.onAfterMoveSecondarySelf
pub fn magician_after_move_secondary_self(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if a.fx.m == NOMV || b.p(p).switch_flag == SW_YES || b.p(p).item != 0 || b.has_vol(p, cn::GEM) {
        return Val::U;
    }
    let k = *b.m(a.fx.m);
    if k.id == mv::FLING || k.cat == Cat::Status {
        return Val::U;
    }
    for t in by_speed(b, k.hit_targets) {
        if t == p {
            continue;
        }
        let i = b.take_item(t, p);
        if i == 0 {
            continue;
        }
        if !b.set_item(p, i, NONE, Fx::NONE) {
            b.pm(t).item = i;
            b.touch();
            continue;
        }
        add!(b, "|-item|{}|{}|[from] ability: Magician|[of] {}", b.nm(p), b.name(Eff::it(i)), b.nm(t));
        break;
    }
    Val::U
}
/// `this.speedSort(list)` of Pokemon.
pub fn by_speed(b: &mut Battle, mut l: Mons) -> Mons {
    let mut k = l.v.map(|p| (p, if p == NONE { 0.0 } else { b.p(p).speed }));
    b.speed_sort(&mut k[..l.n], |a, b| (b.1 - a.1) as f64);
    l.v = k.map(|x| x.0);
    l
}
//= 21ab5e96 ability:magmaarmor.onUpdate
pub fn magmaarmor_update(b: &mut Battle, a: &Args) -> Val {
    super::l::cure_own(b, a, &[cn::FRZ])
}
//= 8f8d330c ability:magmaarmor.onImmunity
pub fn magmaarmor_immunity(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::FRZ)) { Val::F } else { Val::U }
}
//= 466b82f3 ability:magnetpull.onFoeTrapPokemon
//= c8d678f7 ability:magnetpull.onAnyTrapPokemon
pub fn magnetpull_trap(b: &mut Battle, a: &Args) -> Val {
    if b.has_type(a.target, ty::STEEL) && b.is_adjacent(a.target, b.st().target) {
        b.try_trap(a.target, true);
    }
    Val::U
}
//= 1b050f97 ability:magnetpull.onFoeMaybeTrapPokemon
//= 40373406 ability:magnetpull.onAnyMaybeTrapPokemon
pub fn magnetpull_maybe_trap(b: &mut Battle, a: &Args) -> Val {
    let by = if a.source == NONE { b.st().target } else { a.source };
    if is_poke(by) && b.is_adjacent(a.target, by) && (!b.p(a.target).known_type || b.has_type(a.target, ty::STEEL)) {
        b.pm(a.target).maybe_trapped = true;
    }
    Val::U
}
//= bf462c4b ability:marvelscale.onModifyDef
pub fn marvelscale_modify_def(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 57d150c3 ability:megalauncher.onBasePower
pub fn megalauncher_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PULSE) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 0991c476 ability:merciless.onModifyCritRatio
pub fn merciless_modify_crit_ratio(b: &mut Battle, a: &Args) -> Val {
    if is_poke(a.source) && matches!(b.p(a.source).status, cn::PSN | cn::TOX) { Val::N(5.0) } else { Val::U }
}
//= 13c730f2 ability:mimicry.onStart +1
pub fn mimicry_start(b: &mut Battle, a: &Args) -> Val {
    b.single(ev::TERRAIN_CHANGE, pre::ON, b.effect.e, b.state, a.target, NONE, Fx::NONE, Val::U);
    Val::U
}
//= 494f4fc3 ability:mimicry.onTerrainChange
pub fn mimicry_terrain_change(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let types = match b.field.terrain {
        cn::ELECTRICTERRAIN => Types::of(&[ty::ELECTRIC]),
        cn::GRASSYTERRAIN => Types::of(&[ty::GRASS]),
        cn::MISTYTERRAIN => Types::of(&[ty::FAIRY]),
        cn::PSYCHICTERRAIN => Types::of(&[ty::PSYCHIC]),
        _ => b.dex.species[b.p(p).base_species as usize].types,
    };
    if b.types(p).list() == types.list() || !b.set_type(p, types, false) {
        return Val::U;
    }
    let terrain = b.field.terrain != 0;
    if terrain || b.p(p).transformed {
        add!(b, "|-start|{}|typechange|{}|[from] ability: Mimicry", b.nm(p), types.join());
        if !terrain {
            b.hint("Transform Mimicry changes you to your original un-transformed types.", false, NONE);
        }
    } else {
        add!(b, "|-activate|{}|ability: Mimicry", b.nm(p));
        add!(b, "|-end|{}|typechange|[silent]", b.nm(p));
    }
    Val::U
}
/// Plus and Minus: 1.5 when one of `l` has a partner ability.
pub fn plus_minus(b: &mut Battle, l: Mons, with: &[u16]) -> Val {
    if l.into_iter().any(|p| with.iter().any(|&x| b.has_ability(p, x))) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
/// `pokemon.allies()`.
pub fn other_allies(b: &Battle, p: P) -> Mons {
    let mut l = Mons::EMPTY;
    b.allies(b.p(p).side, false).into_iter().filter(|&x| x != p).for_each(|x| l.push(x));
    l
}
//= 7689898e ability:minus.onModifySpA +1
pub fn minus_modify_spa(b: &mut Battle, a: &Args) -> Val {
    plus_minus(b, other_allies(b, a.target), &[ab::MINUS, ab::PLUS])
}
//= e306d2bf ability:minus.onModifySpA
pub fn minus_modify_spa_g4(b: &mut Battle, a: &Args) -> Val {
    plus_minus(b, other_allies(b, a.target), &[ab::PLUS])
}
//= 6e290514 ability:minus.onModifySpA
pub fn minus_modify_spa_g3(b: &mut Battle, _: &Args) -> Val {
    plus_minus(b, b.all_active(false), &[ab::PLUS])
}
//= 933b761a ability:mirrorarmor.onTryBoost
pub fn mirrorarmor_try_boost(b: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    if a.source == NONE || a.target == a.source || a.fx.e == Eff::ab(ab::MIRRORARMOR) {
        return Val::U;
    }
    for (s, v) in x.iter() {
        if v >= 0 || b.p(a.target).boosts[s] == -6 {
            continue;
        }
        x.delete(s);
        if b.p(a.source).hp > 0 {
            add!(b, "|-ability|{}|Mirror Armor", b.nm(a.target));
            b.boost(Boosts::of(&[(s, v)]), a.source, a.target, Fx::NONE, true, false);
        }
    }
    Val::B(x)
}
//= 26e503d5 ability:mistysurge.onStart
pub fn mistysurge_start(b: &mut Battle, _: &Args) -> Val {
    b.set_terrain(cn::MISTYTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= 18b74c80 ability:moldbreaker.onStart
pub fn moldbreaker_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-ability|{}|Mold Breaker", b.nm(a.target));
    Val::U
}
//= 78e9f64a ability:moldbreaker.onModifyMove +2
pub fn moldbreaker_modify_move(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).props |= mp::IGNORE_ABILITY;
    Val::U
}
/// One of the first `n` stats goes up by 2 and another down by 1.
fn moody(b: &mut Battle, p: P, n: usize) -> Val {
    let mut boost = Boosts::EMPTY;
    for by in [2, -1] {
        let (mut l, mut len) = ([0; 7], 0);
        for s in 0..n {
            let v = b.p(p).boosts[s];
            if if by > 0 { v < 6 } else { v > -6 && boost.get(s).is_none() } {
                l[len] = s;
                len += 1;
            }
        }
        if len > 0 {
            boost.set(l[b.prng.random(len as u32) as usize], by);
        }
    }
    b.boost(boost, p, p, Fx::NONE, false, false);
    Val::U
}
//= 4e1033d0 ability:moody.onResidual
pub fn moody_residual(b: &mut Battle, a: &Args) -> Val {
    moody(b, a.target, ACC)
}
//= 90c5618d ability:moody.onResidual
pub fn moody_residual_g7(b: &mut Battle, a: &Args) -> Val {
    moody(b, a.target, 7)
}
//= 4786d63a ability:motordrive.onTryHit
pub fn motordrive_try_hit(b: &mut Battle, a: &Args) -> Val {
    super::l::absorb_boost(b, a, ty::ELECTRIC, SPE)
}
//= 21b1c1ba ability:mountaineer.onDamage
pub fn mountaineer_damage(_: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::STEALTHROCK) || a.fx.e == Eff::mv(mv::STEALTHROCK) { Val::F } else { Val::U }
}
//= edd5e627 ability:mountaineer.onTryHit
pub fn mountaineer_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) != ty::ROCK || b.p(a.target).active_turns != 0 {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] ability: Mountaineer", b.nm(a.target));
    Val::Null
}
//= 568be94c ability:multiscale.onSourceModifyDamage
pub fn multiscale_modify_damage(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.source);
    if k.hp >= k.maxhp { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= 0e15f32f ability:mummy.onDamagingHit
pub fn mummy_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    spreads(b, a, ab::MUMMY)
}
/// Mummy and Lingering Aroma: contact gives the attacker the ability.
pub fn spreads(b: &mut Battle, a: &Args, id: u16) -> Val {
    let (t, p) = (a.target, a.source);
    let old = b.p(p).ability;
    if b.dex.abilities[old as usize].flags & af::CANTSUPPRESS != 0 || old == id || !b.m(a.fx.m).flag(mf::CONTACT) {
        return Val::U;
    }
    if b.has_item(p, it::PROTECTIVEPADS) {
        if !b.is_ally(p, t) {
            add!(b, "|-activate|{}|{}", b.nm(t), b.fullname(b.effect.e));
            add!(b, "|-activate|{}|item: Protective Pads", b.nm(p));
        }
        return Val::U;
    }
    b.set_ability(p, id, t, Fx::NONE, false, false);
    Val::U
}
//= c688ad2c ability:megasol.onWeatherModifyDamage
/// The sun's own function, whose answer is dropped but not its `chainModify`.
pub fn megasol_weather_modify_damage(b: &mut Battle, a: &Args) -> Val {
    super::super::conditions::weather::sunnyday_modify_damage(b, a);
    a.relay
}
//= 3f9f8cf5 ability:mindseye.onTryBoost
pub fn mindseye_try_boost(b: &mut Battle, a: &Args) -> Val {
    stat_guard(b, a, Some(ACC), false, "Mind's Eye")
}
//= 38ea9c96 ability:mindseye.onModifyMove
pub fn mindseye_modify_move(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).props |= mp::IGNORE_EVASION;
    super::s::scrappy_modify_move(b, a)
}
//= 8ec6d324 ability:myceliummight.onFractionalPriority
/// Recharge has no category.
pub fn myceliummight_fractional_priority(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Status && b.m(a.fx.m).id != mv::NONE { Val::N(-0.1) } else { Val::U }
}
//= ac83ed7a ability:myceliummight.onModifyMove
pub fn myceliummight_modify_move(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Status {
        b.mm(a.fx.m).props |= mp::IGNORE_ABILITY;
    }
    Val::U
}
