//! Handlers on moves, and on the conditions Showdown defines with them: D.

use super::super::prelude::*;
use crate::ids::sp;

//= e3601909 condition:defensecurl.onRestart
pub fn defensecurl_restart(_: &mut Battle, _: &Args) -> Val {
    Val::Null
}
//= 60d2e451 condition:destinybond.onBeforeMove
pub fn destinybond_before_move(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).id != mv::DESTINYBOND {
        b.remove_volatile(a.target, cn::DESTINYBOND);
    }
    Val::U
}
//= 10d0b320 condition:destinybond.onFaint
pub fn destinybond_faint_g2(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    if p == NONE || a.fx.is_none() || b.is_ally(t, p) {
        return Val::U;
    }
    if b.is_move(a.fx) && !b.md(a.fx.e.id()).flag(mf::FUTUREMOVE) {
        if b.has_vol(p, cn::DYNAMAX) {
            add!(b, "|-hint|Dynamaxed Pok\u{e9}mon are immune to Destiny Bond.");
            return Val::U;
        }
        add!(b, "|-activate|{}|move: Destiny Bond", b.nm(t));
        b.faint(p, NONE, Fx::NONE);
    }
    Val::U
}
//= 3548c3dd condition:destinybond.onMoveAborted
//= ee97a98c move:destinybond.onPrepareHit
pub fn destinybond_drop(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::DESTINYBOND);
    Val::U
}
//= b5572151 condition:destinybond.onStart
pub fn destinybond_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singlemove|{}|Destiny Bond", b.nm(a.target));
    Val::U
}
//= c7a2d42f condition:dig.onImmunity
pub fn dig_immunity(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::SANDSTORM)) || a.relay == Val::E(Eff::cn(cn::HAIL)) { Val::F } else { Val::U }
}
//= dc02115e condition:dig.onInvulnerability
pub fn dig_invulnerability_g2(b: &mut Battle, a: &Args) -> Val {
    hidden_g2(b, a, &[mv::EARTHQUAKE, mv::MAGNITUDE, mv::FISSURE])
}
//= 21eda5c8 condition:dig.onSourceBasePower
pub fn dig_source_base_power_g2(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.m(a.fx.m).id, mv::EARTHQUAKE | mv::MAGNITUDE) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= ff671e95 condition:disable.durationCallback
pub fn disable_duration_g3(b: &mut Battle, _: &Args) -> Val {
    Val::N(b.prng.range(2, 6) as f64)
}
//= 3dc10e12 condition:disable.onBeforeMove
pub fn disable_before_move(b: &mut Battle, a: &Args) -> Val {
    let k = *b.m(a.fx.m);
    if !(k.is(mp::IS_Z) && k.z_or_max) && k.id == b.st().mv {
        add!(b, "|cant|{}|Disable|{}", b.nm(a.target), b.name(a.fx.e));
        return Val::F;
    }
    Val::U
}
//= 38ba4d68 condition:disable.onBeforeMove
pub fn disable_before_move_g1(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let s = b.stm();
    s.d[1] -= 1;
    let (time, id) = (s.d[1], s.mv);
    if time == 0 {
        b.remove_volatile(p, cn::DISABLE);
        return Val::U;
    }
    let now = if b.has_vol(p, cn::BIDE) { mv::BIDE } else { b.m(a.fx.m).id };
    if now == id {
        add!(b, "|cant|{}|Disable|{}", b.nm(p), b.name(Eff::mv(now)));
        b.remove_volatile(p, cn::TWOTURNMOVE);
        return Val::F;
    }
    Val::U
}
//= 4d675f45 condition:disable.onDisableMove
pub fn disable_disable_move(b: &mut Battle, a: &Args) -> Val {
    let id = b.st().mv;
    if b.p(a.target).has_move(id) {
        b.disable_move(a.target, id, false, Fx::NONE);
    }
    Val::U
}
//= fd7ed43f condition:disable.onDisableMove
pub fn disable_disable_move_g1(b: &mut Battle, a: &Args) -> Val {
    let (i, by) = (b.st().d[0] as usize, b.effect.e);
    if let Some(s) = b.pm(a.target).slots_mut().get_mut(i) {
        s.disabled = 2;
        s.disabled_source = by;
    }
    Val::U
}
//= 6d83f38e condition:disable.onEnd
pub fn disable_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Disable", b.nm(a.target));
    Val::U
}
//= 44c7239b condition:disable.onStart
pub fn disable_start_g4(b: &mut Battle, a: &Args) -> Val {
    if b.will_move(a.target).is_none() {
        b.stm().duration += 1;
    }
    let id = b.p(a.target).last_move;
    if id == 0 || b.p(a.target).slot(id).is_none_or(|s| s.pp == 0) {
        return Val::F;
    }
    add!(b, "|-start|{}|Disable|{}", b.nm(a.target), b.slot_name(a.target, id));
    b.stm().mv = id;
    Val::U
}
//= 2afa5a9c condition:disable.onStart
/// `d[0]`: slotIndex; `d[1]`: time.
pub fn disable_start_g1(b: &mut Battle, a: &Args) -> Val {
    let mut l = [0usize; 4];
    let mut n = 0;
    for (i, _) in b.p(a.target).slots().iter().enumerate().filter(|x| x.1.pp > 0) {
        l[n] = i;
        n += 1;
    }
    let i = l[b.prng.random(n as u32) as usize];
    let id = b.p(a.target).slots()[i].id;
    add!(b, "|-start|{}|Disable|{}", b.nm(a.target), b.name(Eff::mv(id)));
    let time = b.prng.range(1, 9) as i16;
    let s = b.stm();
    s.mv = id;
    s.d = [i as i16, time, 0, 0];
    Val::U
}
//= 802bd3aa condition:fly.onInvulnerability
pub fn fly_invulnerability_g2(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.m(a.fx.m).id, mv::EARTHQUAKE | mv::MAGNITUDE | mv::FISSURE) {
        return Val::F;
    }
    hidden_g2(b, a, &[mv::GUST, mv::TWISTER, mv::THUNDER, mv::WHIRLWIND])
}
fn hidden_g2(b: &Battle, a: &Args, through: &[u16]) -> Val {
    let id = b.m(a.fx.m).id;
    if through.contains(&id) {
        return Val::U;
    }
    let never = matches!(id, mv::ATTRACT | mv::CURSE | mv::FORESIGHT | mv::MEANLOOK | mv::MIMIC | mv::NIGHTMARE | mv::SPIDERWEB | mv::TRANSFORM);
    if !never && b.vol(a.source, cn::LOCKON).is_some_and(|s| s.source == a.target) { Val::U } else { Val::F }
}
//= 5810352d move:dig.onPrepareHit
pub fn awake_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.p(a.source).status != cn::SLP)
}
//= 1f2135b8 move:dig.onTryMove
pub fn dig_try_move_g1(b: &mut Battle, a: &Args) -> Val {
    charge_g1(b, a, true)
}
/// Gen 1's two-turn moves; Dig and Fly also hide their user.
pub fn charge_g1(b: &mut Battle, a: &Args, hides: bool) -> Val {
    let p = a.target;
    if b.remove_volatile(p, cn::TWOTURNMOVE) {
        b.remove_volatile(p, cn::INVULNERABILITY);
        return Val::U;
    }
    add!(b, "|-prepare|{}|{}", b.nm(p), b.name(a.fx.e));
    b.add_volatile(p, cn::TWOTURNMOVE, a.source, Fx::NONE);
    if hides {
        b.add_volatile(p, cn::INVULNERABILITY, a.source, Fx::NONE);
    }
    Val::Null
}
//= b419ae8f move:disable.onTryHit
pub fn disable_try_hit(b: &mut Battle, a: &Args) -> Val {
    let id = b.p(a.target).last_move;
    let d = b.md(id);
    if id == 0 || b.p(a.target).last_move_z || d.is(mp::IS_MAX) || id == mv::STRUGGLE { Val::F } else { Val::U }
}
//= aba4159b move:disable.onTryHit
pub fn disable_try_hit_g1(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.p(a.target).slots().iter().any(|s| s.pp > 0))
}
//= b6115875 move:dreameater.onTryImmunity
pub fn dreameater_try_immunity_g4(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.p(a.target).status == cn::SLP && !b.has_vol(a.target, cn::SUBSTITUTE))
}
//= 651bd7f2 condition:disable.onStart
pub fn disable_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let own_move = p == b.active_pokemon && b.active_move != NOMV && !b.m(b.active_move).external;
    if b.will_move(p).is_some() || own_move {
        let s = b.stm();
        s.duration = s.duration.wrapping_sub(1);
    }
    let id = b.p(p).last_move;
    if id == 0 || b.p(p).slot(id).is_some_and(|s| s.pp == 0) {
        return Val::F;
    }
    if b.et(a.fx.e) == Et::Ability {
        add!(b, "|-start|{}|Disable|{}|[from] ability: {}|[of] {}", b.nm(p), b.name(Eff::mv(id)), b.name(a.fx.e), b.nm(a.source));
    } else {
        add!(b, "|-start|{}|Disable|{}", b.nm(p), b.name(Eff::mv(id)));
    }
    b.stm().mv = id;
    Val::U
}
//= ac418029 condition:disable.durationCallback
pub fn disable_duration_g4(b: &mut Battle, _: &Args) -> Val {
    Val::N(b.prng.range(4, 8) as f64)
}
//= e7da3732 move:darkvoid.onTry
pub fn darkvoid_try(b: &mut Battle, a: &Args) -> Val {
    if b.species(a.target).base_id == sp::DARKRAI || b.m(a.fx.m).has_bounced {
        return Val::U;
    }
    add!(b, "|-fail|{}|move: Dark Void", b.nm(a.target));
    b.hint("Only a Pokemon whose form is Darkrai can use this move.", false, NONE);
    Val::Null
}
const DEFOG_SCREENS: [u16; 5] = [cn::REFLECT, cn::LIGHTSCREEN, cn::AURORAVEIL, cn::SAFEGUARD, cn::MIST];
/// Removes a side condition for Defog, and says so if `aloud`.
fn blow_away(b: &mut Battle, side: u8, c: u16, by: P, aloud: bool) -> bool {
    let gone = b.remove_side_condition(side, c) && aloud;
    if gone {
        add!(b, "|-sideend|{}|{}|[from] move: Defog|[of] {}", b.side_nm(side), b.name(Eff::cn(c)), b.nm(by));
    }
    gone
}
fn defog(b: &mut Battle, a: &Args, hazards: &[u16]) -> bool {
    let (t, p) = (a.target, a.source);
    let mut success = false;
    if !b.has_vol(t, cn::SUBSTITUTE) || b.m(a.fx.m).infiltrates {
        success = b.boost(Boosts::of(&[(EVA, -1)]), NONE, NONE, Fx::NONE, false, false).truthy();
    }
    let (theirs, ours) = (b.p(t).side, b.p(p).side);
    for c in DEFOG_SCREENS {
        blow_away(b, theirs, c, p, false);
    }
    for side in [theirs, ours] {
        for &c in hazards {
            success |= blow_away(b, side, c, p, true);
        }
    }
    success
}
//= c9ad0bec move:defog.onHit
pub fn defog_hit(b: &mut Battle, a: &Args) -> Val {
    let success = defog(b, a, &[cn::SPIKES, cn::TOXICSPIKES, cn::STEALTHROCK, cn::STICKYWEB, cn::GMAXSTEELSURGE]);
    b.clear_terrain();
    Val::b(success)
}
//= 765f2efe move:defog.onHit
pub fn defog_hit_g7(b: &mut Battle, a: &Args) -> Val {
    Val::b(defog(b, a, &[cn::SPIKES, cn::TOXICSPIKES, cn::STEALTHROCK, cn::STICKYWEB]))
}
//= 9d56f15c move:defog.onHit
pub fn defog_hit_g5(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    if !b.has_vol(t, cn::SUBSTITUTE) {
        b.boost(Boosts::of(&[(EVA, -1)]), NONE, NONE, Fx::NONE, false, false);
    }
    for c in [cn::REFLECT, cn::LIGHTSCREEN, cn::SAFEGUARD, cn::MIST, cn::SPIKES, cn::TOXICSPIKES, cn::STEALTHROCK] {
        blow_away(b, b.p(t).side, c, t, true);
    }
    Val::U
}
//= abdaf8ac move:destinybond.onPrepareHit
pub fn destinybond_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    Val::b(!b.remove_volatile(a.target, cn::DESTINYBOND))
}
//= 0423a1f9 condition:destinybond.onFaint
pub fn destinybond_faint(b: &mut Battle, a: &Args) -> Val {
    if a.source == NONE || b.p(a.source).hp == 0 { Val::U } else { destinybond_faint_g2(b, a) }
}
//= cc155fac condition:dig.onInvulnerability
pub fn dig_invulnerability(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.m(a.fx.m).id, mv::EARTHQUAKE | mv::MAGNITUDE) { Val::U } else { Val::F }
}
//= 1e5bff88 condition:dig.onSourceModifyDamage
pub fn dig_source_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.m(a.fx.m).id, mv::EARTHQUAKE | mv::MAGNITUDE) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= aeffc546 condition:dive.onInvulnerability
pub fn dive_invulnerability(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.m(a.fx.m).id, mv::SURF | mv::WHIRLPOOL) { Val::U } else { Val::F }
}
//= 26e30f5d condition:dive.onSourceModifyDamage
pub fn dive_source_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.m(a.fx.m).id, mv::SURF | mv::WHIRLPOOL) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 80cf7f97 move:dive.onTryMove
pub fn dive_try_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let id = b.m(a.fx.m).id;
    if b.end_charge(p, id) {
        return Val::U;
    }
    let k = *b.p(p);
    if b.has_ability(p, ab::GULPMISSILE) && k.species == sp::CRAMORANT && !k.transformed {
        let forme = if k.hp as f64 <= k.maxhp as f64 / 2.0 { sp::CRAMORANTGORGING } else { sp::CRAMORANTGULPING };
        b.forme_change(p, forme, a.fx, false, "");
    }
    add!(b, "|-prepare|{}|{}", b.nm(p), b.name(a.fx.e));
    charge(b, a)
}
/// Starts a future move: what `futuremove_start` asks for, with `damage` in gens 3-4.
fn doomdesire_start(b: &mut Battle, a: &Args, damage: Option<Cat>) -> bool {
    let (p, t) = (a.target, a.source);
    let (side, pos) = (b.p(t).side, b.p(t).position);
    if !b.add_slot_condition(side, pos, cn::FUTUREMOVE, NONE, Fx::NONE).truthy() {
        return false;
    }
    let d = damage.map(|cat| {
        let m = b.new_move(mv::NONE);
        let k = b.mm(m);
        k.bp = 120;
        k.cat = cat;
        k.will_crit = Some(false);
        k.flags = mf::METRONOME | mf::FUTUREMOVE;
        k.ty = ty::UNKNOWN;
        b.get_damage(p, t, m, true).n0() as i16
    });
    if let Some(s) = b.sides[side as usize].slot_conds[pos as usize].get_mut(cn::FUTUREMOVE) {
        s.mv = mv::DOOMDESIRE;
        s.source = p;
        if let Some(d) = d {
            s.duration = 3;
            s.d[1] = d;
        }
    }
    add!(b, "|-start|{}|Doom Desire", b.nm(p));
    true
}
//= 68ecb514 move:doomdesire.onTry
pub fn doomdesire_try(b: &mut Battle, a: &Args) -> Val {
    if doomdesire_start(b, a, None) { Val::NotFail } else { Val::F }
}
//= 80938d54 move:doomdesire.onTry
pub fn doomdesire_try_g4(b: &mut Battle, a: &Args) -> Val {
    if doomdesire_start(b, a, Some(Cat::Special)) { Val::Null } else { Val::F }
}
//= 33bdf90d move:doomdesire.onTry
pub fn doomdesire_try_g3(b: &mut Battle, a: &Args) -> Val {
    if doomdesire_start(b, a, Some(Cat::Physical)) { Val::Null } else { Val::F }
}
//= 8d8fa2fd move:dragonenergy.basePowerCallback
pub fn eruption_base_power(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    Val::N(b.m(a.fx.m).bp as f64 * k.hp as f64 / k.maxhp as f64)
}
//= b2832d5f move:dreameater.onTryImmunity
pub fn dreameater_try_immunity(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.p(a.target).status == cn::SLP || b.has_ability(a.target, ab::COMATOSE))
}
//= 34455229 move:direclaw.secondaries[0].onHit
pub fn direclaw_hit(b: &mut Battle, a: &Args) -> Val {
    let s = [cn::PSN, cn::PAR, cn::SLP][b.prng.random(3) as usize];
    b.try_set_status(a.target, s, a.source, Fx::NONE);
    Val::U
}
//= 4e9e2eeb move:doubleshock.onTryMove
pub fn doubleshock_try_move(b: &mut Battle, a: &Args) -> Val {
    super::b::needs_type(b, a, ty::ELECTRIC, "Double Shock")
}
//= 10719b6b move:doubleshock.self.onHit
pub fn doubleshock_self_hit(b: &mut Battle, a: &Args) -> Val {
    super::b::burn_out(b, a, ty::ELECTRIC, "Double Shock")
}
//= 75c035d9 condition:disable.onBeforeMove
pub fn disable_before_move_champions(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::CANTUSETWICE) { Val::U } else { disable_before_move(b, a) }
}
//= 8e72f2ad move:doodle.onHit
pub fn doodle_hit(b: &mut Battle, a: &Args) -> Val {
    use crate::ids::af;
    let id = b.p(a.target).ability;
    let flag = |b: &Battle, x: u16, f| b.dex.abilities[x as usize].flags & f != 0;
    let mut success = Val::F;
    if !flag(b, id, af::FAILROLEPLAY) {
        for p in b.allies(b.p(a.source).side, false) {
            let own = b.p(p).ability;
            if own == id || flag(b, own, af::CANTSUPPRESS) {
                continue;
            }
            let old = b.set_ability(p, id, NONE, a.fx, false, false);
            if old.truthy() {
                success = Val::T;
            } else if success != Val::T && old == Val::Null {
                success = Val::Null;
            }
        }
    }
    if success == Val::T {
        return Val::U;
    }
    if success == Val::F {
        add!(b, "|-fail|{}", b.nm(a.source));
    }
    b.attr_last_move("[still]");
    Val::NotFail
}
//= 7548eabe condition:dragoncheer.onStart
/// `d[0]`: `hasDragonType`.
pub fn dragoncheer_start(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::FOCUSENERGY) {
        return Val::F;
    }
    let copied = [Eff::ab(ab::COSTAR), Eff::ab(ab::IMPOSTER), Eff::mv(mv::PSYCHUP), Eff::mv(mv::TRANSFORM)].contains(&a.fx.e);
    add!(b, "|-start|{}|move: Dragon Cheer{}", b.nm(a.target), if copied { "|[silent]" } else { "" });
    b.stm().d[0] = b.has_type(a.target, ty::DRAGON) as i16;
    Val::U
}
//= 8e8064d9 condition:dragoncheer.onModifyCritRatio
pub fn dragoncheer_modify_crit_ratio(b: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() + if b.st().d[0] != 0 { 2.0 } else { 1.0 })
}
