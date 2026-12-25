//! Handlers on moves, and on the conditions Showdown defines with them: G.

use super::super::prelude::*;

//= 3ce6fbda move:gyroball.basePowerCallback
pub fn gyroball_base_power(b: &mut Battle, a: &Args) -> Val {
    let foe = b.get_stat(a.source, SPE, false, false);
    let own = b.get_stat(a.target, SPE, false, false);
    Val::N(((25.0 * foe / own.max(1.0)).floor() + 1.0).min(150.0))
}
//= aa0c5ffa move:gmaxbefuddle.self.onHit
pub fn gmaxbefuddle_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        let s = [cn::SLP, cn::PAR, cn::PSN][b.prng.random(3) as usize];
        b.try_set_status(t, s, a.target, Fx::NONE);
    }
    Val::U
}
//= 2aa8a780 move:gmaxcannonade.self.onHit
pub fn gmaxcannonade_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_side_condition(b.p(a.target).side ^ 1, cn::GMAXCANNONADE, NONE, Fx::NONE);
    Val::U
}
//= 34ac98b7 move:gmaxsteelsurge.self.onHit
pub fn gmaxsteelsurge_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_side_condition(b.p(a.target).side ^ 1, cn::GMAXSTEELSURGE, NONE, Fx::NONE);
    Val::U
}
//= 5530ae5d move:gmaxstonesurge.self.onHit
pub fn gmaxstonesurge_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_side_condition(b.p(a.target).side ^ 1, cn::STEALTHROCK, NONE, Fx::NONE);
    Val::U
}
//= 7d7c4243 move:gmaxvinelash.self.onHit
pub fn gmaxvinelash_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_side_condition(b.p(a.target).side ^ 1, cn::GMAXVINELASH, NONE, Fx::NONE);
    Val::U
}
//= d3d74093 move:gmaxvolcalith.self.onHit
pub fn gmaxvolcalith_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_side_condition(b.p(a.target).side ^ 1, cn::GMAXVOLCALITH, NONE, Fx::NONE);
    Val::U
}
//= 5e4a1c90 move:gmaxwildfire.self.onHit
pub fn gmaxwildfire_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_side_condition(b.p(a.target).side ^ 1, cn::GMAXWILDFIRE, NONE, Fx::NONE);
    Val::U
}
//= 1242e07d move:gmaxcentiferno.self.onHit
pub fn gmaxcentiferno_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        b.add_volatile(t, cn::PARTIALLYTRAPPED, a.target, Fx::of(Eff::mv(mv::GMAXCENTIFERNO)));
    }
    Val::U
}
//= b601701f move:gmaxsandblast.self.onHit
pub fn gmaxsandblast_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        b.add_volatile(t, cn::PARTIALLYTRAPPED, a.target, Fx::of(Eff::mv(mv::GMAXSANDBLAST)));
    }
    Val::U
}
//= 65391b81 move:gmaxchistrike.self.onHit
pub fn gmaxchistrike_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.allies(b.p(a.target).side, false) {
        b.add_volatile(t, cn::GMAXCHISTRIKE, NONE, Fx::NONE);
    }
    Val::U
}
//= da2a65f1 move:gmaxcuddle.self.onHit
pub fn gmaxcuddle_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        b.add_volatile(t, cn::ATTRACT, NONE, Fx::NONE);
    }
    Val::U
}
//= 13e2ec6e move:gmaxdepletion.self.onHit
pub fn gmaxdepletion_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        let k = b.p(t);
        let mut id = k.last_move;
        if id == 0 || k.last_move_z || b.md(id).is(mp::IS_Z) {
            continue;
        }
        if b.md(id).is(mp::IS_MAX) && k.last_move_base != 0 {
            id = k.last_move_base;
        }
        let n = b.deduct_pp(t, id, 2);
        if n > 0 {
            add!(b, "|-activate|{}|move: G-Max Depletion|{}|{n}", b.nm(t), b.name(Eff::mv(id)));
        }
    }
    Val::U
}
//= 27bd8fb6 move:gmaxfinale.self.onHit
pub fn gmaxfinale_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.allies(b.p(a.source).side, false) {
        b.heal(b.p(t).maxhp as f64 / 6.0, t, a.source, a.fx);
    }
    Val::U
}
//= 5c3a1170 move:gmaxfoamburst.self.onHit
pub fn gmaxfoamburst_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        b.boost(Boosts::of(&[(SPE, -2)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 8d692c25 move:gmaxgoldrush.self.onHit
pub fn gmaxgoldrush_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        b.add_volatile(t, cn::CONFUSION, NONE, Fx::NONE);
    }
    Val::U
}
//= f3b87a09 move:gmaxsmite.self.onHit
pub fn gmaxsmite_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        b.add_volatile(t, cn::CONFUSION, a.target, Fx::NONE);
    }
    Val::U
}
//= 6b8599d8 move:gmaxmalodor.self.onHit
pub fn gmaxmalodor_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        b.try_set_status(t, cn::PSN, a.target, Fx::NONE);
    }
    Val::U
}
//= 1a414ee6 move:gmaxvoltcrash.self.onHit
pub fn gmaxvoltcrash_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        b.try_set_status(t, cn::PAR, a.target, Fx::NONE);
    }
    Val::U
}
//= e3cc7a00 move:gmaxmeltdown.self.onHit
pub fn gmaxmeltdown_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        if !b.has_vol(t, cn::DYNAMAX) {
            b.add_volatile(t, cn::TORMENT, a.target, a.fx);
        }
    }
    Val::U
}
//= ee0daf57 move:gmaxreplenish.self.onHit
pub fn gmaxreplenish_hit(b: &mut Battle, a: &Args) -> Val {
    if b.random_chance(1.0, 2) {
        return Val::U;
    }
    for t in b.allies(b.p(a.target).side, false) {
        let k = b.p(t);
        let item = k.last_item;
        if k.item == 0 && item != 0 && b.dex.items[item as usize].is_berry {
            b.pm(t).last_item = 0;
            add!(b, "|-item|{}|{}|[from] move: G-Max Replenish", b.nm(t), b.name(Eff::it(item)));
            b.set_item(t, item, NONE, Fx::NONE);
        }
    }
    Val::U
}
//= f1ab6164 move:gmaxsnooze.onHit
//= 1cfe42d7 move:gmaxsnooze.onAfterSubDamage
pub fn gmaxsnooze_hit(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 || !b.run_status_immunity(a.target, cn::SLP, false) || b.random_chance(1.0, 2) {
        return Val::U;
    }
    b.add_volatile(a.target, cn::YAWN, NONE, Fx::NONE);
    Val::U
}
//= d47c48fc move:gmaxstunshock.self.onHit
pub fn gmaxstunshock_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        let s = if b.prng.random(2) == 0 { cn::PAR } else { cn::PSN };
        b.try_set_status(t, s, a.target, Fx::NONE);
    }
    Val::U
}
//= 75dd765e move:gmaxsweetness.self.onHit
pub fn gmaxsweetness_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.party(b.p(a.target).side) {
        b.cure_status(t, false);
    }
    Val::U
}
//= b1b0da10 move:gmaxtartness.self.onHit
pub fn gmaxtartness_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        b.boost(Boosts::of(&[(EVA, -1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 3f91d7f6 move:gmaxterror.self.onHit
pub fn gmaxterror_hit(b: &mut Battle, a: &Args) -> Val {
    for t in b.foes(a.target, false) {
        b.add_linked_volatile(t, cn::TRAPPED, a.target, Fx::NONE, cn::TRAPPER);
    }
    Val::U
}
//= c5530633 move:gmaxwindrage.self.onHit
pub fn gmaxwindrage_hit(b: &mut Battle, a: &Args) -> Val {
    const BOTH: [u16; 5] = [cn::SPIKES, cn::TOXICSPIKES, cn::STEALTHROCK, cn::STICKYWEB, cn::GMAXSTEELSURGE];
    let side = b.p(a.target).side;
    let mut success = false;
    for c in [cn::REFLECT, cn::LIGHTSCREEN, cn::AURORAVEIL, cn::SAFEGUARD, cn::MIST] {
        b.remove_side_condition(side ^ 1, c);
    }
    for s in [side ^ 1, side] {
        for c in BOTH {
            if b.remove_side_condition(s, c) {
                add!(b, "|-sideend|{}|{}|[from] move: G-Max Wind Rage|[of] {}", b.side_nm(s), b.name(Eff::cn(c)), b.nm(a.target));
                success = true;
            }
        }
    }
    b.clear_terrain();
    Val::b(success)
}
//= eaf9d2b3 condition:gmaxcannonade.onSideStart
pub fn gmaxcannonade_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "G-Max Cannonade")
}
//= b7a2ca3a condition:gmaxcannonade.onSideEnd
pub fn gmaxcannonade_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "G-Max Cannonade")
}
//= 605254d6 condition:gmaxcannonade.onResidual
pub fn gmaxcannonade_residual(b: &mut Battle, a: &Args) -> Val {
    if !b.has_type(a.target, ty::WATER) {
        b.damage(b.base_maxhp(a.target) / 6.0, a.target, NONE, Fx::NONE);
    }
    Val::U
}
//= 03a2f431 condition:gmaxvinelash.onSideStart
pub fn gmaxvinelash_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "G-Max Vine Lash")
}
//= a7867038 condition:gmaxvinelash.onSideEnd
pub fn gmaxvinelash_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "G-Max Vine Lash")
}
//= 7d0acf5b condition:gmaxvinelash.onResidual
pub fn gmaxvinelash_residual(b: &mut Battle, a: &Args) -> Val {
    if !b.has_type(a.target, ty::GRASS) {
        b.damage(b.base_maxhp(a.target) / 6.0, a.target, NONE, Fx::NONE);
    }
    Val::U
}
//= d6e4f056 condition:gmaxvolcalith.onSideStart
pub fn gmaxvolcalith_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "G-Max Volcalith")
}
//= a2e58687 condition:gmaxvolcalith.onSideEnd
pub fn gmaxvolcalith_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "G-Max Volcalith")
}
//= 2d4501bc condition:gmaxvolcalith.onResidual
pub fn gmaxvolcalith_residual(b: &mut Battle, a: &Args) -> Val {
    if !b.has_type(a.target, ty::ROCK) {
        b.damage(b.base_maxhp(a.target) / 6.0, a.target, NONE, Fx::NONE);
    }
    Val::U
}
//= 8f097258 condition:gmaxwildfire.onSideStart
pub fn gmaxwildfire_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "G-Max Wildfire")
}
//= 9904484e condition:gmaxwildfire.onSideEnd
pub fn gmaxwildfire_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "G-Max Wildfire")
}
//= 16dff4ec condition:gmaxwildfire.onResidual
pub fn gmaxwildfire_residual(b: &mut Battle, a: &Args) -> Val {
    if !b.has_type(a.target, ty::FIRE) {
        b.damage(b.base_maxhp(a.target) / 6.0, a.target, NONE, Fx::NONE);
    }
    Val::U
}
//= a1424de0 condition:gmaxchistrike.onStart
/// `d[0]`: layers.
pub fn gmaxchistrike_start(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] = 1;
    let quiet = [Eff::ab(ab::COSTAR), Eff::ab(ab::IMPOSTER), Eff::mv(mv::PSYCHUP), Eff::mv(mv::TRANSFORM)].contains(&a.fx.e);
    if !quiet {
        add!(b, "|-start|{}|move: G-Max Chi Strike", b.nm(a.target));
    }
    Val::U
}
//= a52e9ce5 condition:gmaxchistrike.onRestart
pub fn gmaxchistrike_restart(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] >= 3 {
        return Val::F;
    }
    b.stm().d[0] += 1;
    let quiet = [Eff::ab(ab::COSTAR), Eff::ab(ab::IMPOSTER), Eff::mv(mv::PSYCHUP), Eff::mv(mv::TRANSFORM)].contains(&a.fx.e);
    if !quiet {
        add!(b, "|-start|{}|move: G-Max Chi Strike", b.nm(a.target));
    }
    Val::U
}
//= 0b3a9d3b condition:gmaxchistrike.onModifyCritRatio
pub fn gmaxchistrike_crit(b: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() + b.st().d[0] as f64)
}
//= fc204f96 condition:gmaxsteelsurge.onSideStart
pub fn gmaxsteelsurge_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "move: G-Max Steelsurge")
}
//= cf2a5a29 condition:gmaxsteelsurge.onSwitchIn
pub fn gmaxsteelsurge_switch_in(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.has_item(p, it::HEAVYDUTYBOOTS) {
        return Val::U;
    }
    let m = b.new_move(mv::STEALTHROCK);
    b.mm(m).ty = ty::STEEL;
    let x = b.run_effectiveness(p, m).clamp(-6, 6);
    b.dmg(b.p(p).maxhp as f64 * 2f64.powi(x) / 8.0);
    Val::U
}
//= 745a3659 move:genesissupernova.secondaries[0].self.onHit
pub fn genesissupernova_hit(b: &mut Battle, _: &Args) -> Val {
    b.set_terrain(cn::PSYCHICTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= c284fadf move:guardianofalola.damageCallback
pub fn guardianofalola_damage(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    let hp = (b.undynamaxed_hp(t) as f64 * 3.0 / 4.0).floor();
    let shield = [cn::PROTECT, cn::BANEFULBUNKER, cn::KINGSSHIELD, cn::SPIKYSHIELD].iter().any(|&v| b.has_vol(t, v));
    if shield || b.sides[b.p(t).side as usize].conds.get(cn::MATBLOCK).is_some() {
        add!(b, "|-zbroken|{}", b.nm(t));
        return Val::N((hp / 4.0 - 0.5).ceil().max(1.0));
    }
    Val::N(hp.max(1.0))
}
//= a425a340 move:gastroacid.onTryHit
pub fn gastroacid_try_hit(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    if b.dex.abilities[b.p(t).ability as usize].flags & crate::ids::af::CANTSUPPRESS != 0 {
        return Val::F;
    }
    if b.has_item(t, it::ABILITYSHIELD) {
        add!(b, "|-block|{}|item: Ability Shield", b.nm(t));
        return Val::Null;
    }
    Val::U
}
//= 97132019 condition:gastroacid.onStart
pub fn gastroacid_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.has_item(p, it::ABILITYSHIELD) {
        return Val::F;
    }
    add!(b, "|-endability|{}", b.nm(p));
    b.single(ev::END, crate::dex::pre::ON, Eff::ab(b.p(p).ability), b.aref(p), p, p, Fx::NONE, Val::U);
    Val::U
}
//= 9e35ab81 condition:gastroacid.onCopy
pub fn gastroacid_copy(b: &mut Battle, a: &Args) -> Val {
    if b.dex.abilities[b.p(a.target).ability as usize].flags & crate::ids::af::CANTSUPPRESS != 0 {
        b.remove_volatile(a.target, cn::GASTROACID);
    }
    Val::U
}
//= 3140f04e move:gearup.onHitSide
pub fn gearup_hit_side(b: &mut Battle, a: &Args) -> Val {
    let mut l = crate::battle::Mons::EMPTY;
    for p in b.allies(a.target - SIDE0, false) {
        let fits = b.has_ability(p, ab::PLUS) || b.has_ability(p, ab::MINUS);
        if fits && (!b.has_vol(p, cn::MAXGUARD) || b.run_event(ev::TRY_HIT, p, a.source, a.fx, Val::U).truthy()) {
            l.push(p);
        }
    }
    let mut did = Val::F;
    for p in l {
        let r = b.boost(Boosts::of(&[(ATK, 1), (SPA, 1)]), p, a.source, a.fx, false, true);
        if r.truthy() {
            did = r;
        }
    }
    did
}
//= e21fe306 move:grassknot.basePowerCallback
pub fn grassknot_base_power(b: &mut Battle, a: &Args) -> Val {
    let w = b.get_weight(a.source);
    let steps = [(2000.0, 120.0), (1000.0, 100.0), (500.0, 80.0), (250.0, 60.0), (100.0, 40.0)];
    Val::N(steps.iter().find(|s| w >= s.0).map_or(20.0, |s| s.1))
}
//= 1601e1d7 move:grassknot.onTryHit
pub fn grassknot_try_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    add!(b, "|-fail|{}|move: Grass Knot|[from] Dynamax", b.nm(a.source));
    b.attr_last_move("[still]");
    Val::Null
}
//= 7001e83c move:grasspledge.basePowerCallback
pub fn grasspledge_base_power(b: &mut Battle, a: &Args) -> Val {
    super::f::pledge_base_power(b, a, [mv::WATERPLEDGE, mv::FIREPLEDGE], b.m(a.fx.m).bp as f64)
}
//= f90cfedf move:grasspledge.basePowerCallback
pub fn grasspledge_base_power_g5(b: &mut Battle, a: &Args) -> Val {
    super::f::pledge_base_power(b, a, [mv::WATERPLEDGE, mv::FIREPLEDGE], 50.0)
}
//= bf7a84de move:grasspledge.onPrepareHit
pub fn grasspledge_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    super::f::pledge_prepare_hit(b, a, [mv::WATERPLEDGE, mv::FIREPLEDGE])
}
//= b040253c move:grasspledge.onModifyMove
pub fn grasspledge_modify_move(b: &mut Battle, a: &Args) -> Val {
    let by = b.m(a.fx.m).source_effect;
    if by == Eff::mv(mv::WATERPLEDGE) {
        super::f::pledge_combine(b, a, ty::GRASS, cn::GRASSPLEDGE, false);
    } else if by == Eff::mv(mv::FIREPLEDGE) {
        super::f::pledge_combine(b, a, ty::FIRE, cn::FIREPLEDGE, false);
    }
    Val::U
}
//= 0ac02f32 condition:grasspledge.onSideStart
pub fn grasspledge_side_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "Grass Pledge")
}
//= d33e05d6 condition:grasspledge.onSideEnd
pub fn grasspledge_side_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "Grass Pledge")
}
//= 6c2ee6fb condition:grasspledge.onModifySpe
pub fn grasspledge_modify_speed(b: &mut Battle, _: &Args) -> Val {
    b.chain_modify(0.25, 1.0)
}
//= 40b2b0cc move:grassyglide.onModifyPriority
pub fn grassyglide_priority(b: &mut Battle, a: &Args) -> Val {
    if super::e::grounded_on(b, a.target, cn::GRASSYTERRAIN) { Val::N(a.relay.n0() + 1.0) } else { Val::U }
}
//= 8ea5fe40 move:gravapple.onBasePower
pub fn gravapple_base_power(b: &mut Battle, _: &Args) -> Val {
    if b.field.pseudo.get(cn::GRAVITY).is_some() { b.chain_modify(1.5, 1.0) } else { Val::U }
}

