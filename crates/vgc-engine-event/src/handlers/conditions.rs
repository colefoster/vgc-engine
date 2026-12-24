//! Handlers of statuses, volatiles, side and slot conditions, weather and pseudo-weather.
//! `EffectState::d[0]` holds the one number most of these keep (time, stage, counter, layers, hp).

use super::List;
use super::prelude::*;

pub const H: List = &[
    (0x007fb85b, focuspunch_try_add_volatile),
    (0x32005b2d, eighth_residual),
    (0xa621faaf, brn_start),
    (0xb35e69bc, status_start),
    (0xb261b582, par_modify_spe),
    (0x215e7765, par_before_move),
    (0x35d409fb, slp_start),
    (0x9ab78d04, slp_before_move),
    (0x93b5e516, status_start),
    (0xc88e4874, tox_start),
    (0x70bb993d, tox_switch_in),
    (0x7b13a686, tox_residual),
    (0xaa0f1891, confusion_start),
    (0x9dc1e654, confusion_end),
    (0x7a27e047, confusion_before_move),
    (0x9bef19d5, status_start),
    (0xa5696f14, frz_before_move),
    (0xe1a34cf8, frz_modify_move),
    (0xf2c403cf, frz_after_move_secondary),
    (0x901c5814, frz_damaging_hit),
    (0x46e3d900, lockedmove_residual),
    (0x26063d6e, lockedmove_start),
    (0x5d62165f, lockedmove_restart),
    (0x2c7479b6, lockedmove_end),
    (0xaf434ebf, state_move),
    (0x91036fef, choicelock_start),
    (0x41947b5c, choicelock_disable_move),
    (0xca66a080, mustrecharge_before_move),
    (0xaa946dac, mustrecharge_start),
    (0x3a4f59aa, stall_start),
    (0xc61cb08a, stall_stall_move),
    (0x050f6198, stall_restart),
    (0x099b8b70, raindance_duration),
    (0x2974903c, raindance_modify_damage),
    (0xf53f7ae8, weather_start),
    (0x507a8c4c, weather_residual),
    (0xccb4ca56, weather_end),
    (0x1301688c, sunnyday_duration),
    (0x24d960f0, sunnyday_modify_damage),
    (0xbcedefce, weather_start),
    (0xdb350d4f, sunnyday_immunity),
    (0xdc752b4b, weather_residual),
    (0x8d39568a, sandstorm_duration),
    (0xc1a6d90c, sandstorm_modify_spd),
    (0x17f20811, weather_start),
    (0x5eeef6f6, weather_residual),
    (0xddd38cab, sixteenth_weather),
    (0xbfd24aed, hail_duration),
    (0xc73e915d, weather_start),
    (0x43d16023, weather_residual),
    (0x5c0c18be, trapped_trap),
    (0x423e94d0, trapped_start),
    (0x60300f60, flinch_before_move),
    (0xf8cace6f, encore_start),
    (0xac0a3433, encore_override_action),
    (0x6fe02e6f, encore_residual),
    (0x36622c5c, encore_end),
    (0x8eeaf70e, encore_disable_move),
    (0x84922338, encore_duration),
    (0xc39b8d82, focuspunch_start),
    (0x4cff32db, focuspunch_hit),
    (0xba3c24a6, leechseed_start),
    (0xaad5ff33, leechseed_residual),
    (0xa10556f2, reflect_duration),
    (0xdc9bab8c, protect_start),
    (0xf77e3bc9, protect_try_hit),
    (0xfd92c8b3, pursuit_before_switch_out),
    (0xa646fa03, reflect_start),
    (0xb1274e2e, reflect_end),
    (0x573d6887, reflect_modify_damage),
    (0x19e6e3ca, spikes_start),
    (0x242ea350, spikes_restart),
    (0xfbe7a6a2, spikes_entry_hazard),
    (0xe4c9916e, stealthrock_start),
    (0x910274cc, stealthrock_entry_hazard),
    (0x3be4caf1, substitute_start),
    (0xca552d97, substitute_try_primary_hit),
    (0x2cbc489c, substitute_end),
    (0x6067a43c, taunt_start),
    (0x7108fd39, taunt_end),
    (0x5acd94be, taunt_disable_move),
    (0x44584447, taunt_before_move),
    (0x712370a2, taunt_duration),
    (0xc23811f4, trickroom_duration),
    (0xcff3dbcb, trickroom_start),
    (0x94b582c2, trickroom_restart),
    (0x996354dc, trickroom_end),
    (0xb244940f, wish_end),
    (0x76a813d5, roost_start),
    (0x11ff2b20, roost_type),
    (0x6b72b63a, flashfire_start),
    (0x51f65f21, flashfire_end),
    (0x664ccbdc, flashfire_modify_damage),
    (0x18b8f814, focussash_damage),
    (0x4461e5ad, focussash_after_move_secondary),
    (0x947de8a8, lifeorb_after_move_secondary_self),
    (0xdbad1c02, attract_start),
    (0x6a324764, attract_update),
    (0xb97bde4d, attract_before_move),
    (0xfc666ca7, attract_end),
];

