//! Handlers on items, and on their conditions: A.

use super::super::prelude::*;
use crate::ids::sp;

//= e218b67c item:abomasite.onTakeItem
pub fn megastone_take_item(b: &mut Battle, a: &Args) -> Val {
    let Val::E(i) = a.relay else { return Val::U };
    let base = b.base_base(a.target);
    Val::b(!b.dex.items[i.id() as usize].mega.iter().any(|x| x.0 == base))
}
//= 2fc8d154 item:absorbbulb.onDamagingHit
pub fn absorbbulb_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    use_when_hit(b, a, ty::WATER)
}
//= bcd4003b item:adamantcrystal.onTakeItem
pub fn adamantcrystal_take(b: &mut Battle, a: &Args) -> Val {
    bound_to(b, a, 483)
}
//= 5584c064 item:adamantorb.onBasePower
pub fn adamantorb_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.dex.species[b.p(a.target).base_species as usize].num == 483 && matches!(b.mt(a), ty::STEEL | ty::DRAGON) {
        return b.chain_modify(4915.0, 4096.0);
    }
    Val::U
}
//= a7f67399 item:adamantorb.onBasePower
pub fn adamantorb_base_power_g4(b: &mut Battle, a: &Args) -> Val {
    if a.fx.m != NOMV && b.p(a.target).species == sp::DIALGA && matches!(b.mt(a), ty::STEEL | ty::DRAGON) {
        return b.chain_modify(1.2, 1.0);
    }
    Val::U
}
//= e3763208 item:adrenalineorb.onAfterBoost
/// `onAfterBoost(boost, target, source, effect)`
pub fn adrenalineorb_after_boost(b: &mut Battle, a: &Args) -> Val {
    let Val::B(boost) = a.relay else { return Val::U };
    if b.p(a.target).boosts[SPE] == 6 || boost.get(ATK) == Some(0) {
        return Val::U;
    }
    if a.fx.e == Eff::ab(ab::INTIMIDATE) {
        b.use_item(a.target, NONE, Fx::NONE);
    }
    Val::U
}
//= b7dc5013 item:aguavberry.onEat
pub fn aguavberry_eat(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 3.0, SPD)
}
//= f822d529 item:aguavberry.onEat
pub fn aguavberry_eat_g7(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 2.0, SPD)
}
//= 4291aac5 item:aguavberry.onEat
pub fn aguavberry_eat_g6(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 8.0, SPD)
}
//= a2e5fe1d item:aguavberry.onResidual
pub fn half_berry_residual(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.hp as f64 <= k.maxhp as f64 / 2.0 {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
//= b8a635e7 item:aguavberry.onTryEatItem
/// `onTryEatItem(item, pokemon)`
pub fn aguavberry_try_eat(b: &mut Battle, a: &Args) -> Val {
    let x = b.base_maxhp(a.target) / 3.0;
    if b.run_event(ev::TRY_HEAL, a.target, NONE, b.effect, Val::N(x)).truthy() { Val::U } else { Val::F }
}
//= f3b40aaa item:aguavberry.onUpdate
pub fn pinch_berry_update(b: &mut Battle, a: &Args) -> Val {
    if b.pinch_berry(a.target) {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
//= 97fc01d9 item:airballoon.onAfterSubDamage
pub fn airballoon_after_sub_damage(b: &mut Battle, a: &Args) -> Val {
    if b.is_move(a.fx) { pop(b, a.target) } else { Val::U }
}
//= c4394ff0 item:airballoon.onDamagingHit
pub fn airballoon_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    pop(b, a.target)
}
//= ecf49308 item:airballoon.onStart
pub fn airballoon_start(b: &mut Battle, a: &Args) -> Val {
    if !b.ignoring_item(a.target) && b.field.pseudo.get(cn::GRAVITY).is_none() {
        add!(b, "|-item|{}|Air Balloon", b.nm(a.target));
    }
    Val::U
}
fn pop(b: &mut Battle, p: P) -> Val {
    add!(b, "|-enditem|{}|Air Balloon", b.nm(p));
    let k = b.pm(p);
    k.item = 0;
    Battle::clear_state(&mut k.item_state);
    b.touch();
    b.run_event(ev::AFTER_USE_ITEM, p, NONE, Fx::NONE, Val::E(Eff::it(it::AIRBALLOON)));
    Val::U
}
//= f652cf63 item:apicotberry.onEat
pub fn apicotberry_eat(b: &mut Battle, _: &Args) -> Val {
    b.boost(Boosts::of(&[(SPD, 1)]), NONE, NONE, Fx::NONE, false, false);
    Val::U
}
//= 7b127fa9 item:apicotberry.onResidual
pub fn pinch_berry_residual(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.hp as f64 <= k.maxhp as f64 / 4.0 {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
//= 1eeab3b4 item:aspearberry.onEat
pub fn aspearberry_eat(b: &mut Battle, a: &Args) -> Val {
    cure_if(b, a, cn::FRZ)
}
//= dd34701a item:aspearberry.onUpdate
pub fn aspearberry_update(b: &mut Battle, a: &Args) -> Val {
    eat_for(b, a, cn::FRZ)
}
//= 9cb1439c item:assaultvest.onDisableMove
pub fn taunt_disable_move(b: &mut Battle, a: &Args) -> Val {
    for i in 0..b.p(a.target).slots().len() {
        let id = b.p(a.target).slots()[i].id;
        if taunted(b, id) {
            b.disable_move(a.target, id, false, Fx::NONE);
        }
    }
    Val::U
}
//= 7f4b7a58 item:assaultvest.onModifySpD
pub fn assaultvest_modify_spd(b: &mut Battle, _: &Args) -> Val {
    b.chain_modify(1.5, 1.0)
}
//= e8ab493b item:abilityshield.onSetAbility
pub fn abilityshield_set_ability(b: &mut Battle, a: &Args) -> Val {
    if b.et(a.fx.e) == Et::Ability && a.fx.e != Eff::ab(ab::TRACE) {
        add!(b, "|-ability|{}|{}", b.nm(a.source), b.name(a.fx.e));
    }
    add!(b, "|-block|{}|item: Ability Shield", b.nm(a.target));
    Val::Null
}
