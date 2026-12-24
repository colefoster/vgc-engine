//! Handlers on items, and on their conditions: S.

use super::super::prelude::*;
use crate::ids::sp;

//= 8de95f03 item:sitrusberry.onEat
pub fn sitrusberry_eat(b: &mut Battle, a: &Args) -> Val {
    b.heal_t(b.base_maxhp(a.target) / 4.0);
    Val::U
}
//= ba022485 item:shucaberry.onSourceModifyDamage
/// `onSourceModifyDamage(damage, source, target, move)`: `a.target` attacks, `a.source` holds the berry.
pub fn shucaberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    if b.mt(a) != ty::GROUND || b.hit_data(a, t).type_mod <= 0 {
        return Val::U;
    }
    let k = b.m(a.fx.m);
    if b.has_vol(t, cn::SUBSTITUTE) && !k.flag(mf::BYPASSSUB) && !(k.infiltrates && b.gen_ >= 6) {
        return Val::U;
    }
    if !b.eat_item(t, false, NONE, Fx::NONE) {
        return Val::U;
    }
    add!(b, "|-enditem|{}|{}|[weaken]", b.nm(t), b.name(b.effect.e));
    b.chain_modify(0.5, 1.0)
}
//= 32005b2d item:stickybarb.onResidual
pub fn eighth_residual(b: &mut Battle, a: &Args) -> Val {
    b.dmg(b.base_maxhp(a.target) / 8.0);
    Val::U
}

//= 8035ebe5 item:stick.onModifyCritRatio
pub fn stick_modify_crit_ratio_g2(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species == sp::FARFETCHD { Val::N(3.0) } else { Val::U }
}
//= a8f91dd6 item:seaincense.onBasePower
pub fn seaincense_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::WATER)
}
//= 9f539d50 item:sharpbeak.onBasePower
pub fn sharpbeak_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::FLYING)
}
//= 15695095 item:silkscarf.onBasePower
pub fn silkscarf_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::NORMAL)
}
//= 6300e827 item:skyplate.onBasePower
pub fn skyplate_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::FLYING)
}
//= 498aefda item:softsand.onBasePower
pub fn softsand_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::GROUND)
}
//= 99f94c28 item:spelltag.onBasePower item:spookyplate.onBasePower
pub fn spelltag_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::GHOST)
}
//= 3ffa40a7 item:steelgem.onSourceTryPrimaryHit
pub fn steelgem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::STEEL)
}
//= e7eba665 item:sharpbeak.onModifyAtk
pub fn sharpbeak_modify_atk(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::FLYING)
}
//= 18e506c8 item:silkscarf.onModifyAtk
pub fn silkscarf_modify_atk(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::NORMAL)
}
//= ff615e45 item:silverpowder.onModifyAtk
pub fn silverpowder_modify_atk(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::BUG)
}
//= c4d54ff8 item:softsand.onModifyAtk
pub fn softsand_modify_atk(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::GROUND)
}
//= 966c497e item:spelltag.onModifyAtk
pub fn spelltag_modify_atk(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::GHOST)
}
//= b5a37f3e item:salacberry.onEat
pub fn salacberry_eat(b: &mut Battle, _: &Args) -> Val {
    raise(b, SPE)
}
//= 515e1c4c item:seaincense.onModifySpA
pub fn seaincense_modify_spa(b: &mut Battle, a: &Args) -> Val {
    if a.fx.m != NOMV && b.mt(a) == ty::WATER { b.chain_modify(1.05, 1.0) } else { Val::U }
}
//= cb7cfc82 item:souldew.onBasePower
pub fn souldew_base_power(b: &mut Battle, a: &Args) -> Val {
    if a.fx.m != NOMV && matches!(base_num(b, a.target), 380 | 381) { orb_power(b, a, [ty::PSYCHIC, ty::DRAGON]) } else { Val::U }
}
//= 53eea474 item:souldew.onModifySpA
//= b6931479 item:souldew.onModifySpD
pub fn souldew_modify_special(b: &mut Battle, a: &Args) -> Val {
    if matches!(base_num(b, a.target), 380 | 381) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= ac62919e item:starfberry.onEat
pub fn starfberry_eat(b: &mut Battle, a: &Args) -> Val {
    let (mut l, mut n) = ([ATK; 5], 0);
    for s in [ATK, DEF, SPA, SPD, SPE] {
        if b.p(a.target).boosts[s] < 6 {
            l[n] = s;
            n += 1;
        }
    }
    if n > 0 {
        let s = l[b.prng.random(n as u32) as usize];
        b.boost(Boosts::of(&[(s, 2)]), NONE, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 405bb0dd item:stick.onModifyCritRatio
pub fn stick_modify_crit_ratio(b: &mut Battle, a: &Args) -> Val {
    if b.base_base(a.target) == sp::FARFETCHD { Val::N(a.relay.n0() + 2.0) } else { Val::U }
}
//= b29d00e9 item:stick.onModifyCritRatio
pub fn stick_modify_crit_ratio_g4(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species == sp::FARFETCHD { Val::N(a.relay.n0() + 2.0) } else { Val::U }
}