fn log_status(b: &mut Battle, a: &Args, from: &str) -> Val {
    add!(b, "|-status|{}|{}{from}", b.nm(a.target), b.effect.e.slug());
    Val::U
}
/// `[from] ability: X|[of] source` when an ability did it.
fn by_ability(b: &Battle, a: &Args) -> String {
    if b.log.is_some() && b.et(a.fx.e) == Et::Ability { format!("|[from] ability: {}|[of] {}", b.name(a.fx.e), b.nm(a.source)) } else { String::new() }
}
/// Paralysis, poison and freeze. (Freeze also reverts Shaymin-Sky, not ported: forme changes.)
fn status_start(b: &mut Battle, a: &Args) -> Val {
    let s = by_ability(b, a);
    log_status(b, a, &s)
}
fn brn_start(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::it(it::FLAMEORB) { log_status(b, a, "|[from] item: Flame Orb") } else { status_start(b, a) }
}
fn tox_start(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] = 0;
    if a.fx.e == Eff::it(it::TOXICORB) { log_status(b, a, "|[from] item: Toxic Orb") } else { status_start(b, a) }
}
fn eighth_residual(b: &mut Battle, a: &Args) -> Val {
    b.dmg(b.base_maxhp(a.target) / 8.0);
    Val::U
}
fn par_modify_spe(b: &mut Battle, a: &Args) -> Val {
    if b.has_ability(a.target, ab::QUICKFEET) { a.relay } else { b.chain_modify(0.25, 1.0) }
}
fn par_before_move(b: &mut Battle, a: &Args) -> Val {
    if !b.has_ability(a.target, ab::MAGICGUARD) && b.random_chance(1.0, 4) {
        add!(b, "|cant|{}|par", b.nm(a.target));
        return Val::F;
    }
    Val::U
}
fn slp_start(b: &mut Battle, a: &Args) -> Val {
    let s = if b.log.is_some() && b.is_move(a.fx) { format!("|[from] move: {}", b.name(a.fx.e)) } else { String::new() };
    log_status(b, a, &s);
    b.stm().d[0] = b.prng.range(2, 6) as i16;
    if b.remove_volatile(a.target, cn::NIGHTMARE) {
        add!(b, "|-end|{}|Nightmare|[silent]", b.nm(a.target));
    }
    Val::U
}
fn slp_before_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let by = if b.has_ability(p, ab::EARLYBIRD) { 2 } else { 1 };
    b.pm(p).status_state.d[0] -= by;
    if b.p(p).status_state.d[0] <= 0 {
        b.cure_status(p, false);
        return Val::U;
    }
    add!(b, "|cant|{}|slp", b.nm(p));
    if b.m(a.fx.m).is(mp::SLEEP_USABLE) { Val::U } else { Val::F }
}
fn tox_switch_in(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 0;
    Val::U
}
fn tox_residual(b: &mut Battle, a: &Args) -> Val {
    let s = b.stm();
    if s.d[0] < 15 {
        s.d[0] += 1;
    }
    let stage = s.d[0] as f64;
    b.dmg(clamp(b.base_maxhp(a.target) / 16.0, 1.0, f64::MAX) * stage);
    Val::U
}
fn confusion_start(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::LOCKEDMOVE) {
        add!(b, "|-start|{}|confusion|[fatigue]", b.nm(a.target));
    } else {
        let s = by_ability(b, a);
        add!(b, "|-start|{}|confusion{s}", b.nm(a.target));
    }
    let min = if a.fx.e == Eff::mv(mv::AXEKICK) { 3 } else { 2 };
    b.stm().d[0] = b.prng.range(min, 6) as i16;
    Val::U
}
fn confusion_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|confusion", b.nm(a.target));
    Val::U
}
fn confusion_before_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let s = b.stm();
    s.d[0] -= 1;
    if s.d[0] == 0 {
        b.remove_volatile(p, cn::CONFUSION);
        return Val::U;
    }
    add!(b, "|-activate|{}|confusion", b.nm(p));
    if b.random_chance(1.0, 2) {
        return Val::U;
    }
    let d = b.typeless_damage(p, p, 40).n0();
    b.damage(d, p, p, Fx::of(Eff::cn(cn::CONFUSED)));
    Val::F
}
fn frz_before_move(b: &mut Battle, a: &Args) -> Val {
    if b.random_chance(1.0, 5) {
        b.cure_status(a.target, false);
        return Val::U;
    }
    if b.m(a.fx.m).flag(mf::DEFROST) {
        return Val::U;
    }
    add!(b, "|cant|{}|frz", b.nm(a.target));
    Val::F
}
fn frz_modify_move(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::DEFROST) {
        add!(b, "|-curestatus|{}|frz|[from] move: {}", b.nm(a.target), b.name(a.fx.e));
        b.clear_status(a.target);
    }
    Val::U
}
fn frz_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).is(mp::THAWS_TARGET) {
        b.cure_status(a.target, false);
    }
    Val::U
}
fn frz_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE && b.mc(a) != Cat::Status && b.m(a.fx.m).id != mv::POLARFLARE {
        b.cure_status(a.target, false);
    }
    Val::U
}
fn lockedmove_residual(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] -= 1;
    if b.p(a.target).status == cn::SLP {
        b.delete_vol(a.target, cn::LOCKEDMOVE);
    }
    Val::U
}
fn lockedmove_start(b: &mut Battle, a: &Args) -> Val {
    let n = b.prng.range(2, 4) as i16;
    let s = b.stm();
    s.d[0] = n;
    s.mv = a.fx.e.id();
    Val::U
}
fn lockedmove_restart(b: &mut Battle, _: &Args) -> Val {
    let s = b.stm();
    if s.d[0] >= 2 {
        s.duration = 2;
    }
    Val::U
}
fn lockedmove_end(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] <= 1 {
        b.add_volatile(a.target, cn::CONFUSION, NONE, Fx::NONE);
    }
    Val::U
}
/// `return this.effectState.move`
fn state_move(b: &mut Battle, _: &Args) -> Val {
    Val::E(Eff::mv(b.st().mv))
}
fn choicelock_start(b: &mut Battle, a: &Args) -> Val {
    let id = b.p(a.target).last_move;
    if id == 0 {
        return Val::F;
    }
    b.stm().mv = id;
    Val::U
}
fn choicelock_disable_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let s = b.st();
    if !b.dex.items[b.p(p).item as usize].is_choice || !b.p(p).has_move(s.mv) {
        b.remove_volatile(p, cn::CHOICELOCK);
        return Val::U;
    }
    if b.ignoring_item(p) || b.has_vol(p, cn::DYNAMAX) {
        return Val::U;
    }
    disable_others(b, p, s.mv, Fx::of(s.source_effect));
    Val::U
}
fn disable_others(b: &mut Battle, p: P, but: u16, by: Fx) {
    for i in 0..b.p(p).slots().len() {
        let id = b.p(p).slots()[i].id;
        if id != but {
            b.disable_move(p, id, false, by);
        }
    }
}
fn mustrecharge_before_move(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|cant|{}|recharge", b.nm(a.target));
    b.remove_volatile(a.target, cn::MUSTRECHARGE);
    Val::Null
}
fn mustrecharge_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-mustrecharge|{}", b.nm(a.target));
    Val::U
}
fn stall_start(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 2;
    Val::U
}
fn stall_stall_move(b: &mut Battle, _: &Args) -> Val {
    let n = b.st().d[0].max(1);
    if n >= 256 {
        // randomChance(1, 2 ** 32): random(2 ** 32) is the raw draw.
        return Val::b(b.prng.range(0, u32::MAX) == 0);
    }
    Val::b(b.random_chance(1.0, n as u32))
}
fn stall_restart(b: &mut Battle, _: &Args) -> Val {
    let max = b.dex.eff(b.effect.e).counter_max;
    let s = b.stm();
    if s.d[0] < max {
        s.d[0] *= 2;
    }
    s.duration = 2;
    Val::U
}

