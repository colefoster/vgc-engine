//! Handlers on moves, and on the conditions Showdown defines with them: E.

use super::super::prelude::*;

//= e6f4e588 condition:encore.onStart
pub fn encore_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = b.p(p);
    let mut id = k.last_move;
    if b.md(id).is(mp::IS_MAX) && k.last_move_base != 0 {
        id = k.last_move_base;
    }
    if id == 0 || k.last_move_z || b.md(id).is(mp::IS_MAX) || b.has_vol(p, cn::DYNAMAX) || b.md(id).is(mp::IS_Z) || b.md(id).flag(mf::FAILENCORE) || b.p(p).slot(id).is_none_or(|s| s.pp == 0) {
        return Val::F;
    }
    b.stm().mv = id;
    add!(b, "|-start|{}|Encore", b.nm(p));
    if b.will_move(p).is_none() {
        b.stm().duration += 1;
    }
    Val::U
}
//= f8cace6f condition:encore.onStart
pub fn encore_start_g4(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let id = b.p(p).last_move;
    if id == 0 || b.md(id).flag(mf::FAILENCORE) || b.p(p).slot(id).is_none_or(|s| s.pp == 0) {
        return Val::F;
    }
    b.stm().mv = id;
    add!(b, "|-start|{}|Encore", b.nm(p));
    if id == mv::PURSUIT {
        b.add_volatile(p, cn::PURSUIT, p, Fx::of(Eff::mv(mv::PURSUIT)));
    }
    Val::U
}
//= ac0a3433 condition:encore.onOverrideAction
pub fn encore_override_action(b: &mut Battle, a: &Args) -> Val {
    let id = b.st().mv;
    if a.fx.e == Eff::mv(id) { Val::U } else { Val::E(Eff::mv(id)) }
}
//= 6fe02e6f condition:encore.onResidual
pub fn encore_residual(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).slot(b.st().mv).is_none_or(|s| s.pp == 0) {
        b.remove_volatile(a.target, cn::ENCORE);
    }
    Val::U
}
//= 36622c5c condition:encore.onEnd
pub fn encore_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Encore", b.nm(a.target));
    Val::U
}
//= 8eeaf70e condition:encore.onDisableMove
pub fn encore_disable_move(b: &mut Battle, a: &Args) -> Val {
    let id = b.st().mv;
    if b.p(a.target).has_move(id) {
        disable_others(b, a.target, id, Fx::NONE);
    }
    Val::U
}
//= 84922338 condition:encore.durationCallback
pub fn encore_duration(b: &mut Battle, _: &Args) -> Val {
    Val::N(b.prng.range(4, 9) as f64)
}

//= 2fc1cbeb condition:endure.onStart
pub fn endure_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Endure", b.nm(a.target));
    Val::U
}
//= 68f2791f condition:endure.onDamage
pub fn endure_damage_g4(b: &mut Battle, a: &Args) -> Val {
    let future = a.fx.m != NOMV && b.m(a.fx.m).flag(mf::FUTUREMOVE);
    if b.is_move(a.fx) && !future && a.relay.n0() >= b.p(a.target).hp as f64 {
        add!(b, "|-activate|{}|move: Endure", b.nm(a.target));
        return Val::N(b.p(a.target).hp as f64 - 1.0);
    }
    Val::U
}
//= 9cca8c53 condition:encore.onStart
pub fn encore_start_g2(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let id = b.p(p).last_move_encore;
    if id == 0 || b.md(id).flag(mf::FAILENCORE) || b.p(p).slot(id).is_none_or(|s| s.pp == 0) {
        return Val::F;
    }
    b.stm().mv = id;
    add!(b, "|-start|{}|Encore", b.nm(p));
    if id == mv::PURSUIT {
        b.add_volatile(p, cn::PURSUIT, p, Fx::of(Eff::mv(mv::PURSUIT)));
    }
    Val::U
}

