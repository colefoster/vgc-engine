//! Handlers on abilities, and on their conditions: N.

use super::super::prelude::*;

//= 44afc00b ability:naturalcure.onCheckShow
/// Showdown hides which Pokemon Natural Cure healed when two switch out and either could have had it.
pub fn naturalcure_check_show(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.per_half == 1 || b.p(p).show_cure.is_some() {
        return Val::U;
    }
    let side = b.p(p).side as usize;
    let (mut cure, mut n, mut others) = ([NONE; 2], 0, 0);
    for i in 0..b.per_half as usize {
        let q = b.sides[side].active[i];
        if q == NONE || b.p(q).status == 0 || b.p(q).show_cure == Some(true) {
            continue;
        }
        let own = b.dex.species[b.p(q).species as usize].abilities;
        if !own.contains(&ab::NATURALCURE) || (own[1] == 0 && own[2] == 0) || (q != p && !b.queue.list().iter().any(|x| x.ch == Ch::Switch && x.pokemon == q)) {
            continue;
        }
        if b.has_ability(q, ab::NATURALCURE) {
            cure[n] = q;
            n += 1;
        } else {
            others += 1;
        }
    }
    let show = n == 0 || others == 0;
    if !show {
        add!(b, "|-message|({n} of {}'s pokemon {} cured by Natural Cure.)", b.log.as_ref().map_or("", |l| &l.sides[side]), if n == 1 { "was" } else { "were" });
    }
    for &q in &cure[..n] {
        b.pm(q).show_cure = Some(show);
    }
    Val::U
}
//= 156717c9 ability:naturalcure.onSwitchOut
pub fn naturalcure_switch_out(b: &mut Battle, a: &Args) -> Val {
    let s = b.p(a.target).status;
    if s != 0 {
        let show = b.p(a.target).show_cure.unwrap_or(true);
        if show {
            add!(b, "|-curestatus|{}|{}|[from] ability: Natural Cure|[silent]", b.nm(a.target), cn::NAMES[s as usize]);
        }
        b.clear_status(a.target);
        b.pm(a.target).show_cure = show.then_some(true);
    }
    Val::U
}
//= cd353e02 ability:naturalcure.onSwitchOut
pub fn naturalcure_switch_out_g4(b: &mut Battle, a: &Args) -> Val {
    let s = b.p(a.target).status;
    if s != 0 && s != cn::FNT {
        add!(b, "|-curestatus|{}|{}|[from] ability: Natural Cure|[silent]", b.nm(a.target), cn::NAMES[s as usize]);
        b.clear_status(a.target);
    }
    Val::U
}
//= cb32e4f7 ability:noguard.onAnyInvulnerability
pub fn noguard_invulnerability(b: &mut Battle, a: &Args) -> Val {
    if noguard(b, a) { Val::ZERO } else { Val::U }
}
//= 526cb246 ability:noguard.onAnyAccuracy
pub fn noguard_accuracy(b: &mut Battle, a: &Args) -> Val {
    if noguard(b, a) { Val::T } else { a.relay }
}
