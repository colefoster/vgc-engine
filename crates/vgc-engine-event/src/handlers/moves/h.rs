//! Handlers on moves, and on the conditions Showdown defines with them: H.

use super::super::prelude::*;

//= 61663fcc move:hiddenpower.onModifyType
pub fn hiddenpower_modify_type(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).ty = b.p(a.target).hp_type;
    Val::U
}
//= a0b962de move:hiddenpower.basePowerCallback
pub fn hiddenpower_base_power_g5(b: &mut Battle, a: &Args) -> Val {
    Val::N(b.p(a.target).hp_power as f64)
}
//= ec11d102 move:hiddenpower.onModifyMove
pub fn hiddenpower_modify_move_g3(b: &mut Battle, a: &Args) -> Val {
    let t = b.p(a.target).hp_type;
    let special = matches!(t, ty::FIRE | ty::WATER | ty::GRASS | ty::ICE | ty::ELECTRIC | ty::DARK | ty::PSYCHIC | ty::DRAGON);
    let k = b.mm(a.fx.m);
    k.ty = t;
    k.cat = if special { Cat::Special } else { Cat::Physical };
    Val::U
}

//= fa4a028a move:hurricane.onModifyMove
pub fn thunder_modify_move(b: &mut Battle, a: &Args) -> Val {
    if a.source == NONE {
        return Val::U;
    }
    if weather_on(b, a.source, cn::RAINDANCE) || weather_on(b, a.source, cn::PRIMORDIALSEA) {
        b.mm(a.fx.m).acc = None;
    } else if weather_on(b, a.source, cn::SUNNYDAY) || weather_on(b, a.source, cn::DESOLATELAND) {
        b.mm(a.fx.m).acc = Some(50.0);
    }
    Val::U
}
//= 7fabcc44 move:haze.onHitField
//= 20ee39c6 move:freezyfrost.onHit
pub fn haze_hit_field(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-clearallboost");
    for p in b.all_active(false) {
        b.clear_boosts(p);
    }
    Val::U
}
//= 68772709 move:healbell.onHit
pub fn healbell_hit_g2(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-cureteam|{}|[from] move: Heal Bell", b.nm(a.source));
    for p in b.party(b.p(a.target).side) {
        b.clear_status(p);
    }
    Val::U
}
//= bab16d54 move:highjumpkick.onMoveFail
//= 6c158924 move:jumpkick.onMoveFail
pub fn highjumpkick_move_fail_g2(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    // `target.runImmunity('Fighting')`: the move's own type.
    if b.run_immunity(t, a.fx.m, false) {
        match b.get_damage(p, t, a.fx.m, true) {
            Val::N(d) => {
                b.damage(clamp(d / 8.0, 1.0, f64::MAX), p, p, a.fx);
            }
            _ => b.stop("Showdown throws here: Couldn't get Jump Kick recoil"),
        }
    }
    Val::U
}
//= bc4727e2 move:highjumpkick.onMoveFail
pub fn highjumpkick_move_fail_g1(b: &mut Battle, a: &Args) -> Val {
    b.direct_damage(1.0, a.source, a.target, Fx::NONE);
    Val::U
}
//= d320ccd1 move:haze.onHit
pub fn haze_hit_g1(b: &mut Battle, a: &Args) -> Val {
    const L: [(u16, &str); 8] = [
        (cn::DISABLE, ""),
        (cn::CONFUSION, ""),
        (cn::MIST, "Mist"),
        (cn::FOCUSENERGY, "move: Focus Energy"),
        (cn::LEECHSEED, "move: Leech Seed"),
        (cn::LIGHTSCREEN, "Light Screen"),
        (cn::REFLECT, "Reflect"),
        (cn::RESIDUALDMG, "Toxic counter"),
    ];
    add!(b, "|-activate|{}|move: Haze", b.nm(a.target));
    add!(b, "|-clearallboost|[silent]");
    for p in b.all_active(false) {
        b.clear_boosts(p);
        if p != a.source {
            if matches!(b.p(p).status, cn::FRZ | cn::SLP) {
                let s = &mut b.sides[b.pokes[p as usize].side as usize];
                s.last_selected_move = mv::CANNOTMOVE;
                s.last_enemy_selected_move = mv::CANNOTMOVE;
                if b.will_move(p).is_some() {
                    b.change_action(p, Action { mv: mv::CANNOTMOVE, ..Action::new(Ch::Move, p) });
                }
            }
            b.cure_status(p, true);
        }
        if b.p(p).status == cn::TOX {
            b.set_status(p, cn::PSN, NONE, Fx::NONE, true);
        }
        b.pm(p).speed = b.pokemon_action_speed(p) as f32;
        for (v, name) in L {
            if !b.remove_volatile(p, v) {
                continue;
            }
            if !name.is_empty() {
                add!(b, "|-end|{}|{name}|[silent]", b.nm(p));
            } else if let Some(l) = b.log.as_mut().and_then(|l| l.lines.last_mut()) {
                l.push_str("|[silent]");
            }
        }
    }
    Val::U
}
//= a2603bcd move:haze.onHitField
pub fn haze_hit_field_g4(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-clearallboost");
    for p in b.all_active(false) {
        b.clear_boosts(p);
        b.remove_volatile(p, cn::FOCUSENERGY);
    }
    Val::U
}
//= 89d0f3d4 move:happyhour.onTryHit
pub fn happyhour_try_hit(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Happy Hour", b.nm(a.target));
    Val::U
}
//= 4a6c0ac0 move:healbell.onHit
pub fn healbell_hit(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Heal Bell", b.nm(a.source));
    let mut success = false;
    for p in b.party(b.p(a.target).side) {
        if p != a.source && !b.suppressing_ability(p) {
            if b.has_ability(p, ab::SOUNDPROOF) {
                add!(b, "|-immune|{}|[from] ability: Soundproof", b.nm(p));
                continue;
            }
            if b.has_ability(p, ab::GOODASGOLD) {
                add!(b, "|-immune|{}|[from] ability: Good as Gold", b.nm(p));
                continue;
            }
        }
        success |= b.cure_status(p, false);
    }
    Val::b(success)
}
//= ae16473f move:healbell.onHit
pub fn healbell_hit_g7(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Heal Bell", b.nm(a.source));
    let mut success = false;
    for p in b.party(b.p(a.target).side) {
        if b.has_ability(p, ab::SOUNDPROOF) && !b.suppressing_ability(p) {
            add!(b, "|-immune|{}|[from] ability: Soundproof", b.nm(p));
            continue;
        }
        success |= b.cure_status(p, false);
    }
    Val::b(success)
}
//= 8de7879b move:healbell.onHit
pub fn healbell_hit_g5(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Heal Bell", b.nm(a.source));
    for p in b.party(b.p(a.target).side) {
        b.cure_status(p, false);
    }
    Val::U
}
//= ae70ea55 move:healbell.onHit
pub fn healbell_hit_g4(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Heal Bell", b.nm(a.source));
    for p in b.party(b.p(a.target).side) {
        if b.has_ability(p, ab::SOUNDPROOF) && !b.suppressing_ability(p) {
            if b.p(p).is_active {
                add!(b, "|-immune|{}|[from] ability: Soundproof", b.nm(p));
            }
            continue;
        }
        b.cure_status(p, true);
    }
    Val::U
}

