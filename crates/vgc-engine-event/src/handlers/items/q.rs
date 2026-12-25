//! Handlers on items, and on their conditions: Q.

use super::super::prelude::*;
use crate::ids::sp;

//= ea5bc914 item:quickclaw.onFractionalPriority
pub fn quickclaw_fractional_priority(b: &mut Battle, a: &Args) -> Val {
    if super::super::abilities::p::is_status(b, a) && b.has_ability(a.target, ab::MYCELIUMMIGHT) {
        return Val::U;
    }
    if a.relay.n0() <= 0.0 && b.random_chance(1.0, 5) {
        add!(b, "|-activate|{}|item: Quick Claw", b.nm(a.target));
        return Val::N(0.1);
    }
    Val::U
}
//= a55c50e4 item:quickclaw.onBeforeTurn
pub fn quickclaw_before_turn(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.random_chance(1.0, 5) {
        let Some(i) = b.will_move(p) else { return Val::U };
        if !b.queue.list().iter().any(|x| x.ch == Ch::Move && x.pokemon != p) {
            return Val::U;
        }
        let m = b.queue[i];
        b.insert_choice(Action { event: ev::CUSTAP, priority: m.priority + 0.1, mv: m.mv, target_loc: m.target_loc, ..Action::new(Ch::Event, p) });
    }
    Val::U
}
//= dd226092 item:quickclaw.onCustap
pub fn quickclaw_custap(b: &mut Battle, a: &Args) -> Val {
    if let Some(i) = b.will_move(a.target) {
        let action = b.queue[i];
        b.cancel_action(a.target);
        add!(b, "|-activate|{}|item: Quick Claw", b.nm(a.target));
        b.rerun_action(action);
    }
    Val::U
}
//= 41da146f item:quickpowder.onModifySpe
pub fn quickpowder_modify_spe(b: &mut Battle, a: &Args) -> Val {
    untransformed_ditto(b, a)
}
//= f71b3677 item:quickpowder.onModifySpe
pub fn quickpowder_modify_spe_g4(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species == sp::DITTO { b.chain_modify(2.0, 1.0) } else { Val::U }
}