// Weather. Data callbacks get (source, effect), so the source is `a.target`.
fn five_or_eight(b: &Battle, p: P, item: u16) -> Val {
    Val::N(if is_poke(p) && b.has_item(p, item) { 8.0 } else { 5.0 })
}
fn raindance_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.target, it::DAMPROCK)
}
fn sunnyday_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.target, it::HEATROCK)
}
fn sandstorm_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.target, it::SMOOTHROCK)
}
fn hail_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.target, it::ICYROCK)
}
/// `defender.effectiveWeather()` (Utility Umbrella).
fn weather_on(b: &Battle, p: P, w: u16) -> bool {
    let sunny_or_rainy = !matches!(w, cn::SANDSTORM | cn::HAIL);
    b.effective_weather() == w && !(sunny_or_rainy && is_poke(p) && b.has_item(p, it::UTILITYUMBRELLA))
}
fn raindance_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if !weather_on(b, a.source, cn::RAINDANCE) {
        return Val::U;
    }
    match b.mt(a) {
        ty::WATER => b.chain_modify(1.5, 1.0),
        ty::FIRE => b.chain_modify(0.5, 1.0),
        _ => Val::U,
    }
}
fn sunnyday_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).id == mv::HYDROSTEAM && weather_on(b, a.target, cn::SUNNYDAY) {
        return b.chain_modify(1.5, 1.0);
    }
    if !weather_on(b, a.source, cn::SUNNYDAY) {
        return Val::U;
    }
    match b.mt(a) {
        ty::FIRE => b.chain_modify(1.5, 1.0),
        ty::WATER => b.chain_modify(0.5, 1.0),
        _ => Val::U,
    }
}
fn weather_name(b: &Battle) -> &'static str {
    match b.effect.e.id() {
        cn::RAINDANCE => "RainDance",
        cn::SUNNYDAY => "SunnyDay",
        cn::SANDSTORM => "Sandstorm",
        _ => "Hail",
    }
}
fn weather_start(b: &mut Battle, a: &Args) -> Val {
    if b.et(a.fx.e) == Et::Ability && b.gen_ <= 5 {
        b.stm().duration = 0;
    }
    let s = by_ability(b, a);
    add!(b, "|-weather|{}{s}", weather_name(b));
    Val::U
}
fn weather_residual(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-weather|{}|[upkeep]", weather_name(b));
    let w = b.effect.e.id();
    if matches!(w, cn::RAINDANCE | cn::SUNNYDAY) || b.effective_weather() == w {
        b.each_event(ev::WEATHER, Fx::NONE, Val::U);
    }
    Val::U
}
fn weather_end(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-weather|none");
    Val::U
}
fn sixteenth_weather(b: &mut Battle, a: &Args) -> Val {
    b.dmg(b.base_maxhp(a.target) / 16.0);
    Val::U
}
fn sunnyday_immunity(b: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::FRZ)) && weather_on(b, a.target, cn::SUNNYDAY) { Val::F } else { Val::U }
}
fn sandstorm_modify_spd(b: &mut Battle, a: &Args) -> Val {
    if b.has_type(a.target, ty::ROCK) && weather_on(b, a.target, cn::SANDSTORM) { Val::N(modify(a.relay.n0(), 1.5)) } else { Val::U }
}

