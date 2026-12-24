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
pub fn charge_try_move(b: &mut Battle, a: &Args) -> Val {
    let id = b.m(a.fx.m).id;
    let own = charge_volatile(b, id);
    if b.remove_volatile(a.target, own) {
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
