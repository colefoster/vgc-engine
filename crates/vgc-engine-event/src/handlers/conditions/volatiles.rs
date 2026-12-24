//! Handlers on the other conditions of data/conditions.ts.

use super::super::prelude::*;

//= ed9be500 condition:choicelock.onStart
pub fn choicelock_start(b: &mut Battle, _: &Args) -> Val {
    let k = *b.m(b.active_move);
    if k.id == 0 || k.has_bounced || k.source_effect == Eff::mv(mv::SNATCH) {
        return Val::F;
    }
    b.stm().mv = k.id;
    Val::U
}
//= 21199e01 condition:confusion.onBeforeMove
pub fn confusion_before_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let s = b.stm();
    s.d[0] -= 1;
    if s.d[0] == 0 {
        b.remove_volatile(p, cn::CONFUSION);
        return Val::U;
    }
    add!(b, "|-activate|{}|confusion", b.nm(p));
    if b.random_chance(1.0, 2) {
        return Val::U;
    }
    let d = b.confusion_damage(p, 40.0);
    b.damage(d, p, p, Fx::of(Eff::cn(cn::CONFUSED)));
    Val::F
}
//= c457f770 condition:lockedmove.onAfterMove
pub fn lockedmove_after_move(b: &mut Battle, a: &Args) -> Val {
    if b.st().duration == 1 {
        b.remove_volatile(a.target, cn::LOCKEDMOVE);
    }
    Val::U
}
//= aa0f1891 condition:confusion.onStart
pub fn confusion_start(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::LOCKEDMOVE) {
        add!(b, "|-start|{}|confusion|[fatigue]", b.nm(a.target));
    } else {
        let s = by_ability(b, a);
        add!(b, "|-start|{}|confusion{s}", b.nm(a.target));
    }
    let min = if a.fx.e == Eff::mv(mv::AXEKICK) { 3 } else { 2 };
    b.stm().d[0] = b.prng.range(min, 6) as i16;
    Val::U
}
//= 9dc1e654 condition:confusion.onEnd
pub fn confusion_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|confusion", b.nm(a.target));
    Val::U
}
//= 7a27e047 condition:confusion.onBeforeMove
pub fn confusion_before_move_g4(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let s = b.stm();
    s.d[0] -= 1;
    if s.d[0] == 0 {
        b.remove_volatile(p, cn::CONFUSION);
        return Val::U;
    }
    add!(b, "|-activate|{}|confusion", b.nm(p));
    if b.random_chance(1.0, 2) {
        return Val::U;
    }
    let d = b.typeless_damage(p, p, 40).n0();
    b.damage(d, p, p, Fx::of(Eff::cn(cn::CONFUSED)));
    Val::F
}
//= 46e3d900 condition:lockedmove.onResidual
pub fn lockedmove_residual(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] -= 1;
    if b.p(a.target).status == cn::SLP {
        b.delete_vol(a.target, cn::LOCKEDMOVE);
    }
    Val::U
}
//= 26063d6e condition:lockedmove.onStart
pub fn lockedmove_start(b: &mut Battle, a: &Args) -> Val {
    let n = b.prng.range(2, 4) as i16;
    let s = b.stm();
    s.d[0] = n;
    s.mv = a.fx.e.id();
    Val::U
}
//= 5d62165f condition:lockedmove.onRestart
pub fn lockedmove_restart(b: &mut Battle, _: &Args) -> Val {
    let s = b.stm();
    if s.d[0] >= 2 {
        s.duration = 2;
    }
    Val::U
}
//= 2c7479b6 condition:lockedmove.onEnd
pub fn lockedmove_end(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] <= 1 {
        b.add_volatile(a.target, cn::CONFUSION, NONE, Fx::NONE);
    }
    Val::U
}
//= af434ebf condition:lockedmove.onLockMove
pub fn lockedmove_lock_move(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::DYNAMAX) { Val::U } else { Val::E(Eff::mv(b.st().mv)) }
}
//= 91036fef condition:choicelock.onStart
pub fn choicelock_start_g4(b: &mut Battle, a: &Args) -> Val {
    let id = b.p(a.target).last_move;
    if id == 0 {
        return Val::F;
    }
    b.stm().mv = id;
    Val::U
}
//= 41947b5c condition:choicelock.onDisableMove
pub fn choicelock_disable_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let s = b.st();
    if !b.dex.items[b.p(p).item as usize].is_choice || !b.p(p).has_move(s.mv) {
        b.remove_volatile(p, cn::CHOICELOCK);
        return Val::U;
    }
    if b.ignoring_item(p) || b.has_vol(p, cn::DYNAMAX) {
        return Val::U;
    }
    disable_others(b, p, s.mv, Fx::of(s.source_effect));
    Val::U
}
//= ca66a080 condition:mustrecharge.onBeforeMove
pub fn mustrecharge_before_move(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|cant|{}|recharge", b.nm(a.target));
    b.remove_volatile(a.target, cn::MUSTRECHARGE);
    Val::Null
}
//= aa946dac condition:mustrecharge.onStart
pub fn mustrecharge_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-mustrecharge|{}", b.nm(a.target));
    Val::U
}
//= 3a4f59aa condition:stall.onStart
pub fn stall_start(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 2;
    Val::U
}
//= c61cb08a condition:stall.onStallMove
pub fn stall_stall_move(b: &mut Battle, _: &Args) -> Val {
    let n = b.st().d[0].max(1);
    if n >= 256 {
        // randomChance(1, 2 ** 32): random(2 ** 32) is the raw draw.
        return Val::b(b.prng.range(0, u32::MAX) == 0);
    }
    Val::b(b.random_chance(1.0, n as u32))
}
//= 050f6198 condition:stall.onRestart
pub fn stall_restart(b: &mut Battle, _: &Args) -> Val {
    let max = b.dex.eff(b.effect.e).counter_max;
    let s = b.stm();
    if s.d[0] < max {
        s.d[0] *= 2;
    }
    s.duration = 2;
    Val::U
}
//= 5c0c18be condition:trapped.onTrapPokemon
pub fn trapped_trap(b: &mut Battle, a: &Args) -> Val {
    b.try_trap(a.target, false);
    Val::U
}
//= 423e94d0 condition:trapped.onStart
pub fn trapped_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|trapped", b.nm(a.target));
    Val::U
}
//= 60300f60 condition:flinch.onBeforeMove
pub fn flinch_before_move(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|cant|{}|flinch", b.nm(a.target));
    b.run_event(ev::FLINCH, a.target, NONE, Fx::NONE, Val::U);
    Val::F
}
//= 49ea89fd condition:confusion.onBeforeMove
pub fn confusion_before_move_g8(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let s = b.stm();
    s.d[0] -= 1;
    if s.d[0] == 0 {
        b.remove_volatile(p, cn::CONFUSION);
        return Val::U;
    }
    add!(b, "|-activate|{}|confusion", b.nm(p));
    if !b.random_chance(33.0, 100) {
        return Val::U;
    }
    b.active_target = p;
    let d = b.confusion_damage(p, 40.0);
    b.damage(d, p, p, Fx::of(Eff::cn(cn::CONFUSED)));
    Val::F
}
//= fccf7c0b condition:choicelock.onBeforeMove
pub fn choicelock_before_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if !b.dex.items[b.p(p).item as usize].is_choice {
        b.remove_volatile(p, cn::CHOICELOCK);
        return Val::U;
    }
    let id = b.m(a.fx.m).id;
    if !b.ignoring_item(p) && !b.has_vol(p, cn::DYNAMAX) && id != b.st().mv && id != mv::STRUGGLE {
        if b.log.is_some() {
            let line = format!("|move|{}|{}", b.nm(p), b.name(a.fx.e));
            b.add_move(line);
        }
        b.attr_last_move("[still]");
        add!(b, "|-fail|{}", b.nm(p));
        return Val::F;
    }
    Val::U
}
//= 58af6db9 condition:mustrecharge.onBeforeMove
pub fn mustrecharge_before_move_g8(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|cant|{}|recharge", b.nm(a.target));
    b.remove_volatile(a.target, cn::MUSTRECHARGE);
    b.remove_volatile(a.target, cn::TRUANT);
    Val::Null
}
//= afb4c533 condition:stall.onStart
pub fn stall_start_g8(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 3;
    Val::U
}
//= 8da53646 condition:stall.onStallMove
pub fn stall_stall_move_g8(b: &mut Battle, a: &Args) -> Val {
    let n = b.st().d[0].max(1);
    let ok = b.random_chance(1.0, n as u32);
    if !ok {
        b.delete_vol(a.target, cn::STALL);
    }
    Val::b(ok)
}
//= d3e2a79c condition:stall.onRestart
pub fn stall_restart_g8(b: &mut Battle, _: &Args) -> Val {
    let max = b.dex.eff(b.effect.e).counter_max;
    let s = b.stm();
    if s.d[0] < max {
        s.d[0] *= 3;
    }
    s.duration = 2;
    Val::U
}
//= 3094125d condition:partiallytrapped.durationCallback
pub fn partiallytrapped_duration(b: &mut Battle, a: &Args) -> Val {
    if is_poke(a.source) && b.has_item(a.source, it::GRIPCLAW) {
        return Val::N(8.0);
    }
    Val::N(b.prng.range(5, 7) as f64)
}
//= 9948d486 condition:partiallytrapped.durationCallback
pub fn partiallytrapped_duration_g4(b: &mut Battle, a: &Args) -> Val {
    if b.has_item(a.source, it::GRIPCLAW) {
        return Val::N(6.0);
    }
    Val::N(b.prng.range(3, 7) as f64)
}
/// `d[0]`: boundDivisor.
fn bind(b: &mut Battle, a: &Args, band: i16, bare: i16) -> Val {
    add!(b, "|-activate|{}|move: {}|[of] {}", b.nm(a.target), b.name(b.st().source_effect), b.nm(a.source));
    b.stm().d[0] = if b.has_item(a.source, it::BINDINGBAND) { band } else { bare };
    Val::U
}
//= b4b09318 condition:partiallytrapped.onStart
pub fn partiallytrapped_start(b: &mut Battle, a: &Args) -> Val {
    bind(b, a, 6, 8)
}
//= 3c2a51cd condition:partiallytrapped.onStart
pub fn partiallytrapped_start_g5(b: &mut Battle, a: &Args) -> Val {
    bind(b, a, 8, 16)
}
fn gmax_trap(s: &EffectState) -> bool {
    matches!(s.source_effect.slug(), "gmaxcentiferno" | "gmaxsandblast")
}
//= 85dc4716 condition:partiallytrapped.onResidual
//= 3f7a47a5 condition:partiallytrapped.onResidual
/// No generation before 8 has the G-Max moves the older version leaves out.
pub fn partiallytrapped_residual(b: &mut Battle, a: &Args) -> Val {
    let s = b.st();
    if is_poke(s.source) && !gmax_trap(&s) {
        let k = b.p(s.source);
        if !k.is_active || k.hp == 0 || k.active_turns == 0 {
            b.delete_vol(a.target, cn::PARTIALLYTRAPPED);
            add!(b, "|-end|{}|{}|[partiallytrapped]|[silent]", b.nm(a.target), b.name(s.source_effect));
            return Val::U;
        }
    }
    b.dmg(b.base_maxhp(a.target) / s.d[0] as f64);
    Val::U
}
//= da94d8db condition:partiallytrapped.onEnd
pub fn partiallytrapped_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|{}|[partiallytrapped]", b.nm(a.target), b.name(b.st().source_effect));
    Val::U
}
//= 41b7a23f condition:partiallytrapped.onTrapPokemon
pub fn partiallytrapped_trap(b: &mut Battle, a: &Args) -> Val {
    let s = b.st();
    if (is_poke(s.source) && b.p(s.source).is_active) || gmax_trap(&s) {
        b.try_trap(a.target, false);
    }
    Val::U
}
