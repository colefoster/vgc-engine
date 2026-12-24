//! Handlers on abilities, and on their conditions: S.

use super::super::prelude::*;
use crate::ids::sp;

//= cc7b381f ability:serenegrace.onModifyMove
pub fn serenegrace_modify_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if k.id != mv::SECRETPOWER {
        if let Some(s) = k.secs.as_mut() {
            s.e.iter_mut().for_each(|x| x.chance *= 2);
        }
    }
    Val::U
}
//= e5238144 ability:sandforce.onBasePower
pub fn sandforce_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.effective_weather() == cn::SANDSTORM && matches!(b.mt(a), ty::ROCK | ty::GROUND | ty::STEEL) { b.chain_modify(5325.0, 4096.0) } else { Val::U }
}
//= d80a5c3d ability:sandveil.onModifyAccuracy
pub fn sandveil_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) && b.effective_weather() == cn::SANDSTORM { b.chain_modify(3277.0, 4096.0) } else { Val::U }
}
//= 52925a81 ability:steadfast.onFlinch
pub fn steadfast_flinch(b: &mut Battle, _: &Args) -> Val {
    b.boost(Boosts::of(&[(SPE, 1)]), NONE, NONE, Fx::NONE, false, false);
    Val::U
}
//= 601791a0 ability:sturdy.onDamage
pub fn sturdy_damage(b: &mut Battle, a: &Args) -> Val {
    if !would_ko(b, a) {
        return Val::U;
    }
    add!(b, "|-ability|{}|Sturdy", b.nm(a.target));
    Val::N(b.p(a.target).hp as f64 - 1.0)
}
//= 85967e2e ability:superluck.onModifyCritRatio
pub fn superluck_modify_crit_ratio(_: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() + 1.0)
}
//= 02203c3d ability:sandstream.onStart
pub fn sandstream_start(b: &mut Battle, _: &Args) -> Val {
    b.set_weather(cn::SANDSTORM, NONE, Fx::NONE);
    Val::U
}
//= ce6fe79b ability:sandforce.onImmunity
pub fn sandveil_immunity(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::SANDSTORM)) { Val::F } else { Val::U }
}
//= a2c7e76c ability:sandveil.onModifyAccuracy
pub fn sandveil_modify_accuracy_g4(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) && b.effective_weather() == cn::SANDSTORM { b.chain_modify(0.8, 1.0) } else { Val::U }
}
//= b6d971a4 ability:serenegrace.onModifyMove
pub fn serenegrace_modify_move_g4(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if k.id != mv::CHATTER {
        if let Some(s) = k.secs.as_mut() {
            s.e.iter_mut().for_each(|x| x.chance *= 2);
        }
    }
    Val::U
}
//= f489e189 ability:stall.onFractionalPriority
pub fn stall_fractional_priority(_: &mut Battle, a: &Args) -> Val {
    if a.relay.n0() >= 0.0 { Val::N(-0.1) } else { Val::U }
}
//= 8b3d85eb ability:sturdy.onTryHit
pub fn sturdy_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).is(mp::OHKO) {
        add!(b, "|-immune|{}|[from] ability: Sturdy", b.nm(a.target));
        return Val::Null;
    }
    Val::U
}
//= fd9d9941 ability:schooling.onStart
//= 790fc42a ability:schooling.onResidual
pub fn schooling_update(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = b.p(p);
    if b.base_base(p) != sp::WISHIWASHI || k.level < 20 || k.transformed || k.hp == 0 {
        return Val::U;
    }
    let to = if k.hp as u32 * 4 > k.maxhp as u32 { sp::WISHIWASHISCHOOL } else { sp::WISHIWASHI };
    if matches!(k.species, sp::WISHIWASHI | sp::WISHIWASHISCHOOL) && k.species != to {
        b.forme_change(p, to, Fx::NONE, false, "");
    }
    Val::U
}
//= 98c63c87 ability:shieldsdown.onStart
//= 7350d36a ability:shieldsdown.onResidual
pub fn shieldsdown_update(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = b.p(p);
    if b.base_base(p) != sp::MINIOR || k.transformed || k.hp == 0 {
        return Val::U;
    }
    let (meteor, high) = (k.species == sp::MINIORMETEOR, k.hp as u32 * 2 > k.maxhp as u32);
    if high != meteor {
        b.forme_change(p, if high { sp::MINIORMETEOR } else { b.p(p).set_species }, Fx::NONE, false, "");
    }
    Val::U
}
//= c5a4a658 ability:shieldsdown.onSetStatus
pub fn shieldsdown_set_status(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species != sp::MINIORMETEOR || b.p(a.target).transformed {
        return Val::U;
    }
    if a.fx.e.kind() == Kind::Move && b.md(a.fx.e.id()).hit.status != 0 {
        add!(b, "|-immune|{}|[from] ability: Shields Down", b.nm(a.target));
    }
    Val::F
}
//= 37f5f126 ability:shieldsdown.onTryAddVolatile
pub fn shieldsdown_try_add_volatile(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species != sp::MINIORMETEOR || b.p(a.target).transformed || a.relay != Val::E(Eff::cn(cn::YAWN)) {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] ability: Shields Down", b.nm(a.target));
    Val::Null
}
//= 9da20285 ability:stancechange.onModifyMove
//= 8d65dd9b ability:stancechange.onBeforeMove
pub fn stancechange_move(b: &mut Battle, a: &Args) -> Val {
    let (p, k) = (a.target, b.m(a.fx.m));
    let shield = k.id == mv::KINGSSHIELD;
    if b.species(p).base_id != sp::AEGISLASH || b.p(p).transformed || (k.cat == Cat::Status && !shield) {
        return Val::U;
    }
    let to = if shield { sp::AEGISLASH } else { sp::AEGISLASHBLADE };
    if b.p(p).species != to {
        b.forme_change(p, to, Fx::NONE, false, "");
    }
    Val::U
}
