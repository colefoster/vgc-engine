//! Handlers on moves, and on the conditions Showdown defines with them: N.

use super::super::prelude::*;

//= 4a430185 condition:nightmare.onStart
pub fn nightmare_start(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != cn::SLP && !b.has_ability(a.target, ab::COMATOSE) {
        return Val::F;
    }
    add!(b, "|-start|{}|Nightmare", b.nm(a.target));
    Val::U
}
//= 6454c59a condition:nightmare.onAfterMoveSelf
pub fn nightmare_after_move_self_g2(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status == cn::SLP {
        b.dmg(b.base_maxhp(a.target) / 4.0);
    }
    Val::U
}
//= 7399fc6b move:naturalgift.onModifyType
pub fn naturalgift_modify_type(b: &mut Battle, a: &Args) -> Val {
    if !b.ignoring_item(a.target) {
        if let Some((_, t)) = b.dex.items[b.p(a.target).item as usize].natural_gift {
            b.mm(a.fx.m).ty = t;
        }
    }
    Val::U
}
//= dd916060 move:naturalgift.onPrepareHit
pub fn naturalgift_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    let p = a.source;
    let item = b.p(p).item;
    if b.ignoring_item(p) {
        return Val::F;
    }
    let Some((bp, _)) = b.dex.items[item as usize].natural_gift else { return Val::F };
    b.mm(a.fx.m).bp = bp.into();
    b.set_item(p, 0, NONE, Fx::NONE);
    b.pm(p).last_item = item;
    b.pm(p).used_item_this_turn = true;
    b.run_event(ev::AFTER_USE_ITEM, p, NONE, Fx::NONE, Val::E(Eff::it(item)));
    Val::U
}
//= 9c1a9478 move:naturepower.onTryHit
pub fn naturepower_try_hit(b: &mut Battle, a: &Args) -> Val {
    let mut id = mv::TRIATTACK;
    for (c, x) in [
        (cn::ELECTRICTERRAIN, mv::THUNDERBOLT), (cn::GRASSYTERRAIN, mv::ENERGYBALL), (cn::MISTYTERRAIN, mv::MOONBLAST),
        (cn::PSYCHICTERRAIN, mv::PSYCHIC),
    ] {
        if b.is_terrain(c) {
            id = x;
            break;
        }
    }
    b.use_move_id(id, a.source, Some(a.target), Fx::NONE);
    Val::Null
}
//= 6e794600 move:naturepower.onHit
pub fn naturepower_hit_g5(b: &mut Battle, a: &Args) -> Val {
    b.use_move_id(mv::EARTHQUAKE, a.target, None, Fx::NONE);
    Val::U
}
//= fa172a70 move:naturepower.onHit
pub fn naturepower_hit_g4(b: &mut Battle, a: &Args) -> Val {
    b.use_move_id(mv::TRIATTACK, a.target, None, Fx::NONE);
    Val::U
}
//= 80e88daa move:naturepower.onHit
pub fn naturepower_hit_g3(b: &mut Battle, a: &Args) -> Val {
    b.use_move_id(mv::SWIFT, a.target, None, Fx::NONE);
    Val::U
}
//= d41fda39 move:naturesmadness.damageCallback +1
pub fn naturesmadness_damage(b: &mut Battle, a: &Args) -> Val {
    Val::N((b.undynamaxed_hp(a.source) / 2).max(1) as f64)
}
//= c5290138 move:noretreat.onTry
pub fn noretreat_try(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::NORETREAT) { Val::F } else { Val::U }
}
//= 66c2a138 condition:noretreat.onStart
pub fn noretreat_start(b: &mut Battle, a: &Args) -> Val {
    if !b.add_volatile(a.target, cn::TRAPPED, NONE, Fx::NONE).truthy() {
        return Val::F;
    }
    add!(b, "|-start|{}|move: No Retreat", b.nm(a.target));
    Val::U
}
//= 95d86887 condition:noretreat.onStart
pub fn noretreat_start_champions(b: &mut Battle, a: &Args) -> Val {
    noretreat_start(b, a);
    Val::U
}
