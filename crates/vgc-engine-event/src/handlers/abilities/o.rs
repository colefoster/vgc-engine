//! Handlers on abilities, and on their conditions: O.

use super::super::prelude::*;

//= e60ea457 ability:oblivious.onUpdate
pub fn oblivious_update(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.has_vol(p, cn::ATTRACT) {
        add!(b, "|-activate|{}|ability: Oblivious", b.nm(p));
        oblivious_update_g5(b, a);
    }
    if b.has_vol(p, cn::TAUNT) {
        add!(b, "|-activate|{}|ability: Oblivious", b.nm(p));
        b.remove_volatile(p, cn::TAUNT);
    }
    Val::U
}
//= beb1e3cc ability:oblivious.onUpdate
pub fn oblivious_update_g5(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::ATTRACT) {
        b.remove_volatile(a.target, cn::ATTRACT);
        add!(b, "|-end|{}|move: Attract|[from] ability: Oblivious", b.nm(a.target));
    }
    Val::U
}
//= b0162cd3 ability:oblivious.onImmunity
pub fn oblivious_immunity(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::ATTRACT)) { Val::F } else { Val::U }
}
//= b9bb7aed ability:oblivious.onTryHit
pub fn oblivious_try_hit(b: &mut Battle, a: &Args) -> Val {
    if !matches!(b.m(a.fx.m).id, mv::ATTRACT | mv::CAPTIVATE | mv::TAUNT) {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] ability: Oblivious", b.nm(a.target));
    Val::Null
}
//= 22f62562 ability:oblivious.onTryHit
pub fn oblivious_try_hit_g5(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).id != mv::CAPTIVATE {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] Oblivious", b.nm(a.target));
    Val::Null
}
//= 3d39b3ac ability:oblivious.onTryBoost
//= cca18f79 ability:owntempo.onTryBoost
/// Intimidate does nothing to the holder.
pub fn no_intimidate(b: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    if a.fx.e != Eff::ab(ab::INTIMIDATE) || x.get(ATK).unwrap_or(0) == 0 {
        return Val::U;
    }
    x.delete(ATK);
    let n = b.nm(a.target);
    add!(b, "|-fail|{n}|unboost|atk|[from] ability: {}|[of] {n}", b.name(b.effect.e));
    Val::B(x)
}
//= 1d71ee33 ability:overcoat.onImmunity +1
pub fn overcoat_immunity(_: &mut Battle, a: &Args) -> Val {
    let Val::E(e) = a.relay else { return Val::U };
    if [cn::SANDSTORM, cn::HAIL, cn::POWDER].iter().any(|&c| e == Eff::cn(c)) { Val::F } else { Val::U }
}
//= 7044b500 ability:overcoat.onTryHit
pub fn overcoat_try_hit(b: &mut Battle, a: &Args) -> Val {
    // `dex.getImmunity('powder', target)`: Grass, in the generations that have this handler.
    if !b.m(a.fx.m).flag(mf::POWDER) || a.target == a.source || b.has_type(a.target, ty::GRASS) {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] ability: Overcoat", b.nm(a.target));
    Val::Null
}
//= 6fc7193d ability:overgrow.onModifyAtk
//= 68d96b19 ability:overgrow.onModifySpA
//= 5f732fe7 ability:overgrow.onBasePower
pub fn pinch_grass(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::GRASS)
}
//= 32e72f5a ability:owntempo.onUpdate
pub fn owntempo_update(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::CONFUSION) {
        add!(b, "|-activate|{}|ability: Own Tempo", b.nm(a.target));
        b.remove_volatile(a.target, cn::CONFUSION);
    }
    Val::U
}
//= 293d2e69 ability:owntempo.onTryAddVolatile
pub fn owntempo_try_add_volatile(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::CONFUSION)) { Val::Null } else { Val::U }
}
//= 66f851e7 ability:owntempo.onHit
pub fn owntempo_hit(b: &mut Battle, a: &Args) -> Val {
    if a.fx.m != NOMV && b.m(a.fx.m).main.volatile == cn::CONFUSION {
        add!(b, "|-immune|{}|confusion|[from] ability: Own Tempo", b.nm(a.target));
    }
    Val::U
}
//= 4dce651d ability:orichalcumpulse.onStart
pub fn orichalcumpulse_start(b: &mut Battle, a: &Args) -> Val {
    if b.set_weather(cn::SUNNYDAY, NONE, Fx::NONE).truthy() {
        add!(b, "|-activate|{}|Orichalcum Pulse|[source]", b.nm(a.target));
    } else if b.effective_weather() == cn::SUNNYDAY {
        add!(b, "|-activate|{}|ability: Orichalcum Pulse", b.nm(a.target));
    }
    Val::U
}
//= cd82fe00 ability:orichalcumpulse.onModifyAtk
pub fn orichalcumpulse_modify_atk(b: &mut Battle, a: &Args) -> Val {
    if sun_on(b, a.target) { b.chain_modify(5461.0, 4096.0) } else { Val::U }
}
//= 479b4167 ability:opportunist.onFoeAfterBoost
pub fn opportunist_after_boost(b: &mut Battle, a: &Args) -> Val {
    gather_boosts(b, a)
}
//= 6fc79fa2 ability:opportunist.onAnySwitchIn
//= 90715e51 ability:opportunist.onAnyAfterMega
//= b5680934 ability:opportunist.onAnyAfterTerastallization
//= 6aafe50a ability:opportunist.onAnyAfterMove
//= ceb18dfb ability:opportunist.onResidual
pub fn opportunist_boost(b: &mut Battle, _: &Args) -> Val {
    let s = b.st();
    if let Some(l) = gathered(s.d) {
        b.boost(l, s.target, NONE, Fx::NONE, false, false);
        b.stm().d = [0; 4];
    }
    Val::U
}
//= a907ec59 ability:opportunist.onEnd
pub fn opportunist_end(b: &mut Battle, _: &Args) -> Val {
    b.stm().d = [0; 4];
    Val::U
}
