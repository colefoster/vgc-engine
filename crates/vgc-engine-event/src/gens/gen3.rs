//! `data/mods/gen3/scripts.ts`. (`init` is in the data.)

use super::Scripts;
use crate::add;
use crate::battle::{Battle, Mons};
use crate::dex::{Cat, Multihit, Tg, mp};
use crate::ids::{ab, cn, ev, it, mf, mv};
use crate::state::*;
use crate::val::*;

pub const SCRIPTS: Scripts = Scripts { check_fainted, action_speed_of, modify_damage, use_move_inner, try_move_hit, ..super::gen4::SCRIPTS };

/// Replacements can be asked for while other switches are still queued, one at a time when only one side needs any.
fn check_fainted(b: &mut Battle) {
    let mut need = [Mons::EMPTY; SIDES];
    for s in 0..SIDES as u8 {
        if b.can_switch(s) == 0 {
            continue;
        }
        for i in 0..b.per_half as usize {
            let p = b.sides[s as usize].active[i];
            let leaving = b.queue.list().iter().any(|a| matches!(a.ch, Ch::Switch | Ch::Instaswitch) && a.pokemon == p);
            if b.p(p).fainted && !leaving {
                need[s as usize].push(p);
            }
        }
    }
    let one = need.iter().filter(|l| l.n > 0).count() == 1;
    for l in need {
        for &p in l.list() {
            b.pm(p).status = cn::FNT;
            b.touch();
            b.pm(p).switch_flag = SW_YES;
            if one {
                break;
            }
        }
    }
}

fn action_speed_of(b: &mut Battle, p: P) -> f64 {
    let s = b.get_stat(p, SPE, false, false);
    if b.quick_claw_roll && b.has_item(p, it::QUICKCLAW) {
        return 65535.0;
    }
    if b.field.pseudo.get(cn::TRICKROOM).is_some() { -s } else { s }
}

fn modify_damage(b: &mut Battle, base: f64, p: P, t: P, m: u8, quiet: bool) -> f64 {
    let k = *b.m(m);
    let fx = b.mfx(m);
    let phys = k.cat == Cat::Physical;
    let mut d = base;
    if b.p(p).status == cn::BRN && d != 0.0 && phys && !b.has_ability(p, ab::GUTS) {
        d = modify(d, 0.5);
    }
    d = b.run_event(ev::MODIFY_DAMAGE_PHASE1, p, t, fx, Val::N(d)).n0();
    // Moves that also hit the ally are not weakened.
    if k.spread_hit && k.tg == Tg::AllAdjacentFoes {
        d = modify(d, 0.5);
    }
    d = b.priority_event(ev::WEATHER_MODIFY_DAMAGE, p, t, fx, Val::N(d)).n0();
    if phys && d.floor() == 0.0 {
        d = 1.0;
    }
    d += 2.0;
    if k.hits[b.slot_ix(t) as usize].crit {
        let x = b.md(k.id).crit_mod;
        d = modify(d, if x != 0.0 { x } else { 2.0 });
    }
    d = b.run_event(ev::MODIFY_DAMAGE_PHASE2, p, t, fx, Val::N(d)).n0().floor();
    if k.ty != ty::UNKNOWN {
        let stab = if k.is(mp::FORCE_STAB) || b.has_type(p, k.ty) { 1.5 } else { 1.0 };
        let stab = b.run_event(ev::MODIFY_STAB, p, t, fx, Val::N(stab)).n0();
        d = modify(d, stab);
    }
    d = b.type_damage(d, t, m, quiet);
    d = b.run_event(ev::MODIFY_DAMAGE, p, t, fx, Val::N(d)).n0();
    d = b.randomizer(d).floor();
    if d == 0.0 { 1.0 } else { d }
}

