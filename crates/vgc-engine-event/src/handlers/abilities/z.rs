//! Handlers on abilities, and on their conditions: Z.

use super::super::prelude::*;
use crate::ids::sp;
//= 456018ae ability:zenmode.onResidual
pub fn zenmode_residual(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.base_base(p) != sp::DARMANITAN || b.p(p).transformed {
        return Val::U;
    }
    let (zen, low) = (matches!(b.p(p).species, sp::DARMANITANZEN | sp::DARMANITANGALARZEN), b.p(p).hp as u32 * 2 <= b.p(p).maxhp as u32);
    if low != zen {
        b.add_volatile(p, cn::ZENMODE, NONE, Fx::NONE);
        if zen {
            b.remove_volatile(p, cn::ZENMODE);
        }
    }
    Val::U
}
//= 799c9430 ability:zenmode.onEnd
pub fn zenmode_ability_end(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if !b.has_vol(p, cn::ZENMODE) || b.p(p).hp == 0 {
        return Val::U;
    }
    b.pm(p).transformed = false;
    b.delete_vol(p, cn::ZENMODE);
    let d = b.species(p);
    if d.base_id == sp::DARMANITAN && d.battle_only != 0 {
        b.forme_change(p, d.battle_only, b.effect, false, "[silent]");
    }
    Val::U
}
//= 6c7abd77 condition:zenmode.onStart
pub fn zenmode_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let to = if b.species(p).eff.name.contains("Galar") { sp::DARMANITANGALARZEN } else { sp::DARMANITANZEN };
    if b.p(p).species != to {
        b.forme_change(p, to, Fx::NONE, false, "");
    }
    Val::U
}
//= 9560dba1 condition:zenmode.onEnd
pub fn zenmode_end(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if matches!(b.p(p).species, sp::DARMANITANZEN | sp::DARMANITANGALARZEN) {
        b.forme_change(p, b.species(p).battle_only, Fx::NONE, false, "");
    }
    Val::U
}
