//! Handlers on moves, and on the conditions Showdown defines with them: R.

use super::super::prelude::*;
use crate::ids::sp;

//= 6501f9cd condition:reflect.onAnyModifyDamage
/// `onAnyModifyDamage(damage, source, target, move)`: `a.source` is hit.
pub fn reflect_modify_damage(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    if t == a.target || SIDE0 + b.p(t).side != b.st().target || b.mc(a) != Cat::Physical || b.hit_data(a, t).crit || b.m(a.fx.m).infiltrates {
        return Val::U;
    }
    if b.per_half > 1 { b.chain_modify(2703.0, 4096.0) } else { b.chain_modify(0.5, 1.0) }
}
//= 26509a39 move:rest.onTry
pub fn rest_try(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = *b.p(p);
    if k.status == cn::SLP || b.has_ability(p, ab::COMATOSE) {
        return Val::F;
    }
    if k.hp == k.maxhp {
        add!(b, "|-fail|{}|heal", b.nm(p));
        return Val::Null;
    }
    for i in [ab::INSOMNIA, ab::VITALSPIRIT] {
        if b.has_ability(p, i) {
            add!(b, "|-fail|{}|[from] ability: {}|[of] {}", b.nm(p), b.name(Eff::ab(i)), b.nm(p));
            return Val::Null;
        }
    }
    Val::U
}
//= ad17abba move:rest.onHit
pub fn rest_hit(b: &mut Battle, a: &Args) -> Val {
    let r = b.set_status(a.target, cn::SLP, a.source, a.fx, false);
    if !r.truthy() {
        return r;
    }
    b.pm(a.target).status_state.d = [3, 3, 0, 0];
    b.heal_t(b.p(a.target).maxhp as f64);
    Val::U
}
//= 76a813d5 condition:roost.onStart
pub fn roost_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Roost", b.nm(a.target));
    Val::U
}
//= 11ff2b20 condition:roost.onType
/// `d`: typeWas, for Transform.
pub fn roost_type(b: &mut Battle, a: &Args) -> Val {
    let Val::Ty(t) = a.relay else { return Val::U };
    b.stm().d = t.to_d();
    Val::Ty(t.without(ty::FLYING))
}
//= a646fa03 condition:reflect.onSideStart
pub fn reflect_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "Reflect")
}
//= b1274e2e condition:reflect.onSideEnd
pub fn reflect_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "Reflect")
}
//= 573d6887 condition:reflect.onAnyModifyDamagePhase1
/// `onAnyModifyDamagePhase1(damage, source, target, move)`: `a.source` is hit.
pub fn reflect_modify_damage_g4(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    if t == a.target || SIDE0 + b.p(t).side != b.st().target || b.mc(a) != Cat::Physical {
        return Val::U;
    }
    if b.hit_data(a, t).crit || b.m(a.fx.m).infiltrates {
        return Val::U;
    }
    if b.allies(b.p(t).side, false).n > 1 { b.chain_modify(2.0, 3.0) } else { b.chain_modify(0.5, 1.0) }
}
//= f74d01ed move:return.basePowerCallback
pub fn return_base_power(b: &mut Battle, a: &Args) -> Val {
    Val::N(crate::pokemon::happiness_power(b.p(a.target).happiness) as f64)
}

