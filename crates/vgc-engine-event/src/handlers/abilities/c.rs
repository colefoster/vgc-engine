//! Handlers on abilities, and on their conditions: C.

use super::super::prelude::*;

//= 60e7b35e ability:cutecharm.onDamagingHit
pub fn cutecharm_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) && b.random_chance(3.0, 10) {
        b.add_volatile(a.source, cn::ATTRACT, b.st().target, Fx::NONE);
    }
    Val::U
}
//= 19229b91 ability:chillingneigh.onSourceAfterFaint
/// `onSourceAfterFaint(length, target, source, effect)`
pub fn moxie_after_faint(b: &mut Battle, a: &Args) -> Val {
    if b.is_move(a.fx) {
        b.boost(Boosts::of(&[(ATK, a.relay.n0() as i8)]), a.source, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 9bd72935 ability:cutecharm.onDamagingHit
pub fn cutecharm_damaging_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) && b.random_chance(3.0, 10) {
        b.add_volatile(a.source, cn::ATTRACT, b.st().target, Fx::NONE);
    }
    Val::U
}
//= 1b8a710b ability:clearbody.onTryBoost
pub fn clearbody_try_boost(b: &mut Battle, a: &Args) -> Val {
    stat_guard(b, a, None, true, "Clear Body")
}
//= d390703f ability:cloudnine.onSwitchIn
pub fn cloudnine_switch_in(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-ability|{}|Cloud Nine", b.nm(a.target));
    super::a::airlock_start(b, a)
}
//= 52ae8e82 ability:cheekpouch.onEatItem
pub fn cheekpouch_eat_item(b: &mut Battle, a: &Args) -> Val {
    b.heal_t(b.base_maxhp(a.target) / 3.0);
    Val::U
}
//= 1fde3782 ability:chlorophyll.onModifySpe
pub fn chlorophyll_modify_spe(b: &mut Battle, a: &Args) -> Val {
    if sun_on(b, a.target) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
/// The shared part of Color Change; `None`: nothing to change.
fn change_color(b: &mut Battle, a: &Args) -> Option<bool> {
    let (t, mt) = (a.target, b.mt(a));
    if !b.p(t).is_active || !b.is_move(a.fx) || b.mc(a) == Cat::Status || mt == ty::UNKNOWN || b.has_type(t, mt) {
        return None;
    }
    if !b.set_type(t, Types::of(&[mt]), false) {
        return Some(false);
    }
    add!(b, "|-start|{}|typechange|{}|[from] ability: Color Change", b.nm(t), ty::NAMES[mt as usize]);
    Some(true)
}
//= 1c2d1a48 ability:colorchange.onAfterMoveSecondary
pub fn colorchange_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    if b.p(t).hp == 0 {
        return Val::U;
    }
    match change_color(b, a) {
        Some(false) => return Val::F,
        Some(true) if b.per_half == 2 && b.p(t).position == 1 => {
            // Curse is now aimed at the holder.
            if let Some(i) = b.will_move(t) {
                if b.queue.v[i].mv == mv::CURSE {
                    b.queue.v[i].target_loc = -1;
                }
            }
        }
        _ => {}
    }
    Val::U
}
//= 26ab3d24 ability:colorchange.onDamagingHit
pub fn colorchange_damaging_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if a.relay.truthy() && b.p(a.target).hp != 0 && change_color(b, a) == Some(false) { Val::F } else { Val::U }
}
//= 561a930b ability:comatose.onStart
pub fn comatose_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-ability|{}|Comatose", b.nm(a.target));
    Val::U
}
//= 40b962d1 ability:comatose.onSetStatus
pub fn comatose_set_status(b: &mut Battle, a: &Args) -> Val {
    if gives_status(b, a) {
        add!(b, "|-immune|{}|[from] ability: Comatose", b.nm(a.target));
    }
    Val::F
}
//= d42b3ba6 ability:competitive.onAfterEachBoost
pub fn competitive_after_each_boost(b: &mut Battle, a: &Args) -> Val {
    on_foe_drop(b, a, SPA, "In Gen 8, Court Change Sticky Web counts as lowering your own Speed, and Competitive only affects stats lowered by foes.")
}
//= 11a1ead7 ability:compoundeyes.onSourceModifyAccuracy
pub fn compoundeyes_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) { b.chain_modify(5325.0, 4096.0) } else { Val::U }
}
//= 932023cf ability:compoundeyes.onSourceModifyAccuracy
pub fn compoundeyes_modify_accuracy_g4(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) { b.chain_modify(1.3, 1.0) } else { Val::U }
}
//= 3a33686d ability:contrary.onChangeBoost
/// It changes the table it is given and returns nothing.
pub fn contrary_change_boost(_: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    if a.fx.e.slug() == "zpower" {
        return Val::U;
    }
    x.iter().for_each(|(s, v)| x.set(s, -v));
    Val::B(x)
}
//= 827e61f3 ability:cottondown.onDamagingHit
pub fn cottondown_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    let mut activated = false;
    for p in b.all_active(false) {
        if p == a.target || b.p(p).fainted {
            continue;
        }
        if !activated {
            add!(b, "|-ability|{}|Cotton Down", b.nm(a.target));
            activated = true;
        }
        b.boost(Boosts::of(&[(SPE, -1)]), p, a.target, Fx::NONE, true, false);
    }
    Val::U
}
//= 26b010a2 ability:curiousmedicine.onStart
pub fn curiousmedicine_start(b: &mut Battle, a: &Args) -> Val {
    for q in b.allies(b.p(a.target).side, false) {
        if b.is_adjacent(a.target, q) {
            b.clear_boosts(q);
            add!(b, "|-clearboost|{}|[from] ability: Curious Medicine|[of] {}", b.nm(q), b.nm(a.target));
        }
    }
    Val::U
}
//= bf432093 ability:cursedbody.onDamagingHit
pub fn cursedbody_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.source, cn::DISABLE) {
        return Val::U;
    }
    let k = b.m(a.fx.m);
    if !k.is(mp::IS_MAX) && !k.flag(mf::FUTUREMOVE) && k.id != mv::STRUGGLE && b.random_chance(3.0, 10) {
        b.add_volatile(a.source, cn::DISABLE, b.st().target, Fx::NONE);
    }
    Val::U
}
//= b73551aa ability:cutecharm.onDamagingHit
pub fn cutecharm_damaging_hit_g3(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) && b.random_chance(1.0, 3) {
        b.add_volatile(a.source, cn::ATTRACT, a.target, Fx::NONE);
    }
    Val::U
}