//= af1c432f move:echoedvoice.basePowerCallback
pub fn echoedvoice_base_power(b: &mut Battle, a: &Args) -> Val {
    let n = b.field.pseudo.get(cn::ECHOEDVOICE).map_or(1, |s| s.d[0]);
    Val::N(b.m(a.fx.m).bp as f64 * n as f64)
}
//= 520a6e1b move:echoedvoice.onTryMove
pub fn echoedvoice_try_move(b: &mut Battle, _: &Args) -> Val {
    b.add_pseudo_weather(cn::ECHOEDVOICE, NONE, Fx::NONE);
    Val::U
}
//= f8b82b6d condition:echoedvoice.onFieldStart
/// `d[0]`: multiplier.
pub fn echoedvoice_field_start(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 1;
    Val::U
}
//= 30e9dde8 condition:echoedvoice.onFieldRestart
pub fn echoedvoice_field_restart(b: &mut Battle, _: &Args) -> Val {
    let s = b.stm();
    if s.duration != 2 {
        s.duration = 2;
        if s.d[0] < 5 {
            s.d[0] += 1;
        }
    }
    Val::U
}
//= d2500207 move:eeriespell.secondaries[0].onHit
pub fn eeriespell_secondary(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    let k = b.p(t);
    let mut id = k.last_move;
    if k.hp == 0 || id == 0 || k.last_move_z || b.md(id).is(mp::IS_Z) {
        return Val::U;
    }
    if b.md(id).is(mp::IS_MAX) && k.last_move_base != 0 {
        id = k.last_move_base;
    }
    let n = b.deduct_pp(t, id, 3);
    if n > 0 {
        add!(b, "|-activate|{}|move: Eerie Spell|{}|{n}", b.nm(t), b.name(Eff::mv(id)));
    }
    Val::U
}
//= 79db9cd7 move:electrify.onTryHit
pub fn electrify_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.will_move(a.target).is_none() && b.p(a.target).active_turns != 0 { Val::F } else { Val::U }
}
//= 870a5acb condition:electrify.onStart
pub fn electrify_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Electrify", b.nm(a.target));
    Val::U
}
//= 88cbb6ab condition:electrify.onModifyType
pub fn electrify_modify_type(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).id != mv::STRUGGLE {
        b.mm(a.fx.m).ty = ty::ELECTRIC;
    }
    Val::U
}
fn electroball_power(ratio: f64) -> Val {
    Val::N([40.0, 60.0, 80.0, 120.0, 150.0][ratio.min(4.0) as usize])
}
//= 54ea1c65 move:electroball.basePowerCallback
pub fn electroball_base_power(b: &mut Battle, a: &Args) -> Val {
    let ratio = (b.get_stat(a.target, SPE, false, false) / b.get_stat(a.source, SPE, false, false)).floor();
    electroball_power(if ratio.is_finite() { ratio } else { 0.0 })
}
//= 4f253721 move:electroball.basePowerCallback
pub fn electroball_base_power_g5(b: &mut Battle, a: &Args) -> Val {
    let own = b.get_stat(a.target, SPE, false, false);
    electroball_power((own / b.get_stat(a.source, SPE, false, false).max(1.0)).floor())
}
//= 13bbb4fc move:embargo.onTryHit
pub fn embargo_try_hit_g4(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.ability == ab::MULTITYPE || k.item == it::GRISEOUSORB { Val::F } else { Val::U }
}
//= 87562c38 condition:embargo.onStart
pub fn embargo_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    add!(b, "|-start|{}|Embargo", b.nm(p));
    b.single(ev::END, crate::dex::pre::ON, Eff::it(b.p(p).item), b.iref(p), p, NONE, Fx::NONE, Val::U);
    Val::U
}
//= ba1d9c36 condition:embargo.onEnd
pub fn embargo_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Embargo", b.nm(a.target));
    Val::U
}
//= 977df63a move:endeavor.damageCallback
pub fn endeavor_damage(b: &mut Battle, a: &Args) -> Val {
    Val::N(b.undynamaxed_hp(a.source) as f64 - b.p(a.target).hp as f64)
}
//= 04877acb move:endeavor.onTryImmunity
/// `onTryImmunity(target, pokemon)`
pub fn endeavor_try_immunity(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.p(a.source).hp < b.p(a.target).hp)
}
//= 9db3974c move:endeavor.onTry
pub fn endeavor_try_g4(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).hp < b.p(a.source).hp {
        return Val::U;
    }
    add!(b, "|-fail|{}", b.nm(a.target));
    Val::Null
}
//= cf906ad1 condition:endure.onDamage
pub fn endure_damage(b: &mut Battle, a: &Args) -> Val {
    let hp = b.p(a.target).hp as f64;
    if b.is_move(a.fx) && a.relay.n0() >= hp {
        add!(b, "|-activate|{}|move: Endure", b.nm(a.target));
        return Val::N(hp - 1.0);
    }
    Val::U
}
//= 1d6aa006 move:entrainment.onTryHit
pub fn entrainment_try_hit(b: &mut Battle, a: &Args) -> Val {
    use crate::ids::af;
    let (t, p) = (b.p(a.target).ability, b.p(a.source).ability);
    let flags = |x: u16| b.dex.abilities[x as usize].flags;
    let fails = a.target == a.source
        || b.has_vol(a.target, cn::DYNAMAX)
        || t == p
        || flags(t) & af::CANTSUPPRESS != 0
        || t == ab::TRUANT
        || flags(p) & af::NOENTRAIN != 0;
    if fails { Val::F } else { Val::U }
}
//= d272eae6 move:entrainment.onHit
pub fn entrainment_hit(b: &mut Battle, a: &Args) -> Val {
    let old = b.set_ability(a.target, b.p(a.source).ability, a.source, Fx::NONE, false, false);
    if !old.truthy() {
        return old;
    }
    if !b.is_ally(a.target, a.source) {
        // 'external'
        b.pm(a.target).volatile_staleness = 2;
    }
    Val::U
}
/// `this.field.isTerrain(terrain) && source.isGrounded()`
pub fn grounded_on(b: &mut Battle, p: P, terrain: u16) -> bool {
    b.is_terrain(terrain) && b.is_grounded(p, false).truthy()
}
//= a1ea2ed5 move:expandingforce.onBasePower
pub fn expandingforce_base_power(b: &mut Battle, a: &Args) -> Val {
    if grounded_on(b, a.target, cn::PSYCHICTERRAIN) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= f60b7ea2 move:expandingforce.onModifyMove
pub fn expandingforce_modify_move(b: &mut Battle, a: &Args) -> Val {
    if grounded_on(b, a.target, cn::PSYCHICTERRAIN) {
        b.mm(a.fx.m).tg = crate::dex::Tg::AllAdjacentFoes;
    }
    Val::U
}
//= d61b7b9b move:electroshot.onTryMove
pub fn electroshot_try_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let id = b.m(a.fx.m).id;
    if b.end_charge(p, id) {
        return Val::U;
    }
    add!(b, "|-prepare|{}|{}", b.nm(p), b.name(a.fx.e));
    b.boost(Boosts::of(&[(SPA, 1)]), p, p, a.fx, false, false);
    if matches!(b.weather_of(p), cn::RAINDANCE | cn::PRIMORDIALSEA) {
        b.attr_last_move("[still]");
        if b.log.is_some() {
            let line = format!("|-anim|{}|{}|{}", b.nm(p), b.name(a.fx.e), b.nm(a.source));
            b.add_move(line);
        }
        return Val::U;
    }
    charge(b, a)
}
//= 56c14ac7 condition:encore.onStart
/// The move the target has queued is changed at once.
pub fn encore_start_champions(b: &mut Battle, a: &Args) -> Val {
    let queued = b.will_move(a.target).map(|i| b.queue[i].mv);
    let r = encore_start(b, a);
    let id = b.st().mv;
    if r == Val::U && queued.is_some_and(|m| m != id) && !b.has_item(a.target, it::MENTALHERB) {
        b.change_action(a.target, Action { mv: id, ..Action::new(Ch::Move, a.target) });
    }
    r
}
