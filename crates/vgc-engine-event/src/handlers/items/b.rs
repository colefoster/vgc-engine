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
