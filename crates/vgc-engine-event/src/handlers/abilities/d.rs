//! Handlers on abilities, and on their conditions: D.

use super::super::prelude::*;
use crate::ids::sp;

//= 0a3c14e5 ability:damp.onAnyTryMove
/// `onAnyTryMove(target, source, effect)`: `a.target` uses the move.
pub fn damp_try_move(b: &mut Battle, a: &Args) -> Val {
    if ![mv::EXPLOSION, mv::MINDBLOWN, mv::MISTYEXPLOSION, mv::SELFDESTRUCT].contains(&a.fx.e.id()) {
        return Val::U;
    }
    b.attr_last_move("[still]");
    add!(b, "|cant|{}|ability: Damp|{}|[of] {}", b.nm(b.st().target), b.name(a.fx.e), b.nm(a.target));
    Val::F
}
//= b730be79 ability:damp.onAnyDamage
pub fn damp_damage(_: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::ab(ab::AFTERMATH) { Val::F } else { Val::U }
}
//= 92bc8735 ability:disguise.onDamage
/// `d[0]`: busted.
pub fn disguise_damage(b: &mut Battle, a: &Args) -> Val {
    if b.et(a.fx.e) != Et::Move || !matches!(b.p(a.target).species, sp::MIMIKYU | sp::MIMIKYUTOTEM) {
        return Val::U;
    }
    add!(b, "|-activate|{}|ability: Disguise", b.nm(a.target));
    b.stm().d[0] = 1;
    Val::ZERO
}
//= 9972772c ability:disguise.onDamage
pub fn disguise_damage_g7(b: &mut Battle, a: &Args) -> Val {
    if b.et(a.fx.e) != Et::Move || !matches!(b.p(a.target).species, sp::MIMIKYU | sp::MIMIKYUTOTEM) || b.p(a.target).transformed {
        return Val::U;
    }
    if matches!(a.fx.e.id(), mv::ROLLOUT | mv::ICEBALL) {
        b.stop("not ported: ability:disguise.onDamage, contactHitCount of Rollout");
    }
    add!(b, "|-activate|{}|ability: Disguise", b.nm(a.target));
    b.stm().d[0] = 1;
    Val::ZERO
}
//= 1845dbb7 ability:disguise.onCriticalHit
pub fn disguise_critical_hit(b: &mut Battle, a: &Args) -> Val {
    if !(matches!(b.p(a.target).species, sp::MIMIKYU | sp::MIMIKYUTOTEM)) {
        return Val::U;
    }
    let k = b.m(a.fx.m);
    let sub = b.has_vol(a.target, cn::SUBSTITUTE) && !k.flag(mf::BYPASSSUB) && !k.infiltrates;
    if sub || !b.run_immunity(a.target, a.fx.m, false) { Val::U } else { Val::F }
}
//= 3f1ebe67 ability:disguise.onEffectiveness
pub fn disguise_effectiveness(b: &mut Battle, a: &Args) -> Val {
    if !(matches!(b.p(a.target).species, sp::MIMIKYU | sp::MIMIKYUTOTEM) && b.mc(a) != Cat::Status) {
        return Val::U;
    }
    let k = b.m(a.fx.m);
    let sub = b.has_vol(a.target, cn::SUBSTITUTE) && !k.flag(mf::BYPASSSUB) && !k.infiltrates;
    if sub || !b.run_immunity(a.target, a.fx.m, false) { Val::U } else { Val::ZERO }
}
//= 0d1b7808 ability:disguise.onUpdate
pub fn disguise_update(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if matches!(b.p(a.target).species, sp::MIMIKYU | sp::MIMIKYUTOTEM) && b.st().d[0] != 0 {
        let to = if b.p(p).species == sp::MIMIKYUTOTEM { sp::MIMIKYUBUSTEDTOTEM } else { sp::MIMIKYUBUSTED };
        b.forme_change(p, to, b.effect, true, "");
        b.pm(p).forme_regression = true;
        b.damage(b.base_maxhp(p) / 8.0, p, p, Fx::of(Eff::sp(to)));
    }
    Val::U
}
//= 4e95565c ability:disguise.onUpdate
pub fn disguise_update_g7(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if matches!(b.p(a.target).species, sp::MIMIKYU | sp::MIMIKYUTOTEM) && b.st().d[0] != 0 {
        let to = if b.p(p).species == sp::MIMIKYUTOTEM { sp::MIMIKYUBUSTEDTOTEM } else { sp::MIMIKYUBUSTED };
        b.forme_change(p, to, b.effect, true, "");
        b.pm(p).forme_regression = true;
    }
    Val::U
}
