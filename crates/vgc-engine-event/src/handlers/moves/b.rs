//! Handlers on moves, and on the conditions Showdown defines with them: B.

use super::super::prelude::*;

//= 03b71e59 move:banefulbunker.onPrepareHit
pub fn protect_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.will_act() && b.run_event(ev::STALL_MOVE, a.target, NONE, Fx::NONE, Val::U).truthy())
}
//= 7a37fe7d move:banefulbunker.onHit
pub fn protect_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::STALL, NONE, Fx::NONE);
    Val::U
}
//= 6efa939e move:batonpass.onHit
pub fn batonpass_hit(b: &mut Battle, a: &Args) -> Val {
    if b.can_switch(b.p(a.target).side) == 0 || b.has_vol(a.target, cn::COMMANDED) {
        b.attr_last_move("[still]");
        add!(b, "|-fail|{}", b.nm(a.target));
        return Val::NotFail;
    }
    Val::U
}
//= 5b427bf9 move:batonpass.self.onHit
pub fn batonpass_self_hit(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).skip_pursuit = true;
    Val::U
}

//= 327e5e60 move:bide.beforeMoveCallback
pub fn bide_before_move_callback(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::BIDE) { Val::T } else { Val::U }
}
//= 556d28ae condition:bide.onStart
/// `d[0]`: totalDamage; `d[1]`: lastDamageSource, or -1.
pub fn bide_start(b: &mut Battle, a: &Args) -> Val {
    b.stm().d = [0, -1, 0, 0];
    add!(b, "|-start|{}|move: Bide", b.nm(a.target));
    Val::U
}
//= fbb1ad49 condition:bide.onDamage
pub fn bide_damage(b: &mut Battle, a: &Args) -> Val {
    if !b.is_move(a.fx) || a.source == NONE {
        return Val::U;
    }
    let s = b.stm();
    s.d[0] += a.relay.n0() as i16;
    s.d[1] = a.source as i16;
    Val::U
}
//= 8fe6464c condition:bide.onMoveAborted
pub fn bide_move_aborted(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::BIDE);
    Val::U
}
//= 6c33e208 condition:bide.onEnd
pub fn bide_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|move: Bide|[silent]", b.nm(a.target));
    Val::U
}
//= 52fc1018 condition:bide.durationCallback
pub fn bide_duration_g2(b: &mut Battle, _: &Args) -> Val {
    Val::N(b.prng.range(3, 5) as f64)
}
/// The object Showdown builds for the stored damage: Bide's name and little else.
fn bide_hit(b: &mut Battle, damage: i32) -> u8 {
    let m = b.new_move(mv::BIDE);
    let k = b.mm(m);
    k.main = Main::default();
    k.damage = Some(damage);
    m
}
//= 4d0cdbbe condition:bide.onBeforeMove
pub fn bide_before_move_g3(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let s = b.st();
    if s.duration != 1 {
        add!(b, "|-activate|{}|move: Bide", b.nm(p));
        return Val::U;
    }
    add!(b, "|-end|{}|move: Bide", b.nm(p));
    if s.d[0] == 0 || s.d[1] < 0 {
        add!(b, "|-fail|{}", b.nm(p));
        return Val::F;
    }
    let mut t = s.d[1] as P;
    if !b.p(t).is_active {
        t = b.random_target(p, b.md(mv::POUND).tg);
        if t == NONE {
            add!(b, "|-miss|{}", b.nm(p));
            return Val::F;
        }
    }
    let m = bide_hit(b, s.d[0] as i32 * 2);
    let k = b.mm(m);
    k.acc = Some(100.0);
    k.cat = Cat::Physical;
    k.ty = ty::NORMAL;
    k.tg = crate::dex::Tg::Normal;
    k.prio = 0;
    k.ignore_immunity = None;
    k.flags = mf::CONTACT | mf::PROTECT;
    let held = b.hold(m);
    b.try_move_hit(&crate::battle::Mons::of(&[t]), p, m);
    b.held = held;
    b.remove_volatile(p, cn::BIDE);
    Val::F
}
//= 3b52617b condition:bide.onStart
/// `d[0]`: damage; `d[1]`: time.
pub fn bide_start_g1(b: &mut Battle, a: &Args) -> Val {
    let n = b.prng.range(2, 4) as i16;
    b.stm().d = [0, n, 0, 0];
    add!(b, "|-start|{}|Bide", b.nm(a.target));
    Val::U
}
//= 214bc06e condition:bide.onBeforeMove
pub fn bide_before_move_g1(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let last = b.last_damage.min(i16::MAX as i32) as i16;
    let s = b.stm();
    s.d[0] = s.d[0].saturating_add(last);
    s.d[1] -= 1;
    let (damage, time) = (s.d[0], s.d[1]);
    if time != 0 {
        add!(b, "|-activate|{}|Bide", b.nm(p));
        return Val::F;
    }
    add!(b, "|-end|{}|Bide", b.nm(p));
    if damage == 0 {
        add!(b, "|-fail|{}", b.nm(p));
        b.remove_volatile(p, cn::BIDE);
        return Val::F;
    }
    let t = b.random_target(p, b.md(mv::POUND).tg);
    let m = bide_hit(b, damage as i32 * 2);
    let held = b.hold(m);
    b.move_hit(t, p, m, None, false, false);
    b.held = held;
    b.remove_volatile(p, cn::BIDE);
    Val::F
}
//= 675d8890 condition:bounce.onSourceBasePower
//= fbea7559 condition:fly.onSourceModifyDamage
pub fn fly_source_base_power(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.m(a.fx.m).id, mv::GUST | mv::TWISTER) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 3e88bd22 move:block.onTryImmunity
pub fn block_try_immunity(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.run_trapping_immunity(a.target))
}
//= 19690f24 move:block.onHit
pub fn block_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_linked_volatile(a.target, cn::TRAPPED, a.source, a.fx, cn::TRAPPER)
}
//= 067c3e96 move:bounce.onTryMove
//= 0b316178 move:fly.onTryMove
pub fn charge_try_move(b: &mut Battle, a: &Args) -> Val {
    let id = b.m(a.fx.m).id;
    if b.end_charge(a.target, id) {
        return Val::U;
    }
    add!(b, "|-prepare|{}|{}", b.nm(a.target), b.name(a.fx.e));
    charge(b, a)
}
//= fbad3e7a move:beatup.onModifyMove
pub fn beatup_modify_move_g2(b: &mut Battle, a: &Args) -> Val {
    let mut l = crate::battle::Mons::EMPTY;
    b.party(b.p(a.target).side).into_iter().filter(|&x| !b.p(x).fainted && b.p(x).status == 0).for_each(|x| l.push(x));
    let k = b.mm(a.fx.m);
    k.ty = ty::UNKNOWN;
    k.cat = Cat::Special;
    k.allies = l;
    // `multihit` 0 is no multihit.
    k.multihit = if l.n == 0 { Multihit::None } else { Multihit::Fixed(l.n as u8) };
    Val::U
}
//= 194e8bcd move:beatup.basePowerCallback
pub fn beatup_base_power_g4(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).allies.n == 0 { Val::Null } else { Val::N(10.0) }
}
//= 0985dac3 move:bellydrum.onHit
pub fn bellydrum_hit_g2(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    let old = b.p(t).boosts[ATK];
    if old >= 6 {
        return Val::F;
    }
    if b.p(t).hp as f64 <= b.p(t).maxhp as f64 / 2.0 {
        b.boost(Boosts::of(&[(ATK, 2)]), NONE, NONE, Fx::of(Eff::cn(cn::BELLYDRUM2)), false, false);
        return Val::F;
    }
    b.direct_damage(b.p(t).maxhp as f64 / 2.0, NONE, NONE, Fx::NONE);
    let mut cur = old;
    while cur < 6 {
        let at = cur;
        cur = (cur + 2).min(6);
        b.pm(t).boosts[ATK] = at;
        if b.get_stat(t, ATK, false, true) < 999.0 {
            b.pm(t).boosts[ATK] = cur;
            continue;
        }
        b.pm(t).boosts[ATK] = cur - 1;
        break;
    }
    let by = b.p(t).boosts[ATK] - old;
    b.pm(t).boosts[ATK] = old;
    b.boost(Boosts::of(&[(ATK, by)]), NONE, NONE, Fx::NONE, false, false);
    Val::U
}
//= 033e18c2 move:bind.onTryMove
pub fn bind_try_move_g1(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.source, cn::MUSTRECHARGE) {
        b.remove_volatile(a.source, cn::MUSTRECHARGE);
        b.hint("In Gen 1, partial trapping moves negate the recharge turn of Hyper Beam, even if they miss.", true, NONE);
    }
    Val::U
}
//= 77938410 move:barbbarrage.onBasePower
pub fn venoshock_base_power(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.p(a.source).status, cn::PSN | cn::TOX) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= eaf6fbf4 move:beakblast.priorityChargeCallback
pub fn beakblast_priority_charge(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::BEAKBLAST, NONE, Fx::NONE);
    Val::U
}
//= 15bcb2ca move:beakblast.onAfterMove
pub fn beakblast_after_move(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::BEAKBLAST);
    Val::U
}
//= dab3e776 condition:beakblast.onStart
pub fn beakblast_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Beak Blast", b.nm(a.target));
    Val::U
}
//= 8cacd0aa condition:beakblast.onHit
pub fn beakblast_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) {
        b.try_set_status(a.source, cn::BRN, a.target, Fx::NONE);
    }
    Val::U
}
/// `move.allies.shift().set.species`, with what the list still held first.
fn next_ally(b: &mut Battle, m: u8) -> P {
    let l = &mut b.mm(m).allies;
    let p = l.v[0];
    if l.n == 0 {
        b.stop("not ported: move:beatup, a hit more than it has allies");
        return 0;
    }
    l.v.copy_within(1.., 0);
    l.n -= 1;
    p
}
fn set_base(b: &Battle, p: P, stat: usize) -> f64 {
    b.dex.species[b.p(p).set_species as usize].base[stat + 1] as f64
}
//= 804e289a move:beatup.basePowerCallback
pub fn beatup_base_power(b: &mut Battle, a: &Args) -> Val {
    let p = next_ally(b, a.fx.m);
    Val::N(5.0 + (set_base(b, p, ATK) / 10.0).floor())
}
//= c9807e3c move:beatup.onModifyMove
pub fn beatup_modify_move(b: &mut Battle, a: &Args) -> Val {
    let me = a.target;
    let mut l = crate::battle::Mons::EMPTY;
    b.party(b.p(me).side).into_iter().filter(|&x| x == me || (!b.p(x).fainted && b.p(x).status == 0)).for_each(|x| l.push(x));
    let k = b.mm(a.fx.m);
    k.allies = l;
    k.multihit = Multihit::Fixed(l.n as u8);
    Val::U
}
//= 88d178a5 move:beatup.onModifyMove
pub fn beatup_modify_move_g4(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::BEATUP, NONE, Fx::NONE);
    beatup_modify_move_g2(b, a);
    b.mm(a.fx.m).cat = Cat::Physical;
    Val::U
}
//= b15ea2c7 move:beatup.onModifyMove
pub fn beatup_modify_move_g3(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::BEATUP, NONE, Fx::NONE);
    beatup_modify_move_g2(b, a)
}
//= e256bc12 condition:beatup.onModifyAtk
//= a32c0a90 condition:beatup.onModifySpA
/// `ruleTable.has('beatupnicknamesmod')` shows in the rule's own `|rule|` line.
pub fn beatup_modify_attack(b: &mut Battle, a: &Args) -> Val {
    let p = next_ally(b, a.fx.m);
    if b.log.is_some() && !b.format.rule_lines.iter().any(|l| l.starts_with("Beat Up Nicknames Mod")) {
        add!(b, "|-activate|{}|move: Beat Up|[of] {}", b.nm(a.target), b.nick(p));
    }
    b.event.modifier = 4096;
    Val::N(set_base(b, p, ATK))
}
//= 03965c2b condition:beatup.onFoeModifyDef
//= a6f6bef4 condition:beatup.onFoeModifySpD
pub fn beatup_foe_modify_defense(b: &mut Battle, a: &Args) -> Val {
    b.event.modifier = 4096;
    Val::N(set_base(b, a.target, DEF))
}
//= 52cdd3f2 move:belch.onDisableMove
pub fn belch_disable_move(b: &mut Battle, a: &Args) -> Val {
    if !b.p(a.target).ate_berry {
        b.disable_move(a.target, mv::BELCH, false, Fx::NONE);
    }
    Val::U
}
//= ea41d9b1 move:belch.onTry
pub fn belch_try(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.p(a.target).ate_berry)
}
//= e48f70c4 move:bellydrum.onHit
pub fn bellydrum_hit(b: &mut Battle, a: &Args) -> Val {
    let k = *b.p(a.target);
    if k.hp as f64 <= k.maxhp as f64 / 2.0 || k.boosts[ATK] >= 6 || k.maxhp == 1 {
        return Val::F;
    }
    b.direct_damage(k.maxhp as f64 / 2.0, NONE, NONE, Fx::NONE);
    b.boost(Boosts::of(&[(ATK, 12)]), a.target, NONE, Fx::NONE, false, false);
    Val::U
}
/// `!this.singleEvent('TakeItem', item, from.itemState, to, from, move, item) || !to.setItem(item)`, then the item goes back.
pub fn hand_over(b: &mut Battle, item: u16, from: P, to: P, fx: Fx) -> bool {
    let e = Eff::it(item);
    if b.single(ev::TAKE_ITEM, crate::dex::pre::ON, e, b.iref(from), to, from, fx, Val::E(e)).truthy() && b.set_item(to, item, NONE, Fx::NONE) {
        return true;
    }
    b.pm(from).item = item;
    b.touch();
    false
}
//= 743837c7 move:bestow.onHit
pub fn bestow_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    if b.p(t).item != 0 {
        return Val::F;
    }
    let i = b.take_item(p, NONE);
    if i == 0 || !hand_over(b, i, p, t, a.fx) {
        return Val::F;
    }
    add!(b, "|-item|{}|{}|[from] move: Bestow|[of] {}", b.nm(t), b.name(Eff::it(i)), b.nm(p));
    Val::U
}
//= 0f82de80 move:boltbeak.basePowerCallback
//= 645b221a move:fishiousrend.basePowerCallback
pub fn boltbeak_base_power(b: &mut Battle, a: &Args) -> Val {
    super::a::double_if(b, a, b.p(a.source).newly_switched || b.will_move(a.source).is_some())
}
fn break_screens(b: &mut Battle, side: u8, l: &[u16]) -> Val {
    for &c in l {
        b.remove_side_condition(side, c);
    }
    Val::U
}
//= e74a3012 move:brickbreak.onTryHit
pub fn brickbreak_try_hit(b: &mut Battle, a: &Args) -> Val {
    break_screens(b, b.p(a.target).side, &[cn::REFLECT, cn::LIGHTSCREEN, cn::AURORAVEIL])
}
//= 631b43f1 move:brickbreak.onTryHit
pub fn brickbreak_try_hit_g3(b: &mut Battle, a: &Args) -> Val {
    break_screens(b, b.p(a.source).side ^ 1, &[cn::REFLECT, cn::LIGHTSCREEN])
}
//= 2a0b138a move:brine.onBasePower
pub fn brine_base_power(b: &mut Battle, a: &Args) -> Val {
    let t = b.p(a.source);
    if t.hp as u32 * 2 <= t.maxhp as u32 { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 9a1601e8 move:bugbite.onHit
pub fn bugbite_hit(b: &mut Battle, a: &Args) -> Val {
    steal_eat(b, a, "Bug Bite")
}
/// Bug Bite and Pluck: the user eats the target's Berry.
pub fn steal_eat(b: &mut Battle, a: &Args, name: &str) -> Val {
    let (t, p) = (a.target, a.source);
    let i = b.p(t).item;
    if b.p(p).hp == 0 || !b.dex.items[i as usize].is_berry || b.take_item(t, p) == 0 {
        return Val::U;
    }
    let item = Eff::it(i);
    add!(b, "|-enditem|{}|{}|[from] stealeat|[move] {name}|[of] {}", b.nm(t), b.name(item), b.nm(p));
    if b.single(ev::EAT, crate::dex::pre::ON, item, b.iref(t), p, p, a.fx, Val::U).truthy() {
        b.run_event(ev::EAT_ITEM, p, p, a.fx, Val::E(item));
        if i == it::LEPPABERRY {
            // 'external'
            b.pm(t).staleness = 2;
        }
    }
    if b.dex.items[i as usize].eff.truthy(ev::EAT, crate::dex::pre::ON) {
        b.pm(p).ate_berry = true;
    }
    Val::U
}
//= d624637c move:burningjealousy.secondaries[0].onHit
pub fn burningjealousy_secondary(b: &mut Battle, a: &Args) -> Val {
    if is_poke(a.target) && b.p(a.target).stats_raised {
        b.try_set_status(a.target, cn::BRN, a.source, a.fx);
    }
    Val::U
}
//= 906a8d2a move:burnup.onTryMove
pub fn burnup_try_move(b: &mut Battle, a: &Args) -> Val {
    needs_type(b, a, ty::FIRE, "Burn Up")
}
/// Burn Up and Double Shock fail without their type, and take it from the user.
pub fn needs_type(b: &mut Battle, a: &Args, t: u8, name: &str) -> Val {
    if b.has_type(a.target, t) {
        return Val::U;
    }
    add!(b, "|-fail|{}|move: {name}", b.nm(a.target));
    b.attr_last_move("[still]");
    Val::Null
}
//= 63dfb392 move:burnup.self.onHit
pub fn burnup_self_hit(b: &mut Battle, a: &Args) -> Val {
    burn_out(b, a, ty::FIRE, "Burn Up")
}
pub fn burn_out(b: &mut Battle, a: &Args, gone: u8, name: &str) -> Val {
    let p = a.target;
    let mut t = Types::default();
    b.own_types(p).list().iter().for_each(|&x| t.push(if x == gone { ty::UNKNOWN } else { x }));
    b.set_type(p, t, false);
    let now = b.types(p);
    add!(b, "|-start|{}|typechange|{}|[from] move: {name}", b.nm(p), now.join());
    Val::U
}
//= 56154f27 condition:banefulbunker.onStart
pub fn banefulbunker_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Protect", b.nm(a.target));
    Val::U
}
/// `trySetStatus('psn', target, this.dex.getActiveMove('Baneful Bunker'))` on contact.
fn bunker_poison(b: &mut Battle, a: &Args) {
    if b.makes_contact(a.fx.m, a.source) {
        let m = b.new_move(mv::BANEFULBUNKER);
        b.try_set_status(a.source, cn::PSN, a.target, b.mfx(m));
    }
}
//= ab2bc0f7 condition:banefulbunker.onTryHit
pub fn banefulbunker_try_hit(b: &mut Battle, a: &Args) -> Val {
    let r = super::p::protect_try_hit(b, a);
    if r == Val::NotFail {
        bunker_poison(b, a);
    }
    r
}
//= 134a9643 condition:banefulbunker.onHit
pub fn banefulbunker_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).z_or_max {
        bunker_poison(b, a);
    }
    Val::U
}
//= e03de24c move:blizzard.onModifyMove
pub fn blizzard_modify_move_g8(b: &mut Battle, a: &Args) -> Val {
    if b.effective_weather() == cn::HAIL {
        b.mm(a.fx.m).acc = None;
    }
    Val::U
}
//= 6b3eafc5 condition:bide.onBeforeMove
pub fn bide_before_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let s = b.st();
    if s.duration != 1 {
        add!(b, "|-activate|{}|move: Bide", b.nm(p));
        return Val::U;
    }
    add!(b, "|-end|{}|move: Bide", b.nm(p));
    if s.d[0] == 0 || s.d[1] < 0 {
        if b.gen_ >= 5 {
            b.attr_last_move("[still]");
        }
        add!(b, "|-fail|{}", b.nm(p));
        return Val::F;
    }
    let mut t = s.d[1] as P;
    if !b.p(t).is_active {
        t = b.random_target(p, b.md(mv::POUND).tg);
        if t == NONE {
            add!(b, "|-miss|{}", b.nm(p));
            return Val::F;
        }
    }
    let m = bide_hit(b, s.d[0] as i32 * 2);
    let ignore = (b.gen_ == 4).then_some(true);
    let k = b.mm(m);
    k.acc = None;
    k.cat = Cat::Physical;
    k.ty = ty::NORMAL;
    k.tg = crate::dex::Tg::Normal;
    k.prio = 1;
    k.ignore_immunity = ignore;
    k.flags = mf::CONTACT | mf::PROTECT;
    let held = b.hold(m);
    b.try_move_hit(&crate::battle::Mons::of(&[t]), p, m);
    b.held = held;
    b.remove_volatile(p, cn::BIDE);
    Val::F
}
//= 80ea7e5d condition:bide.onBeforeMove
pub fn bide_before_move_g4(b: &mut Battle, a: &Args) -> Val {
    bide_before_move(b, a)
}
//= 53adce5f condition:bide.onAfterSetStatus
pub fn bide_after_set_status_g4(b: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::SLP)) || a.relay == Val::E(Eff::cn(cn::FRZ)) {
        b.remove_volatile(a.target, cn::BIDE);
    }
    Val::U
}
//= 1af5647a condition:bounce.onInvulnerability
pub fn fly_invulnerability(b: &mut Battle, a: &Args) -> Val {
    let id = b.m(a.fx.m).id;
    let hits = matches!(id, mv::GUST | mv::TWISTER | mv::SKYUPPERCUT | mv::THUNDER | mv::HURRICANE | mv::SMACKDOWN | mv::THOUSANDARROWS);
    if hits { Val::U } else { Val::F }
}
//= d8061cf4 move:bleakwindstorm.onModifyMove +2
pub fn bleakwindstorm_modify_move(b: &mut Battle, a: &Args) -> Val {
    if is_poke(a.source) && matches!(b.weather_of(a.source), cn::RAINDANCE | cn::PRIMORDIALSEA) {
        b.mm(a.fx.m).acc = None;
    }
    Val::U
}
//= 89527f9c move:blizzard.onModifyMove
pub fn blizzard_modify_move(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.effective_weather(), cn::HAIL | cn::SNOWSCAPE) {
        b.mm(a.fx.m).acc = None;
    }
    Val::U
}
//= ffe30112 condition:burningbulwark.onTryHit
pub fn burningbulwark_try_hit(b: &mut Battle, a: &Args) -> Val {
    let r = super::k::shield_try_hit(b, a);
    if r == Val::NotFail {
        bulwark_burn(b, a);
    }
    r
}
//= 9f8cb1f1 condition:burningbulwark.onHit
pub fn burningbulwark_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).z_or_max {
        bulwark_burn(b, a);
    }
    Val::U
}
fn bulwark_burn(b: &mut Battle, a: &Args) {
    if b.makes_contact(a.fx.m, a.source) {
        let m = b.new_move(mv::BURNINGBULWARK);
        b.try_set_status(a.source, cn::BRN, a.target, b.mfx(m));
    }
}
