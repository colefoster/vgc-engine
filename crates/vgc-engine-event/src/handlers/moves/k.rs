//! Handlers on moves, and on the conditions Showdown defines with them: K.

use super::super::prelude::*;

//= 884e38ed move:knockoff.onAfterHit
pub fn knockoff_after_hit(b: &mut Battle, a: &Args) -> Val {
    let i = b.take_item(a.target, NONE);
    if i != 0 {
        add!(b, "|-enditem|{}|{}|[from] move: Knock Off|[of] {}", b.nm(a.target), b.name(Eff::it(i)), b.nm(a.source));
    }
    Val::U
}
//= 15e08ee1 move:knockoff.onAfterHit
pub fn knockoff_after_hit_g4(b: &mut Battle, a: &Args) -> Val {
    let item = Eff::it(b.p(a.target).item);
    if item.id() == 0 {
        return Val::U;
    }
    if b.run_event(ev::TAKE_ITEM, a.target, a.source, a.fx, Val::E(item)).truthy() {
        b.pm(a.target).item = 0;
        b.pm(a.target).item_knocked_off = true;
        b.touch();
        add!(b, "|-enditem|{}|{}|[from] move: Knock Off|[of] {}", b.nm(a.target), b.name(item), b.nm(a.source));
        if b.gen_ == 4 {
            b.hint("In Gen 4, Knock Off makes the Pok\u{e9}mon unable to obtain a new item.", true, NONE);
        }
    }
    Val::U
}
//= dc9bab8c condition:kingsshield.onStart
pub fn protect_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|Protect", b.nm(a.target));
    Val::U
}
