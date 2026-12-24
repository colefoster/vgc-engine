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
//= 05865906 condition:confusion.onBeforeMove
pub fn confusion_before_move_g2(b: &mut Battle, a: &Args) -> Val {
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
    let k = *b.m(a.fx.m);
    let boom = b.md(k.id).selfdestruct != crate::dex::SelfDestruct::No;
    let m = b.new_move(mv::NONE);
    let x = b.mm(m);
    x.bp = 40;
    x.ty = ty::UNKNOWN;
    x.base_move = k.ty as u16;
    x.cat = Cat::Physical;
    x.will_crit = Some(false);
    x.props |= mp::NO_DAMAGE_VARIANCE;
    if boom {
        x.status_roll = crate::gens::gen2::SELFDESTRUCT_CONFUSED;
    }
    let d = b.get_damage(p, p, m, false).n0();
    b.direct_damage(d, NONE, NONE, Fx::NONE);
    Val::F
}
//= 6677051c condition:confusion.onBeforeMove
pub fn confusion_before_move_g1(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let s = b.stm();
    s.d[0] -= 1;
    if s.d[0] == 0 {
        b.remove_volatile(p, cn::CONFUSION);
        return Val::U;
    }
    add!(b, "|-activate|{}|confusion", b.nm(p));
    if b.random_chance(128.0, 256) {
        return Val::U;
    }
    let (atk, def) = (b.get_stat(p, ATK, false, false), b.get_stat(p, DEF, false, false));
    let lv = (2.0 * b.p(p).level as f64 / 5.0).floor() + 2.0;
    b.direct_damage(((lv * atk * 40.0 / def).floor() / 50.0).floor() + 2.0, p, a.source, Fx::NONE);
    for v in [cn::BIDE, cn::TWOTURNMOVE, cn::INVULNERABILITY, cn::PARTIALTRAPPINGLOCK, cn::LOCKEDMOVE] {
        b.remove_volatile(p, v);
    }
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
//= 0cce97d7 condition:confusion.onStart
//= cf884b4e condition:confusion.onStart
pub fn confusion_start_g2(b: &mut Battle, a: &Args) -> Val {
    let tail = if a.fx.e == Eff::cn(cn::LOCKEDMOVE) { "|[silent]" } else { "" };
    add!(b, "|-start|{}|confusion{tail}", b.nm(a.target));
    b.stm().d[0] = if a.fx.e == Eff::it(it::BERSERKGENE) { 256 } else { b.prng.range(2, 6) as i16 };
    Val::U
}
//= eb0090b7 condition:fakepartiallytrapped.onDisableMove
pub fn fakepartiallytrapped_disable_move_g1(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).maybe_locked = true;
    Val::U
}
//= 60300f60 condition:flinch.onBeforeMove
pub fn flinch_before_move(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|cant|{}|flinch", b.nm(a.target));
    b.run_event(ev::FLINCH, a.target, NONE, Fx::NONE, Val::U);
    Val::F
}
//= f194fdfa condition:flinch.onBeforeMove
pub fn flinch_before_move_g1(b: &mut Battle, a: &Args) -> Val {
    if !b.run_event(ev::FLINCH, a.target, NONE, Fx::NONE, Val::U).truthy() {
        return Val::U;
    }
    add!(b, "|cant|{}|flinch", b.nm(a.target));
    Val::F
}
//= e64ef33b condition:flinch.onStart
pub fn flinch_start_g1(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::MUSTRECHARGE);
    Val::U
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
        k.damage = Some(s.d[1] as i32);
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
//= 4ad00b7e condition:invulnerability.onInvulnerability
pub fn invulnerability_g1(b: &mut Battle, a: &Args) -> Val {
    if a.target == a.source || matches!(b.m(a.fx.m).id, mv::SWIFT | mv::TRANSFORM) {
        return Val::T;
    }
    add!(b, "|-message|The foe {} can't be hit while invulnerable!", b.nick(a.target));
    Val::F
}
//= d9ab2214 condition:lockedmove.durationCallback
pub fn lockedmove_duration_g2(b: &mut Battle, _: &Args) -> Val {
    Val::N(b.prng.range(2, 4) as f64)
}
//= c457f770 condition:lockedmove.onAfterMove
pub fn lockedmove_after_move(b: &mut Battle, a: &Args) -> Val {
    if b.st().duration == 1 {
        b.remove_volatile(a.target, cn::LOCKEDMOVE);
    }
    Val::U
}
//= e2e5d8a5 condition:lockedmove.onAfterMove
pub fn lockedmove_after_move_g1(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] <= 0 {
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
//= 796f81e4 condition:lockedmove.onEnd
pub fn lockedmove_end_g2(b: &mut Battle, a: &Args) -> Val {
    b.delete_vol(a.target, cn::CONFUSION);
    if b.sides[b.p(a.target).side as usize].conds.get(cn::SAFEGUARD).is_none() {
        b.add_volatile(a.target, cn::CONFUSION, NONE, Fx::NONE);
    }
    Val::U
}
//= af434ebf condition:lockedmove.onLockMove
pub fn lockedmove_lock_move(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::DYNAMAX) { Val::U } else { Val::E(Eff::mv(b.st().mv)) }
}
//= 97700501 condition:lockedmove.onMoveAborted
pub fn lockedmove_move_aborted_g2(b: &mut Battle, a: &Args) -> Val {
    b.delete_vol(a.target, cn::LOCKEDMOVE);
    Val::U
}
//= 46e3d900 condition:lockedmove.onResidual
pub fn lockedmove_residual(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] -= 1;
    if b.p(a.target).status == cn::SLP {
        b.delete_vol(a.target, cn::LOCKEDMOVE);
    }
    Val::U
}
//= 5815455e condition:lockedmove.onResidual
pub fn lockedmove_residual_g2(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).last_move == mv::STRUGGLE || b.p(a.target).status == cn::SLP {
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
//= 360b945f condition:lockedmove.onStart
pub fn lockedmove_start_g2(b: &mut Battle, a: &Args) -> Val {
    b.stm().mv = a.fx.e.id();
    Val::U
}
//= c120400d condition:lockedmove.onStart
/// `d[0]`: time; `d[1]`: accuracy.
pub fn lockedmove_start_g1(b: &mut Battle, a: &Args) -> Val {
    let n = b.prng.range(2, 4) as i16;
    let s = b.stm();
    s.mv = a.fx.e.id();
    s.d = [n, 255, 0, 0];
    Val::U
}
//= 53dd0a44 condition:mustrecharge.onAfterMove
pub fn mustrecharge_after_move_g1(b: &mut Battle, a: &Args) -> Val {
    if a.source != NONE && b.p(a.source).hp == 0 {
        b.delete_vol(a.target, cn::MUSTRECHARGE);
        return Val::U;
    }
    add!(b, "|-mustrecharge|{}", b.nm(a.target));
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
//= 2cf7dc06 condition:partiallytrapped.durationCallback
pub fn partiallytrapped_duration_g2(b: &mut Battle, _: &Args) -> Val {
    Val::N(b.prng.range(3, 6) as f64)
}
//= 32947a71 condition:partiallytrapped.onAccuracy
pub fn partiallytrapped_accuracy_g1(b: &mut Battle, a: &Args) -> Val {
    if a.source == b.st().source { Val::T } else { Val::U }
}
//= 90b5846c condition:partiallytrapped.onBeforeMove
pub fn partiallytrapped_before_move_g1(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|cant|{}|partiallytrapped", b.nm(a.target));
    Val::F
}
//= 20cfb6de condition:partiallytrapped.onDisableMove
/// `d[0]`: maybeLocked.
pub fn partiallytrapped_disable_move_g1(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] != 0 {
        b.pm(a.target).maybe_locked = true;
    }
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
//= b70e1048 condition:partiallytrapped.onRestart
pub fn partiallytrapped_restart_g1(b: &mut Battle, _: &Args) -> Val {
    b.stm().duration = 2;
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
//= 9131f260 condition:partialtrappinglock.durationCallback
pub fn partialtrappinglock_duration_g1(b: &mut Battle, _: &Args) -> Val {
    Val::N([2.0, 2.0, 2.0, 3.0, 3.0, 3.0, 4.0, 5.0][b.prng.random(8) as usize])
}
//= 8e149b7d condition:partialtrappinglock.onAfterMove
pub fn partialtrappinglock_after_move_g1(b: &mut Battle, a: &Args) -> Val {
    let (p, t) = (a.target, a.source);
    if t != NONE && b.p(t).hp == 0 {
        b.delete_vol(p, cn::PARTIALTRAPPINGLOCK);
        return Val::U;
    }
    let s = b.st();
    if s.duration == 1 {
        if s.d[0] != 5 {
            for (x, y) in [(p, t), (t, p)] {
                b.add_volatile(x, cn::FAKEPARTIALLYTRAPPED, NONE, Fx::NONE);
                if let Some(v) = b.vol_mut(x, cn::FAKEPARTIALLYTRAPPED) {
                    v.d[0] = y as i16;
                }
            }
        }
    } else {
        b.add_volatile(t, cn::PARTIALLYTRAPPED, p, a.fx);
        if s.d[0] - s.duration as i16 > 0 {
            if let Some(v) = b.vol_mut(t, cn::PARTIALLYTRAPPED) {
                v.d[0] = 1;
            }
        }
    }
    Val::U
}
//= 89f20a4c condition:partialtrappinglock.onBeforeMove
pub fn partialtrappinglock_before_move_g1(b: &mut Battle, a: &Args) -> Val {
    if a.source as i16 != b.st().d[2] {
        b.remove_volatile(a.target, cn::PARTIALTRAPPINGLOCK);
    }
    Val::U
}
//= 93ccf396 condition:partialtrappinglock.onDisableMove
pub fn partialtrappinglock_disable_move_g1(b: &mut Battle, a: &Args) -> Val {
    let s = b.st();
    if s.d[0] - s.duration as i16 > 1 {
        b.pm(a.target).maybe_locked = true;
    }
    Val::U
}
//= ba15285e condition:partialtrappinglock.onStart
/// `d[0]`: totalDuration; `d[1]`: damage; `d[2]`: locked.
pub fn partialtrappinglock_start_g1(b: &mut Battle, a: &Args) -> Val {
    let l = b.foes(a.target, false);
    if l.n == 0 {
        return Val::F;
    }
    let (foe, damage) = (l.v[0], b.last_damage as i16);
    let s = b.stm();
    s.mv = a.fx.e.id();
    s.d = [s.duration as i16, damage, foe as i16, 0];
    b.add_volatile(foe, cn::PARTIALLYTRAPPED, a.target, a.fx);
    Val::U
}
//= 0520d100 condition:residualdmg.onAfterMoveSelf
//= 109ce734 condition:residualdmg.onAfterSwitchInSelf
pub fn residualdmg_count_g2(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.p(a.target).status, cn::BRN | cn::PSN | cn::TOX) {
        b.stm().d[0] += 1;
    }
    Val::U
}
//= 29386f69 condition:residualdmg.onStart
/// `d[0]`: counter.
pub fn residualdmg_start_g2(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 0;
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
//= af9a7221 condition:stall.onRestart
pub fn stall_restart_g2(b: &mut Battle, _: &Args) -> Val {
    let s = b.stm();
    s.d[0] /= 2;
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
//= 8307c3b0 condition:stall.onStallMove
pub fn stall_stall_move_g2(b: &mut Battle, _: &Args) -> Val {
    let n = b.st().d[0];
    Val::b(b.random_chance(if n == 0 { 127.0 } else { n as f64 }, 255))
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
//= a5f24131 condition:stall.onStart
/// `d[0]`: the counter, rounded down, which is all that is read of its halves.
pub fn stall_start_g2(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 127;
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
//= 658ac7e8 condition:trapped.onTrapPokemon
pub fn trapped_trap_g1(b: &mut Battle, a: &Args) -> Val {
    let s = b.st().source;
    if !is_poke(s) || !b.p(s).is_active {
        b.delete_vol(a.target, cn::TRAPPED);
        return Val::U;
    }
    b.pm(a.target).trapped = TRAPPED;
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
//= 87489e4b condition:partialtrappinglock.onSemiLockMove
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
//= f03e7506 condition:twoturnmove.onStart
pub fn twoturnmove_start_g1(b: &mut Battle, a: &Args) -> Val {
    b.stm().mv = a.fx.e.id();
    b.attr_last_move("[still]");
    Val::U
}
//= d31854ea condition:protosynthesis.onStart
//= fe20858d condition:quarkdrive.onStart
pub fn protosynthesis_start(b: &mut Battle, a: &Args) -> Val {
    best_stat_start(b, a)
}
//= 5951386b condition:protosynthesis.onModifyAtk
//= 7a6bfa67 condition:quarkdrive.onModifyAtk
pub fn protosynthesis_modify_atk(b: &mut Battle, a: &Args) -> Val {
    best_stat_boost(b, a, ATK)
}
//= 4f6e7653 condition:protosynthesis.onModifyDef
//= 0096e97b condition:quarkdrive.onModifyDef
pub fn protosynthesis_modify_def(b: &mut Battle, a: &Args) -> Val {
    best_stat_boost(b, a, DEF)
}
//= 01ff5ff2 condition:protosynthesis.onModifySpA
//= c73f41c3 condition:quarkdrive.onModifySpA
pub fn protosynthesis_modify_sp_a(b: &mut Battle, a: &Args) -> Val {
    best_stat_boost(b, a, SPA)
}
//= 8bcd588a condition:protosynthesis.onModifySpD
//= b22e09f1 condition:quarkdrive.onModifySpD
pub fn protosynthesis_modify_sp_d(b: &mut Battle, a: &Args) -> Val {
    best_stat_boost(b, a, SPD)
}
//= ed3ddb20 condition:protosynthesis.onModifySpe
//= b354f473 condition:quarkdrive.onModifySpe
pub fn protosynthesis_modify_spe(b: &mut Battle, a: &Args) -> Val {
    best_stat_boost(b, a, SPE)
}
//= 3db147ba condition:protosynthesis.onEnd
//= 361931dd condition:quarkdrive.onEnd
pub fn protosynthesis_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|{}", b.nm(a.target), b.name(b.effect.e));
    Val::U
}
