//! Handlers on items, and on their conditions: E.

use super::super::prelude::*;

//= 8e52039d item:enigmaberry.onTryEatItem
/// `onTryEatItem(item, pokemon)`
pub fn sitrusberry_try_eat(b: &mut Battle, a: &Args) -> Val {
    let x = b.base_maxhp(a.target) / 4.0;
    if b.run_event(ev::TRY_HEAL, a.target, NONE, b.effect, Val::N(x)).truthy() { Val::U } else { Val::F }
}
//= 37db1e30 item:expertbelt.onModifyDamage
pub fn expertbelt_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.hit_data(a, a.source).type_mod > 0 { b.chain_modify(4915.0, 4096.0) } else { Val::U }
}
//= 417e801b item:earthplate.onBasePower
pub fn earthplate_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::GROUND)
}
//= 50a944bd item:electricgem.onSourceTryPrimaryHit
pub fn electricgem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PLEDGECOMBO) { Val::U } else { use_gem(b, a, ty::ELECTRIC) }
}
//= 8f03c1b3 item:enigmaberry.onHit
pub fn enigmaberry_hit(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    if a.fx.m != NOMV && b.hit_data(a, t).type_mod > 0 && b.eat_item(t, false, NONE, Fx::NONE) {
        b.heal_t(b.base_maxhp(t) / 4.0);
    }
    Val::U
}
//= 6f14e220 item:eviolite.onModifyDef
//= b43207df item:eviolite.onModifySpD
pub fn eviolite_modify_defenses(b: &mut Battle, a: &Args) -> Val {
    if b.dex.species[b.p(a.target).base_species as usize].nfe { b.chain_modify(1.5, 1.0) } else { Val::U }
}
