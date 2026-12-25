//! Handlers on items, and on their conditions: W.

use super::super::prelude::*;
use crate::ids::sp;

//= 9e28abd8 item:wacanberry.onSourceModifyDamage
pub fn wacanberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::ELECTRIC)
}
//= 61c83e37 item:watergem.onSourceTryPrimaryHit
pub fn watergem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PLEDGECOMBO) { Val::U } else { use_gem(b, a, ty::WATER) }
}
//= 54c3caac item:weaknesspolicy.onDamagingHit
pub fn weaknesspolicy_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    let d = b.md(k.id);
    let fixed = k.damage.is_some_and(|x| x != 0) || d.damage != crate::dex::FixedDamage::None || d.hit.eff.has(ev::DAMAGE_CALLBACK, 0);
    if !fixed && b.hit_data(a, a.target).type_mod > 0 {
        b.use_item(a.target, NONE, Fx::NONE);
    }
    Val::U
}
/// The lowered stats, a bit each.
fn lowered(b: &Battle, p: P) -> i16 {
    b.p(p).boosts.iter().enumerate().fold(0, |m, (i, &v)| if v < 0 { m | 1 << i } else { m })
}
/// `setBoost` to 0 of each stat in `m`, and the line that goes with it.
fn restore(b: &mut Battle, p: P, m: i16) {
    for (i, v) in b.pm(p).boosts.iter_mut().enumerate() {
        if m >> i & 1 != 0 {
            *v = 0;
        }
    }
    add!(b, "|-clearnegativeboost|{}|[silent]", b.nm(p));
}
//= 41496c04 item:whiteherb.onStart
/// `d[0]`: `effectState.boosts`, the stats to set back to 0.
pub fn whiteherb_start(b: &mut Battle, a: &Args) -> Val {
    let m = lowered(b, a.target);
    b.stm().d[0] = m;
    if m != 0 {
        b.use_item(b.st().target, NONE, Fx::NONE);
    }
    b.stm().d[0] = 0;
    Val::U
}
//= 8035350d item:whiteherb.onAnyAfterMega
//= 5ab01e28 item:whiteherb.onAnyAfterMove
//= af9e065e item:whiteherb.onResidual
pub fn whiteherb_again(b: &mut Battle, a: &Args) -> Val {
    super::super::abilities::p::start_again(b, a)
}
//= ed458e5d item:whiteherb.onUse
pub fn whiteherb_use(b: &mut Battle, a: &Args) -> Val {
    restore(b, a.target, b.st().d[0]);
    Val::U
}
//= b3d83852 item:whiteherb.fling.effect
pub fn whiteherb_fling(b: &mut Battle, a: &Args) -> Val {
    let m = lowered(b, a.target);
    if m != 0 {
        restore(b, a.target, m);
    }
    Val::U
}
//= ce15c930 item:widelens.onSourceModifyAccuracy
pub fn widelens_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) { b.chain_modify(4505.0, 4096.0) } else { Val::U }
}
//= 9e2f3290 item:widelens.onSourceModifyAccuracy
pub fn widelens_modify_accuracy_g4(_: &mut Battle, a: &Args) -> Val {
    if let Val::N(x) = a.relay { Val::N(x * 1.1) } else { Val::U }
}
//= 056733ed item:wikiberry.onEat
pub fn wikiberry_eat(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 3.0, SPA)
}
//= db174da2 item:wikiberry.onEat
pub fn wikiberry_eat_g7(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 2.0, SPA)
}
//= 5b72c4a6 item:wikiberry.onEat
pub fn wikiberry_eat_g6(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 8.0, SPA)
}
//= 2fb5ca58 item:wiseglasses.onBasePower
pub fn wiseglasses_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Special { b.chain_modify(4505.0, 4096.0) } else { Val::U }
}
//= abd06d65 item:wellspringmask.onBasePower
pub fn wellspringmask_base_power(b: &mut Battle, a: &Args) -> Val {
    super::c::mask(b, a, [sp::OGERPONWELLSPRING, sp::OGERPONWELLSPRINGTERA])
}
