//! Handlers on moves, and on the conditions Showdown defines with them: A.

use super::super::prelude::*;
use crate::ids::sp;

//= c908fa77 move:attract.onTryImmunity
//= 2240481e move:captivate.onTryImmunity
pub fn attract_try_immunity(b: &mut Battle, a: &Args) -> Val {
    Val::b(opposite(b, a.target, a.source))
}
//= dbad1c02 condition:attract.onStart
pub fn attract_start(b: &mut Battle, a: &Args) -> Val {
    if !opposite(b, a.target, a.source) || !b.run_event(ev::ATTRACT, a.target, a.source, Fx::NONE, Val::U).truthy() {
        return Val::F;
    }
    let from = match a.fx.e {
        e if e == Eff::ab(ab::CUTECHARM) => "ability: Cute Charm",
        e if e == Eff::it(it::DESTINYKNOT) => "item: Destiny Knot",
        _ => "",
    };
    if from.is_empty() {
        add!(b, "|-start|{}|Attract", b.nm(a.target));
    } else {
        add!(b, "|-start|{}|Attract|[from] {from}|[of] {}", b.nm(a.target), b.nm(a.source));
    }
    Val::U
}
//= 6a324764 condition:attract.onUpdate
pub fn attract_update(b: &mut Battle, a: &Args) -> Val {
    let s = b.st().source;
    if is_poke(s) && !b.p(s).is_active {
        b.remove_volatile(a.target, cn::ATTRACT);
    }
    Val::U
}
//= b97bde4d condition:attract.onBeforeMove
pub fn attract_before_move(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Attract|[of] {}", b.nm(a.target), b.nm(b.st().source));
    if b.random_chance(1.0, 2) {
        add!(b, "|cant|{}|Attract", b.nm(a.target));
        return Val::F;
    }
    Val::U
}
//= fc666ca7 condition:attract.onEnd
pub fn attract_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Attract|[silent]", b.nm(a.target));
    Val::U
}
//= a10556f2 condition:auroraveil.durationCallback
pub fn reflect_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.source, it::LIGHTCLAY)
}
//= 0ab663a4 move:allyswitch.onHit
pub fn allyswitch_hit(b: &mut Battle, a: &Args) -> Val {
    let (side, to) = (b.p(a.target).side as usize, 1 - b.p(a.target).position as usize);
    let ally = b.sides[side].active[to];
    if b.per_half < 2 || ally == NONE || b.p(ally).fainted {
        add!(b, "|-fail|{}|move: Ally Switch", b.nm(a.target));
        b.attr_last_move("[still]");
        return Val::NotFail;
    }
    b.swap_position(a.target, to, "[from] move: Ally Switch");
    Val::U
}
//= 40a1d26b move:acrobatics.basePowerCallback
pub fn acrobatics_base_power(b: &mut Battle, a: &Args) -> Val {
    double_if(b, a, b.p(a.target).item == 0)
}
/// `return move.basePower * 2` or `move.basePower`.
pub fn double_if(b: &Battle, a: &Args, yes: bool) -> Val {
    let bp = b.m(a.fx.m).bp as f64;
    Val::N(if yes { bp * 2.0 } else { bp })
}
//= 4433d425 move:acupressure.onHit
pub fn acupressure_hit(b: &mut Battle, a: &Args) -> Val {
    let mut l = [0usize; 7];
    let mut n = 0;
    for (s, _) in b.p(a.target).boosts.iter().enumerate().filter(|x| *x.1 < 6) {
        l[n] = s;
        n += 1;
    }
    if n == 0 {
        return Val::F;
    }
    let s = l[b.prng.random(n as u32) as usize];
    b.boost(Boosts::of(&[(s, 2)]), NONE, NONE, Fx::NONE, false, false);
    Val::U
}
//= abe50b68 move:acupressure.onHit
pub fn acupressure_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::SUBSTITUTE) { Val::F } else { acupressure_hit(b, a) }
}
//= 735466c8 move:afteryou.onHit
pub fn afteryou_hit(b: &mut Battle, a: &Args) -> Val {
    if b.per_half == 1 {
        return Val::F;
    }
    let Some(i) = b.will_move(a.target) else { return Val::F };
    // `queue.prioritizeAction(action)`
    let x = b.queue.remove(i);
    b.queue.insert(0, Action { order: 3, source_effect: Eff::NONE, ..x });
    add!(b, "|-activate|{}|move: After You", b.nm(a.target));
    Val::U
}
//= 2a83f5e6 move:anchorshot.secondaries[0].onHit
pub fn anchorshot_secondary(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.source).is_active && b.run_trapping_immunity(a.target) {
        b.add_linked_volatile(a.target, cn::TRAPPED, a.source, a.fx, cn::TRAPPER);
    }
    Val::U
}
//= 0a405b52 move:aromatherapy.onHit
pub fn aromatherapy_hit(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Aromatherapy", b.nm(a.source));
    let mut success = false;
    for p in b.party(b.p(a.target).side) {
        if p != a.source && !b.suppressing_ability(p) {
            if b.has_ability(p, ab::SAPSIPPER) {
                add!(b, "|-immune|{}|[from] ability: Sap Sipper", b.nm(p));
                continue;
            }
            if b.has_ability(p, ab::GOODASGOLD) {
                add!(b, "|-immune|{}|[from] ability: Good as Gold", b.nm(p));
                continue;
            }
            if b.has_vol(p, cn::SUBSTITUTE) && !b.m(a.fx.m).infiltrates {
                continue;
            }
        }
        success |= b.cure_status(p, false);
    }
    Val::b(success)
}
//= f0c24148 move:aromatherapy.onHit
pub fn aromatherapy_hit_g5(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Aromatherapy", b.nm(a.source));
    for p in b.party(b.p(a.target).side) {
        b.cure_status(p, false);
    }
    Val::U
}
//= 0bcbd90b move:aromatherapy.onHit
pub fn aromatherapy_hit_g4(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-cureteam|{}|[from] move: Aromatherapy", b.nm(a.source));
    for p in b.party(b.p(a.target).side) {
        b.clear_status(p);
    }
    Val::U
}
//= d70d490a move:assist.onHit
pub fn assist_hit(b: &mut Battle, a: &Args) -> Val {
    call_ally_move(b, a.target, |d| !d.flag(mf::NOASSIST) && !d.is(mp::IS_Z | mp::IS_MAX))
}
//= 9368e01b move:assist.onHit
pub fn assist_hit_g4(b: &mut Battle, a: &Args) -> Val {
    let barred = barred_g4(b, a.target);
    call_ally_move(b, a.target, |d| !d.flag(mf::NOASSIST | barred))
}
/// Flags of the moves Gravity and Heal Block keep Assist and Copycat from calling in gens 3-4.
pub fn barred_g4(b: &Battle, p: P) -> u64 {
    let mut f = 0;
    if b.field.pseudo.get(cn::GRAVITY).is_some() {
        f |= mf::GRAVITY;
    }
    if b.has_vol(p, cn::HEALBLOCK) {
        f |= mf::HEAL;
    }
    f
}
fn call_ally_move(b: &mut Battle, p: P, ok: impl Fn(&crate::dex::MoveData) -> bool) -> Val {
    let mut l = [0u16; 20];
    let mut n = 0;
    for q in b.party(b.p(p).side).into_iter().filter(|&q| q != p) {
        for s in b.p(q).slots().iter().filter(|s| ok(b.md(s.id))) {
            l[n] = s.id;
            n += 1;
        }
    }
    if n == 0 {
        return Val::F;
    }
    let id = l[b.prng.random(n as u32) as usize];
    b.use_move_id(id, p, None, Fx::NONE);
    Val::U
}
//= 607ebd68 move:assurance.basePowerCallback
pub fn assurance_base_power(b: &mut Battle, a: &Args) -> Val {
    double_if(b, a, b.p(a.source).hurt_this_turn > 0)
}
//= 91ddcb2f move:aurawheel.onTry
pub fn aurawheel_try(b: &mut Battle, a: &Args) -> Val {
    if b.species(a.target).base_id == sp::MORPEKO {
        return Val::U;
    }
    b.attr_last_move("[still]");
    add!(b, "|-fail|{}|move: Aura Wheel", b.nm(a.target));
    b.hint("Only a Pokemon whose form is Morpeko or Morpeko-Hangry can use this move.", false, NONE);
    Val::Null
}
//= d7e59f44 move:aurawheel.onModifyType
pub fn aurawheel_modify_type(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).ty = if b.p(a.target).species == sp::MORPEKOHANGRY { ty::DARK } else { ty::ELECTRIC };
    Val::U
}
//= 9882c243 move:autotomize.onTryHit
pub fn autotomize_try_hit(b: &mut Battle, a: &Args) -> Val {
    let most = if b.has_ability(a.target, ab::CONTRARY) { -6 } else { 6 };
    if b.p(a.target).boosts[SPE] == most { Val::F } else { Val::U }
}
//= 677bb4d8 move:autotomize.onHit
pub fn autotomize_hit(b: &mut Battle, a: &Args) -> Val {
    let w = b.p(a.target).weighthg;
    if w > 1 {
        b.pm(a.target).weighthg = w.saturating_sub(1000).max(1);
        add!(b, "|-start|{}|Autotomize", b.nm(a.target));
    }
    Val::U
}
//= 33ea5eb5 condition:autotomize.onStart
/// `d[0]`: multiplier, 0 when unset.
pub fn autotomize_start_g5(b: &mut Battle, a: &Args) -> Val {
    if b.species(a.target).weighthg > 1 {
        b.stm().d[0] = 1;
        add!(b, "|-start|{}|Autotomize", b.nm(a.target));
    }
    Val::U
}
//= 16855517 condition:autotomize.onRestart
pub fn autotomize_restart_g5(b: &mut Battle, a: &Args) -> Val {
    let n = b.st().d[0];
    if n != 0 && b.species(a.target).weighthg as i32 - n as i32 * 1000 > 1 {
        b.stm().d[0] += 1;
        add!(b, "|-start|{}|Autotomize", b.nm(a.target));
    }
    Val::U
}
//= 58bdd4f7 condition:autotomize.onModifyWeight
pub fn autotomize_modify_weight_g5(b: &mut Battle, a: &Args) -> Val {
    match b.st().d[0] {
        0 => Val::U,
        n => Val::N((a.relay.n0() - n as f64 * 1000.0).max(1.0)),
    }
}
//= 3f6aa970 move:avalanche.basePowerCallback
pub fn avalanche_base_power(b: &mut Battle, a: &Args) -> Val {
    double_if(b, a, b.hurt_this_turn_by(a.target, a.source))
}
//= 1e9c29b4 condition:allyswitch.onRestart
/// `d[0]`: counter.
pub fn allyswitch_restart(b: &mut Battle, a: &Args) -> Val {
    let n = b.st().d[0].max(1);
    if !b.random_chance(1.0, n as u32) {
        b.delete_vol(a.target, cn::ALLYSWITCH);
        return Val::F;
    }
    let s = b.stm();
    // `counterMax`
    if s.d[0] < 729 {
        s.d[0] *= 3;
    }
    s.duration = 2;
    Val::U
}
//= c33ecab6 condition:aquaring.onStart
pub fn aquaring_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Aqua Ring", b.nm(a.target));
    Val::U
}
//= 30e0e038 move:auroraveil.onTry
pub fn auroraveil_try_g8(b: &mut Battle, _: &Args) -> Val {
    Val::b(b.effective_weather() == cn::HAIL)
}
//= 4090f9a2 condition:auroraveil.onAnyModifyDamage
/// `onAnyModifyDamage(damage, source, target, move)`: `a.source` is hit.
pub fn auroraveil_modify_damage(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    let side = b.p(t).side;
    if t == a.target || SIDE0 + side != b.st().target {
        return Val::U;
    }
    let has = |c: u16| b.sides[side as usize].conds.get(c).is_some();
    let other = match b.mc(a) {
        Cat::Physical => has(cn::REFLECT),
        Cat::Special => has(cn::LIGHTSCREEN),
        _ => false,
    };
    if other || b.hit_data(a, t).crit || b.m(a.fx.m).infiltrates {
        return Val::U;
    }
    if b.per_half > 1 { b.chain_modify(2732.0, 4096.0) } else { b.chain_modify(0.5, 1.0) }
}
//= 3c2f444b condition:auroraveil.onSideStart
pub fn auroraveil_side_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "move: Aurora Veil")
}
//= 6d57de25 condition:auroraveil.onSideEnd
pub fn auroraveil_side_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "move: Aurora Veil")
}
//= 89656336 move:alluringvoice.secondaries[0].onHit
pub fn alluringvoice_hit(b: &mut Battle, a: &Args) -> Val {
    if is_poke(a.target) && b.p(a.target).stats_raised {
        b.add_volatile(a.target, cn::CONFUSION, a.source, a.fx);
    }
    Val::U
}
//= 666abe3c move:allyswitch.onPrepareHit
pub fn allyswitch_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::ALLYSWITCH, NONE, Fx::NONE)
}
//= 2a763d87 move:auroraveil.onTry
pub fn auroraveil_try(b: &mut Battle, _: &Args) -> Val {
    Val::b(matches!(b.effective_weather(), cn::HAIL | cn::SNOWSCAPE))
}
//= e415bf30 move:axekick.onMoveFail
pub fn axekick_move_fail(b: &mut Battle, a: &Args) -> Val {
    super::h::crash(b, a, mv::AXEKICK)
}