fn use_move_inner(b: &mut Battle, m: u8, p: P, target: Option<P>, source: Fx) -> Val {
    let mut source = source;
    if source.is_none() && !matches!(b.effect.e.kind(), Kind::None | Kind::Anon) {
        source = b.effect;
    }
    let id = b.m(m).id;
    b.set_last_used(p, m);
    if b.active_move != NOMV {
        b.mm(m).prio = b.m(b.active_move).prio;
    }
    let base_tg = b.m(m).tg;
    let mut target = match target {
        Some(t) => t,
        None => b.random_target(p, base_tg),
    };
    if matches!(base_tg, Tg::Self_ | Tg::Allies) {
        target = p;
    }
    if !source.is_none() {
        let k = b.mm(m);
        k.source_effect = source.e;
        k.props &= !mp::IGNORE_ABILITY;
    }
    b.set_active_move(m, p, target);
    b.single_mv(ev::MODIFY_MOVE, m, p, target, Val::M(m));
    if b.m(m).tg != base_tg {
        target = b.random_target(p, b.m(m).tg);
    }
    let ok = b.run_event(ev::MODIFY_MOVE, p, target, b.mfx(m), Val::M(m)).truthy();
    if !ok {
        // As in `use_move_inner`: a target is drawn before the move fails.
        b.random_target(p, Tg::Normal);
    } else if b.m(m).tg != base_tg {
        target = b.random_target(p, b.m(m).tg);
    }
    if !ok || b.p(p).fainted {
        return Val::F;
    }
    if b.log.is_some() {
        let from = match source.e {
            Eff::NONE => String::new(),
            e if e == Eff::mv(mv::PURSUIT) => "|[from] Pursuit".into(),
            e => format!("|[from] {}", b.fullname(e)),
        };
        let name = if id == mv::HIDDENPOWER { "Hidden Power" } else { b.name(Eff::mv(id)) };
        let line = format!("|move|{}|{name}|{}{from}", b.nm(p), b.nm(target));
        b.add_move(line);
    }
    if target == NONE {
        b.no_target(p);
        return Val::F;
    }
    let (targets, pressure) = b.move_targets(p, m, target);
    let caller = source.e.kind() == Kind::Move;
    if source.is_none() || caller {
        let mut extra = 0;
        for t in pressure {
            extra += b.run_event(ev::DEDUCT_PP, t, p, b.mfx(m), Val::U).n0() as u8;
        }
        if extra > 0 {
            b.deduct_pp(p, if caller { source.e.id() } else { id }, extra);
        }
    }
    if !b.single_mv(ev::TRY_MOVE, m, p, target, Val::U).truthy() || !b.run_event(ev::TRY_MOVE, p, target, b.mfx(m), Val::U).truthy() {
        return Val::F;
    }
    b.single_mv(ev::USE_MOVE_MESSAGE, m, p, target, Val::U);
    default_immunity(b, m);
    if selfdestructs(b.md(id)) {
        b.faint(p, p, b.mfx(m));
    }
    let tg = b.m(m).tg;
    let mut did = false;
    let mut last = Val::F;
    match tg {
        Tg::All | Tg::FoeSide | Tg::AllySide | Tg::AllyTeam => {
            last = one_target(b, target, p, m);
            did = last.hit() || last == Val::U;
        }
        Tg::AllAdjacent | Tg::AllAdjacentFoes => {
            if targets.n == 0 {
                b.no_target(p);
                return Val::F;
            }
            if targets.n > 1 {
                b.mm(m).spread_hit = true;
            }
            let mut hit = Mons::EMPTY;
            for &t in targets.list() {
                let r = one_target(b, t, p, m);
                if r.hit() || r == Val::U {
                    did = true;
                    hit.push(t);
                }
                if last.truthy() {
                    last = Val::N(last.n0() + r.n0());
                } else if last != Val::F || r != Val::NotFail {
                    last = r;
                }
                if last == Val::NotFail {
                    b.pm(p).move_this_turn_result = Tri::Null;
                }
            }
            if b.m(m).spread_hit {
                b.attr_spread(&hit);
            }
        }
        _ => {
            let t = if targets.n > 0 { targets.v[0] } else { NONE };
            let near = matches!(tg, Tg::AdjacentFoe | Tg::AdjacentAlly | Tg::Normal | Tg::RandomNormal);
            let lacks = t == NONE || b.p(t).fainted || (near && !b.is_adjacent(t, p));
            if lacks && !b.m(m).flag(mf::FUTUREMOVE) {
                b.no_target(p);
                return Val::F;
            }
            target = t;
            last = one_target(b, t, p, m);
            did = last.hit() || last == Val::U;
        }
    }
    if last == Val::NotFail {
        b.pm(p).move_this_turn_result = Tri::Null;
    }
    if did && b.m(m).self_boost {
        if let Some(d) = b.md(id).self_boost.as_deref() {
            b.move_hit(p, p, m, Some(d), false, true);
        }
    }
    if b.p(p).hp == 0 {
        b.faint(p, p, b.mfx(m));
    }
    if !did {
        b.single_mv(ev::MOVE_FAIL, m, target, p, Val::U);
        return Val::F;
    }
    if !b.suppressing_secondaries() {
        b.single_mv(ev::AFTER_MOVE_SECONDARY_SELF, m, p, target, Val::U);
        b.run_event(ev::AFTER_MOVE_SECONDARY_SELF, p, target, b.mfx(m), Val::U);
    }
    Val::T
}
fn default_immunity(b: &mut Battle, m: u8) {
    if b.m(m).ignore_immunity.is_none() {
        b.mm(m).ignore_immunity = Some(b.m(m).cat == Cat::Status);
    }
}
fn one_target(b: &mut Battle, t: P, p: P, m: u8) -> Val {
    let mut l = Mons::EMPTY;
    l.push(t);
    b.try_move_hit(&l, p, m)
}

