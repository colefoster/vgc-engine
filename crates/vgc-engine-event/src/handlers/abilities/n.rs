//! Handlers on abilities, and on their conditions: N.

use super::super::prelude::*;
use crate::dex::pre;
use crate::ids::af;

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
//= 2d8ddb49 ability:neuroforce.onModifyDamage
pub fn neuroforce_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if a.fx.m != NOMV && b.hit_data(a, a.source).type_mod > 0 { b.chain_modify(5120.0, 4096.0) } else { Val::U }
}
//= 1a5d92b9 ability:neutralizinggas.onSwitchIn
pub fn neutralizinggas_switch_in(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-ability|{}|Neutralizing Gas", b.nm(a.target));
    b.pm(a.target).ability_state.ending = false;
    for t in b.all_active(false) {
        if b.has_item(t, it::ABILITYSHIELD) {
            add!(b, "|-block|{}|item: Ability Shield", b.nm(t));
            continue;
        }
        if b.has_vol(t, cn::COMMANDING) {
            continue;
        }
        let k = b.p(t).ability;
        if b.p(t).illusion != NONE {
            b.single(ev::END, pre::ON, Eff::ab(ab::ILLUSION), b.aref(t), t, a.target, Fx::NONE, Val::U);
        }
        // Showdown also ends a `slowstart` volatile here, which nothing in it gives any more.
        if matches!(k, ab::DESOLATELAND | ab::PRIMORDIALSEA | ab::DELTASTREAM) {
            b.single(ev::END, pre::ON, Eff::ab(k), b.aref(t), t, a.target, Fx::NONE, Val::U);
        }
    }
    Val::U
}
//= 1e87f93a ability:neutralizinggas.onEnd
pub fn neutralizinggas_end(b: &mut Battle, a: &Args) -> Val {
    let me = a.target;
    if b.p(me).transformed || b.all_active(false).into_iter().any(|p| p != me && b.has_ability(p, ab::NEUTRALIZINGGAS)) {
        return Val::U;
    }
    add!(b, "|-end|{}|ability: Neutralizing Gas", b.nm(me));
    if b.p(me).ability_state.ending {
        return Val::U;
    }
    b.pm(me).ability_state.ending = true;
    for p in super::m::by_speed(b, b.all_active(false)) {
        let k = b.p(p).ability;
        if p == me || b.dex.abilities[k as usize].flags & af::CANTSUPPRESS != 0 || b.has_item(p, it::ABILITYSHIELD) {
            continue;
        }
        b.single(ev::START, pre::ON, Eff::ab(k), b.aref(p), p, NONE, Fx::NONE, Val::U);
        if b.p(p).ability == ab::GLUTTONY {
            b.pm(p).ability_state.d[0] = 0;
        }
    }
    Val::U
}
//= 9557d08c ability:normalize.onModifyType
pub fn normalize_modify_type(b: &mut Battle, a: &Args) -> Val {
    const KEEP: [u16; 9] = [
        mv::HIDDENPOWER, mv::JUDGMENT, mv::MULTIATTACK, mv::NATURALGIFT, mv::REVELATIONDANCE, mv::STRUGGLE, mv::TECHNOBLAST, mv::TERRAINPULSE,
        mv::WEATHERBALL,
    ];
    if !super::p::keeps_type(b, a, &KEEP) {
        let by = b.effect.e.id();
        let k = b.mm(a.fx.m);
        k.ty = ty::NORMAL;
        k.type_changer = by;
    }
    Val::U
}
//= d7a55887 ability:normalize.onModifyMove
//= 0f1755da ability:normalize.onModifyMove
/// Gens 5-6 skip moves that are Normal in the data; gen 4 does not.
pub fn normalize_modify_move(b: &mut Battle, a: &Args) -> Val {
    let id = b.m(a.fx.m).id;
    if id != mv::STRUGGLE && (b.gen_ <= 4 || b.md(id).ty != ty::NORMAL) {
        b.mm(a.fx.m).ty = ty::NORMAL;
    }
    Val::U
}
