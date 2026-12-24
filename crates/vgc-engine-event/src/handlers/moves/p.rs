//! Handlers on moves, and on the conditions Showdown defines with them: P.

use super::super::prelude::*;

//= 65a6e9d0 condition:pursuit.onFoeBeforeSwitchOut
pub fn pursuit_before_switch_out(b: &mut Battle, a: &Args) -> Val {
    let st = b.st();
    let (p, t) = (st.source, a.target);
    if !b.is_adjacent(p, t) || b.p(p).hp == 0 || b.vol(p, cn::ENCORE).is_some_and(|s| s.mv != mv::PURSUIT) || !b.cancel_move(p) {
        return Val::U;
    }
    if !b.p(t).pursuit_activated {
        add!(b, "|-activate|{}|move: Pursuit", b.nm(t));
        b.pm(t).pursuit_activated = true;
    }
    b.forme_before_pursuit(p);
    b.remove_volatile(t, cn::DESTINYBOND);
    let loc = b.loc_of(p, t);
    b.run_move(mv::PURSUIT, p, loc, Fx::of(st.source_effect), false, NONE);
    Val::U
}
//= a4639af4 condition:protect.onTryHit
pub fn protect_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.bypasses_protect(a.fx, a.source, a.target) {
        return Val::U;
    }
    if b.m(a.fx.m).is(mp::SMART_TARGET) {
        b.mm(a.fx.m).props &= !mp::SMART_TARGET;
    } else {
        add!(b, "|-activate|{}|move: Protect", b.nm(a.target));
    }
    if b.vol(a.source, cn::LOCKEDMOVE).is_some_and(|s| s.duration == 2) {
        b.delete_vol(a.source, cn::LOCKEDMOVE);
    }
    Val::NotFail
}
//= c41d0b08 move:pursuit.basePowerCallback
pub fn pursuit_base_power(b: &mut Battle, a: &Args) -> Val {
    let bp = b.m(a.fx.m).bp as f64;
    Val::N(if leaving(b, a.source) { bp * 2.0 } else { bp })
}
//= b3f75592 move:pursuit.beforeTurnCallback
pub fn pursuit_before_turn(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::PURSUIT, a.target, Fx::of(Eff::mv(mv::PURSUIT)));
    Val::U
}
//= 1b64e952 move:pursuit.onModifyMove
/// `onModifyMove(move, source, target)`
pub fn pursuit_modify_move(b: &mut Battle, a: &Args) -> Val {
    if leaving(b, a.source) {
        let k = b.mm(a.fx.m);
        k.acc = None;
        k.props |= mp::TRACKS_TARGET;
    }
    Val::U
}
//= f77e3bc9 condition:protect.onTryHit
pub fn protect_try_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if b.bypasses_protect(a.fx, a.source, a.target) {
        return Val::U;
    }
    add!(b, "|-activate|{}|Protect", b.nm(a.target));
    if let Some(s) = b.vol_mut(a.source, cn::LOCKEDMOVE).filter(|s| s.d[0] >= 2) {
        s.duration = 2;
    }
    Val::Null
}
//= fd92c8b3 condition:pursuit.onFoeBeforeSwitchOut
pub fn pursuit_before_switch_out_g4(b: &mut Battle, a: &Args) -> Val {
    let st = b.st();
    let (p, t) = (st.source, a.target);
    let truant = b.has_ability(p, ab::TRUANT) && b.has_vol(p, cn::TRUANT);
    if matches!(b.p(p).status, cn::FRZ | cn::SLP)
        || truant
        || !b.is_adjacent(p, t)
        || b.p(p).hp == 0
        || b.vol(p, cn::ENCORE).is_some_and(|s| s.mv != mv::PURSUIT)
        || !b.cancel_move(p)
    {
        return Val::U;
    }
    if !b.p(t).pursuit_activated {
        add!(b, "|-activate|{}|move: Pursuit", b.nm(t));
        b.pm(t).pursuit_activated = true;
    }
    b.forme_before_pursuit(p);
    b.deduct_pp(p, mv::PURSUIT, 1);
    let m = b.new_move(mv::PURSUIT);
    b.move_used(p, m, b.p(t).position as i8);
    if b.use_move_id(mv::PURSUIT, p, Some(t), Fx::of(st.source_effect)).truthy() && b.dex.items[b.p(p).item as usize].is_choice {
        b.add_volatile(p, cn::CHOICELOCK, NONE, Fx::NONE);
    }
    Val::U
}

