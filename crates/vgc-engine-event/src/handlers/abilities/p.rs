//! Handlers on abilities, and on their conditions: P.

use super::super::prelude::*;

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