/// The accuracy after both Pokemon's stages.
fn staged(b: &mut Battle, t: P, p: P, m: u8) -> Val {
    let k = *b.m(m);
    let Some(a) = k.acc else { return Val::T };
    let mut a = a as f64;
    if !k.is(mp::IGNORE_ACCURACY) {
        a = b.table_accuracy(a, p, ACC);
    }
    if !k.is(mp::IGNORE_EVASION) {
        a = b.table_accuracy(a, t, EVA);
    }
    Val::N(a)
}

fn try_move_hit(b: &mut Battle, targets: &Mons, p: P, m: u8) -> Val {
    let t = targets.v[0];
    b.set_active_move(m, p, t);
    let mut r = b.single_mv(ev::PREPARE_HIT, m, t, p, Val::U);
    if r.truthy() {
        r = b.run_event(ev::PREPARE_HIT, p, t, b.mfx(m), Val::U);
    }
    if !r.truthy() {
        if r == Val::F {
            b.fail_still(p);
        }
        return Val::F;
    }
    if !b.single_mv(ev::TRY, m, p, t, Val::U).truthy() {
        return Val::F;
    }
    let tg = b.m(m).tg;
    if matches!(tg, Tg::All | Tg::FoeSide | Tg::AllySide | Tg::AllyTeam) {
        let e = if tg == Tg::All { ev::TRY_HIT_FIELD } else { ev::TRY_HIT_SIDE };
        let r = b.run_event(e, t, p, b.mfx(m), Val::U);
        if !r.truthy() {
            if r == Val::F {
                b.fail_still(p);
            }
            return Val::F;
        }
        return b.move_hit(t, p, m, None, false, false);
    }
    if b.run_event(ev::INVULNERABILITY, t, p, b.mfx(m), Val::U) == Val::F {
        b.miss(p, t, m);
        return Val::F;
    }
    default_immunity(b, m);
    let immune = !b.run_immunity(t, m, false) || b.single_mv(ev::TRY_IMMUNITY, m, t, p, Val::U) == Val::F;

    let mut acc = staged(b, t, p, m);
    if b.m(m).is(mp::OHKO) {
        if !b.is_semi_invulnerable(t) {
            let (x, y) = (b.p(p).level as f64, b.p(t).level as f64);
            if x < y {
                add!(b, "|-immune|{}|[ohko]", b.nm(t));
                return Val::F;
            }
            acc = Val::N(30.0 + x - y);
        }
    } else {
        acc = b.run_event(ev::MODIFY_ACCURACY, t, p, b.mfx(m), acc);
    }
    acc = b.run_event(ev::ACCURACY, t, p, b.mfx(m), acc);
    let pass = acc == Val::T || b.random_chance(acc.n0(), 100);
    if pass {
        let r = b.run_event(ev::TRY_HIT, t, p, b.mfx(m), Val::U);
        if !r.truthy() {
            if r == Val::F {
                b.fail_still(p);
            }
            return Val::F;
        }
    }
    if immune {
        add!(b, "|-immune|{}", b.nm(t));
        return Val::F;
    }
    if !pass {
        b.miss(p, t, m);
        return Val::F;
    }

    b.mm(m).total_damage = 0;
    b.pm(p).last_damage = 0;
    let id = b.m(m).id;
    let damage;
    let hits = match b.m(m).multihit {
        Multihit::None => 0,
        Multihit::Fixed(n) => n,
        Multihit::Range(2, 5) => [2, 2, 2, 3, 3, 3, 4, 5][b.prng.random(8) as usize],
        Multihit::Range(x, y) => b.prng.range(x as u32, y as u32 + 1) as u8,
    };
    if hits > 0 {
        let src = b.m(m).source_effect;
        let sleep_usable = b.m(m).is(mp::SLEEP_USABLE) || (src.kind() == Kind::Move && b.md(src.id()).is(mp::SLEEP_USABLE));
        let mut null_damage = true;
        let mut last = Val::ZERO;
        let mut i = 0;
        while i < hits && b.p(t).hp > 0 && b.p(p).hp > 0 {
            if b.p(p).status == cn::SLP && !sleep_usable {
                break;
            }
            b.mm(m).hit = i + 1;
            b.mm(m).last_hit = i + 1 == hits;
            if b.m(m).is(mp::MULTIACCURACY) && i > 0 {
                let mut acc = staged(b, t, p, m);
                acc = b.run_event(ev::MODIFY_ACCURACY, t, p, b.mfx(m), acc);
                acc = b.run_event(ev::ACCURACY, t, p, b.mfx(m), acc);
                if acc != Val::T && !b.random_chance(acc.n0(), 100) {
                    break;
                }
            }
            let r = b.move_hit(t, p, m, None, false, false);
            if r == Val::F {
                break;
            }
            null_damage &= !(r.hit() || r == Val::U);
            last = Val::N(r.n0());
            b.mm(m).total_damage += r.n0() as i32;
            b.each_event(ev::UPDATE, Fx::NONE, Val::U);
            i += 1;
        }
        if i == 0 {
            return Val::F;
        }
        damage = if null_damage { Val::F } else { last };
        add!(b, "|-hitcount|{}|{i}", b.nm(t));
    } else {
        damage = b.move_hit(t, p, m, None, false, false);
        b.mm(m).total_damage = damage.n0() as i32;
    }
    let total = b.m(m).total_damage;
    if total != 0 {
        b.apply_recoil(total as f64, id, p);
    }
    if p != t {
        b.got_attacked(t, id, damage, p);
    }
    if b.m(m).is(mp::OHKO) && b.p(t).hp == 0 {
        add!(b, "|-ohko");
    }
    if !damage.hit() {
        return damage;
    }
    b.each_event(ev::UPDATE, Fx::NONE, Val::U);
    b.single_mv(ev::AFTER_MOVE_SECONDARY, m, t, p, Val::U);
    b.run_event(ev::AFTER_MOVE_SECONDARY, t, p, b.mfx(m), Val::U);
    damage
}
