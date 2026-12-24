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
