//! Handlers on abilities, and on their conditions: G.

use super::super::prelude::*;
use crate::ids::sp;

//= 7b100e5b ability:guts.onModifyAtk
pub fn guts_modify_atk(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= a4bd9ff1 ability:gluttony.onStart
//= 12a1a796 ability:gluttony.onDamage
/// `pokemon.abilityState.gluttony`.
pub fn gluttony_set(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).ability_state.d[0] = 1;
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
