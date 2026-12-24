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
/// `if (source.volatiles['lockedmove']?.duration === 2) delete source.volatiles['lockedmove']`: Outrage in its last turn.
pub fn end_rampage(b: &mut Battle, p: P) {
    if b.vol(p, cn::LOCKEDMOVE).is_some_and(|s| s.duration == 2) {
        b.delete_vol(p, cn::LOCKEDMOVE);
    }
}
//= de466418 move:partingshot.onHit
pub fn partingshot_hit(b: &mut Battle, a: &Args) -> Val {
    let down = Boosts::of(&[(ATK, -1), (SPA, -1)]);
    if !b.boost(down, a.target, a.source, Fx::NONE, false, false).truthy() && !b.has_ability(a.target, ab::MIRRORARMOR) {
        b.mm(a.fx.m).self_switch = crate::dex::SelfSwitch::No;
    }
    Val::U
}
//= 28b09ae6 move:partingshot.onHit
pub fn partingshot_hit_g6(b: &mut Battle, a: &Args) -> Val {
    b.boost(Boosts::of(&[(ATK, -1), (SPA, -1)]), a.target, a.source, Fx::NONE, false, false);
    Val::U
}
//= 12a28802 move:payback.basePowerCallback
pub fn payback_base_power(b: &mut Battle, a: &Args) -> Val {
    super::a::double_if(b, a, !b.p(a.source).newly_switched && b.will_move(a.source).is_none())
}
//= 3a23c116 move:payback.basePowerCallback
pub fn payback_base_power_g4(b: &mut Battle, a: &Args) -> Val {
    Val::N(if b.will_move(a.source).is_some() { 50.0 } else { 100.0 })
}
//= 13735b1d move:pikapapow.basePowerCallback +1
pub fn pikapapow_base_power(b: &mut Battle, a: &Args) -> Val {
    super::r::return_base_power(b, a)
}
//= 6cc9d931 move:pluck.onHit
pub fn pluck_hit(b: &mut Battle, a: &Args) -> Val {
    super::b::steal_eat(b, a, "Pluck")
}
//= dca993d9 move:polarflare.onAfterMoveSecondarySelf
/// Only Ramnarok changes, and no team can have one (CAP).
pub fn polarflare_after(_: &mut Battle, _: &Args) -> Val {
    Val::U
}
//= 2ada191b move:pollenpuff.onTryHit
pub fn pollenpuff_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.is_ally(a.source, a.target) {
        let k = b.mm(a.fx.m);
        k.bp = 0;
        k.infiltrates = true;
    }
    Val::U
}
//= 2d049e43 move:pollenpuff.onTryMove
/// `onTryMove(source, target, move)`
pub fn pollenpuff_try_move(b: &mut Battle, a: &Args) -> Val {
    if b.is_ally(a.target, a.source) && b.has_vol(a.target, cn::HEALBLOCK) {
        b.attr_last_move("[still]");
        add!(b, "|cant|{}|move: Heal Block|{}", b.nm(a.target), b.name(a.fx.e));
        return Val::F;
    }
    Val::U
}
//= de55ecd0 move:pollenpuff.onHit
pub fn pollenpuff_hit(b: &mut Battle, a: &Args) -> Val {
    let heals = b.is_ally(a.source, a.target);
    if heals && !b.heal_t((b.base_maxhp(a.target) * 0.5).floor()).truthy() { Val::NotFail } else { Val::U }
}
//= 62891ba3 move:pollenpuff.onHit
pub fn pollenpuff_hit_g7(b: &mut Battle, a: &Args) -> Val {
    if pollenpuff_hit(b, a) == Val::U {
        return Val::U;
    }
    add!(b, "|-immune|{}", b.nm(a.target));
    Val::Null
}
//= e4aea794 move:poltergeist.onTry
/// `onTry(source, target)`
pub fn poltergeist_try(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.p(a.source).item != 0)
}
//= c8c352d5 move:poltergeist.onTryHit
pub fn poltergeist_try_hit(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Poltergeist|{}", b.nm(a.target), b.name(Eff::it(b.p(a.target).item)));
    Val::U
}
//= 0e0d47d6 move:powersplit.onHit
pub fn powersplit_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    for s in [ATK, SPA] {
        let mean = ((b.p(t).stored[s] as u32 + b.p(p).stored[s] as u32) / 2) as u16;
        b.pm(t).stored[s] = mean;
        b.pm(p).stored[s] = mean;
    }
    add!(b, "|-activate|{}|move: Power Split|[of] {}", b.nm(p), b.nm(t));
    Val::U
}
//= 726119ce move:powerswap.onHit
pub fn powerswap_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    for s in [ATK, SPA] {
        let (x, y) = (b.p(t).boosts[s], b.p(p).boosts[s]);
        b.pm(p).boosts[s] = x;
        b.pm(t).boosts[s] = y;
    }
    add!(b, "|-swapboost|{}|{}|atk, spa|[from] move: Power Swap", b.nm(p), b.nm(t));
    Val::U
}
/// `positiveBoosts()`
fn positive_boosts(b: &Battle, p: P) -> f64 {
    b.p(p).boosts.iter().filter(|&&x| x > 0).map(|&x| x as f64).sum()
}
//= c83cde46 move:powertrip.basePowerCallback +1
pub fn powertrip_base_power(b: &mut Battle, a: &Args) -> Val {
    Val::N(b.m(a.fx.m).bp as f64 + 20.0 * positive_boosts(b, a.target))
}
//= 95c76390 move:punishment.basePowerCallback
pub fn punishment_base_power(b: &mut Battle, a: &Args) -> Val {
    Val::N((60.0 + 20.0 * positive_boosts(b, a.source)).min(200.0))
}
//= 0480de01 move:psychoshift.onTryHit
pub fn psychoshift_try_hit(b: &mut Battle, a: &Args) -> Val {
    let s = b.p(a.source).status;
    if s == 0 {
        return Val::F;
    }
    b.mm(a.fx.m).main.status = s;
    Val::U
}
//= a79edd4d move:psychoshift.self.onHit
pub fn psychoshift_self_hit(b: &mut Battle, a: &Args) -> Val {
    b.cure_status(a.target, false);
    Val::U
}
//= 6ba5f876 move:psychup.onHit
pub fn psychup_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    b.pm(p).boosts = b.p(t).boosts;
    if b.has_vol(t, cn::DRAGONCHEER) {
        b.stop("not ported: move:psychup.onHit, Dragon Cheer (gen 9)");
    }
    const COPIED: [u16; 4] = [cn::DRAGONCHEER, cn::FOCUSENERGY, cn::GMAXCHISTRIKE, cn::LASERFOCUS];
    for v in COPIED {
        b.remove_volatile(p, v);
    }
    for v in COPIED {
        let Some(&s) = b.vol(t, v) else { continue };
        b.add_volatile(p, v, NONE, Fx::NONE);
        if v == cn::GMAXCHISTRIKE {
            if let Some(x) = b.vol_mut(p, v) {
                x.d[0] = s.d[0];
            }
        }
    }
    add!(b, "|-copyboost|{}|{}|[from] move: Psych Up", b.nm(p), b.nm(t));
    Val::U
}
//= fe5229ef move:psywave.damageCallback
pub fn psywave_damage(b: &mut Battle, a: &Args) -> Val {
    Val::N(b.prng.range(50, 151) as f64 * b.p(a.target).level as f64 / 100.0)
}
//= e1249e4e move:purify.onHit
pub fn purify_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.cure_status(a.target, false) {
        add!(b, "|-fail|{}", b.nm(a.source));
        b.attr_last_move("[still]");
        return Val::NotFail;
    }
    purify_heal(b, a.source)
}
//= 7a62f3eb move:purify.onHit
pub fn purify_hit_g7(b: &mut Battle, a: &Args) -> Val {
    if b.cure_status(a.target, false) { purify_heal(b, a.source) } else { Val::F }
}
fn purify_heal(b: &mut Battle, p: P) -> Val {
    b.heal((b.p(p).maxhp as f64 * 0.5).ceil(), p, NONE, Fx::NONE);
    Val::U
}
//= b7b69dfc condition:powder.onStart
pub fn powder_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|Powder", b.nm(a.target));
    Val::U
}
//= 25723d27 condition:powder.onTryMove
pub fn powder_try_move(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) != ty::FIRE {
        return Val::U;
    }
    add!(b, "|-activate|{}|move: Powder|[move] {}", b.nm(a.target), b.name(a.fx.e));
    b.dmg((b.p(a.target).maxhp as f64 / 4.0 + 0.5).floor().max(1.0));
    b.attr_last_move("[still]");
    Val::F
}
//= 9fe1629c condition:powershift.onCopy +1
pub fn powertrick_copy(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).stored.swap(ATK, DEF);
    Val::U
}
//= f59ca0cc condition:powertrick.onStart
pub fn powertrick_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Power Trick", b.nm(a.target));
    powertrick_copy(b, a)
}
//= 74203c42 condition:powertrick.onEnd
pub fn powertrick_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Power Trick", b.nm(a.target));
    powertrick_copy(b, a)
}
//= 6ea8aa9d condition:powertrick.onRestart
pub fn powertrick_restart(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::POWERTRICK);
    Val::U
}
//= 0c71ff23 condition:pursuit.onFoeBeforeSwitchOut
pub fn pursuit_before_switch_out_g3(b: &mut Battle, a: &Args) -> Val {
    let st = b.st();
    if st.target_loc != b.loc_of(st.source, a.target) { Val::U } else { pursuit_before_switch_out_g4(b, a) }
}
//= 27efbe0e move:psyblade.onBasePower
pub fn psyblade_base_power(b: &mut Battle, _: &Args) -> Val {
    if b.is_terrain(cn::ELECTRICTERRAIN) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 3cec24fd condition:powershift.onStart
pub fn powershift_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Power Shift", b.nm(a.target));
    powertrick_copy(b, a)
}
//= 43cca554 condition:powershift.onEnd
pub fn powershift_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Power Shift", b.nm(a.target));
    powertrick_copy(b, a)
}
//= 17cc64d2 condition:powershift.onRestart
pub fn powershift_restart(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::POWERSHIFT);
    Val::U
}
