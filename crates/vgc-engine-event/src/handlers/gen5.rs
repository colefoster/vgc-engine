//! Handlers whose source gens 5 and later have and gen 4 does not (a measured try at a second generation,
//! docs/all-gens/proto-event.md). In a full port these belong in the files by effect kind.

use super::List;
use super::prelude::*;

pub const H: List = &[
    (0x884e38ed, knockoff_after_hit),
    (0xa01764b6, focuspunch_priority_charge),
    (0x8bf07dab, focuspunch_before_move),
    (0xbb2e2c8c, struggle_modify_move),
    (0xcc7b381f, serenegrace_modify_move),
    (0x3e809eba, roughskin_damaging_hit),
    (0x9f0e6a5b, weakarmor_damaging_hit),
    (0xcadc4b99, technician_base_power),
    (0xd7e10cdd, analytic_base_power),
    (0xfc24c477, pinch_fire),
    (0x90c7811f, pinch_fire),
    (0x60f3c8c6, pinch_water),
    (0xae60db4a, pinch_water),
    (0x60e7b35e, cutecharm_damaging_hit),
    (0x0a3c14e5, damp_try_move),
    (0xb730be79, damp_damage),
    (0xbaa24bde, effectspore_damaging_hit),
    (0x2e42d40f, flamebody_damaging_hit),
    (0x8b2820d7, flashfire_try_hit),
    (0x650b032e, healer_residual),
    (0xf90a79de, heavymetal_modify_weight),
    (0x3f9bee10, lightmetal_modify_weight),
    (0x5266f183, hustle_modify_accuracy),
    (0xe81cf420, hydration_residual),
    (0xc3d93fd0, intimidate_start),
    (0x0c98043f, ironfist_base_power),
    (0x19229b91, moxie_after_faint),
    (0x44afc00b, naturalcure_check_show),
    (0x156717c9, naturalcure_switch_out),
    (0xfb4d746e, pickpocket_after_move_secondary),
    (0x994cf855, pressure_deduct_pp),
    (0x5c6bd845, quickfeet_modify_spe),
    (0xe5238144, sandforce_base_power),
    (0xd80a5c3d, sandveil_modify_accuracy),
    (0x52925a81, steadfast_flinch),
    (0x601791a0, sturdy_damage),
    (0x85967e2e, superluck_modify_crit_ratio),
    (0xa9382bcc, unaware_modify_boost),
    (0x902270dc, unnerve_start),
    (0xaa7de9e2, unnerve_end),
    (0x9fa3b3d3, unnerve_try_eat_item),
    (0x58c8fe4a, custapberry_fractional_priority),
    (0xe7b9fde3, lifeorb_modify_damage),
    (0x7c1032c8, lifeorb_after_move_secondary_self),
    (0x5b9f268a, choice_start),
    (0xe2744e10, choice_modify_move),
    (0x6725ae92, focussash_damage),
    (0x2fb7266c, slp_start),
    (0x89bc698c, slp_switch_in),
    (0x2660be10, par_modify_spe),
    (0x58c33b0f, par_before_move),
    (0x21199e01, confusion_before_move),
    (0xed9be500, choicelock_start),
    (0x904d9502, frz_before_move),
    (0xc457f770, lockedmove_after_move),
    (0x6501f9cd, reflect_modify_damage),
    (0x0ba0d124, substitute_try_primary_hit),
    (0x65a6e9d0, pursuit_before_switch_out),
    (0xe6f4e588, encore_start),
    (0xa4639af4, protect_try_hit),
    (0xdf11647c, spikes_switch_in),
    (0xe559532a, stealthrock_switch_in),
    (0x092feb96, taunt_start),
    (0x9cb1439c, taunt_disable_move),
    (0x871cc528, taunt_before_move),
    (0xedc8f38d, wish_start),
    (0x789d9ce6, wish_restart),
    (0xf7270ba7, wish_residual),
    (0x1bb315da, wish_end),
    (0x8c69574e, flashfire_boost),
    (0xfb2a14e4, flashfire_boost),
];