/// `effect?.name === 'Psychic Noise'`
fn by_psychic_noise(a: &Args) -> bool {
    a.fx.e == Eff::mv(mv::PSYCHICNOISE)
}
//= d9440046 condition:healblock.durationCallback
pub fn healblock_duration(b: &mut Battle, a: &Args) -> Val {
    if by_psychic_noise(a) { Val::N(2.0) } else { super::g::five_or_persistent(b, a.source, "Heal Block") }
}
//= 0c6fd7af condition:healblock.onStart
pub fn healblock_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|move: Heal Block", b.nm(a.target));
    b.pm(a.source).move_this_turn_result = Tri::T;
    Val::U
}
//= dff7994d condition:healblock.onDisableMove
pub fn healblock_disable_move(b: &mut Battle, a: &Args) -> Val {
    super::g::disable_flagged(b, a.target, mf::HEAL)
}
//= 5ef6eb17 condition:healblock.onBeforeMove
//= 154cde43 condition:healblock.onModifyMove
pub fn healblock_before_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if !k.flag(mf::HEAL) || k.is(mp::IS_Z | mp::IS_MAX) {
        return Val::U;
    }
    add!(b, "|cant|{}|move: Heal Block|{}", b.nm(a.target), b.name(a.fx.e));
    Val::F
}
//= a1e792a3 condition:healblock.onEnd
pub fn healblock_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|move: Heal Block", b.nm(a.target));
    Val::U
}
//= 032deeac condition:healblock.onTryHeal
pub fn healblock_try_heal(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    if a.fx.e == Eff::cn(cn::ZPOWER) || a.fx.m != NOMV && b.m(a.fx.m).is(mp::IS_Z) {
        return a.relay;
    }
    if is_poke(p) && t != p && b.p(t).hp != b.p(t).maxhp && a.fx.e == Eff::mv(mv::POLLENPUFF) {
        b.attr_last_move("[still]");
        add!(b, "|cant|{}|move: Heal Block|{}", b.nm(p), b.name(a.fx.e));
        return Val::Null;
    }
    Val::F
}
//= c44feaa2 condition:healblock.onTryHeal
pub fn healblock_try_heal_g4(_: &mut Battle, a: &Args) -> Val {
    if matches!(a.fx.e.slug(), "drain" | "leechseed" | "wish") { Val::F } else { Val::U }
}
//= f48191de condition:healblock.onRestart
pub fn healblock_restart(b: &mut Battle, a: &Args) -> Val {
    if by_psychic_noise(a) {
        return Val::U;
    }
    add!(b, "|-fail|{}|move: Heal Block", b.nm(a.target));
    if b.p(a.source).move_this_turn_result != Tri::T {
        b.pm(a.source).move_this_turn_result = Tri::F;
    }
    Val::U
}

