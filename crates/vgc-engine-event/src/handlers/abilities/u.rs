//! Handlers on abilities, and on their conditions: U.

use super::super::prelude::*;

//= a9382bcc ability:unaware.onAnyModifyBoost
/// `onAnyModifyBoost(boosts, pokemon)` changes the table it is given and returns nothing.
pub fn unaware_modify_boost(b: &mut Battle, a: &Args) -> Val {
    let me = b.st().target;
    let Val::B(mut x) = a.relay else { return Val::U };
    if me == a.target {
        return Val::U;
    }
    if me == b.active_pokemon && a.target == b.active_target {
        [DEF, SPD, EVA].iter().for_each(|&s| x.set(s, 0));
    }
    if a.target == b.active_pokemon && me == b.active_target {
        [ATK, DEF, SPA, ACC].iter().for_each(|&s| x.set(s, 0));
    }
    Val::B(x)
}
//= 902270dc ability:unnerve.onStart
pub fn unnerve_start(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] == 0 {
        add!(b, "|-ability|{}|Unnerve", b.nm(a.target));
        b.stm().d[0] = 1;
    }
    Val::U
}
//= e76243cd ability:unburden.onAfterUseItem
pub fn unburden_after_use_item(b: &mut Battle, a: &Args) -> Val {
    if a.target != b.st().target {
        return Val::U;
    }
    unburden_take_item(b, a)
}
//= 66f93cf4 ability:unburden.onTakeItem
pub fn unburden_take_item(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::UNBURDEN, NONE, Fx::NONE);
    Val::U
}
//= 1b2cea3d ability:unburden.onEnd
pub fn unburden_end(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::UNBURDEN);
    Val::U
}
//= 17bb1962 condition:unburden.onModifySpe
pub fn unburden_modify_spe(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).item == 0 && !b.ignoring_ability(a.target) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= ac1f4d6f ability:unseenfist.onModifyMove
pub fn unseenfist_modify_move(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::CONTACT) {
        b.mm(a.fx.m).flags &= !mf::PROTECT;
    }
    Val::U
}