impl Battle {
    /// `checkMoveMakesContact(move, attacker, defender)`.
    pub fn makes_contact(&self, m: u8, attacker: P) -> bool {
        self.m(m).flag(mf::CONTACT) && !self.has_item(attacker, it::PROTECTIVEPADS)
    }
    /// `getConfusionDamage`.
    fn confusion_damage(&mut self, p: P, bp: f64) -> f64 {
        let (x, y) = (self.p(p).boosts[ATK], self.p(p).boosts[DEF]);
        let atk = self.calculate_stat(p, ATK, x, p);
        let def = self.calculate_stat(p, DEF, y, p);
        let lv = self.p(p).level as f64;
        let d = trunc(trunc(trunc(trunc(2.0 * lv / 5.0 + 2.0) * bp * atk) / def) / 50.0) + 2.0;
        self.randomizer(trunc_bits(d, 16)).max(1.0)
    }
}

fn knockoff_after_hit(b: &mut Battle, a: &Args) -> Val {
    let i = b.take_item(a.target, NONE);
    if i != 0 {
        add!(b, "|-enditem|{}|{}|[from] move: Knock Off|[of] {}", b.nm(a.target), b.name(Eff::it(i)), b.nm(a.source));
    }
    Val::U
}
fn focuspunch_priority_charge(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::FOCUSPUNCH, NONE, Fx::NONE);
    Val::U
}
fn focuspunch_before_move(b: &mut Battle, a: &Args) -> Val {
    if b.vol(a.target, cn::FOCUSPUNCH).is_some_and(|s| s.d[0] != 0) {
        add!(b, "|cant|{}|Focus Punch|Focus Punch", b.nm(a.target));
        return Val::T;
    }
    Val::U
}
fn struggle_modify_move(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).ty = ty::UNKNOWN;
    add!(b, "|-activate|{}|move: Struggle", b.nm(a.target));
    Val::U
}
fn serenegrace_modify_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if k.id != mv::SECRETPOWER {
        if let Some(s) = k.secs.as_mut() {
            s.e.iter_mut().for_each(|x| x.1 *= 2);
        }
    }
    Val::U
}
fn roughskin_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::CONTACT) {
        let mut v = [Val::N(b.base_maxhp(a.source) / 8.0)];
        b.spread_damage(&mut v, &[a.source], a.target, b.effect, true);
    }
    Val::U
}
fn weakarmor_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Physical {
        b.boost(Boosts::of(&[(DEF, -1), (SPE, 1)]), a.target, a.target, Fx::NONE, false, false);
    }
    Val::U
}
fn technician_base_power(b: &mut Battle, a: &Args) -> Val {
    if modify4096(a.relay.n0(), b.event.modifier as f64) <= 60.0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
fn analytic_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.all_active(false).into_iter().any(|t| t != a.target && b.will_move(t).is_some()) { Val::U } else { b.chain_modify(5325.0, 4096.0) }
}
fn pinch(b: &mut Battle, a: &Args, t: u8) -> Val {
    let k = b.p(a.target);
    if b.mt(a) == t && k.hp as f64 <= k.maxhp as f64 / 3.0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
fn pinch_fire(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::FIRE)
}
fn pinch_water(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::WATER)
}
fn cutecharm_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) && b.random_chance(3.0, 10) {
        b.add_volatile(a.source, cn::ATTRACT, b.st().target, Fx::NONE);
    }
    Val::U
}
/// `onAnyTryMove(target, source, effect)`: `a.target` uses the move.
fn damp_try_move(b: &mut Battle, a: &Args) -> Val {
    if ![mv::EXPLOSION, mv::MINDBLOWN, mv::MISTYEXPLOSION, mv::SELFDESTRUCT].contains(&a.fx.e.id()) {
        return Val::U;
    }
    b.attr_last_move("[still]");
    add!(b, "|cant|{}|ability: Damp|{}|[of] {}", b.nm(b.st().target), b.name(a.fx.e), b.nm(a.target));
    Val::F
}
fn damp_damage(_: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::ab(ab::AFTERMATH) { Val::F } else { Val::U }
}
fn effectspore_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) && b.run_status_immunity(a.source, cn::POWDER, false) {
        let s = match b.prng.random(100) {
            0..11 => cn::SLP,
            11..21 => cn::PAR,
            21..30 => cn::PSN,
            _ => return Val::U,
        };
        b.try_set_status(a.source, s, a.target, Fx::NONE);
    }
    Val::U
}
fn flamebody_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) && b.random_chance(3.0, 10) {
        b.try_set_status(a.source, cn::BRN, a.target, Fx::NONE);
    }
    Val::U
}
fn flashfire_try_hit(b: &mut Battle, a: &Args) -> Val {
    if a.target == a.source || b.mt(a) != ty::FIRE {
        return Val::U;
    }
    b.mm(a.fx.m).acc = None;
    if !b.add_volatile(a.target, cn::FLASHFIRE, NONE, Fx::NONE).truthy() {
        add!(b, "|-immune|{}|[from] ability: Flash Fire", b.nm(a.target));
    }
    Val::Null
}
fn healer_residual(b: &mut Battle, a: &Args) -> Val {
    for q in b.allies(b.p(a.target).side, false) {
        if q != a.target && b.p(q).status != 0 && b.random_chance(3.0, 10) {
            add!(b, "|-activate|{}|ability: Healer", b.nm(a.target));
            b.cure_status(q, false);
        }
    }
    Val::U
}
fn heavymetal_modify_weight(_: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() * 2.0)
}
fn lightmetal_modify_weight(_: &mut Battle, a: &Args) -> Val {
    Val::N(trunc(a.relay.n0() / 2.0))
}
fn hustle_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Physical && matches!(a.relay, Val::N(_)) { b.chain_modify(3277.0, 4096.0) } else { Val::U }
}
fn hydration_residual(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 && matches!(b.effective_weather(), cn::RAINDANCE | cn::PRIMORDIALSEA) {
        add!(b, "|-activate|{}|ability: Hydration", b.nm(a.target));
        b.cure_status(a.target, false);
    }
    Val::U
}
fn intimidate_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let foes = b.foes(p, false);
    if foes.n > 0 {
        add!(b, "|-ability|{}|Intimidate|boost", b.nm(p));
    }
    for t in foes {
        if b.has_vol(t, cn::SUBSTITUTE) {
            add!(b, "|-immune|{}", b.nm(t));
        } else {
            b.boost(Boosts::of(&[(ATK, -1)]), t, p, Fx::NONE, true, false);
        }
    }
    Val::U
}
fn ironfist_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::PUNCH) { b.chain_modify(4915.0, 4096.0) } else { Val::U }
}
/// `onSourceAfterFaint(length, target, source, effect)`
fn moxie_after_faint(b: &mut Battle, a: &Args) -> Val {
    if b.is_move(a.fx) {
        b.boost(Boosts::of(&[(ATK, a.relay.n0() as i8)]), a.source, NONE, Fx::NONE, false, false);
    }
    Val::U
}
/// Showdown hides which Pokemon Natural Cure healed when two switch out and either could have had it.
fn naturalcure_check_show(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.per_half == 1 || b.p(p).show_cure.is_some() {
        return Val::U;
    }
    let side = b.p(p).side as usize;
    let (mut cure, mut n, mut others) = ([NONE; 2], 0, 0);
    for i in 0..b.per_half as usize {
        let q = b.sides[side].active[i];
        if q == NONE || b.p(q).status == 0 || b.p(q).show_cure == Some(true) {
            continue;
        }
        let own = b.dex.species[b.p(q).species as usize].abilities;
        if !own.contains(&ab::NATURALCURE) || (own[1] == 0 && own[2] == 0) || (q != p && !b.queue.list().iter().any(|x| x.ch == Ch::Switch && x.pokemon == q)) {
            continue;
        }
        if b.has_ability(q, ab::NATURALCURE) {
            cure[n] = q;
            n += 1;
        } else {
            others += 1;
        }
    }
    let show = n == 0 || others == 0;
    if !show {
        add!(b, "|-message|({n} of {}'s pokemon {} cured by Natural Cure.)", b.log.as_ref().map_or("", |l| &l.sides[side]), if n == 1 { "was" } else { "were" });
    }
    for &q in &cure[..n] {
        b.pm(q).show_cure = Some(show);
    }
    Val::U
}
fn naturalcure_switch_out(b: &mut Battle, a: &Args) -> Val {
    let s = b.p(a.target).status;
    if s != 0 {
        let show = b.p(a.target).show_cure.unwrap_or(true);
        if show {
            add!(b, "|-curestatus|{}|{}|[from] ability: Natural Cure|[silent]", b.nm(a.target), cn::NAMES[s as usize]);
        }
        b.clear_status(a.target);
        b.pm(a.target).show_cure = show.then_some(true);
    }
    Val::U
}
fn pickpocket_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    if !is_poke(p) || p == t || !b.m(a.fx.m).flag(mf::CONTACT) {
        return Val::U;
    }
    let k = b.p(t);
    if k.item != 0 || k.switch_flag != SW_NO || k.force_switch_flag || b.p(p).switch_flag == SW_YES {
        return Val::U;
    }
    let i = b.take_item(p, t);
    if i == 0 {
        return Val::U;
    }
    if !b.set_item(t, i, NONE, Fx::NONE) {
        b.pm(p).item = i;
        b.touch();
        return Val::U;
    }
    let name = b.name(Eff::it(i));
    add!(b, "|-enditem|{}|{name}|[silent]|[from] ability: Pickpocket|[of] {}", b.nm(p), b.nm(p));
    add!(b, "|-item|{}|{name}|[from] ability: Pickpocket|[of] {}", b.nm(t), b.nm(p));
    Val::U
}
fn pressure_deduct_pp(b: &mut Battle, a: &Args) -> Val {
    if b.is_ally(a.target, a.source) { Val::U } else { Val::N(1.0) }
}
fn quickfeet_modify_spe(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
fn sandforce_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.effective_weather() == cn::SANDSTORM && matches!(b.mt(a), ty::ROCK | ty::GROUND | ty::STEEL) { b.chain_modify(5325.0, 4096.0) } else { Val::U }
}
fn sandveil_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) && b.effective_weather() == cn::SANDSTORM { b.chain_modify(3277.0, 4096.0) } else { Val::U }
}
fn steadfast_flinch(b: &mut Battle, _: &Args) -> Val {
    b.boost(Boosts::of(&[(SPE, 1)]), NONE, NONE, Fx::NONE, false, false);
    Val::U
}
fn would_ko(b: &Battle, a: &Args) -> bool {
    let k = b.p(a.target);
    k.hp == k.maxhp && a.relay.n0() >= k.hp as f64 && b.is_move(a.fx)
}
fn sturdy_damage(b: &mut Battle, a: &Args) -> Val {
    if !would_ko(b, a) {
        return Val::U;
    }
    add!(b, "|-ability|{}|Sturdy", b.nm(a.target));
    Val::N(b.p(a.target).hp as f64 - 1.0)
}
fn focussash_damage(b: &mut Battle, a: &Args) -> Val {
    if would_ko(b, a) && b.use_item(a.target, NONE, Fx::NONE) { Val::N(b.p(a.target).hp as f64 - 1.0) } else { Val::U }
}
fn superluck_modify_crit_ratio(_: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() + 1.0)
}
/// `onAnyModifyBoost(boosts, pokemon)` changes the table it is given and returns nothing.
fn unaware_modify_boost(b: &mut Battle, a: &Args) -> Val {
    let me = b.st().target;
    let Val::B(mut x) = a.relay else { return Val::U };
    if me == a.target {
        return Val::U;
    }
    if me == b.active_pokemon && a.target == b.active_target {
        [DEF, SPD, EVA].iter().for_each(|&s| x.set(s, 0));
    }
    if a.target == b.active_pokemon && me == b.active_target {
        [ATK, DEF, SPA, ACC].iter().for_each(|&s| x.set(s, 0));
    }
    Val::B(x)
}
fn unnerve_start(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] == 0 {
        add!(b, "|-ability|{}|Unnerve", b.nm(a.target));
        b.stm().d[0] = 1;
    }
    Val::U
}
fn unnerve_end(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 0;
    Val::U
}
fn unnerve_try_eat_item(b: &mut Battle, _: &Args) -> Val {
    Val::b(b.st().d[0] == 0)
}
/// Gluttony's own state is not ported (no Gluttony in the pool).
fn custapberry_fractional_priority(b: &mut Battle, a: &Args) -> Val {
    let k = *b.p(a.target);
    if a.relay.n0() <= 0.0 && k.hp as f64 <= k.maxhp as f64 / 4.0 && b.eat_item(a.target, false, NONE, Fx::NONE) {
        add!(b, "|-activate|{}|item: Custap Berry|[consumed]", b.nm(a.target));
        return Val::N(0.1);
    }
    Val::U
}
fn lifeorb_modify_damage(b: &mut Battle, _: &Args) -> Val {
    b.chain_modify(5324.0, 4096.0)
}
fn lifeorb_after_move_secondary_self(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if p != a.source && b.mc(a) != Cat::Status && !b.m(a.fx.m).is(mp::OHKO) {
        b.damage(b.base_maxhp(p) / 10.0, p, p, Fx::of(Eff::it(it::LIFEORB)));
    }
    Val::U
}
fn choice_start(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::CHOICELOCK);
    Val::U
}
fn choice_modify_move(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::CHOICELOCK, NONE, Fx::NONE);
    Val::U
}
fn choicelock_start(b: &mut Battle, _: &Args) -> Val {
    let k = *b.m(b.active_move);
    if k.id == 0 || k.has_bounced || k.source_effect == Eff::mv(mv::SNATCH) {
        return Val::F;
    }
    b.stm().mv = k.id;
    Val::U
}
/// `d[0]`: time; `d[1]`: startTime.
fn slp_start(b: &mut Battle, a: &Args) -> Val {
    let from = if b.log.is_none() {
        String::new()
    } else if b.et(a.fx.e) == Et::Ability {
        format!("|[from] ability: {}|[of] {}", b.name(a.fx.e), b.nm(a.source))
    } else if b.is_move(a.fx) {
        format!("|[from] move: {}", b.name(a.fx.e))
    } else {
        String::new()
    };
    add!(b, "|-status|{}|slp{from}", b.nm(a.target));
    let n = b.prng.range(2, 5) as i16;
    b.stm().d = [n, n, 0, 0];
    if b.remove_volatile(a.target, cn::NIGHTMARE) {
        add!(b, "|-end|{}|Nightmare|[silent]", b.nm(a.target));
    }
    Val::U
}
fn slp_switch_in(b: &mut Battle, _: &Args) -> Val {
    let s = b.stm();
    s.d[0] = s.d[1];
    Val::U
}
fn par_modify_spe(b: &mut Battle, a: &Args) -> Val {
    let x = b.final_modify(a.relay.n0());
    Val::N(if b.has_ability(a.target, ab::QUICKFEET) { x } else { (x * 25.0 / 100.0).floor() })
}
fn par_before_move(b: &mut Battle, a: &Args) -> Val {
    if b.random_chance(1.0, 4) {
        add!(b, "|cant|{}|par", b.nm(a.target));
        return Val::F;
    }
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
    let d = b.confusion_damage(p, 40.0);
    b.damage(d, p, p, Fx::of(Eff::cn(cn::CONFUSED)));
    Val::F
}
fn frz_before_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if k.flag(mf::DEFROST) && !(k.id == mv::BURNUP && !b.has_type(a.target, ty::FIRE)) {
        return Val::U;
    }
    if b.random_chance(1.0, 5) {
        b.cure_status(a.target, false);
        return Val::U;
    }
    add!(b, "|cant|{}|frz", b.nm(a.target));
    Val::F
}
fn lockedmove_after_move(b: &mut Battle, a: &Args) -> Val {
    if b.st().duration == 1 {
        b.remove_volatile(a.target, cn::LOCKEDMOVE);
    }
    Val::U
}
/// `onAnyModifyDamage(damage, source, target, move)`: `a.source` is hit.
fn reflect_modify_damage(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    if t == a.target || SIDE0 + b.p(t).side != b.st().target || b.mc(a) != Cat::Physical || b.hit_data(a, t).crit || b.m(a.fx.m).infiltrates {
        return Val::U;
    }
    if b.per_half > 1 { b.chain_modify(2703.0, 4096.0) } else { b.chain_modify(0.5, 1.0) }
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
        if b.m(m).is(mp::OHKO) {
            add!(b, "|-ohko");
        }
        b.remove_volatile(t, cn::SUBSTITUTE);
    } else {
        add!(b, "|-activate|{}|Substitute|[damage]", b.nm(t));
    }
    if d != 0.0 {
        b.apply_recoil(d, id, p);
    }
    if let Some((x, y)) = b.md(id).drain {
        b.heal((d * x as f64 / y as f64).ceil(), p, t, Fx::of(Eff::cn(cn::DRAIN)));
    }
    b.single_mv(ev::AFTER_SUB_DAMAGE, m, t, p, Val::N(d));
    b.run_event(ev::AFTER_SUB_DAMAGE, t, p, a.fx, Val::N(d));
    Val::ZERO
}
/// Mega Evolution and Terastallization before Pursuit are not ported.
fn pursuit_before_switch_out(b: &mut Battle, a: &Args) -> Val {
    let st = b.st();
    let (p, t) = (st.source, a.target);
    if !b.is_adjacent(p, t) || b.p(p).hp == 0 || b.vol(p, cn::ENCORE).is_some_and(|s| s.mv != mv::PURSUIT) || !b.cancel_move(p) {
        return Val::U;
    }
    if !b.p(t).pursuit_activated {
        add!(b, "|-activate|{}|move: Pursuit", b.nm(t));
        b.pm(t).pursuit_activated = true;
    }
    b.remove_volatile(t, cn::DESTINYBOND);
    let loc = b.loc_of(p, t);
    b.run_move(mv::PURSUIT, p, loc, Fx::of(st.source_effect), false, NONE);
    Val::U
}
fn encore_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let id = b.p(p).last_move;
    if id == 0 || b.has_vol(p, cn::DYNAMAX) || b.md(id).flag(mf::FAILENCORE) || b.p(p).slot(id).is_none_or(|s| s.pp == 0) {
        return Val::F;
    }
    b.stm().mv = id;
    add!(b, "|-start|{}|Encore", b.nm(p));
    if b.will_move(p).is_none() {
        b.stm().duration += 1;
    }
    Val::U
}
fn protect_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.bypasses_protect(a.fx, a.source, a.target) {
        return Val::U;
    }
    add!(b, "|-activate|{}|move: Protect", b.nm(a.target));
    if b.vol(a.source, cn::LOCKEDMOVE).is_some_and(|s| s.duration == 2) {
        b.delete_vol(a.source, cn::LOCKEDMOVE);
    }
    Val::NotFail
}
fn spikes_switch_in(b: &mut Battle, a: &Args) -> Val {
    if !b.is_grounded(a.target, false).truthy() || b.has_item(a.target, it::HEAVYDUTYBOOTS) {
        return Val::U;
    }
    let n = [0.0, 3.0, 4.0, 6.0][b.st().d[0] as usize];
    b.dmg(n * b.p(a.target).maxhp as f64 / 24.0);
    Val::U
}
fn stealthrock_switch_in(b: &mut Battle, a: &Args) -> Val {
    if b.has_item(a.target, it::HEAVYDUTYBOOTS) {
        return Val::U;
    }
    let m = b.new_move(mv::STEALTHROCK);
    let x = b.run_effectiveness(a.target, m).clamp(-6, 6);
    b.dmg(b.p(a.target).maxhp as f64 * 2f64.powi(x) / 8.0);
    Val::U
}
fn taunt_start(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).active_turns > 0 && b.will_move(a.target).is_none() {
        b.stm().duration += 1;
    }
    add!(b, "|-start|{}|move: Taunt", b.nm(a.target));
    Val::U
}
fn taunted(b: &Battle, id: u16) -> bool {
    b.md(id).cat == Cat::Status && id != mv::MEFIRST
}
fn taunt_disable_move(b: &mut Battle, a: &Args) -> Val {
    for i in 0..b.p(a.target).slots().len() {
        let id = b.p(a.target).slots()[i].id;
        if taunted(b, id) {
            b.disable_move(a.target, id, false, Fx::NONE);
        }
    }
    Val::U
}
fn taunt_before_move(b: &mut Battle, a: &Args) -> Val {
    if taunted(b, b.m(a.fx.m).id) {
        add!(b, "|cant|{}|move: Taunt|{}", b.nm(a.target), b.name(a.fx.e));
        return Val::F;
    }
    Val::U
}
/// `d[0]`: twice the HP to heal (it may end in .5); `d[1]`: startingTurn.
fn wish_start(b: &mut Battle, a: &Args) -> Val {
    let hp = b.p(a.source).maxhp as i16;
    let t = b.overflowed_turn();
    b.stm().d = [hp, t, 0, 0];
    if b.gen_ >= 8 && t == 255 {
        b.hit_missing = 0xedc8f38d;
    }
    Val::U
}
fn wish_restart(_: &mut Battle, _: &Args) -> Val {
    Val::F
}
fn wish_residual(b: &mut Battle, a: &Args) -> Val {
    let s = b.st();
    if b.overflowed_turn() > s.d[1] {
        b.remove_slot_condition(b.p(a.target).side, (s.source_slot - 1) & 1, cn::WISH);
    }
    Val::U
}
fn wish_end(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if is_poke(p) && !b.p(p).fainted {
        let s = b.st();
        if b.heal(s.d[0] as f64 / 2.0, p, p, Fx::NONE).truthy() && b.log.is_some() {
            let tail = format!("|[from] move: Wish|[wisher] {}", b.log.as_ref().map_or("", |l| &l.names[s.source as usize]));
            b.add_hp("|-heal", p, &tail);
        }
    }
    Val::U
}
fn flashfire_boost(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE && b.has_ability(a.target, ab::FLASHFIRE) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
