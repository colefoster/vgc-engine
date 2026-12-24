//! Handlers written on abilities.

use super::List;
use super::prelude::*;

pub const H: List = &[
    (0x7e4ca0da, blaze_base_power),
    (0x9bd72935, cutecharm_damaging_hit),
    (0x47ceeed9, effectspore_damaging_hit),
    (0xd7852488, flashfire_try_hit),
    (0x9993cc07, flashfire_end),
    (0x7d6d1dd4, hustle_modify_atk),
    (0x6c77583a, hustle_modify_accuracy),
    (0xcf5b302a, intimidate_start),
    (0x285dd014, magicguard_damage),
    (0x046e6dab, magicguard_set_status),
    (0xcd353e02, naturalcure_switch_out),
    (0xda10dbfd, pressure_start),
    (0x722f31b9, pressure_deduct_pp),
    (0x02203c3d, sandstream_start),
    (0xce6fe79b, sandveil_immunity),
    (0xa2c7e76c, sandveil_modify_accuracy),
    (0xb6d971a4, serenegrace_modify_move),
    (0xf489e189, stall_fractional_priority),
    (0x8b3d85eb, sturdy_try_hit),
    (0xa6a385ed, torrent_base_power),
    (0x8bd4a368, keeneye_try_boost),
    (0x1b8a710b, clearbody_try_boost),
    (0x7b100e5b, guts_modify_atk),
    (0xff213b8b, heatproof_damage),
    (0x0de09925, heatproof_base_power),
    (0xcb32e4f7, noguard_invulnerability),
    (0x526cb246, noguard_accuracy),
    (0x61458896, poisonheal_damage),
    (0x1da72da4, voltabsorb_try_hit),
    (0xe7b09765, waterabsorb_try_hit),
];

