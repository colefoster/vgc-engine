//! Handlers on abilities, and on their conditions: D.

use super::super::prelude::*;
use crate::ids::sp;
use crate::dex::Tg;

//= b730be79 ability:damp.onAnyDamage
pub fn damp_damage(_: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::ab(ab::AFTERMATH) { Val::F } else { Val::U }
}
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
//= 472520c2 ability:darkaura.onAnyBasePower
pub fn darkaura_base_power(b: &mut Battle, a: &Args) -> Val {
    aura_base_power(b, a, ty::DARK)
}
//= 98cb3160 ability:darkaura.onStart
pub fn darkaura_start(b: &mut Battle, a: &Args) -> Val {
    aura_start(b, a)
}
//= b72ee498 ability:dauntlessshield.onStart
pub fn dauntlessshield_start_g8(b: &mut Battle, a: &Args) -> Val {
    b.boost(Boosts::of(&[(DEF, 1)]), a.target, NONE, Fx::NONE, false, false);
    Val::U
}
//= b39d925e ability:dazzling.onFoeTryMove
/// `onFoeTryMove(target, source, move)`: `a.target` uses the move on `a.source`.
pub fn dazzling_try_move(b: &mut Battle, a: &Args) -> Val {
    let (k, me) = (*b.m(a.fx.m), b.st().target);
    if k.tg == Tg::FoeSide || (k.tg == Tg::All && ![mv::PERISHSONG, mv::FLOWERSHIELD, mv::ROTOTILLER].contains(&k.id)) {
        return Val::U;
    }
    if (b.is_ally(a.source, me) || k.tg == Tg::All) && k.prio > 0 {
        b.attr_last_move("[still]");
        add!(b, "|cant|{}|ability: {}|{}|[of] {}", b.nm(me), b.name(b.effect.e), b.name(a.fx.e), b.nm(a.target));
        return Val::F;
    }
    Val::U
}
//= 1dda9e96 ability:defeatist.onModifyAtk
//= f429aee7 ability:defeatist.onModifySpA
pub fn defeatist_halve(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.hp as f64 <= k.maxhp as f64 / 2.0 { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= 98d75eeb ability:defiant.onAfterEachBoost
pub fn defiant_after_each_boost(b: &mut Battle, a: &Args) -> Val {
    on_foe_drop(b, a, ATK, "In Gen 8, Court Change Sticky Web counts as lowering your own Speed, and Defiant only affects stats lowered by foes.")
}
/// `onAnySetWeather` of Delta Stream and Desolate Land: `w` gives way only to another of the strong weathers.
pub fn strong_set_weather(b: &mut Battle, a: &Args, w: u16) -> Val {
    if b.field.weather == w && ![cn::DESOLATELAND, cn::PRIMORDIALSEA, cn::DELTASTREAM].contains(&a.fx.e.id()) { Val::F } else { Val::U }
}
/// Their `onEnd`: the weather stays while another Pokemon has the ability.
pub fn strong_weather_end(b: &mut Battle, a: &Args) -> Val {
    if b.field.weather_state.source != a.target {
        return Val::U;
    }
    let me = b.effect.e.id();
    for t in b.all_active(false) {
        if t != a.target && b.has_ability(t, me) {
            b.field.weather_state.source = t;
            return Val::U;
        }
    }
    b.clear_weather();
    Val::U
}
//= 392b6363 ability:deltastream.onAnySetWeather
pub fn deltastream_set_weather(b: &mut Battle, a: &Args) -> Val {
    strong_set_weather(b, a, cn::DELTASTREAM)
}
//= f250aae9 ability:deltastream.onEnd
pub fn deltastream_end(b: &mut Battle, a: &Args) -> Val {
    strong_weather_end(b, a)
}
//= f890663a ability:deltastream.onStart
pub fn deltastream_start(b: &mut Battle, _: &Args) -> Val {
    b.set_weather(cn::DELTASTREAM, NONE, Fx::NONE);
    Val::U
}
//= 832a8fcd ability:desolateland.onAnySetWeather
pub fn desolateland_set_weather(b: &mut Battle, a: &Args) -> Val {
    strong_set_weather(b, a, cn::DESOLATELAND)
}
//= 64ea094d ability:desolateland.onEnd
pub fn desolateland_end(b: &mut Battle, a: &Args) -> Val {
    strong_weather_end(b, a)
}
fn download(b: &mut Battle, a: &Args, past_substitute: bool) -> Val {
    let (mut def, mut spd) = (0.0, 0.0);
    for t in b.foes(a.target, false) {
        if past_substitute || !b.has_vol(t, cn::SUBSTITUTE) {
            def += b.get_stat(t, DEF, false, true);
            spd += b.get_stat(t, SPD, false, true);
        }
    }
    let s = if def != 0.0 && def >= spd {
        SPA
    } else if spd != 0.0 {
        ATK
    } else {
        return Val::U;
    };
    b.boost(Boosts::of(&[(s, 1)]), NONE, NONE, Fx::NONE, false, false);
    Val::U
}
//= 37432ff0 ability:desolateland.onStart
pub fn desolateland_start(b: &mut Battle, _: &Args) -> Val {
    b.set_weather(cn::DESOLATELAND, NONE, Fx::NONE);
    Val::U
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
    let own = match a.fx.e.id() {
        mv::ROLLOUT => cn::ROLLOUT,
        mv::ICEBALL => cn::ICEBALL,
        _ => 0,
    };
    // `d[1]`: contactHitCount.
    if let Some(s) = b.vol_mut(a.source, own).filter(|_| own != 0) {
        s.d[1] -= 1;
    }
    add!(b, "|-activate|{}|ability: Disguise", b.nm(a.target));
    b.stm().d[0] = 1;
    Val::ZERO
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
//= 792b0c18 ability:download.onStart
pub fn download_start(b: &mut Battle, a: &Args) -> Val {
    download(b, a, true)
}
//= f2d137a8 ability:download.onStart
pub fn download_start_g4(b: &mut Battle, a: &Args) -> Val {
    download(b, a, false)
}
//= 009650b5 ability:dragonsmaw.onModifyAtk
//= 1bf78584 ability:dragonsmaw.onModifySpA
pub fn dragonsmaw_boost(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::DRAGON { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 9940e3c1 ability:drizzle.onStart
pub fn drizzle_start(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species != sp::KYOGRE || b.p(a.target).item != it::BLUEORB {
        b.set_weather(cn::RAINDANCE, NONE, Fx::NONE);
    }
    Val::U
}
//= fd280761 ability:drought.onStart
pub fn drought_start(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species != sp::GROUDON || b.p(a.target).item != it::REDORB {
        b.set_weather(cn::SUNNYDAY, NONE, Fx::NONE);
    }
    Val::U
}
//= 154c29f4 ability:dryskin.onSourceBasePower
pub fn dryskin_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE { b.chain_modify(1.25, 1.0) } else { Val::U }
}
//= 63b29d29 ability:dryskin.onTryHit
pub fn dryskin_try_hit(b: &mut Battle, a: &Args) -> Val {
    absorb(b, a, ty::WATER)
}
//= 60486cdb ability:dryskin.onWeather
pub fn dryskin_weather(b: &mut Battle, a: &Args) -> Val {
    let (t, w) = (a.target, a.fx.e.id());
    if !weather_on(b, t, w) {
        return Val::U;
    }
    let x = b.base_maxhp(t) / 8.0;
    match w {
        cn::RAINDANCE | cn::PRIMORDIALSEA => b.heal_t(x),
        cn::SUNNYDAY | cn::DESOLATELAND => b.damage(x, t, t, Fx::NONE),
        _ => Val::U,
    };
    Val::U
}
/// Dark Aura and Fairy Aura.
pub fn aura_start(b: &mut Battle, a: &Args) -> Val {
    if !b.suppressing_ability(a.target) {
        add!(b, "|-ability|{}|{}", b.nm(a.target), b.name(b.effect.e));
    }
    Val::U
}
/// `onAnyBasePower(basePower, source, target, move)`: `a.target` attacks.
pub fn aura_base_power(b: &mut Battle, a: &Args, t: u8) -> Val {
    if a.target == a.source || b.mc(a) == Cat::Status || b.mt(a) != t {
        return Val::U;
    }
    let (me, by) = (b.st().target, b.m(a.fx.m).aura_booster);
    if !is_poke(by) || !b.has_ability(by, b.effect.e.id()) {
        b.mm(a.fx.m).aura_booster = me;
    }
    if b.m(a.fx.m).aura_booster != me {
        return Val::U;
    }
    b.chain_modify(if b.m(a.fx.m).aura_break { 3072.0 } else { 5448.0 }, 4096.0)
}
//= bf057b59 ability:dauntlessshield.onStart
pub fn dauntlessshield_start(b: &mut Battle, a: &Args) -> Val {
    if !b.p(a.target).shield_boost {
        b.pm(a.target).shield_boost = true;
        raise(b, DEF);
    }
    Val::U
}
//= 91face3e ability:dragonize.onModifyType
pub fn dragonize_modify_type(b: &mut Battle, a: &Args) -> Val {
    super::a::normal_becomes(b, a, ty::DRAGON)
}
//= bacaa652 ability:defiant.onAfterEachBoost
pub fn defiant_after_each_boost_g9(b: &mut Battle, a: &Args) -> Val {
    super::c::foe_drop(b, a, ATK)
}
//= afd5ec19 ability:disguise.onUpdate
/// The busted form stays after fainting.
pub fn disguise_update_g9(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if matches!(b.p(p).species, sp::MIMIKYU | sp::MIMIKYUTOTEM) && b.st().d[0] != 0 {
        let to = if b.p(p).species == sp::MIMIKYUTOTEM { sp::MIMIKYUBUSTEDTOTEM } else { sp::MIMIKYUBUSTED };
        b.forme_change(p, to, b.effect, true, "");
        b.damage(b.base_maxhp(p) / 8.0, p, p, Fx::of(Eff::sp(to)));
    }
    Val::U
}