// Volatiles.
fn trapped_trap(b: &mut Battle, a: &Args) -> Val {
    b.try_trap(a.target, false);
    Val::U
}
fn trapped_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|trapped", b.nm(a.target));
    Val::U
}
fn flinch_before_move(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|cant|{}|flinch", b.nm(a.target));
    b.run_event(ev::FLINCH, a.target, NONE, Fx::NONE, Val::U);
    Val::F
}
fn encore_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let id = b.p(p).last_move;
    if id == 0 || b.md(id).flag(mf::FAILENCORE) || b.p(p).slot(id).is_none_or(|s| s.pp == 0) {
        return Val::F;
    }
    b.stm().mv = id;
    add!(b, "|-start|{}|Encore", b.nm(p));
    if id == mv::PURSUIT {
        b.add_volatile(p, cn::PURSUIT, p, Fx::of(Eff::mv(mv::PURSUIT)));
    }
    Val::U
}
fn encore_override_action(b: &mut Battle, a: &Args) -> Val {
    let id = b.st().mv;
    if a.fx.e == Eff::mv(id) { Val::U } else { Val::E(Eff::mv(id)) }
}
fn encore_residual(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).slot(b.st().mv).is_none_or(|s| s.pp == 0) {
        b.remove_volatile(a.target, cn::ENCORE);
    }
    Val::U
}
fn encore_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Encore", b.nm(a.target));
    Val::U
}
fn encore_disable_move(b: &mut Battle, a: &Args) -> Val {
    let id = b.st().mv;
    if b.p(a.target).has_move(id) {
        disable_others(b, a.target, id, Fx::NONE);
    }
    Val::U
}
fn encore_duration(b: &mut Battle, _: &Args) -> Val {
    Val::N(b.prng.range(4, 9) as f64)
}
fn focuspunch_try_add_volatile(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::FLINCH)) { Val::Null } else { Val::U }
}
fn focuspunch_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Focus Punch", b.nm(a.target));
    Val::U
}
/// `d[0]`: lostFocus.
fn focuspunch_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) != Cat::Status {
        b.stm().d[0] = 1;
    }
    Val::U
}
fn leechseed_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|move: Leech Seed", b.nm(a.target));
    Val::U
}
fn leechseed_residual(b: &mut Battle, a: &Args) -> Val {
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
fn protect_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|Protect", b.nm(a.target));
    Val::U
}
impl Battle {
    /// `checkMoveBypassesProtect(move, attacker, defender)`.
    pub fn bypasses_protect(&mut self, m: Fx, attacker: P, defender: P) -> bool {
        !(self.m(m.m).flag(mf::PROTECT) && self.run_event(ev::HIT_PROTECT, attacker, defender, m, Val::U).truthy())
    }
}
fn protect_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.bypasses_protect(a.fx, a.source, a.target) {
        return Val::U;
    }
    add!(b, "|-activate|{}|Protect", b.nm(a.target));
    if let Some(s) = b.vol_mut(a.source, cn::LOCKEDMOVE).filter(|s| s.d[0] >= 2) {
        s.duration = 2;
    }
    Val::Null
}
fn pursuit_before_switch_out(b: &mut Battle, a: &Args) -> Val {
    let st = b.st();
    let (p, t) = (st.source, a.target);
    let truant = b.has_ability(p, ab::TRUANT) && b.has_vol(p, cn::TRUANT);
    if matches!(b.p(p).status, cn::FRZ | cn::SLP)
        || truant
        || !b.is_adjacent(p, t)
        || b.p(p).hp == 0
        || b.vol(p, cn::ENCORE).is_some_and(|s| s.mv != mv::PURSUIT)
        || !b.cancel_move(p)
    {
        return Val::U;
    }
    if !b.p(t).pursuit_activated {
        add!(b, "|-activate|{}|move: Pursuit", b.nm(t));
        b.pm(t).pursuit_activated = true;
    }
    b.deduct_pp(p, mv::PURSUIT, 1);
    b.move_used(p, mv::PURSUIT, b.p(t).position as i8);
    if b.use_move_id(mv::PURSUIT, p, Some(t), Fx::of(st.source_effect)).truthy() && b.dex.items[b.p(p).item as usize].is_choice {
        b.add_volatile(p, cn::CHOICELOCK, NONE, Fx::NONE);
    }
    Val::U
}
/// `d[0]`: the Substitute's HP.
fn substitute_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let from = if a.fx.e == Eff::mv(mv::SHEDTAIL) { "|[from] move: Shed Tail" } else { "" };
    add!(b, "|-start|{}|Substitute{from}", b.nm(p));
    b.stm().d[0] = (b.p(p).maxhp / 4) as i16;
    if let Some(by) = b.vol(p, cn::PARTIALLYTRAPPED).map(|s| s.source_effect) {
        add!(b, "|-end|{}|{}|[partiallytrapped]|[silent]", b.nm(p), b.name(by));
        b.delete_vol(p, cn::PARTIALLYTRAPPED);
    }
    Val::U
}
fn substitute_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p, m) = (a.target, a.source, a.fx.m);
    if t == p || b.m(m).flag(mf::BYPASSSUB) {
        return Val::U;
    }
    let d = b.get_damage(p, t, m, false);
    if !d.hit() {
        b.fail_still(p);
        return Val::Null;
    }
    let hp = b.vol(t, cn::SUBSTITUTE).map_or(0, |s| s.d[0]);
    let d = d.n0().min(hp as f64);
    if let Some(s) = b.vol_mut(t, cn::SUBSTITUTE) {
        s.d[0] -= d as i16;
    }
    b.pm(p).last_damage = d as i32;
    let id = b.m(m).id;
    if hp as f64 - d <= 0.0 {
        b.remove_volatile(t, cn::SUBSTITUTE);
        b.add_volatile(t, cn::SUBSTITUTEBROKEN, NONE, Fx::NONE);
        if let Some(s) = b.vol_mut(t, cn::SUBSTITUTEBROKEN) {
            s.mv = id;
        }
    } else {
        add!(b, "|-activate|{}|Substitute|[damage]", b.nm(t));
    }
    if b.m(m).is(mp::OHKO) {
        add!(b, "|-ohko");
    }
    if d != 0.0 {
        b.apply_recoil(d, id, p);
    }
    if let Some((x, y)) = b.md(id).drain {
        b.heal((d * x as f64 / y as f64).ceil(), p, t, Fx::of(Eff::cn(cn::DRAIN)));
    }
    b.run_event(ev::AFTER_SUB_DAMAGE, t, p, a.fx, Val::N(d));
    Val::ZERO
}
fn substitute_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Substitute", b.nm(a.target));
    Val::U
}
fn taunt_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|move: Taunt", b.nm(a.target));
    Val::U
}
fn taunt_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|move: Taunt", b.nm(a.target));
    Val::U
}
fn taunt_disable_move(b: &mut Battle, a: &Args) -> Val {
    for i in 0..b.p(a.target).slots().len() {
        let id = b.p(a.target).slots()[i].id;
        if b.md(id).cat == Cat::Status {
            b.disable_move(a.target, id, false, Fx::NONE);
        }
    }
    Val::U
}
fn taunt_before_move(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Status {
        add!(b, "|cant|{}|move: Taunt|{}", b.nm(a.target), b.name(a.fx.e));
        return Val::F;
    }
    Val::U
}
fn taunt_duration(b: &mut Battle, _: &Args) -> Val {
    Val::N(b.prng.range(3, 6) as f64)
}
fn roost_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Roost", b.nm(a.target));
    Val::U
}
fn roost_type(_: &mut Battle, a: &Args) -> Val {
    if let Val::Ty(t) = a.relay { Val::Ty(t.without(ty::FLYING)) } else { Val::U }
}
fn flashfire_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|ability: Flash Fire", b.nm(a.target));
    Val::U
}
fn flashfire_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|ability: Flash Fire|[silent]", b.nm(a.target));
    Val::U
}
fn flashfire_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE { b.chain_modify(1.5, 1.0) } else { Val::U }
}
/// `d[0]`: activated.
fn focussash_damage(b: &mut Battle, a: &Args) -> Val {
    let hp = b.p(a.target).hp as f64;
    if b.is_move(a.fx) && a.relay.n0() >= hp {
        b.stm().d[0] = 1;
        return Val::N(hp - 1.0);
    }
    Val::U
}
fn focussash_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] != 0 {
        b.use_item(a.target, NONE, Fx::NONE);
    }
    b.remove_volatile(a.target, cn::FOCUSSASH);
    Val::U
}
fn lifeorb_after_move_secondary_self(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.has_vol(p, cn::LIFEORB) {
        b.damage(b.base_maxhp(p) / 10.0, p, p, Fx::of(Eff::it(it::LIFEORB)));
        b.remove_volatile(p, cn::LIFEORB);
    }
    Val::U
}
fn attract_start(b: &mut Battle, a: &Args) -> Val {
    if !super::moves::opposite(b, a.target, a.source) || !b.run_event(ev::ATTRACT, a.target, a.source, Fx::NONE, Val::U).truthy() {
        return Val::F;
    }
    let from = match a.fx.e {
        e if e == Eff::ab(ab::CUTECHARM) => "ability: Cute Charm",
        e if e == Eff::it(it::DESTINYKNOT) => "item: Destiny Knot",
        _ => "",
    };
    if from.is_empty() {
        add!(b, "|-start|{}|Attract", b.nm(a.target));
    } else {
        add!(b, "|-start|{}|Attract|[from] {from}|[of] {}", b.nm(a.target), b.nm(a.source));
    }
    Val::U
}
fn attract_update(b: &mut Battle, a: &Args) -> Val {
    let s = b.st().source;
    if is_poke(s) && !b.p(s).is_active {
        b.remove_volatile(a.target, cn::ATTRACT);
    }
    Val::U
}
fn attract_before_move(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Attract|[of] {}", b.nm(a.target), b.nm(b.st().source));
    if b.random_chance(1.0, 2) {
        add!(b, "|cant|{}|Attract", b.nm(a.target));
        return Val::F;
    }
    Val::U
}
fn attract_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Attract|[silent]", b.nm(a.target));
    Val::U
}