//= b5e3f495 move:healingwish.onTryHit
pub fn healingwish_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.can_switch(b.p(a.target).side) > 0 {
        return Val::U;
    }
    b.attr_last_move("[still]");
    add!(b, "|-fail|{}", b.nm(a.target));
    Val::NotFail
}
//= 965345c2 move:healingwish.onAfterMove
pub fn healingwish_after_move_g4(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).switch_flag = SW_YES;
    Val::U
}
fn healingwish(b: &mut Battle, t: P) {
    b.heal_hp(t, b.p(t).maxhp as f64);
    b.clear_status(t);
    b.add_hp("|-heal", t, "|[from] move: Healing Wish");
    b.remove_slot_condition(b.p(t).side, b.p(t).position, cn::HEALINGWISH);
}
//= 25071ee0 condition:healingwish.onSwitchIn
pub fn healingwish_switch_in(b: &mut Battle, a: &Args) -> Val {
    b.single(ev::SWAP, crate::dex::pre::ON, b.effect.e, b.state, a.target, NONE, Fx::NONE, Val::U);
    Val::U
}
//= f8bde6b6 condition:healingwish.onSwap
pub fn healingwish_swap(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if !k.fainted && (k.hp < k.maxhp || k.status != 0) {
        healingwish(b, a.target);
    }
    Val::U
}
//= 3b8cd96e condition:healingwish.onSwitchIn
pub fn healingwish_switch_in_g7(b: &mut Battle, a: &Args) -> Val {
    if !b.p(a.target).fainted {
        healingwish(b, a.target);
    }
    Val::U
}
//= ee615838 condition:healingwish.onEntryHazard
pub fn healingwish_entry_hazard_g4(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    if b.p(t).hp > 0 {
        healingwish(b, t);
        let (id, base, z) = (b.last_move, b.last_move_base, b.last_move_z);
        let k = b.pm(t);
        (k.last_move, k.last_move_base, k.last_move_z) = (id, base, z);
    } else {
        b.pm(t).switch_flag = SW_YES;
    }
    Val::U
}
fn healpulse(b: &mut Battle, a: &Args, failed: Val) -> Val {
    let max = b.base_maxhp(a.target);
    let x = if b.has_ability(a.source, ab::MEGALAUNCHER) { modify(max, 0.75) } else { (max * 0.5).ceil() };
    super::f::heal_other(b, a, x, failed)
}
//= 15e5a36b move:healpulse.onHit
pub fn healpulse_hit(b: &mut Battle, a: &Args) -> Val {
    healpulse(b, a, Val::NotFail)
}
//= e8b4ed92 move:healpulse.onHit
pub fn healpulse_hit_g7(b: &mut Battle, a: &Args) -> Val {
    healpulse(b, a, Val::Null)
}
//= 1d502332 move:healpulse.onHit
pub fn healpulse_hit_g5(b: &mut Battle, a: &Args) -> Val {
    let success = b.heal_t((b.base_maxhp(a.target) * 0.5).ceil()).truthy();
    if success && !b.is_ally(a.target, a.source) {
        // 'external'
        b.pm(a.target).staleness = 2;
    }
    Val::b(success)
}
//= 60ca0962 move:heartswap.onHit
pub fn heartswap_hit(b: &mut Battle, a: &Args) -> Val {
    super::g::swap_boosts(b, a.target, a.source, ATK..=EVA);
    add!(b, "|-swapboost|{}|{}|[from] move: Heart Swap", b.nm(a.source), b.nm(a.target));
    Val::U
}
//= 50ea4b99 move:heatcrash.basePowerCallback
pub fn heatcrash_base_power(b: &mut Battle, a: &Args) -> Val {
    let theirs = b.get_weight(a.source);
    let own = b.get_weight(a.target);
    let steps = [(5.0, 120.0), (4.0, 100.0), (3.0, 80.0), (2.0, 60.0)];
    Val::N(steps.iter().find(|s| own >= theirs * s.0).map_or(40.0, |s| s.1))
}
//= a90e3b11 move:heatcrash.onTryHit
pub fn heatcrash_try_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    add!(b, "|-fail|{}|Dynamax", b.nm(a.source));
    b.attr_last_move("[still]");
    Val::Null
}