//= caac263f move:rapidspin.onAfterHit
pub fn rapidspin_after_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.m(a.fx.m).sheer_force {
        spin(b, a.source, true, false);
    }
    Val::U
}
//= 12fd1698 move:rapidspin.onAfterSubDamage
pub fn rapidspin_after_sub_damage(b: &mut Battle, a: &Args) -> Val {
    if !b.m(a.fx.m).sheer_force {
        spin(b, a.source, true, true);
    }
    Val::U
}
//= eb61b722 move:rapidspin.self.onHit
pub fn rapidspin_self_hit_g4(b: &mut Battle, a: &Args) -> Val {
    spin(b, a.target, false, false);
    Val::U
}
/// `alive`: each step asks for `pokemon.hp`.
fn spin(b: &mut Battle, p: P, steel: bool, alive: bool) {
    let go = |b: &Battle| !alive || b.p(p).hp > 0;
    if go(b) && b.remove_volatile(p, cn::LEECHSEED) {
        add!(b, "|-end|{}|Leech Seed|[from] move: Rapid Spin|[of] {}", b.nm(p), b.nm(p));
    }
    let side = b.p(p).side;
    for c in [cn::SPIKES, cn::TOXICSPIKES, cn::STEALTHROCK, cn::STICKYWEB, cn::GMAXSTEELSURGE] {
        if (steel || c != cn::GMAXSTEELSURGE) && go(b) && b.remove_side_condition(side, c) {
            add!(b, "|-sideend|{}|{}|[from] move: Rapid Spin|[of] {}", b.side_nm(side), b.name(Eff::cn(c)), b.nm(p));
        }
    }
    if go(b) && b.has_vol(p, cn::PARTIALLYTRAPPED) {
        b.remove_volatile(p, cn::PARTIALLYTRAPPED);
    }
}
//= e30ed4b0 move:rollout.basePowerCallback
pub fn rollout_base_power(b: &mut Battle, a: &Args) -> Val {
    rolling_base_power(b, a, cn::ROLLOUT)
}
/// Rollout and Ice Ball. The volatile's `d[0]`: hitCount; `d[1]`: contactHitCount.
pub fn rolling_base_power(b: &mut Battle, a: &Args, c: u16) -> Val {
    let p = a.target;
    let mut bp = b.m(a.fx.m).bp as f64;
    let asleep = b.p(p).status == cn::SLP;
    if let Some(s) = b.vol_mut(p, c) {
        if s.d[0] != 0 {
            bp *= (1 << s.d[1]) as f64;
        }
        if !asleep {
            s.d[0] += 1;
            s.d[1] += 1;
            if s.d[0] < 5 {
                s.duration = 2;
            }
        }
    }
    if b.has_vol(p, cn::DEFENSECURL) {
        bp *= 2.0;
    }
    Val::N(bp)
}
//= 3804fe43 move:rollout.onModifyMove
pub fn rollout_modify_move(b: &mut Battle, a: &Args) -> Val {
    rolling_modify_move(b, a, cn::ROLLOUT)
}
pub fn rolling_modify_move(b: &mut Battle, a: &Args, c: u16) -> Val {
    let (p, t) = (a.target, a.source);
    if b.has_vol(p, c) || b.p(p).status == cn::SLP || t == NONE {
        return Val::U;
    }
    b.add_volatile(p, c, NONE, Fx::NONE);
    if !b.m(a.fx.m).source_effect.is_none() {
        b.pm(p).last_move_target_loc = b.loc_of(p, t);
    }
    Val::U
}
//= d740874c move:rollout.onAfterMove
pub fn rollout_after_move(b: &mut Battle, a: &Args) -> Val {
    rolling_after_move(b, a, cn::ROLLOUT)
}
pub fn rolling_after_move(b: &mut Battle, a: &Args, c: u16) -> Val {
    if let Some(s) = b.vol(a.target, c).copied().filter(|s| s.d[0] == 5 && s.d[1] < 5) {
        b.add_volatile(a.target, cn::ROLLOUTSTORAGE, NONE, Fx::NONE);
        if let Some(x) = b.vol_mut(a.target, cn::ROLLOUTSTORAGE) {
            x.d[0] = s.d[1];
        }
    }
    Val::U
}
//= 6032715e condition:rollout.onResidual
pub fn rollout_residual(b: &mut Battle, a: &Args) -> Val {
    rolling_residual(b, a, cn::ROLLOUT)
}
pub fn rolling_residual(b: &mut Battle, a: &Args, c: u16) -> Val {
    if b.p(a.target).last_move == mv::STRUGGLE {
        b.delete_vol(a.target, c);
    }
    Val::U
}
//= c8d560d3 condition:rage.onStart
pub fn rage_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singlemove|{}|Rage", b.nm(a.target));
    Val::U
}
//= bb694f7f condition:rage.onHit
pub fn rage_hit(b: &mut Battle, a: &Args) -> Val {
    if a.target != a.source && b.mc(a) != Cat::Status {
        b.boost(Boosts::of(&[(ATK, 1)]), NONE, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= dc54d06f condition:rage.onBeforeMove
pub fn rage_before_move(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::RAGE);
    Val::U
}
//= f532c436 condition:rage.onStart
/// `d[1]`: accuracy.
pub fn rage_start_g1(b: &mut Battle, _: &Args) -> Val {
    let s = b.stm();
    s.mv = mv::RAGE;
    s.d[1] = 255;
    Val::U
}
//= 4050d6b6 condition:rage.onHit
pub fn rage_hit_g1(b: &mut Battle, a: &Args) -> Val {
    let boom = b.md(b.m(a.fx.m).id).selfdestruct != crate::dex::SelfDestruct::No;
    if b.p(a.target).boosts[ATK] < 6 && b.mc(a) != Cat::Status && !boom {
        b.boost(Boosts::of(&[(ATK, 1)]), NONE, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= a2c34982 move:rest.onTry
pub fn rest_try_g2(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).hp < b.p(a.target).maxhp {
        return Val::U;
    }
    add!(b, "|-fail|{}", b.nm(a.target));
    Val::Null
}
//= 1b549813 move:rest.onHit
pub fn rest_hit_g2(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    if b.p(t).status != cn::SLP {
        if !b.set_status(t, cn::SLP, a.source, a.fx, false).truthy() {
            return Val::U;
        }
    } else {
        add!(b, "|-status|{}|slp|[from] move: Rest", b.nm(t));
    }
    let s = &mut b.pm(t).status_state;
    s.d = [3, 3, 0, 0];
    s.source = t;
    b.heal_t(b.p(t).maxhp as f64);
    Val::U
}
/// Whether gen 1's recovery moves fail: at full HP, or 255 or 511 below it.
fn recovery_fails_g1(b: &mut Battle, t: P) -> bool {
    let (hp, max) = (b.p(t).hp as i32, b.p(t).maxhp as i32);
    if hp == max {
        return true;
    }
    if (hp == max - 255 || hp == max - 511) && hp % 256 != 0 {
        b.hint("In Gen 1, recovery moves fail if (user's maximum HP - user's current HP + 1) is divisible by 256, unless the current hp is also divisible by 256.", false, NONE);
        return true;
    }
    false
}
//= 2e90e41c move:recover.onHit
pub fn recover_hit_g1(b: &mut Battle, a: &Args) -> Val {
    if recovery_fails_g1(b, a.target) {
        return Val::F;
    }
    b.heal((b.p(a.target).maxhp / 2) as f64, a.target, a.target, Fx::NONE);
    Val::U
}
//= e10ab266 move:rest.onHit
pub fn rest_hit_g1(b: &mut Battle, a: &Args) -> Val {
    if recovery_fails_g1(b, a.target) || !b.set_status(a.target, cn::SLP, a.source, a.fx, false).truthy() {
        return Val::F;
    }
    b.pm(a.target).status_state.d = [2, 2, 0, 0];
    b.heal_t(b.p(a.target).maxhp as f64);
    Val::U
}
//= eb57d8dc move:return.basePowerCallback
pub fn return_base_power_g2(b: &mut Battle, a: &Args) -> Val {
    let n = b.p(a.target).happiness as u32 * 10 / 25;
    if n == 0 { Val::Null } else { Val::N(n as f64) }
}
//= 00df41df move:frustration.basePowerCallback
pub fn frustration_base_power_g2(b: &mut Battle, a: &Args) -> Val {
    let n = (255 - b.p(a.target).happiness as u32) * 10 / 25;
    if n == 0 { Val::Null } else { Val::N(n as f64) }
}
//= b22f11dc move:roar.onTryHit
pub fn roar_try_hit_g2(b: &mut Battle, _: &Args) -> Val {
    if b.queue.list().iter().any(|a| matches!(a.ch, Ch::Move | Ch::Switch)) { Val::F } else { Val::U }
}
//= 2cd3ba2d move:razorwind.onTryMove
pub fn razorwind_try_move_g1(b: &mut Battle, a: &Args) -> Val {
    super::d::charge_g1(b, a, false)
}
//= 912a17fa move:reflect.onTryHit
pub fn reflect_try_hit_g1(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::REFLECT) { Val::F } else { Val::U }
}
//= 713e8151 condition:reflect.onStart
pub fn reflect_start_g1(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Reflect", b.nm(a.target));
    Val::U
}
//= 020f5463 move:relicsong.onAfterMoveSecondarySelf
pub fn relicsong_after(b: &mut Battle, a: &Args) -> Val {
    if b.base_base(a.target) == sp::MELOETTA && !b.p(a.target).transformed {
        let to = if b.p(a.target).species == sp::MELOETTAPIROUETTE { sp::MELOETTA } else { sp::MELOETTAPIROUETTE };
        b.forme_change(a.target, to, b.effect, false, "[msg]");
    }
    Val::U
}
