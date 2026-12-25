//! Handlers on items, and on their conditions: C.

use super::super::prelude::*;
use crate::ids::sp;

//= 65f58808 item:cellbattery.onDamagingHit
pub fn cellbattery_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    use_when_hit(b, a, ty::ELECTRIC)
}
//= 104bbca0 item:charcoal.onBasePower
pub fn charcoal_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::FIRE)
}
//= 1e1c3d20 item:charcoal.onModifySpA
pub fn charcoal_modify_spa(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::FIRE)
}
//= 31f2c09b item:chartiberry.onSourceModifyDamage
pub fn chartiberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::ROCK)
}
//= eb6d747c item:cheriberry.onEat
pub fn cheriberry_eat(b: &mut Battle, a: &Args) -> Val {
    cure_if(b, a, cn::PAR)
}
//= b3c4b20a item:cheriberry.onUpdate
pub fn cheriberry_update(b: &mut Battle, a: &Args) -> Val {
    eat_for(b, a, cn::PAR)
}
//= b9dbe0c3 item:chestoberry.onEat
pub fn chestoberry_eat(b: &mut Battle, a: &Args) -> Val {
    cure_if(b, a, cn::SLP)
}
//= 20be1228 item:chestoberry.onUpdate
pub fn chestoberry_update(b: &mut Battle, a: &Args) -> Val {
    eat_for(b, a, cn::SLP)
}
//= c8ff615d item:chilanberry.onSourceModifyDamage
pub fn chilanberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::NORMAL { weaken(b, a) } else { Val::U }
}
//= 219057e3 item:choiceband.onAfterMove
pub fn choice_after_move(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::CHOICELOCK, NONE, Fx::NONE);
    Val::U
}
//= 098e2196 item:choiceband.onModifyAtk
//= 6ca026e6 item:choicescarf.onModifySpe
//= 21588b3f item:choicespecs.onModifySpA
/// Choice Band, Specs and Scarf (the Dynamax check matters in gen 8 only).
pub fn half_more(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::DYNAMAX) { Val::U } else { b.chain_modify(1.5, 1.0) }
}
//= e2744e10 item:choiceband.onModifyMove
pub fn choice_modify_move(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::CHOICELOCK, NONE, Fx::NONE);
    Val::U
}
//= 5b9f268a item:choiceband.onStart
pub fn choice_start(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::CHOICELOCK);
    Val::U
}
//= a2b92343 item:chopleberry.onSourceModifyDamage
pub fn chopleberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::FIGHTING)
}
//= 80ef5a44 item:chopleberry.onSourceModifyDamage
pub fn chopleberry_modify_damage_g4(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).crash_damage { a.relay } else { resist_berry(b, a, ty::FIGHTING) }
}
//= 9df18933 item:cobaberry.onSourceModifyDamage
pub fn cobaberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::FLYING)
}
//= 4ba9b7ee item:colburberry.onSourceModifyDamage
pub fn colburberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::DARK)
}
//= f114c07b item:custapberry.onBeforeTurn
pub fn custapberry_before_turn(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = *b.p(p);
    let (hp, max) = (k.hp as f64, k.maxhp as f64);
    if hp <= max / 4.0 || (hp <= max / 2.0 && k.ability == ab::GLUTTONY) {
        let Some(i) = b.will_move(p) else { return Val::U };
        if !b.queue.list().iter().any(|x| x.ch == Ch::Move && x.pokemon != p) {
            return Val::U;
        }
        let m = b.queue[i];
        b.insert_choice(Action { event: ev::CUSTAP, priority: m.priority + 0.1, mv: m.mv, target_loc: m.target_loc, ..Action::new(Ch::Event, p) });
    }
    Val::U
}
//= 93e5ac50 item:custapberry.onCustap
pub fn custapberry_custap(b: &mut Battle, a: &Args) -> Val {
    let Some(i) = b.will_move(a.target) else { return Val::U };
    let action = b.queue[i];
    if b.eat_item(a.target, false, NONE, Fx::NONE) {
        b.cancel_action(a.target);
        add!(b, "|-activate|{}|item: Custap Berry|[consumed]", b.nm(a.target));
        b.rerun_action(action);
    }
    Val::U
}
//= 58c8fe4a item:custapberry.onFractionalPriority
/// `pokemon.abilityState.gluttony` is `ability_state.d[0]`; Gluttony's own handlers set it.
pub fn custapberry_fractional_priority(b: &mut Battle, a: &Args) -> Val {
    let k = *b.p(a.target);
    if super::super::abilities::p::is_status(b, a) && b.has_ability(a.target, ab::MYCELIUMMIGHT) {
        return Val::U;
    }
    let (hp, max) = (k.hp as f64, k.maxhp as f64);
    let low = hp <= max / 4.0 || (hp <= max / 2.0 && b.has_ability(a.target, ab::GLUTTONY) && k.ability_state.d[0] != 0);
    if a.relay.n0() <= 0.0 && low && b.eat_item(a.target, false, NONE, Fx::NONE) {
        add!(b, "|-activate|{}|item: Custap Berry|[consumed]", b.nm(a.target));
        return Val::N(0.1);
    }
    Val::U
}
//= 7496b6ad item:clearamulet.onTryBoost
pub fn clearamulet_try_boost(b: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    if a.source == a.target || !x.iter().any(|e| e.1 < 0) {
        return Val::U;
    }
    x.iter().filter(|e| e.1 < 0).for_each(|(s, _)| x.delete(s));
    if !has_secondaries(b, a) && a.fx.e.slug() != "octolock" {
        let n = b.nm(a.target);
        add!(b, "|-fail|{n}|unboost|[from] item: Clear Amulet|[of] {n}");
    }
    Val::B(x)
}
/// An Ogerpon mask on the user's own form (`names`: that form and its Tera form).
pub fn mask(b: &mut Battle, a: &Args, forms: [u16; 2]) -> Val {
    if forms.contains(&b.p(a.target).base_species) { b.chain_modify(4915.0, 4096.0) } else { Val::U }
}
//= b0c27f7a item:cornerstonemask.onBasePower
pub fn cornerstonemask_base_power(b: &mut Battle, a: &Args) -> Val {
    mask(b, a, [sp::OGERPONCORNERSTONE, sp::OGERPONCORNERSTONETERA])
}
//= 07698a79 item:cornerstonemask.onTakeItem +2
pub fn cornerstonemask_take_item(b: &mut Battle, a: &Args) -> Val {
    stays_with(b, a, sp::OGERPON)
}
//= 11b70491 item:covertcloak.onModifySecondaries
pub fn covertcloak_modify_secondaries(b: &mut Battle, _: &Args) -> Val {
    b.secs.retain(|f| f.self_.is_some());
    Val::S
}