//= db164805 move:painsplit.onHit
/// `onHit(target, pokemon)`
pub fn painsplit_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    let hp = b.undynamaxed_hp(t) as f64;
    let mean = ((hp + b.p(p).hp as f64) / 2.0).floor().max(1.0);
    b.set_hp(t, b.p(t).hp as f64 - (hp - mean));
    b.add_hp("|-sethp", t, "|[from] move: Pain Split|[silent]");
    b.set_hp(p, mean);
    b.add_hp("|-sethp", p, "|[from] move: Pain Split");
    Val::U
}
//= f3f8af16 move:perishsong.onHitField
pub fn perishsong_hit_field(b: &mut Battle, a: &Args) -> Val {
    let (mut result, mut message) = (false, false);
    for p in b.all_active(false) {
        if b.run_event(ev::INVULNERABILITY, p, a.source, a.fx, Val::U) == Val::F {
            add!(b, "|-miss|{}|{}", b.nm(a.source), b.nm(p));
            result = true;
        } else if b.run_event(ev::TRY_HIT, p, a.source, a.fx, Val::U) == Val::Null {
            result = true;
        } else if !b.has_vol(p, cn::PERISHSONG) {
            b.add_volatile(p, cn::PERISHSONG, NONE, Fx::NONE);
            add!(b, "|-start|{}|perish3|[silent]", b.nm(p));
            result = true;
            message = true;
        }
    }
    if !result {
        return Val::F;
    }
    if message {
        add!(b, "|-fieldactivate|move: Perish Song");
    }
    Val::U
}
//= 4b188e63 condition:perishsong.onEnd
pub fn perishsong_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|perish0", b.nm(a.target));
    b.faint(a.target, NONE, Fx::NONE);
    Val::U
}
//= 06cc8747 condition:perishsong.onResidual
pub fn perishsong_residual(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|perish{}", b.nm(a.target), b.st().duration);
    Val::U
}
//= dd0e58fd move:present.onModifyMove
pub fn present_modify_move(b: &mut Battle, a: &Args) -> Val {
    let r = b.prng.random(10);
    let k = b.mm(a.fx.m);
    match r {
        0..2 => {
            k.main.heal = Some((1, 4));
            k.infiltrates = true;
        }
        2..6 => k.bp = 40,
        6..9 => k.bp = 80,
        _ => k.bp = 120,
    }
    Val::U
}
//= 2782b24a move:psychup.onHit
pub fn psychup_hit_g5(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.source).boosts = b.p(a.target).boosts;
    add!(b, "|-copyboost|{}|{}|[from] move: Psych Up", b.nm(a.source), b.nm(a.target));
    Val::U
}
//= 7bfe76f8 move:payday.onHit
pub fn payday_hit_g4(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-fieldactivate|move: Pay Day");
    Val::U
}
//= 238cf3e3 move:pursuit.beforeTurnCallback
pub fn pursuit_before_turn_g3(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    b.add_volatile(p, cn::PURSUIT, p, Fx::of(Eff::mv(mv::PURSUIT)));
    let loc = b.loc_of(p, a.source);
    if let Some(s) = b.vol_mut(p, cn::PURSUIT) {
        s.target_loc = loc;
    }
    Val::U
}
//= c84ca266 condition:pursuit.onFoeBeforeSwitchOut
pub fn pursuit_before_switch_out_g2(b: &mut Battle, a: &Args) -> Val {
    let st = b.st();
    let (p, t) = (st.source, a.target);
    if st.target_loc != b.loc_of(p, t)
        || !b.is_adjacent(p, t)
        || b.p(p).hp == 0
        || b.vol(p, cn::ENCORE).is_some_and(|s| s.mv != mv::PURSUIT)
        || !b.cancel_move(p)
    {
        return Val::U;
    }
    if !b.p(t).pursuit_activated {
        add!(b, "|-activate|{}|move: Pursuit", b.nm(t));
        b.pm(t).pursuit_activated = true;
    }
    b.forme_before_pursuit(p);
    let (x, y) = (b.p(p).speed, b.p(t).speed);
    if x < y || (x == y && b.random_chance(1.0, 2)) {
        b.remove_volatile(t, cn::DESTINYBOND);
    }
    let loc = b.loc_of(p, t);
    b.run_move(mv::PURSUIT, p, loc, Fx::of(st.source_effect), false, NONE);
    Val::U
}
//= ef7d64d4 move:psywave.damageCallback
pub fn psywave_damage_g2(b: &mut Battle, a: &Args) -> Val {
    let lv = b.p(a.target).level as u32;
    Val::N(b.prng.range(1, lv + lv / 2) as f64)
}
//= 628e8c2a move:psywave.damageCallback
pub fn psywave_damage_g1(b: &mut Battle, a: &Args) -> Val {
    let lv = b.p(a.target).level as u32;
    if (lv + (lv >> 1)) & 255 < 2 {
        b.hint("In Gen 1, if a Pok\u{e9}mon at level 0, 1 or 171 uses Psywave, the game softlocks.", false, NONE);
        return Val::F;
    }
    Val::N(b.prng.range(1, lv * 3 / 2) as f64)
}
