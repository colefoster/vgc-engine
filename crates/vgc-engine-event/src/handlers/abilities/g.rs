//! Handlers on abilities, and on their conditions: G.

use super::super::prelude::*;
use crate::ids::sp;

//= e64dd84f ability:galewings.onModifyPriority
pub fn galewings_modify_priority(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if b.mt(a) == ty::FLYING && k.hp == k.maxhp { Val::N(a.relay.n0() + 1.0) } else { Val::U }
}
//= f6f05d9f ability:galewings.onModifyPriority
pub fn galewings_modify_priority_g6(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FLYING { Val::N(a.relay.n0() + 1.0) } else { Val::U }
}
//= 664266c1 ability:galvanize.onModifyType
pub fn galvanize_modify_type(b: &mut Battle, a: &Args) -> Val {
    super::a::normal_becomes(b, a, ty::ELECTRIC)
}
//= a4bd9ff1 ability:gluttony.onStart
//= 12a1a796 ability:gluttony.onDamage
/// `pokemon.abilityState.gluttony`.
pub fn gluttony_set(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).ability_state.d[0] = 1;
    Val::U
}
//= 9b7d3edb ability:gooey.onDamagingHit
pub fn gooey_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact_aloud(a.fx.m, a.source, a.target) {
        add!(b, "|-ability|{}|{}", b.nm(a.target), b.name(b.effect.e));
        b.boost(Boosts::of(&[(SPE, -1)]), a.source, a.target, Fx::NONE, true, false);
    }
    Val::U
}
//= aab8b461 ability:gorillatactics.onBeforeMove
pub fn gorillatactics_before_move(b: &mut Battle, a: &Args) -> Val {
    let (k, lock) = (b.m(a.fx.m), b.p(a.target).ability_state.mv);
    if k.z_or_max || k.id == mv::STRUGGLE || lock == 0 || lock == k.id {
        return Val::U;
    }
    if b.log.is_some() {
        let line = format!("|move|{}|{}", b.nm(a.target), b.name(a.fx.e));
        b.add_move(line);
    }
    b.attr_last_move("[still]");
    add!(b, "|-fail|{}", b.nm(a.target));
    Val::F
}
//= e0812318 ability:gorillatactics.onDisableMove
pub fn gorillatactics_disable_move(b: &mut Battle, a: &Args) -> Val {
    let lock = b.p(a.target).ability_state.mv;
    if lock != 0 && !b.has_vol(a.target, cn::DYNAMAX) {
        disable_others(b, a.target, lock, Fx::of(b.st().source_effect));
    }
    Val::U
}
//= 62a982fe ability:gorillatactics.onModifyAtk
pub fn gorillatactics_modify_atk(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::DYNAMAX) { Val::U } else { b.chain_modify(1.5, 1.0) }
}
//= 0991dde1 ability:gorillatactics.onModifyMove
pub fn gorillatactics_modify_move(b: &mut Battle, a: &Args) -> Val {
    let (z, id) = (b.m(a.fx.m).z_or_max, b.m(a.fx.m).id);
    if b.p(a.target).ability_state.mv == 0 && !z && id != mv::STRUGGLE {
        b.pm(a.target).ability_state.mv = id;
    }
    Val::U
}
//= 70684257 ability:gorillatactics.onStart
//= 938fd291 ability:gorillatactics.onEnd
/// `pokemon.abilityState.choiceLock` is `mv`.
pub fn gorillatactics_unlock(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).ability_state.mv = 0;
    Val::U
}
//= 32e0b473 ability:grasspelt.onModifyDef
pub fn grasspelt_modify_def(b: &mut Battle, _: &Args) -> Val {
    if b.is_terrain(cn::GRASSYTERRAIN) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= b725bb21 ability:grassysurge.onStart
pub fn grassysurge_start(b: &mut Battle, _: &Args) -> Val {
    b.set_terrain(cn::GRASSYTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= 0760b85c ability:grimneigh.onSourceAfterFaint
pub fn grimneigh_after_faint(b: &mut Battle, a: &Args) -> Val {
    if b.is_move(a.fx) {
        b.boost(Boosts::of(&[(SPA, a.relay.n0() as i8)]), a.source, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= b88989fd ability:gulpmissile.onDamagingHit
pub fn gulpmissile_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, s) = (a.target, a.source);
    if b.p(s).hp == 0 || !b.p(s).is_active || b.is_semi_invulnerable(t) {
        return Val::U;
    }
    let id = b.p(t).species;
    if matches!(id, sp::CRAMORANTGULPING | sp::CRAMORANTGORGING) {
        b.damage(b.base_maxhp(s) / 4.0, s, t, Fx::NONE);
        if id == sp::CRAMORANTGULPING {
            b.boost(Boosts::of(&[(DEF, -1)]), s, t, Fx::NONE, true, false);
        } else {
            b.try_set_status(s, cn::PAR, t, a.fx);
        }
        b.forme_change(t, sp::CRAMORANT, a.fx, false, "");
    }
    Val::U
}
//= 539715c9 ability:gulpmissile.onSourceTryPrimaryHit
pub fn gulpmissile_try_hit(b: &mut Battle, a: &Args) -> Val {
    let s = a.source;
    if a.fx.e == Eff::mv(mv::SURF) && b.has_ability(s, ab::GULPMISSILE) && b.p(s).species == sp::CRAMORANT {
        let to = if b.p(s).hp <= b.p(s).maxhp / 2 { sp::CRAMORANTGORGING } else { sp::CRAMORANTGULPING };
        b.forme_change(s, to, a.fx, false, "");
    }
    Val::U
}
//= 7b100e5b ability:guts.onModifyAtk
pub fn guts_modify_atk(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 945aa79f ability:goodasgold.onTryHit
pub fn goodasgold_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) != Cat::Status || a.target == a.source {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] ability: Good as Gold", b.nm(a.target));
    Val::Null
}
//= bc7f9c9c ability:guarddog.onDragOut
pub fn guarddog_drag_out(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|ability: Guard Dog", b.nm(a.target));
    Val::Null
}
//= d5ad7422 ability:guarddog.onTryBoost
pub fn guarddog_try_boost(b: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    if a.fx.e != Eff::ab(ab::INTIMIDATE) || x.get(ATK).unwrap_or(0) == 0 {
        return Val::U;
    }
    x.delete(ATK);
    b.boost(Boosts::of(&[(ATK, 1)]), a.target, a.target, Fx::NONE, false, true);
    Val::B(x)
}
