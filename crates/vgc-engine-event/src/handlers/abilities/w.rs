//! Handlers on abilities, and on their conditions: W.

use super::super::prelude::*;

//= 9f0e6a5b ability:weakarmor.onDamagingHit
pub fn weakarmor_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Physical {
        b.boost(Boosts::of(&[(DEF, -1), (SPE, 1)]), a.target, a.target, Fx::NONE, false, false);
    }
    Val::U
}
//= e7b09765 ability:waterabsorb.onTryHit
pub fn waterabsorb_try_hit(b: &mut Battle, a: &Args) -> Val {
    absorb(b, a, ty::WATER)
}
//= 5959d085 ability:wanderingspirit.onDamagingHit
pub fn wanderingspirit_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) {
        b.skill_swap(a.source, a.target);
    }
    Val::U
}
//= e85cb96e ability:waterbubble.onSourceModifyAtk
//= 01c54c58 ability:waterbubble.onSourceModifySpA
pub fn waterbubble_weaken(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= 328c2797 ability:waterbubble.onModifyAtk
//= a8bd3ea9 ability:waterbubble.onModifySpA
pub fn waterbubble_boost(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::WATER { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 26be1545 ability:waterbubble.onUpdate
//= fc2844ef ability:waterveil.onUpdate
pub fn waterveil_update(b: &mut Battle, a: &Args) -> Val {
    super::l::cure_own(b, a, &[cn::BRN])
}
//= 3f0d373a ability:waterbubble.onSetStatus
//= 76d82f6b ability:waterveil.onSetStatus
pub fn waterveil_set_status(b: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::BRN)) { super::l::no_status(b, a) } else { Val::U }
}
//= b27d4528 ability:watercompaction.onDamagingHit
pub fn watercompaction_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::WATER {
        b.boost(Boosts::of(&[(DEF, 2)]), NONE, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 1076f65c ability:weakarmor.onDamagingHit
pub fn weakarmor_damaging_hit_g9(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Physical {
        b.boost(Boosts::of(&[(DEF, -1), (SPE, 2)]), a.target, a.target, Fx::NONE, false, false);
    }
    Val::U
}
//= 485ec67e ability:whitesmoke.onTryBoost
pub fn whitesmoke_try_boost(b: &mut Battle, a: &Args) -> Val {
    stat_guard(b, a, None, true, "White Smoke")
}
//= 57003938 ability:wimpout.onEmergencyExit
pub fn wimpout_exit(b: &mut Battle, a: &Args) -> Val {
    super::e::emergencyexit_exit(b, a)
}
//= 73685b52 ability:wonderguard.onTryHit
pub fn wonderguard_try_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, m, id) = (a.target, a.fx.m, b.m(a.fx.m).id);
    if t == a.source || b.mc(a) == Cat::Status || id == mv::STRUGGLE || (id == mv::SKYDROP && !b.has_vol(a.source, cn::SKYDROP)) {
        return Val::U;
    }
    if b.run_effectiveness(t, m) > 0 && b.run_immunity(t, m, false) {
        return Val::U;
    }
    if !b.no_longer_smart(m) {
        add!(b, "|-immune|{}|[from] ability: Wonder Guard", b.nm(t));
    }
    Val::Null
}
//= e7b75a4f ability:wonderguard.onTryHit
pub fn wonderguard_try_hit_g4(b: &mut Battle, a: &Args) -> Val {
    let (t, m) = (a.target, a.fx.m);
    if b.m(m).id == mv::FIREFANG {
        b.hint("In Gen 4, Fire Fang is always able to hit through Wonder Guard.", true, b.p(t).side);
        return Val::U;
    }
    if t == a.source || b.mc(a) == Cat::Status || b.mt(a) == ty::UNKNOWN || (b.run_effectiveness(t, m) > 0 && b.run_immunity(t, m, false)) {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] ability: Wonder Guard", b.nm(t));
    Val::Null
}
//= 14448a11 ability:wonderskin.onModifyAccuracy
pub fn wonderskin_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Status && matches!(a.relay, Val::N(_)) { Val::N(50.0) } else { Val::U }
}
//= d4899e1b ability:wellbakedbody.onTryHit
pub fn wellbakedbody_try_hit(b: &mut Battle, a: &Args) -> Val {
    if a.target == a.source || b.mt(a) != ty::FIRE {
        return Val::U;
    }
    if !b.boost(Boosts::of(&[(DEF, 2)]), NONE, NONE, Fx::NONE, false, false).truthy() {
        add!(b, "|-immune|{}|[from] ability: Well-Baked Body", b.nm(a.target));
    }
    Val::Null
}
//= df0d7bc9 ability:windpower.onDamagingHit
pub fn windpower_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::WIND) {
        b.add_volatile(a.target, cn::CHARGE, NONE, Fx::NONE);
    }
    Val::U
}
//= 993185a4 ability:windpower.onSideConditionStart
pub fn windpower_side_condition_start(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::TAILWIND) {
        let p = b.st().target;
        b.add_volatile(p, cn::CHARGE, NONE, Fx::NONE);
    }
    Val::U
}
fn rides(b: &mut Battle, p: P) -> bool {
    b.boost(Boosts::of(&[(ATK, 1)]), p, p, Fx::NONE, false, false).truthy()
}
//= 7225c403 ability:windrider.onStart
pub fn windrider_start(b: &mut Battle, a: &Args) -> Val {
    if b.sides[b.p(a.target).side as usize].conds.get(cn::TAILWIND).is_some() {
        rides(b, a.target);
    }
    Val::U
}
//= 67665316 ability:windrider.onTryHit
pub fn windrider_try_hit(b: &mut Battle, a: &Args) -> Val {
    if a.target == a.source || !b.m(a.fx.m).flag(mf::WIND) {
        return Val::U;
    }
    if !rides(b, a.target) {
        add!(b, "|-immune|{}|[from] ability: Wind Rider", b.nm(a.target));
    }
    Val::Null
}
//= fe7d1619 ability:windrider.onSideConditionStart
pub fn windrider_side_condition_start(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::TAILWIND) {
        let p = b.st().target;
        rides(b, p);
    }
    Val::U
}
