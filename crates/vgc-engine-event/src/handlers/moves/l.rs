//! Handlers on moves, and on the conditions Showdown defines with them: L.

use super::super::prelude::*;

//= 76ac336a move:leechseed.onTryImmunity
pub fn leechseed_try_immunity(b: &mut Battle, a: &Args) -> Val {
    Val::b(!b.has_type(a.target, ty::GRASS))
}
//= ba3c24a6 condition:leechseed.onStart
pub fn leechseed_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|move: Leech Seed", b.nm(a.target));
    Val::U
}
//= aad5ff33 condition:leechseed.onResidual
pub fn leechseed_residual(b: &mut Battle, a: &Args) -> Val {
    let to = b.at_slot(b.st().source_slot);
    if to == NONE || b.p(to).fainted || b.p(to).hp == 0 {
        return Val::U;
    }
    let d = b.damage(b.base_maxhp(a.target) / 8.0, a.target, to, Fx::NONE);
    if d.truthy() {
        b.heal(d.n0(), to, a.target, Fx::NONE);
    }
    Val::U
}

//= 3f7c5aa6 condition:lightscreen.onSideStart
pub fn lightscreen_side_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "move: Light Screen")
}
//= 4de406e0 condition:lightscreen.onSideEnd
pub fn lightscreen_side_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "move: Light Screen")
}
//= 90051598 move:lockon.onHit
//= eb557f20 move:mindreader.onHit
pub fn lockon_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.source, cn::LOCKON, a.target, Fx::NONE);
    add!(b, "|-activate|{}|move: {}|[of] {}", b.nm(a.source), b.name(a.fx.e), b.nm(a.target));
    Val::U
}
//= c1146c0d condition:lockon.onSourceAccuracy
/// `onSourceAccuracy(accuracy, target, source, move)`
pub fn lockon_source_accuracy(b: &mut Battle, a: &Args) -> Val {
    let s = b.st();
    if a.source == s.target && a.target == s.source { Val::T } else { Val::U }
}
//= b757443f move:lockon.onTryHit
pub fn lockon_try_hit_g2(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::FORESIGHT) || b.has_vol(a.target, cn::LOCKON) { Val::F } else { Val::U }
}
//= c434e69f condition:leechseed.onAfterMoveSelf
pub fn leechseed_after_move_self_g2(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let by = b.at_slot(b.st().source_slot);
    if b.p(p).hp == 0 || by == NONE || b.p(by).fainted || b.p(by).hp == 0 {
        return Val::U;
    }
    let d = b.damage(clamp(b.p(p).maxhp as f64 / 8.0, 1.0, f64::MAX), p, by, Fx::NONE);
    if d.truthy() {
        b.heal(d.n0(), by, p, Fx::NONE);
    }
    Val::U
}
//= df9a5057 move:lightscreen.onTryHit
pub fn lightscreen_try_hit_g1(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::LIGHTSCREEN) { Val::F } else { Val::U }
}
//= 1da14ab8 condition:lightscreen.onStart
pub fn lightscreen_start_g1(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Light Screen", b.nm(a.target));
    Val::U
}
//= e04d22c9 condition:leechseed.onAfterMoveSelf
pub fn leechseed_after_move_self_g1(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let by = b.at_slot(b.st().source_slot);
    if by == NONE || b.p(by).fainted || b.p(by).hp == 0 {
        return Val::U;
    }
    let count = b.vol_mut(p, cn::RESIDUALDMG).map(|s| {
        s.d[0] += 1;
        s.d[0]
    });
    let to = clamp(b.base_maxhp(p) / 16.0, 1.0, f64::MAX) * count.unwrap_or(1) as f64;
    let d = b.damage(to, p, by, Fx::NONE);
    if count.is_some() {
        b.hint("In Gen 1, Leech Seed's damage is affected by Toxic's counter.", true, NONE);
    }
    if !d.truthy() || to > d.n0() {
        b.hint("In Gen 1, Leech Seed recovery is not limited by the remaining HP of the seeded Pokemon.", true, NONE);
    }
    b.heal(to, by, p, Fx::NONE);
    Val::U
}
//= 322d5144 move:lightthatburnsthesky.onModifyMove
pub fn photongeyser_modify_move(b: &mut Battle, a: &Args) -> Val {
    if b.get_stat(a.target, ATK, false, true) > b.get_stat(a.target, SPA, false, true) {
        b.mm(a.fx.m).cat = Cat::Physical;
    }
    Val::U
}
