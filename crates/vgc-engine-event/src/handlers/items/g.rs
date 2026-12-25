//! Handlers on items, and on their conditions: G.

use super::super::prelude::*;

//= c8ec7840 item:goldberry.onTryEatItem
pub fn goldberry_try_eat(b: &mut Battle, a: &Args) -> Val {
    if b.run_event(ev::TRY_HEAL, a.target, NONE, b.effect, Val::N(30.0)).truthy() { Val::U } else { Val::F }
}
//= f5944bec item:goldberry.onEat
pub fn goldberry_eat(b: &mut Battle, _: &Args) -> Val {
    b.heal_t(30.0);
    Val::U
}
//= 735b0837 item:ghostgem.onSourceTryPrimaryHit
pub fn ghostgem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::GHOST)
}
//= 8fdbbec8 item:grassgem.onSourceTryPrimaryHit
pub fn grassgem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PLEDGECOMBO) { Val::U } else { use_gem(b, a, ty::GRASS) }
}
//= d951fb3f item:groundgem.onSourceTryPrimaryHit
pub fn groundgem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::GROUND)
}
//= 3150a0dc item:ganlonberry.onEat item:keeberry.onEat
pub fn ganlonberry_eat(b: &mut Battle, _: &Args) -> Val {
    raise(b, DEF)
}
//= 442548ee item:grassyseed.onStart
pub fn grassyseed_start(b: &mut Battle, a: &Args) -> Val {
    seed_start(b, a, cn::GRASSYTERRAIN)
}
//= bf723455 item:grassyseed.onTerrainChange
pub fn grassyseed_terrain_change(b: &mut Battle, a: &Args) -> Val {
    seed_terrain_change(b, a, cn::GRASSYTERRAIN)
}
//= 216dba73 item:griseouscore.onBasePower item:griseousorb.onBasePower
pub fn griseousorb_base_power(b: &mut Battle, a: &Args) -> Val {
    if base_num(b, a.target) == 487 { orb_power(b, a, [ty::GHOST, ty::DRAGON]) } else { Val::U }
}
//= 0bb0098c item:griseousorb.onBasePower
pub fn griseousorb_base_power_g4(b: &mut Battle, a: &Args) -> Val {
    let own = b.dex.species[b.p(a.target).species as usize].num == 487;
    if own && matches!(b.mt(a), ty::GHOST | ty::DRAGON) { b.chain_modify(1.2, 1.0) } else { Val::U }
}
//= 665e0b28 item:griseouscore.onTakeItem item:griseousorb.onTakeItem
pub fn griseousorb_take(b: &mut Battle, a: &Args) -> Val {
    bound_to(b, a, 487)
}
