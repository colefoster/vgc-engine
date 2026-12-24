//! Handlers on the other conditions of data/conditions.ts.

use super::super::prelude::*;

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
//= ed9be500 condition:choicelock.onStart
pub fn choicelock_start(b: &mut Battle, _: &Args) -> Val {
    let k = *b.m(b.active_move);
    if k.id == 0 || k.has_bounced || k.source_effect == Eff::mv(mv::SNATCH) {
        return Val::F;
    }
    b.stm().mv = k.id;
    Val::U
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
//= 9dc1e654 condition:confusion.onEnd
pub fn confusion_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|confusion", b.nm(a.target));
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
//= 60300f60 condition:flinch.onBeforeMove
pub fn flinch_before_move(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|cant|{}|flinch", b.nm(a.target));
    b.run_event(ev::FLINCH, a.target, NONE, Fx::NONE, Val::U);
    Val::F
}
//= b3e350ef condition:futuremove.onEnd
pub fn futuremove_end(b: &mut Battle, a: &Args) -> Val {
    let (t, s) = (a.target, b.st());
    let (p, id) = (s.source, s.mv);
    if b.p(t).fainted || t == p {
        b.hint(match (id == mv::FUTURESIGHT, b.p(t).fainted) {
            (true, true) => "Future Sight did not hit because the target is fainted.",
            (true, false) => "Future Sight did not hit because the target is the user.",
            (false, true) => "Doom Desire did not hit because the target is fainted.",
            (false, false) => "Doom Desire did not hit because the target is the user.",
        }, false, NONE);
        return Val::U;
    }
    add!(b, "|-end|{}|move: {}", b.nm(t), b.name(Eff::mv(id)));
    let m = b.new_move(id);
    let old = b.gen_ <= 4;
    let k = b.mm(m);
    k.ignore_immunity = Some(false);
    if old {
        k.bp = 0;
        k.ty = ty::UNKNOWN;
        k.damage = Some(s.d[1] as u16);
    }
    if b.gen_ >= 6 && b.has_ability(p, ab::INFILTRATOR) {
        b.mm(m).infiltrates = true;
    }
    if b.gen_ >= 6 && b.has_ability(p, ab::NORMALIZE) {
        b.mm(m).ty = ty::NORMAL;
    }
    b.delayed_hit(t, p, m);
    if b.gen_ >= 5 && b.p(p).is_active && b.has_item(p, it::LIFEORB) {
        let item = Eff::it(b.p(p).item);
        b.single(ev::AFTER_MOVE_SECONDARY_SELF, crate::dex::pre::ON, item, b.iref(p), p, t, Fx::of(item), Val::U);
    }
    b.active_move = NOMV;
    b.check_win(None);
    Val::U
}
//= 31742949 condition:futuremove.onResidual
pub fn futuremove_residual(b: &mut Battle, _: &Args) -> Val {
    if b.overflowed_turn() >= b.st().d[0] {
        let slot = b.state.owner;
        b.remove_slot_condition(slot >> 1, slot & 1, cn::FUTUREMOVE);
    }
    Val::U
}
//= 711f3bc6 condition:futuremove.onRestart
pub fn futuremove_restart(b: &mut Battle, _: &Args) -> Val {
    if b.gen_ >= 8 && b.st().d[0] >= 256 {
        b.hint("A previous future attack is stuck on this slot and will never resolve.", false, NONE);
    }
    Val::F
}
//= 7696c385 condition:futuremove.onStart
/// `d[0]`: endingTurn. The move that adds it sets `mv`, `source`, in gens 2-5 `duration` = 3, and in gens 2-4 `d[1]`, the
/// `damage` it worked out. `targetSlot` is the slot the condition is on.
pub fn futuremove_start(b: &mut Battle, _: &Args) -> Val {
    let end = b.turn as i16 - 1 + 2;
    b.stm().d[0] = end;
    if b.gen_ >= 8 && end >= 256 {
        b.hint("In Gen 8+, Future attacks will never resolve when used on the 255th turn or later.", false, NONE);
    }
    Val::U
}
//= 6e88b9b4 condition:gem.onBasePower
pub fn gem_base_power_g5(b: &mut Battle, _: &Args) -> Val {
    b.chain_modify(1.5, 1.0)
}
//= 2843c2d4 condition:gem.onBasePower
pub fn gem_base_power(b: &mut Battle, _: &Args) -> Val {
    b.chain_modify(5325.0, 4096.0)
}
//= 2a649ced condition:healreplacement.onStart
pub fn healreplacement_start(b: &mut Battle, a: &Args) -> Val {
    b.stm().source_effect = a.fx.e;
    add!(b, "|-activate|{}|healreplacement", b.nm(a.source));
    Val::U
}
//= 9bb9d508 condition:healreplacement.onSwitchIn
pub fn healreplacement_switch_in(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if !b.p(p).fainted {
        b.heal_hp(p, b.p(p).maxhp as f64);
        if b.log.is_some() {
            let tail = format!("|[from] move: {}|[zeffect]", b.name(b.st().source_effect));
            b.add_hp("|-heal", p, &tail);
        }
        b.remove_slot_condition(b.p(p).side, b.p(p).position, cn::HEALREPLACEMENT);
    }
    Val::U
}
//= c457f770 condition:lockedmove.onAfterMove
pub fn lockedmove_after_move(b: &mut Battle, a: &Args) -> Val {
    if b.st().duration == 1 {
        b.remove_volatile(a.target, cn::LOCKEDMOVE);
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
//= 46e3d900 condition:lockedmove.onResidual
pub fn lockedmove_residual(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] -= 1;
    if b.p(a.target).status == cn::SLP {
        b.delete_vol(a.target, cn::LOCKEDMOVE);
    }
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
//= 26063d6e condition:lockedmove.onStart
pub fn lockedmove_start(b: &mut Battle, a: &Args) -> Val {
    let n = b.prng.range(2, 4) as i16;
    let s = b.stm();
    s.d[0] = n;
    s.mv = a.fx.e.id();
    Val::U
}
//= ca66a080 condition:mustrecharge.onBeforeMove
pub fn mustrecharge_before_move(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|cant|{}|recharge", b.nm(a.target));
    b.remove_volatile(a.target, cn::MUSTRECHARGE);
    Val::Null
}
//= 58af6db9 condition:mustrecharge.onBeforeMove
pub fn mustrecharge_before_move_g8(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|cant|{}|recharge", b.nm(a.target));
    b.remove_volatile(a.target, cn::MUSTRECHARGE);
    b.remove_volatile(a.target, cn::TRUANT);
    Val::Null
}
//= aa946dac condition:mustrecharge.onStart
pub fn mustrecharge_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-mustrecharge|{}", b.nm(a.target));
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
//= da94d8db condition:partiallytrapped.onEnd
pub fn partiallytrapped_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|{}|[partiallytrapped]", b.nm(a.target), b.name(b.st().source_effect));
    Val::U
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
//= 41b7a23f condition:partiallytrapped.onTrapPokemon
pub fn partiallytrapped_trap(b: &mut Battle, a: &Args) -> Val {
    let s = b.st();
    if (is_poke(s.source) && b.p(s.source).is_active) || gmax_trap(&s) {
        b.try_trap(a.target, false);
    }
    Val::U
}
//= 80acf199 condition:rolloutstorage.onBasePower
/// `d[0]`: contactHitCount, set by whoever adds it.
pub fn rolloutstorage_base_power(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let hits = b.vol(p, cn::ROLLOUTSTORAGE).map_or(0, |s| s.d[0]);
    let mut bp = b.m(a.fx.m).bp.max(1) as f64 * 2f64.powi(hits as i32);
    if b.has_vol(p, cn::DEFENSECURL) {
        bp *= 2.0;
    }
    b.remove_volatile(p, cn::ROLLOUTSTORAGE);
    Val::N(bp)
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
//= c61cb08a condition:stall.onStallMove
pub fn stall_stall_move(b: &mut Battle, _: &Args) -> Val {
    let n = b.st().d[0].max(1);
    if n >= 256 {
        // randomChance(1, 2 ** 32): random(2 ** 32) is the raw draw.
        return Val::b(b.prng.range(0, u32::MAX) == 0);
    }
    Val::b(b.random_chance(1.0, n as u32))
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
//= 3a4f59aa condition:stall.onStart
pub fn stall_start(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 2;
    Val::U
}
//= afb4c533 condition:stall.onStart
pub fn stall_start_g8(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 3;
    Val::U
}
//= 423e94d0 condition:trapped.onStart
pub fn trapped_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|trapped", b.nm(a.target));
    Val::U
}
//= 5c0c18be condition:trapped.onTrapPokemon
pub fn trapped_trap(b: &mut Battle, a: &Args) -> Val {
    b.try_trap(a.target, false);
    Val::U
}
//= bf98d249 condition:twoturnmove.onEnd
pub fn twoturnmove_end(b: &mut Battle, a: &Args) -> Val {
    let own = charge_cond(b.st().mv);
    if own != 0 {
        b.remove_volatile(a.target, own);
    }
    Val::U
}
//= bb4b3443 condition:twoturnmove.onLockMove
pub fn twoturnmove_lock_move(b: &mut Battle, _: &Args) -> Val {
    Val::E(Eff::mv(b.st().mv))
}
//= 3bd2dba0 condition:twoturnmove.onMoveAborted
pub fn twoturnmove_move_aborted(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::TWOTURNMOVE);
    Val::U
}
//= 0623f207 condition:twoturnmove.onStart
/// `d[0]`: 1 while it stands in for the volatile of a move without a condition (`Battle::end_charge`).
pub fn twoturnmove_start(b: &mut Battle, a: &Args) -> Val {
    let (p, id) = (a.target, a.fx.e.id());
    let own = charge_cond(id);
    b.stm().mv = id;
    if own != 0 {
        b.add_volatile(p, own, NONE, Fx::NONE);
    } else {
        // The events of `addVolatile` still run, for their speed ties.
        b.run_event(ev::IMMUNITY, p, NONE, Fx::NONE, Val::E(Eff::NONE));
        b.run_event(ev::TRY_ADD_VOLATILE, p, a.source, b.effect, Val::E(Eff::NONE));
        b.stm().d[0] = 1;
    }
    let mut loc = b.p(p).last_move_target_loc;
    if !b.m(a.fx.m).source_effect.is_none() && b.md(id).tg != crate::dex::Tg::Self_ {
        let mut t = a.source;
        if b.p(t).fainted {
            let l = b.foes(p, true);
            t = l.v[b.prng.random(l.n as u32) as usize];
        }
        loc = b.loc_of(p, t);
    }
    if own == 0 {
        b.stm().target_loc = loc;
    } else if let Some(s) = b.vol_mut(p, own) {
        s.target_loc = loc;
    }
    b.attr_last_move("[still]");
    b.run_event(ev::PREPARE_HIT, p, a.source, a.fx, Val::U);
    Val::U
}