// Side, slot and field conditions.
fn reflect_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.source, it::LIGHTCLAY)
}
fn side_line(b: &mut Battle, a: &Args, head: &str, what: &str) -> Val {
    add!(b, "|{head}|{}|{what}", b.side_nm(a.target - SIDE0));
    Val::U
}
fn reflect_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "Reflect")
}
fn reflect_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "Reflect")
}
/// `onAnyModifyDamagePhase1(damage, source, target, move)`: `a.source` is hit.
fn reflect_modify_damage(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    if t == a.target || SIDE0 + b.p(t).side != b.st().target || b.mc(a) != Cat::Physical {
        return Val::U;
    }
    if b.hit_data(a, t).crit || b.m(a.fx.m).infiltrates {
        return Val::U;
    }
    if b.allies(b.p(t).side, false).n > 1 { b.chain_modify(2.0, 3.0) } else { b.chain_modify(0.5, 1.0) }
}
/// `d[0]`: layers.
fn spikes_start(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] = 1;
    side_line(b, a, "-sidestart", "Spikes")
}
fn spikes_restart(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] >= 3 {
        return Val::F;
    }
    b.stm().d[0] += 1;
    side_line(b, a, "-sidestart", "Spikes")
}
fn spikes_entry_hazard(b: &mut Battle, a: &Args) -> Val {
    if !b.is_grounded(a.target, false).truthy() || b.has_item(a.target, it::HEAVYDUTYBOOTS) {
        return Val::U;
    }
    let n = [0.0, 3.0, 4.0, 6.0][b.st().d[0] as usize];
    b.dmg(n * b.p(a.target).maxhp as f64 / 24.0);
    Val::U
}
fn stealthrock_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "move: Stealth Rock")
}
fn stealthrock_entry_hazard(b: &mut Battle, a: &Args) -> Val {
    if b.has_item(a.target, it::HEAVYDUTYBOOTS) {
        return Val::U;
    }
    let m = b.new_move(mv::STEALTHROCK);
    let x = b.run_effectiveness(a.target, m).clamp(-6, 6);
    b.dmg(b.p(a.target).maxhp as f64 * 2f64.powi(x) / 8.0);
    Val::U
}
fn trickroom_duration(b: &mut Battle, a: &Args) -> Val {
    if is_poke(a.target) && b.has_ability(a.target, ab::PERSISTENT) {
        add!(b, "|-activate|{}|ability: Persistent|[move] Trick Room", b.nm(a.target));
        return Val::N(7.0);
    }
    Val::N(5.0)
}
fn trickroom_start(b: &mut Battle, a: &Args) -> Val {
    let tail = if is_poke(a.source) && b.has_ability(a.source, ab::PERSISTENT) { "|[persistent]" } else { "" };
    add!(b, "|-fieldstart|move: Trick Room|[of] {}{tail}", b.nm(a.source));
    Val::U
}
fn trickroom_restart(b: &mut Battle, _: &Args) -> Val {
    b.remove_pseudo_weather(cn::TRICKROOM);
    Val::U
}
fn trickroom_end(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-fieldend|move: Trick Room");
    Val::U
}
fn wish_end(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if !b.p(p).fainted {
        let by = b.st().source;
        if b.heal(b.base_maxhp(p) / 2.0, p, p, Fx::NONE).truthy() && b.log.is_some() {
            let tail = format!("|[from] move: Wish|[wisher] {}", b.log.as_ref().map_or("", |l| &l.names[by as usize]));
            b.add_hp("|-heal", p, &tail);
        }
    }
    Val::U
}
