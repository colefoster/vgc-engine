//! Handlers on moves, and on the conditions Showdown defines with them: R.

use super::super::prelude::*;
use crate::ids::sp;

//= 6501f9cd condition:reflect.onAnyModifyDamage
/// `onAnyModifyDamage(damage, source, target, move)`: `a.source` is hit.
pub fn reflect_modify_damage(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    if t == a.target || SIDE0 + b.p(t).side != b.st().target || b.mc(a) != Cat::Physical || b.hit_data(a, t).crit || b.m(a.fx.m).infiltrates {
        return Val::U;
    }
    if b.per_half > 1 { b.chain_modify(2703.0, 4096.0) } else { b.chain_modify(0.5, 1.0) }
}
//= 26509a39 move:rest.onTry
pub fn rest_try(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = *b.p(p);
    if k.status == cn::SLP || b.has_ability(p, ab::COMATOSE) {
        return Val::F;
    }
    if k.hp == k.maxhp {
        add!(b, "|-fail|{}|heal", b.nm(p));
        return Val::Null;
    }
    for i in [ab::INSOMNIA, ab::VITALSPIRIT] {
        if b.has_ability(p, i) {
            add!(b, "|-fail|{}|[from] ability: {}|[of] {}", b.nm(p), b.name(Eff::ab(i)), b.nm(p));
            return Val::Null;
        }
    }
    Val::U
}
//= ad17abba move:rest.onHit
pub fn rest_hit(b: &mut Battle, a: &Args) -> Val {
    let r = b.set_status(a.target, cn::SLP, a.source, a.fx, false);
    if !r.truthy() {
        return r;
    }
    b.pm(a.target).status_state.d = [3, 3, 0, 0];
    b.heal_t(b.p(a.target).maxhp as f64);
    Val::U
}
//= 76a813d5 condition:roost.onStart
pub fn roost_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Roost", b.nm(a.target));
    Val::U
}
//= 11ff2b20 condition:roost.onType
pub fn roost_type(_: &mut Battle, a: &Args) -> Val {
    if let Val::Ty(t) = a.relay { Val::Ty(t.without(ty::FLYING)) } else { Val::U }
}
//= a646fa03 condition:reflect.onSideStart
pub fn reflect_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "Reflect")
}
//= b1274e2e condition:reflect.onSideEnd
pub fn reflect_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "Reflect")
}
//= 573d6887 condition:reflect.onAnyModifyDamagePhase1
/// `onAnyModifyDamagePhase1(damage, source, target, move)`: `a.source` is hit.
pub fn reflect_modify_damage_g4(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    if t == a.target || SIDE0 + b.p(t).side != b.st().target || b.mc(a) != Cat::Physical {
        return Val::U;
    }
    if b.hit_data(a, t).crit || b.m(a.fx.m).infiltrates {
        return Val::U;
    }
    if b.allies(b.p(t).side, false).n > 1 { b.chain_modify(2.0, 3.0) } else { b.chain_modify(0.5, 1.0) }
}
//= f74d01ed move:return.basePowerCallback
pub fn return_base_power(b: &mut Battle, a: &Args) -> Val {
    Val::N(crate::pokemon::happiness_power(b.p(a.target).happiness) as f64)
}
//= 020f5463 move:relicsong.onAfterMoveSecondarySelf
pub fn relicsong_after(b: &mut Battle, a: &Args) -> Val {
    if b.base_base(a.target) == sp::MELOETTA && !b.p(a.target).transformed {
        let to = if b.p(a.target).species == sp::MELOETTAPIROUETTE { sp::MELOETTA } else { sp::MELOETTAPIROUETTE };
        b.forme_change(a.target, to, b.effect, false, "[msg]");
    }
    Val::U
}
