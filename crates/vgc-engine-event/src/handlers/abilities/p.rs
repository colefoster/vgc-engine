//! Handlers on abilities, and on their conditions: P.

use super::super::prelude::*;
use crate::ids::sp;

//= fb4d746e ability:pickpocket.onAfterMoveSecondary
pub fn pickpocket_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    if !is_poke(p) || p == t || !b.m(a.fx.m).flag(mf::CONTACT) {
        return Val::U;
    }
    let k = b.p(t);
    if k.item != 0 || k.switch_flag != SW_NO || k.force_switch_flag || b.p(p).switch_flag == SW_YES {
        return Val::U;
    }
    let i = b.take_item(p, t);
    if i == 0 {
        return Val::U;
    }
    if !b.set_item(t, i, NONE, Fx::NONE) {
        b.pm(p).item = i;
        b.touch();
        return Val::U;
    }
    let name = b.name(Eff::it(i));
    add!(b, "|-enditem|{}|{name}|[silent]|[from] ability: Pickpocket|[of] {}", b.nm(p), b.nm(p));
    add!(b, "|-item|{}|{name}|[from] ability: Pickpocket|[of] {}", b.nm(t), b.nm(p));
    Val::U
}
//= 994cf855 ability:pressure.onDeductPP
pub fn pressure_deduct_pp(b: &mut Battle, a: &Args) -> Val {
    if b.is_ally(a.target, a.source) { Val::U } else { Val::N(1.0) }
}
//= da10dbfd ability:pressure.onStart
pub fn pressure_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-ability|{}|Pressure", b.nm(a.target));
    Val::U
}
//= 722f31b9 ability:pressure.onDeductPP
pub fn pressure_deduct_pp_g4(_: &mut Battle, a: &Args) -> Val {
    if a.target == a.source { Val::U } else { Val::N(1.0) }
}
//= 61458896 ability:poisonheal.onDamage
pub fn poisonheal_damage(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::PSN) || a.fx.e == Eff::cn(cn::TOX) {
        b.heal_t(b.base_maxhp(a.target) / 8.0);
        return Val::F;
    }
    Val::U
}
//= 1aa21334 ability:parentalbond.onPrepareHit
pub fn parentalbond_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if k.cat == Cat::Status
        || k.multihit != Multihit::None
        || k.flag(mf::NOPARENTALBOND | mf::CHARGE | mf::FUTUREMOVE)
        || k.spread_hit
        || k.is(mp::OHKO | mp::IS_Z | mp::IS_MAX)
    {
        return Val::U;
    }
    k.multihit = Multihit::Fixed(2);
    k.parental_bond = true;
    Val::U
}
//= 91913eed ability:parentalbond.onSourceModifySecondaries
pub fn parentalbond_secondaries(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if let Val::S(mut l) = a.relay {
        if k.parental_bond && k.id == mv::SECRETPOWER && k.hit < 2 {
            l.retain(|f| f.volatile == cn::FLINCH);
            return Val::S(l);
        }
    }
    Val::U
}
//= b08f2e92 ability:powerconstruct.onResidual
pub fn powerconstruct_residual(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = b.p(p);
    if b.base_base(p) != sp::ZYGARDE || k.transformed || k.hp == 0 || k.species == sp::ZYGARDECOMPLETE || k.hp > k.maxhp / 2 {
        return Val::U;
    }
    add!(b, "|-activate|{}|ability: Power Construct", b.nm(p));
    b.forme_change(p, sp::ZYGARDECOMPLETE, b.effect, true, "");
    let mega = if b.sides[b.p(p).side as usize].mega_used { 0 } else { b.can_mega_evo(p) };
    let k = b.pm(p);
    k.can_mega = mega;
    k.forme_regression = true;
    Val::U
}
