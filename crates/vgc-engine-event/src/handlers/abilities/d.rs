//! Handlers on abilities, and on their conditions: D.

use super::super::prelude::*;

//= 0a3c14e5 ability:damp.onAnyTryMove
/// `onAnyTryMove(target, source, effect)`: `a.target` uses the move.
pub fn damp_try_move(b: &mut Battle, a: &Args) -> Val {
    if ![mv::EXPLOSION, mv::MINDBLOWN, mv::MISTYEXPLOSION, mv::SELFDESTRUCT].contains(&a.fx.e.id()) {
        return Val::U;
    }
    b.attr_last_move("[still]");
    add!(b, "|cant|{}|ability: Damp|{}|[of] {}", b.nm(b.st().target), b.name(a.fx.e), b.nm(a.target));
    Val::F
}
//= b730be79 ability:damp.onAnyDamage
pub fn damp_damage(_: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::ab(ab::AFTERMATH) { Val::F } else { Val::U }
}