//= 3f06060e move:helpinghand.onTryHit
pub fn helpinghand_try_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.p(a.target).newly_switched && b.will_move(a.target).is_none() { Val::F } else { Val::U }
}
//= c5d7260e condition:helpinghand.onStart
/// `d[0]`: how many times the multiplier holds 1.5.
pub fn helpinghand_start(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] = 0;
    helpinghand_restart(b, a)
}
//= a0ef87f6 condition:helpinghand.onRestart
pub fn helpinghand_restart(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] += 1;
    add!(b, "|-singleturn|{}|Helping Hand|[of] {}", b.nm(a.target), b.nm(a.source));
    Val::U
}
//= d34bc433 condition:helpinghand.onBasePower
pub fn helpinghand_base_power(b: &mut Battle, _: &Args) -> Val {
    let n = b.st().d[0] as i32;
    b.chain_modify(1.5f64.powi(n), 1.0)
}
//= ebf7a079 move:hex.basePowerCallback
pub fn hex_base_power(b: &mut Battle, a: &Args) -> Val {
    super::a::double_if(b, a, b.p(a.source).status != 0 || b.has_ability(a.source, ab::COMATOSE))
}
//= c9685b0d move:highjumpkick.onMoveFail
pub fn highjumpkick_move_fail(b: &mut Battle, a: &Args) -> Val {
    crash(b, a, mv::HIGHJUMPKICK)
}
/// `this.damage(source.baseMaxhp / 2, source, source, this.dex.conditions.get(name))`
pub fn crash(b: &mut Battle, a: &Args, id: u16) -> Val {
    b.damage(b.base_maxhp(a.source) / 2.0, a.source, a.source, Fx::of(Eff::named(id)));
    Val::U
}
/// Half of what the kick would have done, at most half the target's HP.
fn crash_by_damage(b: &mut Battle, a: &Args, damage: f64) {
    let most = (b.p(a.target).maxhp as f64 / 2.0).floor();
    b.damage(clamp(damage / 2.0, 1.0, most), a.source, a.source, a.fx);
}
//= 06f8196f move:highjumpkick.onMoveFail
pub fn highjumpkick_move_fail_g4(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).crash_damage = true;
    let d = b.get_damage(a.source, a.target, a.fx.m, true);
    crash_by_damage(b, a, if d.truthy() { d.n0() } else { b.p(a.target).maxhp as f64 });
    Val::U
}
//= a9869a02 move:highjumpkick.onMoveFail
//= 92bb2cab move:jumpkick.onMoveFail
pub fn highjumpkick_move_fail_g3(b: &mut Battle, a: &Args) -> Val {
    // `target.runImmunity('Fighting')`: the move's own type.
    if b.run_immunity(a.target, a.fx.m, false) {
        match b.get_damage(a.source, a.target, a.fx.m, true) {
            Val::N(d) => crash_by_damage(b, a, d),
            _ => b.stop("Showdown throws here: HJK recoil failed"),
        }
    }
    Val::U
}
//= 068e1a05 move:hyperspacefury.onTry
pub fn hyperspacefury_try(b: &mut Battle, a: &Args) -> Val {
    use crate::ids::sp;
    let s = b.p(a.target).species;
    if s == sp::HOOPAUNBOUND {
        return Val::U;
    }
    b.hint("Only a Pokemon whose form is Hoopa Unbound can use this move.", false, NONE);
    b.attr_last_move("[still]");
    let tail = if s == sp::HOOPA { "|[forme]" } else { "" };
    add!(b, "|-fail|{}|move: Hyperspace Fury{tail}", b.nm(a.target));
    Val::Null
}
//= 98d018ce move:hardpress.basePowerCallback
pub fn hardpress_base_power(b: &mut Battle, a: &Args) -> Val {
    let t = b.p(a.source);
    let x = 100 * (100 * (t.hp as i64 * 4096 / t.maxhp as i64));
    Val::N(((x + 2047) / 4096 / 100).max(1) as f64)
}
