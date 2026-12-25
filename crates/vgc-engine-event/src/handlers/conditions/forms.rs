//! Handlers on species with rules of their own, and Dynamax.

use super::super::prelude::*;
use crate::ids::sp;
//= 6775125b condition:dynamax.onStart
/// `d[0]`: turns.
pub fn dynamax_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    b.stm().d[0] = 3;
    b.remove_volatile(p, cn::MINIMIZE);
    b.remove_volatile(p, cn::SUBSTITUTE);
    if b.has_vol(p, cn::TORMENT) {
        b.delete_vol(p, cn::TORMENT);
        add!(b, "|-end|{}|Torment|[silent]", b.nm(p));
    }
    if matches!(b.p(p).species, sp::CRAMORANTGULPING | sp::CRAMORANTGORGING) && !b.p(p).transformed {
        b.forme_change(p, sp::CRAMORANT, Fx::NONE, false, "");
    }
    add!(b, "|-start|{}|Dynamax|{}", b.nm(p), if b.p(p).gigantamax { "Gmax" } else { "" });
    if b.p(p).base_species == sp::SHEDINJA {
        return Val::U;
    }
    let ratio = 1.5 + b.p(p).dynamax_level as f64 * 0.05;
    let k = b.pm(p);
    k.maxhp = (k.maxhp as f64 * ratio).floor() as u16;
    k.hp = (k.hp as f64 * ratio).floor() as u16;
    b.add_hp("|-heal", p, "|[silent]");
    Val::U
}
//= e63b89bb condition:dynamax.onBeforeSwitchOut
pub fn dynamax_before_switch_out(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::DYNAMAX);
    Val::U
}
//= 7ad21347 condition:dynamax.onSourceModifyDamage
pub fn dynamax_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.m(a.fx.m).id, mv::BEHEMOTHBASH | mv::BEHEMOTHBLADE | mv::DYNAMAXCANNON) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 6d25f7e5 condition:dynamax.onDragOut
pub fn dynamax_drag_out(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-block|{}|Dynamax", b.nm(a.target));
    Val::Null
}
//= f679793e condition:dynamax.onResidual
pub fn dynamax_residual(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] -= 1;
    Val::U
}
//= e75c9373 condition:dynamax.onEnd
pub fn dynamax_end(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    add!(b, "|-end|{}|Dynamax", b.nm(p));
    if b.p(p).base_species == sp::SHEDINJA {
        return Val::U;
    }
    let hp = b.undynamaxed_hp(p);
    let k = b.pm(p);
    k.hp = hp;
    k.maxhp = k.base_maxhp;
    b.add_hp("|-heal", p, "|[silent]");
    Val::U
}
//= bafd25c2 condition:arceus.onType
pub fn arceus_type(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.transformed || (k.ability != ab::MULTITYPE && b.gen_ >= 8) {
        return a.relay;
    }
    let t = if k.ability == ab::MULTITYPE { b.dex.items[k.item as usize].plate } else { 0 };
    Val::Ty(Types::of(&[if t == 0 { ty::NORMAL } else { t }]))
}
//= 81064efd condition:silvally.onType
pub fn silvally_type(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.transformed || (k.ability != ab::RKSSYSTEM && b.gen_ >= 8) {
        return a.relay;
    }
    let t = if k.ability == ab::RKSSYSTEM { b.dex.items[k.item as usize].memory } else { 0 };
    Val::Ty(Types::of(&[if t == 0 { ty::NORMAL } else { t }]))
}
//= 06827b83 condition:arceus.onBeforeSwitchIn
pub fn arceus_before_switch_in_g4(b: &mut Battle, a: &Args) -> Val {
    b.set_type(a.target, Types::of(&[ty::NORMAL]), false);
    Val::U
}
//= 853ea182 condition:arceus.onSwitchIn
pub fn arceus_switch_in_g4(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.ability == ab::MULTITYPE {
        let to = crate::pokemon::arceus(b.dex.items[k.item as usize].plate);
        if k.species != to {
            b.forme_change(a.target, to, Fx::NONE, false, "");
        }
    }
    Val::U
}
/// Zacian and Zamazenta with their items: the forme, its ability, and Iron Head's replacement.
fn crowned(b: &mut Battle, a: &Args, item: u16, to: u16, by: u16) -> Val {
    let p = a.target;
    if b.p(p).item != item {
        return Val::U;
    }
    b.set_species(p, to, false);
    b.pm(p).base_species = to;
    b.touch_poke(p);
    b.set_ability(p, b.dex.species[to as usize].abilities[0], NONE, Fx::NONE, true, false);
    let (pp, tg) = (b.full_pp(by), Some(b.md(by).tg));
    let k = b.pm(p);
    k.base_ability = k.ability;
    let n = k.n_base_slots as usize;
    if let Some(s) = k.base_slots[..n].iter_mut().find(|s| s.id == mv::IRONHEAD) {
        *s = MoveSlot { id: by, pp, maxpp: pp, tg, ..Default::default() };
    }
    Val::U
}
//= f7f39bf6 condition:zacian.onBattleStart
pub fn zacian_battle_start(b: &mut Battle, a: &Args) -> Val {
    crowned(b, a, it::RUSTEDSWORD, sp::ZACIANCROWNED, mv::BEHEMOTHBLADE)
}
//= 1fdc9e63 condition:zamazenta.onBattleStart
pub fn zamazenta_battle_start(b: &mut Battle, a: &Args) -> Val {
    crowned(b, a, it::RUSTEDSHIELD, sp::ZAMAZENTACROWNED, mv::BEHEMOTHBASH)
}
