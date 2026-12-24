//! Handlers written on format rules.

use super::List;
use super::prelude::*;

pub const H: List = &[(0xd6181949, sleepclause_set_status), (0xdd05f91c, freezeclause_set_status)];

/// `onSetStatus(status, target, source)`
fn sleepclause_set_status(b: &mut Battle, a: &Args) -> Val {
    if b.is_ally(a.source, a.target) || a.relay != Val::E(Eff::cn(cn::SLP)) {
        return Val::U;
    }
    for p in b.party(b.p(a.target).side) {
        let k = b.p(p);
        if k.hp > 0 && k.status == cn::SLP && !b.is_ally(k.status_state.source, p) {
            add!(b, "|-message|Sleep Clause Mod activated.");
            b.hint("Sleep Clause Mod prevents players from putting more than one of their opponent's Pokemon to sleep at a time", false, NONE);
            return Val::F;
        }
    }
    Val::U
}
fn freezeclause_set_status(b: &mut Battle, a: &Args) -> Val {
    if b.is_ally(a.source, a.target) || a.relay != Val::E(Eff::cn(cn::FRZ)) {
        return Val::U;
    }
    if b.party(b.p(a.target).side).into_iter().any(|p| b.p(p).status == cn::FRZ) {
        add!(b, "|-message|Freeze Clause activated.");
        return Val::F;
    }
    Val::U
}
