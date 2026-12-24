//! Handlers on moves, and on the conditions Showdown defines with them: F.

use super::super::prelude::*;

//= a01764b6 move:focuspunch.priorityChargeCallback
pub fn focuspunch_priority_charge(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::FOCUSPUNCH, NONE, Fx::NONE);
    Val::U
}
//= 8bf07dab move:focuspunch.beforeMoveCallback
pub fn focuspunch_before_move(b: &mut Battle, a: &Args) -> Val {
    if b.vol(a.target, cn::FOCUSPUNCH).is_some_and(|s| s.d[0] != 0) {
        add!(b, "|cant|{}|Focus Punch|Focus Punch", b.nm(a.target));
        return Val::T;
    }
    Val::U
}
//= d67d07ec move:fakeout.onTry
pub fn fakeout_try(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).active_move_actions > 1 {
        b.hint("Fake Out only works on your first turn out.", false, NONE);
        return Val::F;
    }
    Val::U
}
//= 8669a33c move:focuspunch.beforeTurnCallback
pub fn focuspunch_before_turn(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::FOCUSPUNCH, NONE, Fx::NONE);
    Val::U
}
//= 5c791feb move:focuspunch.onTry
pub fn focuspunch_try(b: &mut Battle, a: &Args) -> Val {
    if b.vol(a.target, cn::FOCUSPUNCH).is_some_and(|s| s.d[0] != 0) {
        b.attr_last_move("[still]");
        add!(b, "|cant|{}|Focus Punch|Focus Punch", b.nm(a.target));
        return Val::Null;
    }
    Val::U
}
//= c39b8d82 condition:focuspunch.onStart
pub fn focuspunch_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Focus Punch", b.nm(a.target));
    Val::U
}
//= 4cff32db condition:focuspunch.onHit
/// `d[0]`: lostFocus.
pub fn focuspunch_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) != Cat::Status {
        b.stm().d[0] = 1;
    }
    Val::U
}
//= e49b69bd move:frustration.basePowerCallback
pub fn frustration_base_power(b: &mut Battle, a: &Args) -> Val {
    Val::N(crate::pokemon::happiness_power(255 - b.p(a.target).happiness) as f64)
}

