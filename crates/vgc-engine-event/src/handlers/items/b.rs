//! Handlers on items, and on their conditions: B.

use super::super::prelude::*;
use crate::ids::sp;

//= 9d1cca24 item:blacksludge.onResidual
pub fn blacksludge_residual(b: &mut Battle, a: &Args) -> Val {
    let hp = b.base_maxhp(a.target);
    if b.has_type(a.target, ty::POISON) {
        b.heal_t(hp / 16.0);
    } else {
        b.dmg(hp / 8.0);
    }
    Val::U
}
//= e8c92691 item:babiriberry.onEat
pub fn eat_nothing(_: &mut Battle, _: &Args) -> Val {
    Val::U
}

//= 3e32c81d item:berry.onResidual
pub fn berry_residual(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if (k.hp as f64) < k.maxhp as f64 / 2.0 {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
//= dcad3c82 item:berryjuice.onResidual
pub fn berryjuice_residual_g2(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if (k.hp as f64) < k.maxhp as f64 / 2.0
        && b.run_event(ev::TRY_HEAL, a.target, NONE, b.effect, Val::N(20.0)).truthy()
        && b.use_item(a.target, NONE, Fx::NONE)
    {
        b.heal_t(20.0);
    }
    Val::U
}
//= fbef6268 item:berserkgene.onUpdate
pub fn berserkgene_update(b: &mut Battle, a: &Args) -> Val {
    if b.use_item(a.target, NONE, Fx::NONE) {
        b.add_volatile(a.target, cn::CONFUSION, NONE, Fx::NONE);
    }
    Val::U
}
//= 7c72bab0 item:blackbelt.onModifyDamage
//= 1ec4a81f item:blackglasses.onModifyDamage
//= 7c7494ff item:charcoal.onModifyDamage
//= f4eb3118 item:dragonscale.onModifyDamage
//= 67691fe9 item:hardstone.onModifyDamage
//= 8c61f729 item:magnet.onModifyDamage
//= 44c297ff item:metalcoat.onModifyDamage
//= 62868652 item:miracleseed.onModifyDamage
//= 3c84b636 item:mysticwater.onModifyDamage
//= 5f9453ab item:nevermeltice.onModifyDamage
//= b2f35262 item:poisonbarb.onModifyDamage
//= 73ee89d5 item:sharpbeak.onModifyDamage
//= f1856e01 item:silverpowder.onModifyDamage
//= 83307b78 item:softsand.onModifyDamage
//= d0d763b4 item:spelltag.onModifyDamage
//= bed92a3a item:twistedspoon.onModifyDamage
//= c9d683c8 item:pinkbow.onModifyDamage
/// The items that raise one type's damage by 10%.
pub fn type_item_modify_damage_g2(b: &mut Battle, a: &Args) -> Val {
    let t = match b.effect.e.id() {
        it::BLACKBELT => ty::FIGHTING,
        it::BLACKGLASSES => ty::DARK,
        it::CHARCOAL => ty::FIRE,
        it::DRAGONSCALE => ty::DRAGON,
        it::HARDSTONE => ty::ROCK,
        it::MAGNET => ty::ELECTRIC,
        it::METALCOAT => ty::STEEL,
        it::MIRACLESEED => ty::GRASS,
        it::MYSTICWATER => ty::WATER,
        it::NEVERMELTICE => ty::ICE,
        it::POISONBARB => ty::POISON,
        it::SHARPBEAK => ty::FLYING,
        it::SILVERPOWDER => ty::BUG,
        it::SOFTSAND => ty::GROUND,
        it::SPELLTAG => ty::GHOST,
        it::TWISTEDSPOON => ty::PSYCHIC,
        it::PINKBOW | it::POLKADOTBOW => ty::NORMAL,
        _ => {
            b.stop("not ported: item.onModifyDamage (gen 2) of an item not in the list");
            return Val::U;
        }
    };
    if b.mt(a) == t { Val::N(a.relay.n0() * 1.1) } else { Val::U }
}
//= ff392fa0 item:brightpowder.onModifyAccuracy
pub fn brightpowder_modify_accuracy_g2(_: &mut Battle, a: &Args) -> Val {
    if let Val::N(x) = a.relay { Val::N(x - 20.0) } else { Val::U }
}
//= 91743acf item:blueorb.onSwitchIn
pub fn blueorb_switch_in(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.is_active && k.base_species == sp::KYOGRE && !k.transformed {
        b.forme_change(a.target, sp::KYOGREPRIMAL, b.effect, true, "");
    }
    Val::U
}
//= a6eb2ac7 item:blueorb.onTakeItem
pub fn blueorb_take_item(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.base_base(a.target) != sp::KYOGRE)
}
