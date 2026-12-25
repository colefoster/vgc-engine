//! Handlers on items, and on their conditions: B.

use super::super::prelude::*;
use crate::ids::sp;

//= e8c92691 item:babiriberry.onEat
pub fn eat_nothing(_: &mut Battle, _: &Args) -> Val {
    Val::U
}
//= 25a183f1 item:babiriberry.onSourceModifyDamage
pub fn babiriberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::STEEL)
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
//= 49760cb7 item:berryjuice.onUpdate
//= 59e2e49f item:berryjuice.onResidual
pub fn berryjuice_update(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.hp as f64 <= k.maxhp as f64 / 2.0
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
//= 54a7608b item:bigroot.onTryHeal
/// `onTryHeal(damage, target, source, effect)`
pub fn bigroot_try_heal(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.fx.e.slug(), "drain" | "leechseed" | "ingrain" | "aquaring" | "strengthsap") { b.chain_modify(5324.0, 4096.0) } else { Val::U }
}
//= 0b843de8 item:bigroot.onTryHeal
pub fn bigroot_try_heal_g4(_: &mut Battle, a: &Args) -> Val {
    if matches!(a.fx.e.slug(), "drain" | "leechseed" | "ingrain" | "aquaring") { Val::N((a.relay.n0() * 1.3).floor()) } else { Val::U }
}
//= f9f6929f item:blackbelt.onBasePower
pub fn blackbelt_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::FIGHTING)
}
//= 76f75fcd item:blackbelt.onModifyAtk
pub fn blackbelt_modify_atk(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::FIGHTING)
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
//= d2f3dfe7 item:blackglasses.onBasePower
pub fn blackglasses_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::DARK)
}
//= 6858b9a5 item:blackglasses.onModifySpA
pub fn blackglasses_modify_spa(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::DARK)
}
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
//= ac7d4868 item:brightpowder.onModifyAccuracy
pub fn brightpowder_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) { b.chain_modify(3686.0, 4096.0) } else { Val::U }
}
//= 69d6b6b8 item:brightpowder.onModifyAccuracy
pub fn brightpowder_modify_accuracy_g4(_: &mut Battle, a: &Args) -> Val {
    if let Val::N(x) = a.relay { Val::N(x * 0.9) } else { Val::U }
}
//= ff392fa0 item:brightpowder.onModifyAccuracy
pub fn brightpowder_modify_accuracy_g2(_: &mut Battle, a: &Args) -> Val {
    if let Val::N(x) = a.relay { Val::N(x - 20.0) } else { Val::U }
}
//= b1cdea3f item:buggem.onSourceTryPrimaryHit
pub fn buggem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::BUG)
}
//= 832ef03e item:bugmemory.onTakeItem
pub fn memory_take(b: &mut Battle, a: &Args) -> Val {
    bound_to(b, a, 773)
}
//= 181cf14d item:burndrive.onTakeItem
pub fn drive_take(b: &mut Battle, a: &Args) -> Val {
    bound_to(b, a, 649)
}
//= 4f2ea661 item:boosterenergy.onStart
pub fn boosterenergy_start(b: &mut Battle, a: &Args) -> Val {
    b.stm().started = true;
    boosterenergy_update(b, a)
}
//= c28b7778 item:boosterenergy.onUpdate
pub fn boosterenergy_update(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if !b.st().started || b.p(p).transformed {
        return Val::U;
    }
    if b.has_ability(p, ab::PROTOSYNTHESIS) && b.effective_weather() != cn::SUNNYDAY && b.use_item(p, NONE, Fx::NONE) {
        b.add_volatile(p, cn::PROTOSYNTHESIS, NONE, Fx::NONE);
    }
    if b.has_ability(p, ab::QUARKDRIVE) && !b.is_terrain(cn::ELECTRICTERRAIN) && b.use_item(p, NONE, Fx::NONE) {
        b.add_volatile(p, cn::QUARKDRIVE, NONE, Fx::NONE);
    }
    Val::U
}
//= c4aae928 item:boosterenergy.onTakeItem
/// `baseSpecies.tags.includes('Paradox')` (data/pokedex.ts).
pub fn boosterenergy_take_item(b: &mut Battle, a: &Args) -> Val {
    const PARADOX: [u16; 16] = [
        sp::GREATTUSK, sp::SCREAMTAIL, sp::BRUTEBONNET, sp::FLUTTERMANE, sp::SLITHERWING, sp::SANDYSHOCKS, sp::IRONTREADS, sp::IRONBUNDLE,
        sp::IRONHANDS, sp::IRONJUGULIS, sp::IRONMOTH, sp::IRONTHORNS, sp::ROARINGMOON, sp::IRONVALIANT, sp::WALKINGWAKE, sp::IRONLEAVES,
    ];
    Val::b(!is_poke(a.target) || !PARADOX.contains(&b.p(a.target).base_species))
}
