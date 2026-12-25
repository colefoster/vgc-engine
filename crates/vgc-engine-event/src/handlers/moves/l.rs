//! Handlers on moves, and on the conditions Showdown defines with them: L.

use super::super::prelude::*;

//= 76ac336a move:leechseed.onTryImmunity
pub fn leechseed_try_immunity(b: &mut Battle, a: &Args) -> Val {
    Val::b(!b.has_type(a.target, ty::GRASS))
}
//= ba3c24a6 condition:leechseed.onStart
pub fn leechseed_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|move: Leech Seed", b.nm(a.target));
    Val::U
}
//= aad5ff33 condition:leechseed.onResidual
pub fn leechseed_residual(b: &mut Battle, a: &Args) -> Val {
    let to = b.at_slot(b.st().source_slot);
    if to == NONE || b.p(to).fainted || b.p(to).hp == 0 {
        return Val::U;
    }
    let d = b.damage(b.base_maxhp(a.target) / 8.0, a.target, to, Fx::NONE);
    if d.truthy() {
        b.heal(d.n0(), to, a.target, Fx::NONE);
    }
    Val::U
}

//= 3f7c5aa6 condition:lightscreen.onSideStart
pub fn lightscreen_side_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "move: Light Screen")
}
//= 4de406e0 condition:lightscreen.onSideEnd
pub fn lightscreen_side_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "move: Light Screen")
}
//= 90051598 move:lockon.onHit
//= eb557f20 move:mindreader.onHit
pub fn lockon_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.source, cn::LOCKON, a.target, Fx::NONE);
    add!(b, "|-activate|{}|move: {}|[of] {}", b.nm(a.source), b.name(a.fx.e), b.nm(a.target));
    Val::U
}
//= c1146c0d condition:lockon.onSourceAccuracy
/// `onSourceAccuracy(accuracy, target, source, move)`
pub fn lockon_source_accuracy(b: &mut Battle, a: &Args) -> Val {
    let s = b.st();
    if a.source == s.target && a.target == s.source { Val::T } else { Val::U }
}
//= b757443f move:lockon.onTryHit
pub fn lockon_try_hit_g2(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::FORESIGHT) || b.has_vol(a.target, cn::LOCKON) { Val::F } else { Val::U }
}
//= c434e69f condition:leechseed.onAfterMoveSelf
pub fn leechseed_after_move_self_g2(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let by = b.at_slot(b.st().source_slot);
    if b.p(p).hp == 0 || by == NONE || b.p(by).fainted || b.p(by).hp == 0 {
        return Val::U;
    }
    let d = b.damage(clamp(b.p(p).maxhp as f64 / 8.0, 1.0, f64::MAX), p, by, Fx::NONE);
    if d.truthy() {
        b.heal(d.n0(), by, p, Fx::NONE);
    }
    Val::U
}
//= df9a5057 move:lightscreen.onTryHit
pub fn lightscreen_try_hit_g1(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::LIGHTSCREEN) { Val::F } else { Val::U }
}
//= 1da14ab8 condition:lightscreen.onStart
pub fn lightscreen_start_g1(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Light Screen", b.nm(a.target));
    Val::U
}
//= e04d22c9 condition:leechseed.onAfterMoveSelf
pub fn leechseed_after_move_self_g1(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let by = b.at_slot(b.st().source_slot);
    if by == NONE || b.p(by).fainted || b.p(by).hp == 0 {
        return Val::U;
    }
    let count = b.vol_mut(p, cn::RESIDUALDMG).map(|s| {
        s.d[0] += 1;
        s.d[0]
    });
    let to = clamp(b.base_maxhp(p) / 16.0, 1.0, f64::MAX) * count.unwrap_or(1) as f64;
    let d = b.damage(to, p, by, Fx::NONE);
    if count.is_some() {
        b.hint("In Gen 1, Leech Seed's damage is affected by Toxic's counter.", true, NONE);
    }
    if !d.truthy() || to > d.n0() {
        b.hint("In Gen 1, Leech Seed recovery is not limited by the remaining HP of the seeded Pokemon.", true, NONE);
    }
    b.heal(to, by, p, Fx::NONE);
    Val::U
}
//= 322d5144 move:lightthatburnsthesky.onModifyMove
pub fn photongeyser_modify_move(b: &mut Battle, a: &Args) -> Val {
    if b.get_stat(a.target, ATK, false, true) > b.get_stat(a.target, SPA, false, true) {
        b.mm(a.fx.m).cat = Cat::Physical;
    }
    Val::U
}
//= af7166f5 move:lashout.onBasePower
pub fn lashout_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).stats_lowered { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 1591b726 move:lastresort.onTry
pub fn lastresort_try(b: &mut Battle, a: &Args) -> Val {
    let l = b.p(a.target).slots();
    let has = |s: &MoveSlot| s.id == mv::LASTRESORT;
    Val::b(l.len() >= 2 && l.iter().any(has) && l.iter().all(|s| has(s) || s.used))
}
//= 754c9b47 move:lockon.onTryHit +1
pub fn lockon_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.source, cn::LOCKON) { Val::F } else { Val::U }
}
//= 7eb9b8a0 condition:lockon.onSourceInvulnerability
pub fn lockon_source_invulnerability(b: &mut Battle, a: &Args) -> Val {
    let s = b.st();
    if a.fx.m != NOMV && a.source == s.target && a.target == s.source { Val::ZERO } else { Val::U }
}
//= 585ea589 condition:laserfocus.onStart
pub fn laserfocus_start(b: &mut Battle, a: &Args) -> Val {
    let copied = [Eff::ab(ab::COSTAR), Eff::ab(ab::IMPOSTER), Eff::mv(mv::PSYCHUP), Eff::mv(mv::TRANSFORM)].contains(&a.fx.e);
    add!(b, "|-start|{}|move: Laser Focus{}", b.nm(a.target), if copied { "|[silent]" } else { "" });
    Val::U
}
//= 0ba287dd condition:laserfocus.onRestart
pub fn laserfocus_restart(b: &mut Battle, a: &Args) -> Val {
    b.stm().duration = 2;
    add!(b, "|-start|{}|move: Laser Focus", b.nm(a.target));
    Val::U
}
//= ad913b2b condition:laserfocus.onModifyCritRatio
pub fn laserfocus_modify_crit_ratio(_: &mut Battle, _: &Args) -> Val {
    Val::N(5.0)
}
//= 900c3e41 condition:laserfocus.onEnd
pub fn laserfocus_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|move: Laser Focus|[silent]", b.nm(a.target));
    Val::U
}
//= 2739ba15 condition:lightscreen.onAnyModifyDamage
pub fn lightscreen_modify_damage(b: &mut Battle, a: &Args) -> Val {
    super::r::screen(b, a, Cat::Special, 2732.0)
}
//= bbe4c2bb condition:lightscreen.onAnyModifyDamage
pub fn lightscreen_modify_damage_g5(b: &mut Battle, a: &Args) -> Val {
    super::r::screen(b, a, Cat::Special, 2703.0)
}
//= eb09aa0f condition:lightscreen.onAnyModifyDamagePhase1
pub fn lightscreen_modify_damage_g4(b: &mut Battle, a: &Args) -> Val {
    super::r::screen_g4(b, a, Cat::Special)
}
//= 6b713790 condition:luckychant.onSideStart
pub fn luckychant_side_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "move: Lucky Chant")
}
//= a32a154b condition:luckychant.onSideEnd
pub fn luckychant_side_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "move: Lucky Chant")
}
/// Lunar Dance heals `p` and is used up.
fn lunar_heal(b: &mut Battle, p: P) {
    b.heal_hp(p, b.p(p).maxhp as f64);
    b.clear_status(p);
    for i in 0..b.p(p).slots().len() {
        let k = b.pm(p);
        let s = &mut k.slots_mut()[i];
        s.pp = s.maxpp;
        k.share_slot(i);
    }
    b.add_hp("|-heal", p, "|[from] move: Lunar Dance");
    b.remove_slot_condition(b.p(p).side, b.p(p).position, cn::LUNARDANCE);
}
//= 85d77ea2 condition:lunardance.onSwap
pub fn lunardance_swap(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if !k.fainted && (k.hp < k.maxhp || k.status != 0 || k.slots().iter().any(|s| s.pp < s.maxpp)) {
        lunar_heal(b, a.target);
    }
    Val::U
}
//= 832eb289 condition:lunardance.onSwitchIn
pub fn lunardance_switch_in_g7(b: &mut Battle, a: &Args) -> Val {
    if !b.p(a.target).fainted {
        lunar_heal(b, a.target);
    }
    Val::U
}
//= 099f2f4f condition:lunardance.onStart
pub fn lunardance_start_g4(_: &mut Battle, _: &Args) -> Val {
    Val::U
}
//= ee529ab5 condition:lunardance.onEntryHazard
pub fn lunardance_entry_hazard_g4(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.get_slot(p) != b.st().source_slot {
        return Val::U;
    }
    if b.p(p).hp == 0 {
        b.pm(p).switch_flag = SW_YES;
        return Val::U;
    }
    lunar_heal(b, p);
    let (last, base, z) = (b.last_move, b.last_move_base, b.last_move_z);
    let k = b.pm(p);
    (k.last_move, k.last_move_base, k.last_move_z) = (last, base, z);
    Val::U
}
//= 9ac13f47 move:lastresort.onDisableMove
pub fn lastresort_disable_move(b: &mut Battle, a: &Args) -> Val {
    let l = b.p(a.target).slots();
    if l.len() < 2 || l.iter().any(|s| !s.used && s.id != mv::LASTRESORT) {
        b.disable_move(a.target, mv::LASTRESORT, false, Fx::NONE);
    }
    Val::U
}
//= 3c87317b move:lastrespects.basePowerCallback
pub fn lastrespects_base_power(b: &mut Battle, a: &Args) -> Val {
    Val::N(50.0 + 50.0 * b.sides[b.p(a.target).side as usize].total_fainted as f64)
}
