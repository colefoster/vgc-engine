//! Handlers on the terrains.

use super::super::prelude::*;

/// `pokemon.isGrounded() && !pokemon.isSemiInvulnerable()`.
fn on_ground(b: &mut Battle, p: P) -> bool {
    is_poke(p) && b.is_grounded(p, false).truthy() && !b.is_semi_invulnerable(p)
}
fn boost(b: &mut Battle, a: &Args, t: u8) -> Val {
    if b.mt(a) != t || !on_ground(b, a.target) {
        return Val::U;
    }
    if b.gen_ >= 8 { b.chain_modify(5325.0, 4096.0) } else { b.chain_modify(1.5, 1.0) }
}
fn is_yawn(a: &Args) -> bool {
    a.fx.e == Eff::cn(cn::YAWN) || a.fx.e == Eff::mv(mv::YAWN)
}

//= 874046b3 condition:electricterrain.durationCallback
pub fn terrain_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.target, it::TERRAINEXTENDER)
}
//= 8fc7b0c8 condition:electricterrain.onFieldStart
//= 7b5d9aa2 condition:grassyterrain.onFieldStart
//= 177427b7 condition:mistyterrain.onFieldStart
//= e0d0fa48 condition:psychicterrain.onFieldStart
pub fn terrain_start(b: &mut Battle, a: &Args) -> Val {
    let name = b.name(b.effect.e);
    if b.et(a.fx.e) == Et::Ability {
        add!(b, "|-fieldstart|move: {name}|[from] ability: {}|[of] {}", b.name(a.fx.e), b.nm(a.source));
    } else {
        add!(b, "|-fieldstart|move: {name}");
    }
    Val::U
}
//= 6d856b14 condition:electricterrain.onFieldEnd
//= 21575786 condition:grassyterrain.onFieldEnd
//= 3e70c634 condition:psychicterrain.onFieldEnd
pub fn terrain_end(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-fieldend|move: {}", b.name(b.effect.e));
    Val::U
}
//= 490c0446 condition:mistyterrain.onFieldEnd
pub fn mistyterrain_end(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-fieldend|Misty Terrain");
    Val::U
}
//= 7206ea31 condition:electricterrain.onSetStatus
pub fn electricterrain_set_status(b: &mut Battle, a: &Args) -> Val {
    if a.relay != Val::E(Eff::cn(cn::SLP)) || !on_ground(b, a.target) {
        return Val::U;
    }
    if is_yawn(a) || (b.et(a.fx.e) == Et::Move && !has_secondaries(b, a)) {
        add!(b, "|-activate|{}|move: Electric Terrain", b.nm(a.target));
    }
    Val::F
}
//= 642c47f1 condition:electricterrain.onTryAddVolatile
pub fn electricterrain_try_add_volatile(b: &mut Battle, a: &Args) -> Val {
    if a.relay != Val::E(Eff::cn(cn::YAWN)) || !on_ground(b, a.target) {
        return Val::U;
    }
    add!(b, "|-activate|{}|move: Electric Terrain", b.nm(a.target));
    Val::Null
}
//= d875cc59 condition:electricterrain.onBasePower
//= 71b96b7c condition:electricterrain.onBasePower
pub fn electricterrain_base_power(b: &mut Battle, a: &Args) -> Val {
    boost(b, a, ty::ELECTRIC)
}
//= 82c85acc condition:grassyterrain.onBasePower
//= f720cc3a condition:grassyterrain.onBasePower
pub fn grassyterrain_base_power(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.m(a.fx.m).id, mv::EARTHQUAKE | mv::BULLDOZE | mv::MAGNITUDE) && on_ground(b, a.source) {
        return b.chain_modify(0.5, 1.0);
    }
    // Unlike the others, this one does not ask whether the user is semi-invulnerable.
    if b.mt(a) != ty::GRASS || !b.is_grounded(a.target, false).truthy() {
        return Val::U;
    }
    if b.gen_ >= 8 { b.chain_modify(5325.0, 4096.0) } else { b.chain_modify(1.5, 1.0) }
}
//= bdbec0f3 condition:grassyterrain.onResidual
pub fn grassyterrain_residual(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if on_ground(b, p) {
        b.heal(b.base_maxhp(p) / 16.0, p, p, Fx::NONE);
    }
    Val::U
}
//= d4d9f9f5 condition:mistyterrain.onSetStatus
pub fn mistyterrain_set_status(b: &mut Battle, a: &Args) -> Val {
    if !on_ground(b, a.target) {
        return Val::U;
    }
    let by_move = a.fx.e.kind() == Kind::Move && b.md(a.fx.e.id()).hit.status != 0;
    if by_move || is_yawn(a) {
        add!(b, "|-activate|{}|move: Misty Terrain", b.nm(a.target));
    }
    Val::F
}
//= fcb7f402 condition:mistyterrain.onTryAddVolatile
pub fn mistyterrain_try_add_volatile(b: &mut Battle, a: &Args) -> Val {
    if a.relay != Val::E(Eff::cn(cn::CONFUSION)) || !on_ground(b, a.target) {
        return Val::U;
    }
    if b.et(a.fx.e) == Et::Move && !has_secondaries(b, a) {
        add!(b, "|-activate|{}|move: Misty Terrain", b.nm(a.target));
    }
    Val::Null
}
//= 66833cde condition:mistyterrain.onBasePower
pub fn mistyterrain_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::DRAGON && on_ground(b, a.source) { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= 98fe9a3a condition:psychicterrain.onTryHit
pub fn psychicterrain_try_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, k) = (a.target, *b.m(a.fx.m));
    if k.prio <= 0 || k.tg == crate::dex::Tg::Self_ || b.is_semi_invulnerable(t) || b.is_ally(t, a.source) {
        return Val::U;
    }
    if !b.is_grounded(t, false).truthy() {
        if b.md(k.id).prio > 0 {
            b.hint("Psychic Terrain doesn't affect airborne Pokémon.", false, NONE);
        }
        return Val::U;
    }
    add!(b, "|-activate|{}|move: Psychic Terrain", b.nm(t));
    Val::Null
}
//= 373492c5 condition:psychicterrain.onBasePower
//= d463aca1 condition:psychicterrain.onBasePower
pub fn psychicterrain_base_power(b: &mut Battle, a: &Args) -> Val {
    boost(b, a, ty::PSYCHIC)
}
