//! Handlers on items, and on their conditions: P.

use super::super::prelude::*;

//= 94f90ccc item:pechaberry.onUpdate
pub fn pechaberry_update(b: &mut Battle, a: &Args) -> Val {
    eat_for_status(b, a, &[cn::PSN, cn::TOX])
}
//= 7d03acfc item:pechaberry.onEat
pub fn pechaberry_eat(b: &mut Battle, a: &Args) -> Val {
    cure_of_status(b, a, &[cn::PSN, cn::TOX])
}
//= 474792a0 item:persimberry.onUpdate
pub fn persimberry_update(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::CONFUSION) {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
//= 2ffcdd8a item:persimberry.onEat
pub fn persimberry_eat(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::CONFUSION);
    Val::U
}
//= 83ace742 item:passhoberry.onSourceModifyDamage
pub fn passhoberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::WATER)
}
//= 8e8c672c item:payapaberry.onSourceModifyDamage
pub fn payapaberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::PSYCHIC)
}
//= f80a9991 item:poisonbarb.onBasePower item:toxicplate.onBasePower
pub fn poisonbarb_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::POISON)
}
//= c863a0c7 item:poisongem.onSourceTryPrimaryHit
pub fn poisongem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::POISON)
}
//= ac161268 item:psychicgem.onSourceTryPrimaryHit
pub fn psychicgem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::PSYCHIC)
}
//= 96af3034 item:poisonbarb.onModifyAtk
pub fn poisonbarb_modify_atk(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::POISON)
}
//= a44c1da8 item:petayaberry.onEat
pub fn petayaberry_eat(b: &mut Battle, _: &Args) -> Val {
    raise(b, SPA)
}
//= 1a674760 item:pinkbow.onBasePower item:polkadotbow.onBasePower
pub fn pinkbow_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::NORMAL { Val::N(a.relay.n0() * 1.1) } else { Val::U }
}
//= 6018f6f0 item:powerherb.onChargeMove
/// `onChargeMove(pokemon, target, move)`
pub fn powerherb_charge_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if !b.use_item(p, NONE, Fx::NONE) {
        return Val::U;
    }
    b.attr_last_move("[still]");
    if b.log.is_some() {
        let line = format!("|-anim|{}|{}|{}", b.nm(p), b.name(a.fx.e), b.nm(a.source));
        b.add_move(line);
    }
    Val::F
}
//= 9aa3c0ca item:psychicseed.onStart
pub fn psychicseed_start(b: &mut Battle, a: &Args) -> Val {
    seed_start(b, a, cn::PSYCHICTERRAIN)
}
//= 6477ca5e item:psychicseed.onTerrainChange
pub fn psychicseed_terrain_change(b: &mut Battle, a: &Args) -> Val {
    seed_terrain_change(b, a, cn::PSYCHICTERRAIN)
}
//= 3b841e68 item:punchingglove.onBasePower
pub fn punchingglove_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PUNCH) { b.chain_modify(4506.0, 4096.0) } else { Val::U }
}
//= 1b97b105 item:punchingglove.onModifyMove
pub fn punchingglove_modify_move(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PUNCH) {
        b.mm(a.fx.m).flags &= !mf::CONTACT;
    }
    Val::U
}