fn pinch(b: &mut Battle, a: &Args, t: u8) -> Val {
    let k = b.p(a.target);
    if b.mt(a) == t && k.hp as f64 <= k.maxhp as f64 / 3.0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
fn blaze_base_power(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::FIRE)
}
fn torrent_base_power(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::WATER)
}
fn touched(b: &Battle, a: &Args) -> bool {
    a.relay.truthy() && b.m(a.fx.m).flag(mf::CONTACT)
}
fn cutecharm_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) && b.random_chance(3.0, 10) {
        b.add_volatile(a.source, cn::ATTRACT, b.st().target, Fx::NONE);
    }
    Val::U
}
fn effectspore_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) && b.random_chance(3.0, 10) {
        let s = [cn::SLP, cn::PAR, cn::PSN][b.prng.random(3) as usize];
        b.try_set_status(a.source, s, a.target, Fx::NONE);
    }
    Val::U
}
fn flashfire_try_hit(b: &mut Battle, a: &Args) -> Val {
    if a.target == a.source || b.mt(a) != ty::FIRE || b.p(a.target).status == cn::FRZ {
        return Val::U;
    }
    if !b.add_volatile(a.target, cn::FLASHFIRE, NONE, Fx::NONE).truthy() {
        add!(b, "|-immune|{}|[from] ability: Flash Fire", b.nm(a.target));
    }
    Val::Null
}
fn flashfire_end(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::FLASHFIRE);
    Val::U
}
fn hustle_modify_atk(_: &mut Battle, a: &Args) -> Val {
    Val::N(modify(a.relay.n0(), 1.5))
}
fn hustle_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Physical && matches!(a.relay, Val::N(_)) { b.chain_modify(0.8, 1.0) } else { Val::U }
}
fn intimidate_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let uturned = |b: &Battle, t: P| b.vol(t, cn::SUBSTITUTEBROKEN).is_some_and(|s| s.mv == mv::UTURN);
    if !b.foes(p, false).into_iter().any(|t| !b.has_vol(t, cn::SUBSTITUTE) && !uturned(b, t)) {
        let s = b.p(p).side;
        b.hint("In Gen 4, Intimidate does not activate if every target has a Substitute (or the Substitute was just broken by U-turn).", false, s);
        return Val::U;
    }
    add!(b, "|-ability|{}|Intimidate|boost", b.nm(p));
    for t in b.foes(p, false) {
        if b.has_vol(t, cn::SUBSTITUTE) {
            add!(b, "|-immune|{}", b.nm(t));
        } else if uturned(b, t) {
            b.hint("In Gen 4, if U-turn breaks Substitute the incoming Intimidate does nothing.", false, NONE);
        } else {
            b.boost(Boosts::of(&[(ATK, -1)]), t, p, Fx::NONE, true, false);
        }
    }
    Val::U
}
fn magicguard_damage(b: &mut Battle, a: &Args) -> Val {
    if b.is_move(a.fx) { Val::U } else { Val::F }
}
fn magicguard_set_status(_: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::TOXICSPIKES) || a.fx.e == Eff::mv(mv::TOXICSPIKES) { Val::F } else { Val::U }
}
fn naturalcure_switch_out(b: &mut Battle, a: &Args) -> Val {
    let s = b.p(a.target).status;
    if s != 0 && s != cn::FNT {
        add!(b, "|-curestatus|{}|{}|[from] ability: Natural Cure|[silent]", b.nm(a.target), cn::NAMES[s as usize]);
        b.clear_status(a.target);
    }
    Val::U
}
fn pressure_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-ability|{}|Pressure", b.nm(a.target));
    Val::U
}
fn pressure_deduct_pp(_: &mut Battle, a: &Args) -> Val {
    if a.target == a.source { Val::U } else { Val::N(1.0) }
}
fn sandstream_start(b: &mut Battle, _: &Args) -> Val {
    b.set_weather(cn::SANDSTORM, NONE, Fx::NONE);
    Val::U
}
fn sandveil_immunity(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::SANDSTORM)) { Val::F } else { Val::U }
}
fn sandveil_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) && b.effective_weather() == cn::SANDSTORM { b.chain_modify(0.8, 1.0) } else { Val::U }
}
fn serenegrace_modify_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if k.id != mv::CHATTER {
        if let Some(s) = k.secs.as_mut() {
            s.e.iter_mut().for_each(|x| x.1 *= 2);
        }
    }
    Val::U
}
fn stall_fractional_priority(_: &mut Battle, a: &Args) -> Val {
    if a.relay.n0() >= 0.0 { Val::N(-0.1) } else { Val::U }
}
fn sturdy_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).is(mp::OHKO) {
        add!(b, "|-immune|{}|[from] ability: Sturdy", b.nm(a.target));
        return Val::Null;
    }
    Val::U
}
/// `effect.secondaries`: the effect is a move that still has secondaries.
fn has_secondaries(b: &Battle, a: &Args) -> bool {
    a.fx.m != NOMV && b.m(a.fx.m).secs.is_some()
}
fn keeneye_try_boost(b: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    if a.source == a.target || x.get(ACC).unwrap_or(0) >= 0 {
        return Val::U;
    }
    x.delete(ACC);
    if !has_secondaries(b, a) {
        let n = b.nm(a.target);
        add!(b, "|-fail|{n}|unboost|accuracy|[from] ability: Keen Eye|[of] {n}");
    }
    Val::B(x)
}
fn clearbody_try_boost(b: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    if a.source == a.target || !x.iter().any(|(_, v)| v < 0) {
        return Val::U;
    }
    x.iter().filter(|e| e.1 < 0).for_each(|(s, _)| x.delete(s));
    if !has_secondaries(b, a) {
        let n = b.nm(a.target);
        add!(b, "|-fail|{n}|unboost|[from] ability: Clear Body|[of] {n}");
    }
    Val::B(x)
}
fn guts_modify_atk(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
fn heatproof_damage(_: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::BRN) { Val::N(a.relay.n0() / 2.0) } else { Val::U }
}
fn heatproof_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE { b.chain_modify(0.5, 1.0) } else { Val::U }
}
fn noguard(b: &Battle, a: &Args) -> bool {
    let me = b.st().target;
    a.source == me || a.target == me
}
fn noguard_invulnerability(b: &mut Battle, a: &Args) -> Val {
    if noguard(b, a) { Val::ZERO } else { Val::U }
}
fn noguard_accuracy(b: &mut Battle, a: &Args) -> Val {
    if noguard(b, a) { Val::T } else { a.relay }
}
fn poisonheal_damage(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::PSN) || a.fx.e == Eff::cn(cn::TOX) {
        b.heal_t(b.base_maxhp(a.target) / 8.0);
        return Val::F;
    }
    Val::U
}
fn absorb(b: &mut Battle, a: &Args, t: u8) -> Val {
    if a.target == a.source || b.mt(a) != t {
        return Val::U;
    }
    if !b.heal_t(b.base_maxhp(a.target) / 4.0).truthy() {
        add!(b, "|-immune|{}|[from] ability: {}", b.nm(a.target), b.name(b.effect.e));
    }
    Val::Null
}
fn voltabsorb_try_hit(b: &mut Battle, a: &Args) -> Val {
    absorb(b, a, ty::ELECTRIC)
}
fn waterabsorb_try_hit(b: &mut Battle, a: &Args) -> Val {
    absorb(b, a, ty::WATER)
}
