//! Handlers on abilities, and on their conditions: L.

use super::super::prelude::*;
use crate::dex::Tg;

//= 3f9bee10 ability:lightmetal.onModifyWeight
pub fn lightmetal_modify_weight(_: &mut Battle, a: &Args) -> Val {
    Val::N(trunc(a.relay.n0() / 2.0))
}
/// `effect?.status`: a move that gives a status by itself, not by a secondary.
pub fn by_status_move(b: &Battle, a: &Args) -> bool {
    gives_status(b, a)
}
/// `onSetStatus` of an ability that keeps a status away.
pub fn no_status(b: &mut Battle, a: &Args) -> Val {
    if by_status_move(b, a) {
        add!(b, "|-immune|{}|[from] ability: {}", b.nm(a.target), b.name(b.effect.e));
    }
    Val::F
}
fn leafguard_sun(b: &Battle, p: P) -> bool {
    weather_on(b, p, cn::SUNNYDAY) || weather_on(b, p, cn::DESOLATELAND)
}
//= 95a70e15 ability:leafguard.onSetStatus
pub fn leafguard_set_status(b: &mut Battle, a: &Args) -> Val {
    if leafguard_sun(b, a.target) { no_status(b, a) } else { Val::U }
}
//= dff96875 ability:leafguard.onSetStatus
pub fn leafguard_set_status_g4(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e != Eff::mv(mv::REST) && b.effective_weather() == cn::SUNNYDAY { Val::F } else { Val::U }
}
//= eb864723 ability:leafguard.onTryAddVolatile
pub fn leafguard_try_add_volatile(b: &mut Battle, a: &Args) -> Val {
    if a.relay != Val::E(Eff::cn(cn::YAWN)) || !leafguard_sun(b, a.target) {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] ability: Leaf Guard", b.nm(a.target));
    Val::Null
}
/// Protean and Libero before gen 9: the user takes the move's type every time.
pub fn become_move_type(b: &mut Battle, a: &Args) -> Val {
    let (p, k) = (a.target, *b.m(a.fx.m));
    let snatched = k.source_effect == Eff::cn(cn::SNATCH) || k.source_effect == Eff::mv(mv::SNATCH);
    if k.has_bounced || k.flag(mf::FUTUREMOVE) || snatched || k.is(mp::CALLS_MOVE) {
        return Val::U;
    }
    if k.ty != ty::UNKNOWN && b.types(p).list() != [k.ty] && b.set_type(p, Types::of(&[k.ty]), false) {
        add!(b, "|-start|{}|typechange|{}|[from] ability: {}", b.nm(p), ty::NAMES[k.ty as usize], b.name(b.effect.e));
    }
    Val::U
}
//= 0331fdd5 ability:libero.onPrepareHit
pub fn libero_prepare_hit_g8(b: &mut Battle, a: &Args) -> Val {
    become_move_type(b, a)
}
/// Lightning Rod and Motor Drive: a move of one type raises a stat and does nothing else.
pub fn absorb_boost(b: &mut Battle, a: &Args, t: u8, stat: usize) -> Val {
    if a.target == a.source || b.mt(a) != t {
        return Val::U;
    }
    if !b.boost(Boosts::of(&[(stat, 1)]), NONE, NONE, Fx::NONE, false, false).truthy() {
        add!(b, "|-immune|{}|[from] ability: {}", b.nm(a.target), b.name(b.effect.e));
    }
    Val::Null
}
//= 2099b5e8 ability:lightningrod.onTryHit
pub fn lightningrod_try_hit(b: &mut Battle, a: &Args) -> Val {
    absorb_boost(b, a, ty::ELECTRIC, SPA)
}
/// `onAnyRedirectTarget(target, source, source2, move)`: the target is the relay value, the source is the user.
/// Lightning Rod and Storm Drain, for type `t`.
pub fn redirect_type(b: &mut Battle, a: &Args, t: u8) -> Val {
    let (me, k) = (b.st().target, *b.m(a.fx.m));
    if k.ty != t || k.flag(mf::PLEDGECOMBO) {
        return Val::U;
    }
    let tg = if matches!(k.tg, Tg::RandomNormal | Tg::AdjacentFoe) { Tg::Normal } else { k.tg };
    if !b.valid_target_loc(b.loc_of(a.target, me), a.target, tg) {
        return Val::U;
    }
    b.mm(a.fx.m).props &= !mp::SMART_TARGET;
    if a.relay != Val::P(me) {
        add!(b, "|-activate|{}|ability: {}", b.nm(me), b.name(b.effect.e));
    }
    Val::P(me)
}
//= 3f813fbb ability:lightningrod.onAnyRedirectTarget
pub fn lightningrod_redirect_target(b: &mut Battle, a: &Args) -> Val {
    redirect_type(b, a, ty::ELECTRIC)
}
//= 36ef0cb3 ability:lightningrod.onFoeRedirectTarget
pub fn lightningrod_redirect_target_g3(b: &mut Battle, a: &Args) -> Val {
    let (me, k) = (b.st().target, *b.m(a.fx.m));
    if b.md(k.id).ty == ty::ELECTRIC && b.valid_target_loc(b.loc_of(a.target, me), a.target, k.tg) { Val::P(me) } else { Val::U }
}
/// `onUpdate` of an ability that cures a status.
pub fn cure_own(b: &mut Battle, a: &Args, statuses: &[u16]) -> Val {
    if statuses.contains(&b.p(a.target).status) {
        add!(b, "|-activate|{}|ability: {}", b.nm(a.target), b.name(b.effect.e));
        b.cure_status(a.target, false);
    }
    Val::U
}
//= 7e4e9e59 ability:limber.onUpdate
pub fn limber_update(b: &mut Battle, a: &Args) -> Val {
    cure_own(b, a, &[cn::PAR])
}
//= 1e64e932 ability:limber.onSetStatus
pub fn limber_set_status(b: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::PAR)) { no_status(b, a) } else { Val::U }
}
/// The healing Pokemon is the event's target, the holder its source.
fn drains(a: &Args) -> bool {
    let e = a.fx.e;
    e == Eff::cn(cn::DRAIN) || e == Eff::cn(cn::LEECHSEED) || e == Eff::mv(mv::LEECHSEED)
}
//= 48f5a31d ability:liquidooze.onSourceTryHeal
pub fn liquidooze_try_heal(b: &mut Battle, a: &Args) -> Val {
    if !drains(a) && a.fx.e != Eff::mv(mv::STRENGTHSAP) {
        return Val::U;
    }
    b.dmg(a.relay.n0());
    Val::ZERO
}
//= 3372f37d ability:liquidooze.onSourceTryHeal
pub fn liquidooze_try_heal_g6(b: &mut Battle, a: &Args) -> Val {
    if !drains(a) {
        return Val::U;
    }
    let mut v = [a.relay];
    b.spread_damage(&mut v, &[a.target], a.source, b.effect, true);
    Val::ZERO
}
//= eac50844 ability:liquidooze.onSourceTryHeal
pub fn liquidooze_try_heal_g4(b: &mut Battle, a: &Args) -> Val {
    if b.active_move != NOMV && b.m(b.active_move).id == mv::DREAMEATER { Val::U } else { liquidooze_try_heal_g6(b, a) }
}
//= 30b85957 ability:liquidvoice.onModifyType
pub fn liquidvoice_modify_type(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::SOUND) && !b.has_vol(a.target, cn::DYNAMAX) {
        b.mm(a.fx.m).ty = ty::WATER;
    }
    Val::U
}
//= 3f933fbd ability:longreach.onModifyMove
pub fn longreach_modify_move(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).flags &= !mf::CONTACT;
    Val::U
}
//= df7238d5 ability:lingeringaroma.onDamagingHit
pub fn lingeringaroma_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    super::m::spreads(b, a, ab::LINGERINGAROMA)
}
//= be8158aa ability:libero.onPrepareHit
//= b4490b22 ability:protean.onPrepareHit
/// `d[0]`: `libero` / `protean`, once each time the holder is out.
pub fn libero_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] != 0 {
        return Val::U;
    }
    let (p, k) = (a.target, *b.m(a.fx.m));
    let snatched = k.source_effect == Eff::cn(cn::SNATCH) || k.source_effect == Eff::mv(mv::SNATCH);
    if k.has_bounced || k.flag(mf::FUTUREMOVE) || snatched || k.is(mp::CALLS_MOVE) {
        return Val::U;
    }
    if k.ty != ty::UNKNOWN && b.types(p).list() != [k.ty] && b.set_type(p, Types::of(&[k.ty]), false) {
        b.stm().d[0] = 1;
        add!(b, "|-start|{}|typechange|{}|[from] ability: {}", b.nm(p), ty::NAMES[k.ty as usize], b.name(b.effect.e));
    }
    Val::U
}
