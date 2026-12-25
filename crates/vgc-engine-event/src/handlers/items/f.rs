//! Handlers on items, and on their conditions: F.

use super::super::prelude::*;

//= 6725ae92 item:focussash.onDamage
pub fn focussash_damage(b: &mut Battle, a: &Args) -> Val {
    if would_ko(b, a) && b.use_item(a.target, NONE, Fx::NONE) { Val::N(b.p(a.target).hp as f64 - 1.0) } else { Val::U }
}
//= 04632d56 item:flameorb.onResidual
pub fn flameorb_residual(b: &mut Battle, a: &Args) -> Val {
    b.try_set_status(a.target, cn::BRN, a.target, Fx::NONE);
    Val::U
}
//= 51dfaee5 item:focussash.onTryHit
pub fn focussash_try_hit(b: &mut Battle, a: &Args) -> Val {
    if a.target != a.source && b.p(a.target).hp == b.p(a.target).maxhp {
        b.add_volatile(a.target, cn::FOCUSSASH, NONE, Fx::NONE);
    }
    Val::U
}
//= 18b8f814 condition:focussash.onDamage
/// `d[0]`: activated.
pub fn focussash_damage_g4(b: &mut Battle, a: &Args) -> Val {
    let hp = b.p(a.target).hp as f64;
    if b.is_move(a.fx) && a.relay.n0() >= hp {
        b.stm().d[0] = 1;
        return Val::N(hp - 1.0);
    }
    Val::U
}
//= 4461e5ad condition:focussash.onAfterMoveSecondary
pub fn focussash_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] != 0 {
        b.use_item(a.target, NONE, Fx::NONE);
    }
    b.remove_volatile(a.target, cn::FOCUSSASH);
    Val::U
}

//= eea3077c item:focusband.onDamage
pub fn focusband_damage_g2(b: &mut Battle, a: &Args) -> Val {
    let hp = b.p(a.target).hp as f64;
    if b.random_chance(30.0, 256) && a.relay.n0() >= hp && b.is_move(a.fx) {
        add!(b, "|-activate|{}|item: Focus Band", b.nm(a.target));
        return Val::N(hp - 1.0);
    }
    Val::U
}
//= a42a3338 item:fairyfeather.onBasePower item:pixieplate.onBasePower
pub fn fairyfeather_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::FAIRY)
}
//= 5c15da97 item:fairygem.onSourceTryPrimaryHit
pub fn fairygem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::FAIRY)
}
//= fadb5825 item:fightinggem.onSourceTryPrimaryHit
pub fn fightinggem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::FIGHTING)
}
//= 9aaa6e08 item:firegem.onSourceTryPrimaryHit
pub fn firegem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PLEDGECOMBO) { Val::U } else { use_gem(b, a, ty::FIRE) }
}
//= 0cddd808 item:flyinggem.onSourceTryPrimaryHit
pub fn flyinggem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::FLYING)
}
//= dc7e0375 item:focusband.onDamage
pub fn focusband_damage(b: &mut Battle, a: &Args) -> Val {
    let hp = b.p(a.target).hp as f64;
    if b.random_chance(1.0, 10) && a.relay.n0() >= hp && b.is_move(a.fx) {
        add!(b, "|-activate|{}|item: Focus Band", b.nm(a.target));
        return Val::N(hp - 1.0);
    }
    Val::U
}
//= 52b15d3c item:figyberry.onEat
pub fn figyberry_eat(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 3.0, ATK)
}
//= 0ec7deb0 item:figyberry.onEat
pub fn figyberry_eat_g7(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 2.0, ATK)
}
//= bf1a7f58 item:figyberry.onEat
pub fn figyberry_eat_g6(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 8.0, ATK)
}
//= 1e841972 item:floettite.onTakeItem +3
pub fn floettite_take_item(b: &mut Battle, a: &Args) -> Val {
    let (i, s) = (a.relay, b.p(a.target).base_species);
    let Val::E(i) = i else { return Val::T };
    Val::b(!b.dex.items[i.id() as usize].mega.iter().any(|x| x.0 == s || x.1 == s))
}
