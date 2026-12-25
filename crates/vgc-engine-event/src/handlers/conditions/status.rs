//! Handlers on the status conditions.

use super::super::prelude::*;
use crate::ids::sp;

//= 5943faaf condition:brn.onAfterMoveSelf
//= a8dfaedc condition:brn.onAfterSwitchInSelf
pub fn brn_after_g2(b: &mut Battle, a: &Args) -> Val {
    residual_g2(b, a.target)
}
//= bfd9180e condition:brn.onAfterMoveSelf
pub fn brn_after_move_self_g1(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let n = b.vol(p, cn::RESIDUALDMG).map(|s| s.d[0]);
    b.damage(clamp(b.p(p).maxhp as f64 / 16.0, 1.0, f64::MAX) * n.unwrap_or(1) as f64, p, NONE, Fx::NONE);
    if b.has_vol(p, cn::RESIDUALDMG) {
        b.hint("In Gen 1, Toxic's counter is retained after Rest and applies to PSN/BRN.", true, NONE);
    }
    Val::U
}
//= 87fcb3a4 condition:brn.onResidual
pub fn brn_residual(b: &mut Battle, a: &Args) -> Val {
    b.dmg(b.base_maxhp(a.target) / 16.0);
    Val::U
}
//= a621faaf condition:brn.onStart
pub fn brn_start(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::it(it::FLAMEORB) { log_status(b, a, "|[from] item: Flame Orb") } else { status_start(b, a) }
}
//= 065fcf5e condition:brn.onStart
//= 6ef7d046 condition:psn.onStart
//= 097378e8 condition:par.onStart
//= 9cdef8b9 condition:frz.onStart
pub fn status_start_g2(b: &mut Battle, a: &Args) -> Val {
    log_status(b, a, "")
}
/// `residualdmg(battle, pokemon)` of gen 2.
fn residual_g2(b: &mut Battle, p: P) -> Val {
    let max = b.p(p).maxhp as f64;
    if let Some(n) = b.vol(p, cn::RESIDUALDMG).map(|s| s.d[0]) {
        b.damage(clamp(clamp(max / 16.0, 1.0, f64::MAX) * n as f64, 1.0, f64::MAX), p, NONE, Fx::NONE);
        b.hint("In Gen 2, Toxic's counter is retained through Baton Pass/Heal Bell and applies to PSN/BRN.", true, NONE);
    } else {
        b.damage(clamp(max / 8.0, 1.0, f64::MAX), p, NONE, Fx::NONE);
    }
    Val::U
}
//= f2c403cf condition:frz.onAfterMoveSecondary
pub fn frz_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).is(mp::THAWS_TARGET) {
        b.cure_status(a.target, false);
    }
    Val::U
}
//= dd87e6d4 condition:frz.onAfterMoveSecondary
//= 8b428fa0 condition:frz.onAfterMoveSecondary
pub fn frz_after_move_secondary_g2(b: &mut Battle, a: &Args) -> Val {
    if burns(b, a) || b.m(a.fx.m).status_roll == cn::BRN {
        b.cure_status(a.target, false);
    }
    Val::U
}
//= d5788f78 condition:frz.onAfterMoveSecondarySelf
pub fn frz_after_move_secondary_self_g2(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::DEFROST) {
        b.cure_status(a.target, false);
    }
    Val::U
}
//= 904d9502 condition:frz.onBeforeMove
pub fn frz_before_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if k.flag(mf::DEFROST) && !(k.id == mv::BURNUP && !b.has_type(a.target, ty::FIRE)) {
        return Val::U;
    }
    if b.random_chance(1.0, 5) {
        b.cure_status(a.target, false);
        return Val::U;
    }
    add!(b, "|cant|{}|frz", b.nm(a.target));
    Val::F
}
//= a5696f14 condition:frz.onBeforeMove
pub fn frz_before_move_g4(b: &mut Battle, a: &Args) -> Val {
    if b.random_chance(1.0, 5) {
        b.cure_status(a.target, false);
        return Val::U;
    }
    if b.m(a.fx.m).flag(mf::DEFROST) {
        return Val::U;
    }
    add!(b, "|cant|{}|frz", b.nm(a.target));
    Val::F
}
//= 20b4a0c9 condition:frz.onBeforeMove
pub fn frz_before_move_g2(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::DEFROST) {
        return Val::U;
    }
    add!(b, "|cant|{}|frz", b.nm(a.target));
    Val::F
}
/// `move.secondary?.status === 'brn'`: the move's own, so one that has exactly one.
fn burns(b: &Battle, a: &Args) -> bool {
    matches!(&b.md(b.m(a.fx.m).id).secs[..], [s] if s.status == cn::BRN)
}
//= e6233525 condition:frz.onBeforeMove
pub fn frz_before_move_g1(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|cant|{}|frz", b.nm(a.target));
    b.pm(a.target).last_move = 0;
    Val::F
}
//= 901c5814 condition:frz.onDamagingHit
pub fn frz_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE && b.mc(a) != Cat::Status && b.m(a.fx.m).id != mv::POLARFLARE {
        b.cure_status(a.target, false);
    }
    Val::U
}
//= 9ddd6acd condition:frz.onDamagingHit
pub fn frz_damaging_hit_g3(b: &mut Battle, a: &Args) -> Val {
    if b.md(b.m(a.fx.m).id).ty == ty::FIRE && b.mc(a) != Cat::Status {
        b.cure_status(a.target, false);
    }
    Val::U
}
//= e1a34cf8 condition:frz.onModifyMove
pub fn frz_modify_move(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::DEFROST) {
        add!(b, "|-curestatus|{}|frz|[from] move: {}", b.nm(a.target), b.name(a.fx.e));
        b.clear_status(a.target);
    }
    Val::U
}
//= d858363a condition:frz.onResidual
pub fn frz_residual_g2(b: &mut Battle, a: &Args) -> Val {
    if b.random_chance(25.0, 256) {
        b.cure_status(a.target, false);
    }
    Val::U
}
//= 9bef19d5 condition:frz.onStart
pub fn frz_start(b: &mut Battle, a: &Args) -> Val {
    status_start(b, a);
    if b.p(a.target).species == sp::SHAYMINSKY && b.base_base(a.target) == sp::SHAYMIN {
        b.forme_change(a.target, sp::SHAYMIN, b.effect, true, "");
    }
    Val::U
}
//= 58c33b0f condition:par.onBeforeMove
pub fn par_before_move(b: &mut Battle, a: &Args) -> Val {
    if b.random_chance(1.0, 4) {
        add!(b, "|cant|{}|par", b.nm(a.target));
        return Val::F;
    }
    Val::U
}
//= 215e7765 condition:par.onBeforeMove
pub fn par_before_move_g4(b: &mut Battle, a: &Args) -> Val {
    if !b.has_ability(a.target, ab::MAGICGUARD) && b.random_chance(1.0, 4) {
        add!(b, "|cant|{}|par", b.nm(a.target));
        return Val::F;
    }
    Val::U
}
//= 911dc347 condition:par.onBeforeMove
pub fn par_before_move_g2(b: &mut Battle, a: &Args) -> Val {
    if b.random_chance(63.0, 256) {
        add!(b, "|cant|{}|par", b.nm(a.target));
        return Val::F;
    }
    Val::U
}
//= 46f1d90c condition:par.onBeforeMove
pub fn par_before_move_g1(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if !b.random_chance(63.0, 256) {
        return Val::U;
    }
    add!(b, "|cant|{}|par", b.nm(p));
    b.remove_volatile(p, cn::BIDE);
    if b.remove_volatile(p, cn::TWOTURNMOVE) && b.has_vol(p, cn::INVULNERABILITY) {
        b.hint("In Gen 1, when a Dig/Fly user is fully paralyzed while semi-invulnerable, it will remain semi-invulnerable until it switches out or fully executes Dig/Fly", true, NONE);
    }
    b.remove_volatile(p, cn::PARTIALTRAPPINGLOCK);
    b.remove_volatile(p, cn::LOCKEDMOVE);
    Val::F
}
//= 2660be10 condition:par.onModifySpe
pub fn par_modify_spe(b: &mut Battle, a: &Args) -> Val {
    let x = b.final_modify(a.relay.n0());
    Val::N(if b.has_ability(a.target, ab::QUICKFEET) { x } else { (x * 25.0 / 100.0).floor() })
}
//= b261b582 condition:par.onModifySpe
pub fn par_modify_spe_g4(b: &mut Battle, a: &Args) -> Val {
    if b.has_ability(a.target, ab::QUICKFEET) { a.relay } else { b.chain_modify(0.25, 1.0) }
}
//= a7cfb016 condition:par.onModifySpe
pub fn par_modify_spe_g8(b: &mut Battle, a: &Args) -> Val {
    let x = b.final_modify(a.relay.n0());
    Val::N(if b.has_ability(a.target, ab::QUICKFEET) { x } else { (x * 50.0 / 100.0).floor() })
}
//= b35e69bc condition:par.onStart
//= 93b5e516 condition:psn.onStart
/// Paralysis and poison.
pub fn status_start(b: &mut Battle, a: &Args) -> Val {
    let s = by_ability(b, a);
    log_status(b, a, &s)
}
//= 3bc4b763 condition:slp.onAfterMoveSelf
pub fn slp_after_move_self_g1(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status_state.d[0] <= 0 {
        b.cure_status(a.target, false);
    }
    Val::U
}
//= 9ab78d04 condition:slp.onBeforeMove
pub fn slp_before_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let by = if b.has_ability(p, ab::EARLYBIRD) { 2 } else { 1 };
    b.pm(p).status_state.d[0] -= by;
    if b.p(p).status_state.d[0] <= 0 {
        b.cure_status(p, false);
        return Val::U;
    }
    add!(b, "|cant|{}|slp", b.nm(p));
    if b.m(a.fx.m).is(mp::SLEEP_USABLE) { Val::U } else { Val::F }
}
//= a48c2878 condition:slp.onBeforeMove
pub fn slp_before_move_g3(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let by = if b.has_ability(p, ab::EARLYBIRD) { 2 } else { 1 };
    b.pm(p).status_state.d[0] -= by;
    if b.p(p).status_state.d[0] <= 0 {
        b.cure_status(p, false);
        return Val::U;
    }
    add!(b, "|cant|{}|slp", b.nm(p));
    if b.m(a.fx.m).is(mp::SLEEP_USABLE) {
        b.stm().d[2] += 1;
        return Val::U;
    }
    b.stm().d[2] = 0;
    Val::F
}
//= f3ce4d01 condition:slp.onBeforeMove
pub fn slp_before_move_g2(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    b.pm(p).status_state.d[0] -= 1;
    if b.p(p).status_state.d[0] <= 0 {
        b.cure_status(p, false);
        return Val::U;
    }
    add!(b, "|cant|{}|slp", b.nm(p));
    if b.m(a.fx.m).is(mp::SLEEP_USABLE) { Val::U } else { Val::F }
}
//= ff05d244 condition:slp.onBeforeMove
pub fn slp_before_move_g1(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    b.pm(p).status_state.d[0] -= 1;
    if b.p(p).status_state.d[0] > 0 {
        add!(b, "|cant|{}|slp", b.nm(p));
    }
    b.pm(p).last_move = 0;
    Val::F
}
//= a69ce070 condition:slp.onDisableMove
pub fn slp_disable_move_g1(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).maybe_locked = false;
    Val::U
}
//= 2fb7266c condition:slp.onStart
/// `d[0]`: time; `d[1]`: startTime.
pub fn slp_start(b: &mut Battle, a: &Args) -> Val {
    slp_for(b, a, |b| b.prng.range(2, 5) as i16)
}
//= 27b00695 condition:slp.onStart
pub fn slp_start_champions(b: &mut Battle, a: &Args) -> Val {
    slp_for(b, a, |b| [2, 3, 3][b.prng.random(3) as usize])
}
fn slp_for(b: &mut Battle, a: &Args, turns: fn(&mut Battle) -> i16) -> Val {
    let from = if b.log.is_none() {
        String::new()
    } else if b.et(a.fx.e) == Et::Ability {
        format!("|[from] ability: {}|[of] {}", b.name(a.fx.e), b.nm(a.source))
    } else if b.is_move(a.fx) {
        format!("|[from] move: {}", b.name(a.fx.e))
    } else {
        String::new()
    };
    add!(b, "|-status|{}|slp{from}", b.nm(a.target));
    let n = turns(b);
    b.stm().d = [n, n, 0, 0];
    if b.remove_volatile(a.target, cn::NIGHTMARE) {
        add!(b, "|-end|{}|Nightmare|[silent]", b.nm(a.target));
    }
    Val::U
}
//= 35d409fb condition:slp.onStart
//= 0a971b2a condition:slp.onStart
/// `d[0]`: time; in gen 3 `d[2]`: skippedTime.
pub fn slp_start_g4(b: &mut Battle, a: &Args) -> Val {
    let s = if b.log.is_some() && b.is_move(a.fx) { format!("|[from] move: {}", b.name(a.fx.e)) } else { String::new() };
    log_status(b, a, &s);
    b.stm().d[0] = b.prng.range(2, 6) as i16;
    if b.remove_volatile(a.target, cn::NIGHTMARE) {
        add!(b, "|-end|{}|Nightmare|[silent]", b.nm(a.target));
    }
    Val::U
}
//= 35bfafbb condition:slp.onStart
pub fn slp_start_g2(b: &mut Battle, a: &Args) -> Val {
    slp_begin(b, a, 2, 8)
}
//= 96e45236 condition:slp.onStart
pub fn slp_start_g1(b: &mut Battle, a: &Args) -> Val {
    slp_begin(b, a, 1, 8)
}
fn slp_begin(b: &mut Battle, a: &Args, from: u32, to: u32) -> Val {
    let s = if b.log.is_some() && b.is_move(a.fx) { format!("|[from] move: {}", b.name(a.fx.e)) } else { String::new() };
    add!(b, "|-status|{}|slp{s}", b.nm(a.target));
    let n = b.prng.range(from, to) as i16;
    b.stm().d = [n, n, 0, 0];
    if b.remove_volatile(a.target, cn::NIGHTMARE) {
        add!(b, "|-end|{}|Nightmare|[silent]", b.nm(a.target));
    }
    Val::U
}
//= 89bc698c condition:slp.onSwitchIn
pub fn slp_switch_in(b: &mut Battle, _: &Args) -> Val {
    let s = b.stm();
    s.d[0] = s.d[1];
    Val::U
}
//= 5c9b3a23 condition:slp.onSwitchOut
pub fn slp_switch_out(b: &mut Battle, _: &Args) -> Val {
    let s = b.stm();
    s.d[0] += s.d[2];
    s.d[2] = 0;
    Val::U
}
//= b361f864 condition:tox.onAfterMoveSelf
pub fn tox_after_move_self_g2(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let n = b.vol(p, cn::RESIDUALDMG).map_or(0, |s| s.d[0]) as f64;
    b.damage(clamp(b.p(p).maxhp as f64 / 16.0, 1.0, f64::MAX) * n, p, p, Fx::NONE);
    Val::U
}
//= 4f16ed0c condition:tox.onAfterSwitchInSelf
pub fn tox_after_switch_in_g2(b: &mut Battle, a: &Args) -> Val {
    b.dmg(clamp(b.p(a.target).maxhp as f64 / 16.0, 1.0, f64::MAX));
    Val::U
}
//= 7b13a686 condition:tox.onResidual
pub fn tox_residual(b: &mut Battle, a: &Args) -> Val {
    let s = b.stm();
    if s.d[0] < 15 {
        s.d[0] += 1;
    }
    let stage = s.d[0] as f64;
    b.dmg(clamp(b.base_maxhp(a.target) / 16.0, 1.0, f64::MAX) * stage);
    Val::U
}
//= c88e4874 condition:tox.onStart
pub fn tox_start(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] = 0;
    if a.fx.e == Eff::it(it::TOXICORB) { log_status(b, a, "|[from] item: Toxic Orb") } else { status_start(b, a) }
}
//= 1ce6dc32 condition:tox.onStart
/// The counter is `residualdmg`'s `d[0]`.
pub fn tox_start_g2(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    add!(b, "|-status|{}|tox", b.nm(p));
    if !b.has_vol(p, cn::RESIDUALDMG) {
        b.add_volatile(p, cn::RESIDUALDMG, NONE, Fx::NONE);
    }
    if let Some(s) = b.vol_mut(p, cn::RESIDUALDMG) {
        s.d[0] = 0;
    }
    Val::U
}
//= 70bb993d condition:tox.onSwitchIn
pub fn tox_switch_in(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 0;
    Val::U
}
//= 6a4c732c condition:tox.onSwitchOut
pub fn tox_switch_out_g2(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).status = cn::PSN;
    b.touch();
    Val::U
}
//= db8f7388 condition:par.onBeforeMove
pub fn par_before_move_champions(b: &mut Battle, a: &Args) -> Val {
    if !b.random_chance(1.0, 8) {
        return Val::U;
    }
    add!(b, "|cant|{}|par", b.nm(a.target));
    Val::F
}
//= c758e33a condition:frz.onStart
/// `d[0]`: time.
pub fn frz_start_champions(b: &mut Battle, a: &Args) -> Val {
    let s = b.state;
    frz_start(b, a);
    b.lookup_mut(s).d = [3, 3, 0, 0];
    Val::U
}
//= 58de7fa4 condition:frz.onBeforeMove
pub fn frz_before_move_champions(b: &mut Battle, a: &Args) -> Val {
    let k = *b.m(a.fx.m);
    if k.flag(mf::DEFROST) && !(k.id == mv::BURNUP && !b.has_type(a.target, ty::FIRE)) {
        return Val::U;
    }
    let t = &mut b.pm(a.target).status_state.d[0];
    *t -= 1;
    if *t <= 0 || b.random_chance(1.0, 4) {
        b.cure_status(a.target, false);
        return Val::U;
    }
    add!(b, "|cant|{}|frz", b.nm(a.target));
    Val::F
}
