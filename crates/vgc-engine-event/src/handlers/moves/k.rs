//! Handlers on moves, and on the conditions Showdown defines with them: K.

use super::super::prelude::*;

//= 884e38ed move:knockoff.onAfterHit
pub fn knockoff_after_hit(b: &mut Battle, a: &Args) -> Val {
    let i = b.take_item(a.target, NONE);
    if i != 0 {
        add!(b, "|-enditem|{}|{}|[from] move: Knock Off|[of] {}", b.nm(a.target), b.name(Eff::it(i)), b.nm(a.source));
    }
    Val::U
}
//= 15e08ee1 move:knockoff.onAfterHit
pub fn knockoff_after_hit_g4(b: &mut Battle, a: &Args) -> Val {
    let item = Eff::it(b.p(a.target).item);
    if item.id() == 0 {
        return Val::U;
    }
    if b.run_event(ev::TAKE_ITEM, a.target, a.source, a.fx, Val::E(item)).truthy() {
        b.pm(a.target).item = 0;
        b.pm(a.target).item_knocked_off = true;
        b.touch();
        add!(b, "|-enditem|{}|{}|[from] move: Knock Off|[of] {}", b.nm(a.target), b.name(item), b.nm(a.source));
        if b.gen_ == 4 {
            b.hint("In Gen 4, Knock Off makes the Pok\u{e9}mon unable to obtain a new item.", true, NONE);
        }
    }
    Val::U
}
//= dc9bab8c condition:kingsshield.onStart
pub fn protect_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|Protect", b.nm(a.target));
    Val::U
}
//= c7827585 move:knockoff.onBasePower
/// `onBasePower(basePower, source, target, move)`
pub fn knockoff_base_power(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    let item = Eff::it(b.p(t).item);
    if !b.single(ev::TAKE_ITEM, crate::dex::pre::ON, item, b.iref(t), t, t, a.fx, Val::E(item)).truthy() {
        return Val::U;
    }
    if item.id() != 0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
/// `boost({atk: by}, source, target, getActiveMove("King's Shield"))` on contact.
fn kingsshield_drop(b: &mut Battle, a: &Args, by: i8) {
    if b.makes_contact(a.fx.m, a.source) {
        let m = b.new_move(mv::KINGSSHIELD);
        b.boost(Boosts::of(&[(ATK, by)]), a.source, a.target, b.mfx(m), false, false);
    }
}
fn kingsshield_try_hit(b: &mut Battle, a: &Args, by: i8) -> Val {
    let r = shield_try_hit(b, a);
    if r == Val::NotFail {
        kingsshield_drop(b, a, by);
    }
    r
}
/// `onTryHit` of the shields that let status moves through, up to what contact does.
pub fn shield_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.bypasses(a.fx, a.source, a.target, false) {
        return Val::U;
    }
    // No move before gen 8 has a smart target.
    if !b.no_longer_smart(a.fx.m) {
        add!(b, "|-activate|{}|move: Protect", b.nm(a.target));
    }
    if b.vol(a.source, cn::LOCKEDMOVE).is_some_and(|s| s.duration == 2) {
        b.delete_vol(a.source, cn::LOCKEDMOVE);
    }
    Val::NotFail
}
//= 4162e68a condition:kingsshield.onTryHit
pub fn kingsshield_try_hit_g8(b: &mut Battle, a: &Args) -> Val {
    kingsshield_try_hit(b, a, -1)
}
//= 2394fa30 condition:kingsshield.onTryHit
pub fn kingsshield_try_hit_g7(b: &mut Battle, a: &Args) -> Val {
    kingsshield_try_hit(b, a, -2)
}
fn kingsshield_hit(b: &mut Battle, a: &Args, by: i8) -> Val {
    if b.m(a.fx.m).z_or_max {
        kingsshield_drop(b, a, by);
    }
    Val::U
}
//= 4f218f5a condition:kingsshield.onHit
pub fn kingsshield_hit_g8(b: &mut Battle, a: &Args) -> Val {
    kingsshield_hit(b, a, -1)
}
//= d639a7ef condition:kingsshield.onHit
pub fn kingsshield_hit_g7(b: &mut Battle, a: &Args) -> Val {
    kingsshield_hit(b, a, -2)
}
