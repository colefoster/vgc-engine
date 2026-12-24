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
//= bf7a84de move:grasspledge.onPrepareHit
pub fn grasspledge_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    pledge_prepare(b, a, [mv::WATERPLEDGE, mv::FIREPLEDGE])
}
//= b040253c move:grasspledge.onModifyMove
pub fn grasspledge_modify_move(b: &mut Battle, a: &Args) -> Val {
    let by = b.m(a.fx.m).source_effect;
    if by == Eff::mv(mv::WATERPLEDGE) {
        pledge_combine(b, a, ty::GRASS, cn::GRASSPLEDGE);
    }
    if by == Eff::mv(mv::FIREPLEDGE) {
        pledge_combine(b, a, ty::FIRE, cn::FIREPLEDGE);
    }
    Val::U
}
//= 7001e83c move:grasspledge.basePowerCallback
pub fn grasspledge_base_power(b: &mut Battle, a: &Args) -> Val {
    pledge_power(b, a, [mv::WATERPLEDGE, mv::FIREPLEDGE], b.m(a.fx.m).bp as f64)
}
//= f90cfedf move:grasspledge.basePowerCallback
pub fn grasspledge_base_power_g5(b: &mut Battle, a: &Args) -> Val {
    pledge_power(b, a, [mv::WATERPLEDGE, mv::FIREPLEDGE], 50.0)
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
pub fn grasspledge_modify_spe(b: &mut Battle, _: &Args) -> Val {
    b.chain_modify(0.25, 1.0)
}