/// `source?.hasAbility('persistent')`
fn persistent(b: &Battle, p: P) -> bool {
    is_poke(p) && b.has_ability(p, ab::PERSISTENT)
}
/// 5 turns, or 7 with Persistent: `durationCallback` of Gravity and Heal Block.
pub fn five_or_persistent(b: &mut Battle, p: P, name: &str) -> Val {
    if persistent(b, p) {
        add!(b, "|-activate|{}|ability: Persistent|[move] {name}", b.nm(p));
        return Val::N(7.0);
    }
    Val::N(5.0)
}
//= fe4f4e8a condition:gravity.durationCallback
/// `durationCallback(source, effect)`, called with the source twice.
pub fn gravity_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_persistent(b, a.target, "Gravity")
}
//= f76ac054 condition:gravity.onFieldStart
pub fn gravity_field_start(b: &mut Battle, a: &Args) -> Val {
    let tail = if persistent(b, a.source) { "|[persistent]" } else { "" };
    add!(b, "|-fieldstart|move: Gravity{tail}");
    for p in b.all_active(false) {
        let mut applies = false;
        if b.remove_volatile(p, cn::BOUNCE) || b.remove_volatile(p, cn::FLY) {
            applies = true;
            b.cancel_move(p);
            b.remove_volatile(p, cn::TWOTURNMOVE);
        }
        if b.has_vol(p, cn::SKYDROP) {
            applies = true;
            b.cancel_move(p);
            if let Some(t) = b.vol(p, cn::TWOTURNMOVE).map(|s| s.source) {
                add!(b, "|-end|{}|Sky Drop|[interrupt]", b.nm(t));
            }
            b.remove_volatile(p, cn::SKYDROP);
            b.remove_volatile(p, cn::TWOTURNMOVE);
        }
        for v in [cn::MAGNETRISE, cn::TELEKINESIS] {
            if b.has_vol(p, v) {
                applies = true;
                b.delete_vol(p, v);
            }
        }
        if applies {
            add!(b, "|-activate|{}|move: Gravity", b.nm(p));
        }
    }
    Val::U
}
//= 74d366ca condition:gravity.onModifyAccuracy
pub fn gravity_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if a.relay.num().is_some() { b.chain_modify(6840.0, 4096.0) } else { Val::U }
}
/// Disables the moves of `p` that have the flag.
pub fn disable_flagged(b: &mut Battle, p: P, flag: u64) -> Val {
    for i in 0..b.p(p).slots().len() {
        let id = b.p(p).slots()[i].id;
        if b.md(id).flag(flag) {
            b.disable_move(p, id, false, Fx::NONE);
        }
    }
    Val::U
}
//= d0afd9c8 condition:gravity.onDisableMove
pub fn gravity_disable_move(b: &mut Battle, a: &Args) -> Val {
    disable_flagged(b, a.target, mf::GRAVITY)
}
//= b796c77a condition:gravity.onBeforeMove
//= 183ec42d condition:gravity.onModifyMove
pub fn gravity_before_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if !k.flag(mf::GRAVITY) || k.is(mp::IS_Z) {
        return Val::U;
    }
    add!(b, "|cant|{}|move: Gravity|{}", b.nm(a.target), b.name(a.fx.e));
    Val::F
}
//= c4cf7b42 condition:gravity.onFieldEnd
pub fn gravity_field_end(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-fieldend|move: Gravity");
    Val::U
}
//= e56dc3c2 move:growth.onModifyMove
pub fn growth_modify_move(b: &mut Battle, a: &Args) -> Val {
    if sun_on(b, a.target) {
        b.mm(a.fx.m).main.boosts = Boosts::of(&[(ATK, 2), (SPA, 2)]);
    }
    Val::U
}
//= 5a7d39dd condition:grudge.onStart
pub fn grudge_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singlemove|{}|Grudge", b.nm(a.target));
    Val::U
}
//= 8cf43227 condition:grudge.onFaint
pub fn grudge_faint(b: &mut Battle, a: &Args) -> Val {
    let p = a.source;
    if !is_poke(p) || b.p(p).hp == 0 || a.fx.is_none() || !b.is_move(a.fx) || b.md(a.fx.e.id()).flag(mf::FUTUREMOVE) {
        return Val::U;
    }
    let k = b.p(p);
    let mut id = k.last_move;
    if b.md(id).is(mp::IS_MAX) && k.last_move_base != 0 {
        id = k.last_move_base;
    }
    if id == 0 {
        return Val::U;
    }
    for i in 0..k.slots().len() {
        if b.p(p).slots()[i].id == id {
            b.pm(p).slots_mut()[i].pp = 0;
            b.pm(p).share_slot(i);
            add!(b, "|-activate|{}|move: Grudge|{}", b.nm(p), b.name(Eff::mv(id)));
        }
    }
    Val::U
}
//= d98249c6 condition:grudge.onBeforeMove
pub fn grudge_before_move(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::GRUDGE);
    Val::U
}
//= aa0c9960 move:guardsplit.onHit
pub fn guardsplit_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    for s in [DEF, SPD] {
        let mean = ((b.p(t).stored[s] as u32 + b.p(p).stored[s] as u32) / 2) as u16;
        b.pm(t).stored[s] = mean;
        b.pm(p).stored[s] = mean;
    }
    add!(b, "|-activate|{}|move: Guard Split|[of] {}", b.nm(p), b.nm(t));
    Val::U
}
/// Swaps some stages of two Pokemon (`setBoost`).
pub fn swap_boosts(b: &mut Battle, t: P, p: P, stats: std::ops::RangeInclusive<usize>) {
    for s in stats {
        let (x, y) = (b.p(t).boosts[s], b.p(p).boosts[s]);
        b.pm(t).boosts[s] = y;
        b.pm(p).boosts[s] = x;
    }
}
//= 1c52e789 move:guardswap.onHit
pub fn guardswap_hit(b: &mut Battle, a: &Args) -> Val {
    swap_boosts(b, a.target, a.source, DEF..=DEF);
    swap_boosts(b, a.target, a.source, SPD..=SPD);
    add!(b, "|-swapboost|{}|{}|def, spd|[from] move: Guard Swap", b.nm(a.source), b.nm(a.target));
    Val::U
}
//= c1c834f7 move:gyroball.basePowerCallback
pub fn gyroball_base_power_g8(b: &mut Battle, a: &Args) -> Val {
    let foe = b.get_stat(a.source, SPE, false, false);
    let own = b.get_stat(a.target, SPE, false, false);
    let bp = (25.0 * foe / own).floor() + 1.0;
    Val::N(if bp.is_finite() { bp.min(150.0) } else { 1.0 })
}
//= 32022931 condition:glaiverush.onStart
pub fn glaiverush_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singlemove|{}|Glaive Rush|[silent]", b.nm(a.target));
    Val::U
}
//= 404574ee condition:glaiverush.onAccuracy
pub fn glaiverush_accuracy(_: &mut Battle, _: &Args) -> Val {
    Val::T
}
//= 1ebcd961 condition:glaiverush.onSourceModifyDamage
pub fn glaiverush_modify_damage(b: &mut Battle, _: &Args) -> Val {
    b.chain_modify(2.0, 1.0)
}
//= 473bbe6f condition:glaiverush.onBeforeMove
pub fn glaiverush_before_move(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::GLAIVERUSH);
    Val::U
}