//= d41d9ba5 move:falseswipe.onDamage
pub fn falseswipe_damage(b: &mut Battle, a: &Args) -> Val {
    let hp = b.p(a.target).hp as f64;
    if a.relay.n0() >= hp { Val::N(hp - 1.0) } else { Val::U }
}
//= 2a45571e move:flail.basePowerCallback
pub fn flail_base_power(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    Val::N(match (k.hp as u32 * 48 / k.maxhp as u32).max(1) {
        0..2 => 200.0,
        2..5 => 150.0,
        5..10 => 100.0,
        10..17 => 80.0,
        17..33 => 40.0,
        _ => 20.0,
    })
}
//= 07499b3e move:furycutter.basePowerCallback
pub fn furycutter_base_power(b: &mut Battle, a: &Args) -> Val {
    let k = *b.m(a.fx.m);
    if !b.has_vol(a.target, cn::FURYCUTTER) || k.hit == 1 {
        b.add_volatile(a.target, cn::FURYCUTTER, NONE, Fx::NONE);
    }
    let n = b.vol(a.target, cn::FURYCUTTER).map_or(1, |s| s.d[0]) as f64;
    Val::N(clamp(k.bp as f64 * n, 1.0, 160.0))
}
//= c4245dc5 condition:furycutter.onStart
/// `d[0]`: multiplier.
pub fn furycutter_start(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 1;
    Val::U
}
//= 89e81003 condition:furycutter.onRestart
pub fn furycutter_restart_g4(b: &mut Battle, _: &Args) -> Val {
    let s = b.stm();
    if s.d[0] < 16 {
        s.d[0] <<= 1;
    }
    s.duration = 2;
    Val::U
}
//= 56c4b3e9 move:furycutter.onHit
pub fn furycutter_hit_g3(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.source, cn::FURYCUTTER, NONE, Fx::NONE);
    Val::U
}
//= 629c5fa6 condition:focusenergy.onStart
pub fn focusenergy_start(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::DRAGONCHEER) {
        return Val::F;
    }
    let e = a.fx.e;
    let copied = [Eff::ab(ab::COSTAR), Eff::ab(ab::IMPOSTER), Eff::mv(mv::PSYCHUP), Eff::mv(mv::TRANSFORM)].contains(&e);
    let tail = if copied { "|[silent]" } else if e.slug() == "zpower" { "|[zeffect]" } else { "" };
    add!(b, "|-start|{}|move: Focus Energy{tail}", b.nm(a.target));
    Val::U
}
//= 5879065c condition:foresight.onStart
pub fn foresight_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Foresight", b.nm(a.target));
    Val::U
}
//= a1ca19da condition:foresight.onNegateImmunity
/// `onNegateImmunity(pokemon, type)`
pub fn foresight_negate_immunity(b: &mut Battle, a: &Args) -> Val {
    if (a.source == TYPE0 + ty::NORMAL || a.source == TYPE0 + ty::FIGHTING) && b.has_type(a.target, ty::GHOST) { Val::F } else { Val::U }
}
//= 470ba3d8 condition:foresight.onModifyBoost
pub fn foresight_modify_boost(_: &mut Battle, a: &Args) -> Val {
    if let Val::B(mut t) = a.relay {
        if t.get(EVA).is_some_and(|x| x > 0) {
            t.set(EVA, 0);
            return Val::B(t);
        }
    }
    Val::U
}
//= 200ce18d move:futuresight.onTry
pub fn futuresight_try_g4(b: &mut Battle, a: &Args) -> Val {
    let (p, t) = (a.target, a.source);
    let (side, pos) = (b.p(t).side, b.p(t).position);
    if !b.add_slot_condition(side, pos, cn::FUTUREMOVE, NONE, Fx::NONE).truthy() {
        return Val::F;
    }
    let m = b.new_move(mv::NONE);
    let k = b.mm(m);
    k.bp = 80;
    k.cat = Cat::Special;
    k.will_crit = Some(false);
    k.flags = mf::METRONOME | mf::FUTUREMOVE;
    k.ty = ty::UNKNOWN;
    let d = b.get_damage(p, t, m, true).n0();
    if let Some(s) = b.sides[side as usize].slot_conds[pos as usize].get_mut(cn::FUTUREMOVE) {
        s.duration = 3;
        s.mv = mv::FUTURESIGHT;
        s.source = p;
        s.d[1] = d as i16;
    }
    add!(b, "|-start|{}|Future Sight", b.nm(p));
    Val::Null
}
//= 6ca7c094 move:firepledge.onPrepareHit
pub fn firepledge_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    pledge_prepare(b, a, [mv::GRASSPLEDGE, mv::WATERPLEDGE])
}
//= 3b0b573a move:firepledge.onModifyMove
pub fn firepledge_modify_move(b: &mut Battle, a: &Args) -> Val {
    let by = b.m(a.fx.m).source_effect;
    if by == Eff::mv(mv::WATERPLEDGE) {
        pledge_combine(b, a, ty::WATER, cn::WATERPLEDGE);
    }
    if by == Eff::mv(mv::GRASSPLEDGE) {
        pledge_combine(b, a, ty::FIRE, cn::FIREPLEDGE);
    }
    Val::U
}
//= b74af419 move:firepledge.basePowerCallback
pub fn firepledge_base_power(b: &mut Battle, a: &Args) -> Val {
    pledge_power(b, a, [mv::GRASSPLEDGE, mv::WATERPLEDGE], b.m(a.fx.m).bp as f64)
}
//= a66d0299 move:firepledge.basePowerCallback
pub fn firepledge_base_power_g5(b: &mut Battle, a: &Args) -> Val {
    pledge_power(b, a, [mv::GRASSPLEDGE, mv::WATERPLEDGE], 50.0)
}
//= 4f6f7ece condition:firepledge.onSideStart
pub fn firepledge_side_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "Fire Pledge")
}
//= cdb9315e condition:firepledge.onSideEnd
pub fn firepledge_side_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "Fire Pledge")
}

//= b16b80bb condition:firepledge.onResidual
pub fn firepledge_residual(b: &mut Battle, a: &Args) -> Val {
    if !b.has_type(a.target, ty::FIRE) {
        b.damage(b.base_maxhp(a.target) / 8.0, a.target, NONE, Fx::NONE);
    }
    Val::U
}
