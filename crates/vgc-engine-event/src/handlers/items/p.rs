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
