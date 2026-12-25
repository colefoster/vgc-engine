//! Handlers on items, and on their conditions: E.

use super::super::prelude::*;

//= 8e52039d item:enigmaberry.onTryEatItem
/// `onTryEatItem(item, pokemon)`
pub fn sitrusberry_try_eat(b: &mut Battle, a: &Args) -> Val {
    let x = b.base_maxhp(a.target) / 4.0;
    if b.run_event(ev::TRY_HEAL, a.target, NONE, b.effect, Val::N(x)).truthy() { Val::U } else { Val::F }
}
//= 37db1e30 item:expertbelt.onModifyDamage
pub fn expertbelt_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.hit_data(a, a.source).type_mod > 0 { b.chain_modify(4915.0, 4096.0) } else { Val::U }
}
//= 417e801b item:earthplate.onBasePower
pub fn earthplate_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::GROUND)
}
//= 50a944bd item:electricgem.onSourceTryPrimaryHit
pub fn electricgem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PLEDGECOMBO) { Val::U } else { use_gem(b, a, ty::ELECTRIC) }
}
//= 72c1f5b2 item:ejectbutton.onAfterMoveSecondary
pub fn ejectbutton_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    let (t, s) = (a.target, a.source);
    if !is_poke(s) || s == t || b.p(t).hp == 0 || a.fx.m == NOMV || b.mc(a) == Cat::Status || b.m(a.fx.m).flag(mf::FUTUREMOVE) {
        return Val::U;
    }
    let k = b.p(t);
    if b.can_switch(k.side) == 0 || k.force_switch_flag || k.being_called_back || b.is_sky_dropped(t) {
        return Val::U;
    }
    if b.has_vol(t, cn::COMMANDING) || b.has_vol(t, cn::COMMANDED) || someone_leaves(b) {
        return Val::U;
    }
    b.pm(t).switch_flag = SW_YES;
    if b.use_item(t, NONE, Fx::NONE) {
        b.pm(s).switch_flag = SW_NO;
    } else {
        b.pm(t).switch_flag = SW_NO;
    }
    Val::U
}
/// Some active Pokemon has `switchFlag === true`.
fn someone_leaves(b: &Battle) -> bool {
    b.all_active(false).into_iter().any(|p| b.p(p).switch_flag == SW_YES)
}
//= 704ca331 item:ejectpack.onAfterBoost
/// `d[0]`: `effectState.eject`.
pub fn ejectpack_after_boost(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] != 0 || (b.active_move != NOMV && b.m(b.active_move).id == mv::PARTINGSHOT) {
        return Val::U;
    }
    if matches!(a.relay, Val::B(x) if x.iter().any(|(_, v)| v < 0)) {
        b.stm().d[0] = 1;
    }
    Val::U
}
//= b3ccbcfd item:ejectpack.onAnySwitchIn
//= eade6c69 item:ejectpack.onAnyAfterMega
//= d3713023 item:ejectpack.onAnyAfterMove
//= 1bd577a0 item:ejectpack.onResidual
pub fn ejectpack_eject(b: &mut Battle, _: &Args) -> Val {
    let s = b.st();
    if s.d[0] != 0 {
        b.use_item(s.target, NONE, Fx::NONE);
        b.stm().d[0] = 0;
    }
    Val::U
}
//= e231fa69 item:ejectpack.onUseItem
/// `onUseItem(item, pokemon)`
pub fn ejectpack_use_item(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let stays = b.can_switch(b.p(p).side) == 0 || b.has_vol(p, cn::COMMANDING) || b.has_vol(p, cn::COMMANDED) || someone_leaves(b);
    Val::b(!stays)
}
//= d17a47aa item:ejectpack.onUse
pub fn ejectpack_use(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).switch_flag = SW_YES;
    Val::U
}
//= 629c71ea item:ejectpack.onEnd
pub fn ejectpack_end(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 0;
    Val::U
}
//= 3f14ce3b item:electricseed.onStart
pub fn electricseed_start(b: &mut Battle, a: &Args) -> Val {
    seed_start(b, a, cn::ELECTRICTERRAIN)
}
//= f1bdd407 item:electricseed.onTerrainChange
pub fn electricseed_terrain_change(b: &mut Battle, a: &Args) -> Val {
    seed_terrain_change(b, a, cn::ELECTRICTERRAIN)
}
//= 8f03c1b3 item:enigmaberry.onHit
pub fn enigmaberry_hit(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    if a.fx.m != NOMV && b.hit_data(a, t).type_mod > 0 && b.eat_item(t, false, NONE, Fx::NONE) {
        b.heal_t(b.base_maxhp(t) / 4.0);
    }
    Val::U
}
//= 6f14e220 item:eviolite.onModifyDef
//= b43207df item:eviolite.onModifySpD
pub fn eviolite_modify_defenses(b: &mut Battle, a: &Args) -> Val {
    if b.dex.species[b.p(a.target).base_species as usize].nfe { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= dd965fa6 item:ejectbutton.onAfterMoveSecondary
/// The attacker's own `switchFlag` stays.
pub fn ejectbutton_after_move_secondary_champions(b: &mut Battle, a: &Args) -> Val {
    let was = if is_poke(a.source) { b.p(a.source).switch_flag } else { SW_NO };
    let r = ejectbutton_after_move_secondary(b, a);
    if is_poke(a.source) && a.source != a.target {
        b.pm(a.source).switch_flag = was;
    }
    r
}
