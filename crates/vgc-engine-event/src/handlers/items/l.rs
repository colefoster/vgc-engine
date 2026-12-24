//! Handlers on items, and on their conditions: L.

use super::super::prelude::*;
use crate::ids::sp;

//= e7b9fde3 item:lifeorb.onModifyDamage
pub fn lifeorb_modify_damage(b: &mut Battle, _: &Args) -> Val {
    b.chain_modify(5324.0, 4096.0)
}
//= 7c1032c8 item:lifeorb.onAfterMoveSecondarySelf
pub fn lifeorb_after_move_secondary_self(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    // Future Sight passes the item for the move: it has no category and no `ohko`.
    let fits = a.fx.m == NOMV || (b.mc(a) != Cat::Status && !b.m(a.fx.m).is(mp::OHKO));
    if p != a.source && !a.fx.is_none() && fits {
        b.damage(b.base_maxhp(p) / 10.0, p, p, Fx::of(Eff::it(it::LIFEORB)));
    }
    Val::U
}
//= a3c68e98 item:leftovers.onResidual
pub fn leftovers_residual(b: &mut Battle, a: &Args) -> Val {
    b.heal_t(b.base_maxhp(a.target) / 16.0);
    Val::U
}
//= f838344a item:lifeorb.onBasePower
pub fn lifeorb_base_power(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.source, cn::SUBSTITUTE) {
        b.add_volatile(a.target, cn::LIFEORB, NONE, Fx::NONE);
    }
    a.relay
}
//= 0589b190 item:lifeorb.onModifyDamagePhase2
pub fn lifeorb_modify_damage_g4(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::FUTUREMOVE) { Val::U } else { Val::N(a.relay.n0() * 1.3) }
}
//= f7c940d7 item:lumberry.onAfterSetStatus
pub fn lumberry_after_set_status(b: &mut Battle, a: &Args) -> Val {
    b.eat_item(a.target, false, NONE, Fx::NONE);
    Val::U
}
//= 044ba2b7 item:lumberry.onUpdate
pub fn lumberry_update(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 || b.has_vol(a.target, cn::CONFUSION) {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
//= bf9e7876 item:lumberry.onEat
pub fn lumberry_eat(b: &mut Battle, a: &Args) -> Val {
    b.cure_status(a.target, false);
    b.remove_volatile(a.target, cn::CONFUSION);
    Val::U
}
//= 947de8a8 condition:lifeorb.onAfterMoveSecondarySelf
pub fn lifeorb_after_move_secondary_self_g4(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.has_vol(p, cn::LIFEORB) {
        b.damage(b.base_maxhp(p) / 10.0, p, p, Fx::of(Eff::it(it::LIFEORB)));
        b.remove_volatile(p, cn::LIFEORB);
    }
    Val::U
}

//= f7d8dc8b item:luckypunch.onModifyCritRatio
pub fn luckypunch_modify_crit_ratio_g2(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species == sp::CHANSEY { Val::N(3.0) } else { Val::U }
}
//= f34034ba item:lansatberry.onEat
pub fn lansatberry_eat(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::FOCUSENERGY, NONE, Fx::NONE);
    Val::U
}
//= 4ed06ca0 item:laxincense.onModifyAccuracy
pub fn laxincense_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) { b.chain_modify(3686.0, 4096.0) } else { Val::U }
}
//= 5ab410a5 item:laxincense.onModifyAccuracy
pub fn laxincense_modify_accuracy_g4(_: &mut Battle, a: &Args) -> Val {
    if let Val::N(x) = a.relay { Val::N(x * 0.9) } else { Val::U }
}
//= 1bc428a1 item:laxincense.onModifyAccuracy
pub fn laxincense_modify_accuracy_g3(_: &mut Battle, a: &Args) -> Val {
    if let Val::N(x) = a.relay { Val::N(x * 0.95) } else { Val::U }
}
//= de439f68 item:leek.onModifyCritRatio
pub fn leek_modify_crit_ratio(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.base_base(a.target), sp::FARFETCHD | sp::SIRFETCHD) { Val::N(a.relay.n0() + 2.0) } else { Val::U }
}
//= e2bbbf02 item:leppaberry.onUpdate
pub fn leppaberry_update(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.hp != 0 && k.slots().iter().any(|s| s.pp == 0) {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
//= d7bcaf49 item:leppaberry.onEat
pub fn leppaberry_eat(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let l = b.p(p).slots();
    let Some(i) = l.iter().position(|s| s.pp == 0).or_else(|| l.iter().position(|s| s.pp < s.maxpp)) else { return Val::U };
    let more = if b.has_ability(p, ab::RIPEN) { 20 } else { 10 };
    let k = b.pm(p);
    let s = &mut k.slots_mut()[i];
    s.pp = (s.pp + more).min(s.maxpp);
    let id = s.id;
    k.share_slot(i);
    add!(b, "|-activate|{}|item: Leppa Berry|{}|[consumed]", b.nm(p), b.slot_name(p, id));
    Val::U
}
//= 454a290f item:liechiberry.onEat
pub fn liechiberry_eat(b: &mut Battle, _: &Args) -> Val {
    raise(b, ATK)
}
//= ce8b2909 item:lifeorb.onAfterMoveSecondarySelf
pub fn lifeorb_after_move_secondary_self_g7(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    // Future Sight passes the item for the move: it has no category.
    let fits = !a.fx.is_none() && (a.fx.m == NOMV || b.mc(a) != Cat::Status);
    if p != a.source && fits && !b.p(p).force_switch_flag {
        b.damage(b.base_maxhp(p) / 10.0, p, p, Fx::of(Eff::it(it::LIFEORB)));
    }
    Val::U
}
//= 23abfc46 item:lightball.onModifyAtk
//= c3c21e6d item:lightball.onModifySpA
pub fn lightball_modify_attack(b: &mut Battle, a: &Args) -> Val {
    if b.base_base(a.target) == sp::PIKACHU { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 790d5368 item:lightball.onBasePower
//= fe753e3b item:lightball.onModifySpA
pub fn lightball_g4(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species == sp::PIKACHU { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 13dc0e7f item:luckypunch.onModifyCritRatio
pub fn luckypunch_modify_crit_ratio(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).base_species == sp::CHANSEY { Val::N(a.relay.n0() + 2.0) } else { Val::U }
}
//= 3ca1eec2 item:luckypunch.onModifyCritRatio
pub fn luckypunch_modify_crit_ratio_g4(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species == sp::CHANSEY { Val::N(a.relay.n0() + 2.0) } else { Val::U }
}
//= 18ac0194 item:lustrousglobe.onBasePower item:lustrousorb.onBasePower
pub fn lustrousorb_base_power(b: &mut Battle, a: &Args) -> Val {
    if base_num(b, a.target) == 484 { orb_power(b, a, [ty::WATER, ty::DRAGON]) } else { Val::U }
}
//= cec62f61 item:lustrousorb.onBasePower
pub fn lustrousorb_base_power_g4(b: &mut Battle, a: &Args) -> Val {
    let own = a.fx.m != NOMV && b.p(a.target).species == sp::PALKIA;
    if own && matches!(b.mt(a), ty::WATER | ty::DRAGON) { b.chain_modify(1.2, 1.0) } else { Val::U }
}
//= 40a88cef item:lustrousglobe.onTakeItem
pub fn lustrousglobe_take(b: &mut Battle, a: &Args) -> Val {
    bound_to(b, a, 484)
}
//= f02857f9 item:loadeddice.onModifyMove
pub fn loadeddice_modify_move(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).props &= !mp::MULTIACCURACY;
    Val::U
}
