//! Handlers on the status conditions.

use super::super::prelude::*;
use crate::ids::sp;

//= 2fb7266c condition:slp.onStart
/// `d[0]`: time; `d[1]`: startTime.
pub fn slp_start(b: &mut Battle, a: &Args) -> Val {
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
    let n = b.prng.range(2, 5) as i16;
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
//= 2660be10 condition:par.onModifySpe
pub fn par_modify_spe(b: &mut Battle, a: &Args) -> Val {
    let x = b.final_modify(a.relay.n0());
    Val::N(if b.has_ability(a.target, ab::QUICKFEET) { x } else { (x * 25.0 / 100.0).floor() })
}
//= 58c33b0f condition:par.onBeforeMove
pub fn par_before_move(b: &mut Battle, a: &Args) -> Val {
    if b.random_chance(1.0, 4) {
        add!(b, "|cant|{}|par", b.nm(a.target));
        return Val::F;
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
//= b35e69bc condition:par.onStart
//= 93b5e516 condition:psn.onStart
/// Paralysis and poison.
pub fn status_start(b: &mut Battle, a: &Args) -> Val {
    let s = by_ability(b, a);
    log_status(b, a, &s)
}
//= a621faaf condition:brn.onStart
pub fn brn_start(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::it(it::FLAMEORB) { log_status(b, a, "|[from] item: Flame Orb") } else { status_start(b, a) }
}
//= c88e4874 condition:tox.onStart
pub fn tox_start(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] = 0;
    if a.fx.e == Eff::it(it::TOXICORB) { log_status(b, a, "|[from] item: Toxic Orb") } else { status_start(b, a) }
}
//= b261b582 condition:par.onModifySpe
pub fn par_modify_spe_g4(b: &mut Battle, a: &Args) -> Val {
    if b.has_ability(a.target, ab::QUICKFEET) { a.relay } else { b.chain_modify(0.25, 1.0) }
}
//= 215e7765 condition:par.onBeforeMove
pub fn par_before_move_g4(b: &mut Battle, a: &Args) -> Val {
    if !b.has_ability(a.target, ab::MAGICGUARD) && b.random_chance(1.0, 4) {
        add!(b, "|cant|{}|par", b.nm(a.target));
        return Val::F;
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
//= 70bb993d condition:tox.onSwitchIn
pub fn tox_switch_in(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 0;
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
//= e1a34cf8 condition:frz.onModifyMove
pub fn frz_modify_move(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::DEFROST) {
        add!(b, "|-curestatus|{}|frz|[from] move: {}", b.nm(a.target), b.name(a.fx.e));
        b.clear_status(a.target);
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
//= 901c5814 condition:frz.onDamagingHit
pub fn frz_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE && b.mc(a) != Cat::Status && b.m(a.fx.m).id != mv::POLARFLARE {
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
//= a7cfb016 condition:par.onModifySpe
pub fn par_modify_spe_g8(b: &mut Battle, a: &Args) -> Val {
    let x = b.final_modify(a.relay.n0());
    Val::N(if b.has_ability(a.target, ab::QUICKFEET) { x } else { (x * 50.0 / 100.0).floor() })
}
//= 87fcb3a4 condition:brn.onResidual
pub fn brn_residual(b: &mut Battle, a: &Args) -> Val {
    b.dmg(b.base_maxhp(a.target) / 16.0);
    Val::U
}
//= 5c9b3a23 condition:slp.onSwitchOut
pub fn slp_switch_out(b: &mut Battle, _: &Args) -> Val {
    let s = b.stm();
    s.d[0] += s.d[2];
    s.d[2] = 0;
    Val::U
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
//= 9ddd6acd condition:frz.onDamagingHit
pub fn frz_damaging_hit_g3(b: &mut Battle, a: &Args) -> Val {
    if b.md(b.m(a.fx.m).id).ty == ty::FIRE && b.mc(a) != Cat::Status {
        b.cure_status(a.target, false);
    }
    Val::U
}
