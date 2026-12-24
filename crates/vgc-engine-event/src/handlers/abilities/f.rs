//! Handlers on abilities, and on their conditions: F.

use super::super::prelude::*;

//= 2e42d40f ability:flamebody.onDamagingHit
pub fn flamebody_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) && b.random_chance(3.0, 10) {
        b.try_set_status(a.source, cn::BRN, a.target, Fx::NONE);
    }
    Val::U
}
//= 8b2820d7 ability:flashfire.onTryHit
pub fn flashfire_try_hit(b: &mut Battle, a: &Args) -> Val {
    if a.target == a.source || b.mt(a) != ty::FIRE {
        return Val::U;
    }
    b.mm(a.fx.m).acc = None;
    if !b.add_volatile(a.target, cn::FLASHFIRE, NONE, Fx::NONE).truthy() {
        add!(b, "|-immune|{}|[from] ability: Flash Fire", b.nm(a.target));
    }
    Val::Null
}
//= 8c69574e condition:flashfire.onModifyAtk
//= fb2a14e4 condition:flashfire.onModifySpA
pub fn flashfire_boost(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE && b.has_ability(a.target, ab::FLASHFIRE) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= d7852488 ability:flashfire.onTryHit
pub fn flashfire_try_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if a.target == a.source || b.mt(a) != ty::FIRE || b.p(a.target).status == cn::FRZ {
        return Val::U;
    }
    if !b.add_volatile(a.target, cn::FLASHFIRE, NONE, Fx::NONE).truthy() {
        add!(b, "|-immune|{}|[from] ability: Flash Fire", b.nm(a.target));
    }
    Val::Null
}
//= 9993cc07 ability:flashfire.onEnd
pub fn flashfire_ability_end(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::FLASHFIRE);
    Val::U
}
//= 6b72b63a condition:flashfire.onStart
pub fn flashfire_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|ability: Flash Fire", b.nm(a.target));
    Val::U
}
//= 51f65f21 condition:flashfire.onEnd
pub fn flashfire_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|ability: Flash Fire|[silent]", b.nm(a.target));
    Val::U
}
//= 664ccbdc condition:flashfire.onModifyDamagePhase1
pub fn flashfire_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE { b.chain_modify(1.5, 1.0) } else { Val::U }
}
