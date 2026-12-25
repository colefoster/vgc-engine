//! `data/mods/gen2/scripts.ts`.

use super::Scripts;
use crate::add;
use crate::battle::{Battle, Mons};
use crate::dex::{Cat, FixedDamage, HitFx, Multihit, SelfDestruct, SelfSwitch, Tg, mp, pre};
use crate::ids::{cn, ev, it, mv, sp};
use crate::state::*;
use crate::val::*;

pub const SCRIPTS: Scripts =
    Scripts { get_stat, boost_by, run_move, try_move_hit, move_hit, get_damage, ..super::gen3::SCRIPTS };

/// `getStat` (:10).
fn get_stat(b: &mut Battle, p: P, stat: usize, unboosted: bool, unmodified: bool) -> f64 {
    let k = *b.p(p);
    let mut x = k.stored[stat] as f64;
    if !unboosted {
        let by = k.boosts[stat].clamp(-6, 6);
        x = if by >= 0 {
            (x * [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0][by as usize]).floor()
        } else {
            (x * [100.0, 66.0, 50.0, 40.0, 33.0, 28.0, 25.0][-by as usize] / 100.0).floor()
        };
    }
    if k.status == cn::PAR && stat == SPE {
        x = (x / 4.0).floor();
    }
    if !unmodified && k.status == cn::BRN && stat == ATK {
        x = (x / 2.0).floor();
    }
    x = clamp(x, 1.0, 999.0);
    if !unboosted {
        let c = &b.sides[k.side as usize].conds;
        if (stat == DEF && c.get(cn::REFLECT).is_some()) || (stat == SPD && c.get(cn::LIGHTSCREEN).is_some()) {
            x *= 2.0;
        }
    }
    if (matches!(k.base_species, sp::CUBONE | sp::MAROWAK) && k.item == it::THICKCLUB && stat == ATK)
        || (k.base_species == sp::PIKACHU && k.item == it::LIGHTBALL && stat == SPA)
    {
        x *= 2.0;
    } else if k.base_species == sp::DITTO && k.item == it::METALPOWDER && matches!(stat, DEF | SPD) {
        x = (x * 1.5).floor();
    }
    x
}

/// `boostBy` (:67).
fn boost_by(b: &mut Battle, p: P, stat: usize, by: i8) -> i8 {
    if by > 0 && stat <= SPE && b.get_stat(p, stat, false, true) == 999.0 {
        return 0;
    }
    b.base_boost_by(p, stat, by)
}

/// `runMove` (:91).
fn run_move(b: &mut Battle, id: u16, p: P, loc: i8, source: Fx, external: bool, original: P) {
    let held = b.held;
    run_move_inner(b, id, p, loc, source, external, original);
    b.held = held;
}
fn run_move_inner(b: &mut Battle, id: u16, p: P, loc: i8, source: Fx, _: bool, _: P) {
    let queued = b.queued.take();
    let mut m = b.new_move(id);
    if let Some(Queued { prio, .. }) = queued {
        b.mm(m).prio = prio;
    }
    let mut target = b.get_target(p, id, b.m(m).tg, loc, NONE);
    if source.is_none() && id != mv::STRUGGLE {
        if let Val::E(e) = b.run_event(ev::OVERRIDE_ACTION, p, target, b.mfx(m), Val::U) {
            m = b.new_move(e.id());
            target = b.random_target(p, b.m(m).tg);
        }
    }
    if target == NONE {
        target = b.random_target(p, b.m(m).tg);
    }
    let id = b.m(m).id;
    let _ = b.hold(m);
    b.set_active_move(m, p, target);
    if b.p(p).move_this_turn != 0 {
        b.clear_active_move(true);
        return;
    }
    if !b.run_event(ev::BEFORE_MOVE, p, target, b.mfx(m), Val::U).truthy() {
        b.run_event(ev::MOVE_ABORTED, p, target, b.mfx(m), Val::U);
        b.clear_active_move(true);
        b.run_event(ev::AFTER_MOVE_SELF, p, target, b.mfx(m), Val::U);
        return;
    }
    if b.callback(Eff::mv(id), ev::BEFORE_MOVE_CALLBACK, p, target, b.mfx(m)).truthy() {
        b.clear_active_move(true);
        return;
    }
    b.pm(p).last_damage = 0;
    let locked = b.locked_move(p).is_some() || b.semi_locked_move(p, false).is_some();
    if !locked && b.deduct_pp(p, id, 1) == 0 && id != mv::STRUGGLE {
        add!(b, "|cant|{}|nopp|{}", b.nm(p), b.name(Eff::mv(id)));
        b.clear_active_move(true);
        return;
    }
    b.move_used(p, m, 0);
    b.use_move(m, p, Some(target), source);
    b.single_mv(ev::AFTER_MOVE, m, p, target, Val::U);
    let foe = b.sides[b.p(p).side as usize ^ 1].active[0];
    if b.m(m).self_switch == SelfSwitch::No && b.p(foe).hp > 0 {
        b.run_event(ev::AFTER_MOVE_SELF, p, target, b.mfx(m), Val::U);
    }
}

/// `tryMoveHit` (:149).
fn try_move_hit(b: &mut Battle, targets: &Mons, p: P, m: u8) -> Val {
    const UP: [f64; 7] = [1.0, 1.33, 1.66, 2.0, 2.33, 2.66, 3.0];
    const DOWN: [f64; 7] = [1.0, 0.75, 0.6, 0.5, 0.43, 0.36, 0.33];
    let t = targets.v[0];
    let id = b.m(m).id;
    if b.md(id).selfdestruct != SelfDestruct::No {
        b.faint(p, p, b.mfx(m));
    }
    let r = b.single_mv(ev::PREPARE_HIT, m, t, p, Val::U);
    if !r.truthy() {
        if r == Val::F {
            add!(b, "|-fail|{}", b.nm(t));
        }
        return Val::F;
    }
    b.run_event(ev::PREPARE_HIT, p, t, b.mfx(m), Val::U);
    if !b.single_mv(ev::TRY, m, p, t, Val::U).truthy() {
        return Val::F;
    }
    let tg = b.m(m).tg;
    if matches!(tg, Tg::All | Tg::FoeSide | Tg::AllySide | Tg::AllyTeam) {
        let r = b.run_event(if tg == Tg::All { ev::TRY_HIT_FIELD } else { ev::TRY_HIT_SIDE }, t, p, b.mfx(m), Val::U);
        if !r.truthy() {
            if r == Val::F {
                b.fail_still(p);
            }
            return Val::F;
        }
        return b.move_hit(t, p, m, None, false, false);
    }
    if b.run_event(ev::INVULNERABILITY, t, p, b.mfx(m), Val::U) == Val::F {
        return miss(b, p);
    }
    if b.m(m).ignore_immunity.is_none() {
        b.mm(m).ignore_immunity = Some(b.m(m).cat == Cat::Status);
    }
    if !b.run_immunity(t, m, true) {
        return Val::F;
    }
    if b.single_mv(ev::TRY_IMMUNITY, m, t, p, Val::U) == Val::F {
        add!(b, "|-immune|{}", b.nm(t));
        return Val::F;
    }
    let r = b.run_event(ev::TRY_HIT, t, p, b.mfx(m), Val::U);
    if !r.truthy() {
        if r == Val::F {
            add!(b, "|-fail|{}", b.nm(t));
        }
        return Val::F;
    }
    let ohko = b.m(m).is(mp::OHKO);
    let (lv, tlv) = (b.p(p).level as f64, b.p(t).level as f64);
    if ohko && lv < tlv {
        add!(b, "|-immune|{}|[ohko]", b.nm(t));
        return Val::F;
    }
    // No move or effect of this generation sets `alwaysHit` or `ignorePositiveEvasion`.
    let k = *b.m(m);
    let mut acc = b.run_event(ev::ACCURACY, t, p, b.mfx(m), k.acc.map_or(Val::T, |a| Val::N(a as f64)));
    if acc != Val::T {
        let mut a = (acc.n0() * 255.0 / 100.0).floor();
        if ohko {
            a = (a + (lv - tlv) * 2.0).min(255.0);
        }
        if !k.is(mp::IGNORE_ACCURACY) {
            let x = b.p(p).boosts[ACC];
            a *= if x > 0 { UP[x as usize] } else { DOWN[-x as usize] };
        }
        if !k.is(mp::IGNORE_EVASION) {
            let x = b.p(t).boosts[EVA];
            if x > 0 {
                a *= DOWN[x as usize];
            } else if x < 0 {
                a *= UP[-x as usize];
            }
        }
        acc = Val::N(a.floor().clamp(1.0, 255.0));
    } else {
        acc = b.run_event(ev::ACCURACY, t, p, b.mfx(m), acc);
    }
    acc = b.run_event(ev::MODIFY_ACCURACY, t, p, b.mfx(m), acc);
    if acc != Val::T {
        acc = Val::N(acc.n0().max(0.0));
    }
    acc = b.run_event(ev::ACCURACY, t, p, b.mfx(m), acc);
    if acc != Val::T && acc != Val::N(255.0) && !b.random_chance(acc.n0(), 256) {
        return miss(b, p);
    }
    b.mm(m).total_damage = 0;
    b.pm(p).last_damage = 0;
    let mut damage = Val::ZERO;
    if k.multihit != Multihit::None {
        let hits = match k.multihit {
            Multihit::Fixed(n) => n,
            Multihit::Range(2, 5) => [2, 2, 2, 3, 3, 3, 4, 5][b.prng.random(8) as usize],
            Multihit::Range(x, y) => b.prng.range(x as u32, y as u32 + 1) as u8,
            Multihit::None => 0,
        };
        let src = k.source_effect;
        let sleep_usable = k.is(mp::SLEEP_USABLE) || (src.kind() == Kind::Move && b.md(src.id()).is(mp::SLEEP_USABLE));
        let mut null_damage = true;
        let mut i = 0;
        while i < hits && b.p(t).hp > 0 && b.p(p).hp > 0 {
            if b.p(p).status == cn::SLP && !sleep_usable {
                break;
            }
            b.mm(m).hit = i + 1;
            b.mm(m).last_hit = i + 1 == hits;
            let d = b.move_hit(t, p, m, None, false, false);
            if d == Val::F {
                break;
            }
            if d.hit() || d == Val::U {
                null_damage = false;
            }
            damage = Val::N(d.n0());
            b.mm(m).total_damage += d.n0() as i32;
            b.each_event(ev::UPDATE, Fx::NONE, Val::U);
            i += 1;
        }
        if i == 0 {
            return Val::N(1.0);
        }
        if null_damage {
            damage = Val::F;
        }
        add!(b, "|-hitcount|{}|{i}", b.nm(t));
    } else {
        damage = b.move_hit(t, p, m, None, false, false);
        b.mm(m).total_damage = damage.n0() as i32;
    }
    if b.m(m).cat != Cat::Status {
        b.got_attacked(t, id, damage, p);
    }
    if ohko {
        add!(b, "|-ohko");
    }
    b.single_mv(ev::AFTER_MOVE_SECONDARY, m, t, p, Val::U);
    b.run_event(ev::AFTER_MOVE_SECONDARY, t, p, b.mfx(m), Val::U);
    let total = b.m(m).total_damage;
    if total != 0 {
        b.apply_recoil(total as f64, id, p);
    }
    damage
}
fn miss(b: &mut Battle, p: P) -> Val {
    b.attr_last_move("[miss]");
    add!(b, "|-miss|{}", b.nm(p));
    Val::F
}

/// JavaScript's `a || b`.
pub fn or(a: Val, b: Val) -> Val {
    if a.truthy() { a } else { b }
}

/// `moveHit` (:307). `d` is a `self` or secondary; `None` is the move itself.
fn move_hit(b: &mut Battle, target: P, p: P, m: u8, d: Option<&'static HitFx>, secondary: bool, is_self: bool) -> Val {
    let primary = d.is_none();
    let id = b.m(m).id;
    let md = b.md(id);
    let d = d.unwrap_or(&md.hit);
    let eff = if primary { Eff::mv(id) } else { Eff::ANON };
    let (fx, tg) = (b.mfx(m), b.m(m).tg);
    let mut t = target;
    let sided = matches!(tg, Tg::FoeSide | Tg::AllySide) && !is_self;
    let field = tg == Tg::All && !is_self;
    let (e, to) = if field {
        (ev::TRY_HIT_FIELD, t)
    } else if sided {
        (ev::TRY_HIT_SIDE, if t == NONE { NONE } else { SIDE0 + b.p(t).side })
    } else {
        (ev::TRY_HIT, t)
    };
    if field || sided || t != NONE {
        let r = b.single_on(&d.eff, e, pre::ON, eff, StRef::default(), to, p, fx, Val::U);
        if !r.truthy() {
            if r == Val::F {
                add!(b, "|-fail|{}", b.nm(t));
            }
            return Val::F;
        }
    }
    if t != NONE && !secondary && !is_self {
        let r = b.run_event(ev::TRY_PRIMARY_HIT, t, p, fx, Val::U);
        if r == Val::ZERO {
            // Showdown's special Substitute flag.
            t = NONE;
        } else if !r.truthy() {
            return Val::F;
        }
    }
    let mut damage = Val::U;
    let has_self = if primary { b.m(m).self_ } else { d.self_.as_deref() };
    if t != NONE {
        let mut did = Val::F;
        // A `self` or secondary has no base power, damage or type: `getDamage` returns undefined.
        damage = if primary { b.get_damage(p, t, m, false) } else { Val::U };
        if damage.hit() && !b.p(t).fainted {
            damage = b.damage(damage.n0(), t, p, fx);
            if !damage.hit() {
                return Val::F;
            }
            did = Val::T;
        }
        if matches!(damage, Val::F | Val::Null) {
            if damage == Val::F && !secondary && !is_self {
                add!(b, "|-fail|{}", b.nm(t));
            }
            return Val::F;
        }
        // Read after the events above, which can change it.
        let v = if primary {
            b.m(m).main
        } else {
            Main { boosts: d.boosts, heal: d.heal, status: d.status, volatile: d.volatile, side_cond: d.side_cond }
        };
        if !v.boosts.is_empty() && !b.p(t).fainted {
            if b.vol(p, cn::LOCKON).is_some_and(|s| s.source == t) && b.is_semi_invulnerable(t) && !is_self {
                if !secondary {
                    add!(b, "|-fail|{}", b.nm(t));
                }
                return Val::F;
            }
            let r = b.boost(v.boosts, t, p, fx, false, false);
            did = or(did, r);
        }
        if let Some((x, y)) = v.heal.filter(|_| !b.p(t).fainted) {
            let n = (b.p(t).maxhp as f64 * x as f64 / y as f64 + 0.5).floor();
            if b.heal_hp(t, n).is_none() {
                add!(b, "|-fail|{}", b.nm(t));
                return Val::F;
            }
            b.add_hp("|-heal", t, "");
            did = Val::T;
        }
        if v.status != 0 {
            let r = b.try_set_status(t, v.status, p, fx);
            if !r.truthy() && b.m(m).main.status != 0 {
                return r;
            }
            did = or(did, r);
        }
        if d.force_status != 0 {
            let r = b.set_status(t, d.force_status, p, fx, false);
            did = or(did, r);
        }
        if v.volatile != 0 {
            let r = b.add_volatile(t, v.volatile, p, fx);
            did = or(did, r);
        }
        let side = b.p(t).side;
        if v.side_cond != 0 {
            let r = b.add_side_condition(side, v.side_cond, p, fx);
            did = or(did, r);
        }
        if d.weather != 0 {
            let r = b.set_weather(d.weather, p, fx);
            did = or(did, r);
        }
        if d.pseudo != 0 {
            let r = b.add_pseudo_weather(d.pseudo, p, fx);
            did = or(did, r);
        }
        if primary && b.m(m).is(mp::FORCE_SWITCH) && b.can_switch(side) > 0 {
            did = Val::T;
        }
        if primary && b.m(m).self_switch != SelfSwitch::No && b.can_switch(b.p(p).side) > 0 {
            did = Val::T;
        }
        let mut r = Val::Null;
        if field || sided {
            let (e, to) = if field { (ev::HIT_FIELD, t) } else { (ev::HIT_SIDE, SIDE0 + side) };
            if d.eff.has(e, pre::ON) {
                r = b.single_on(&d.eff, e, pre::ON, eff, StRef::default(), to, p, fx, Val::U);
            }
        } else {
            match b.m(m).on_hit {
                OnHit::Deleted if primary => {}
                OnHit::Other(h) if primary => r = b.hit_call(h, eff, t, p, fx),
                _ if d.eff.has(ev::HIT, pre::ON) => r = b.single_on(&d.eff, ev::HIT, pre::ON, eff, StRef::default(), t, p, fx, Val::U),
                _ => {}
            }
            if !is_self && !secondary {
                b.run_event(ev::HIT, t, p, fx, Val::U);
            }
            if d.eff.has(ev::AFTER_HIT, pre::ON) {
                r = b.single_on(&d.eff, ev::AFTER_HIT, pre::ON, eff, StRef::default(), t, p, fx, Val::U);
            }
        }
        if !r.truthy() && !did.truthy() && has_self.is_none() && !(primary && md.selfdestruct != SelfDestruct::No) {
            if !is_self && !secondary && (r == Val::F || did == Val::F) {
                add!(b, "|-fail|{}", b.nm(t));
            }
            return Val::F;
        }
    }
    // `move.self` can be set by the handlers above (Curse).
    let has_self = if primary { b.m(m).self_ } else { has_self };
    if let Some(s) = has_self {
        if !secondary && !s.boosts.is_empty() {
            b.prng.random(100);
        }
        b.move_hit(p, p, m, Some(s), secondary, true);
    }
    // Nothing handles `TrySecondaryHit`. A secondary has no secondaries of its own.
    if primary && t != NONE && b.p(t).hp > 0 {
        if let Some(l) = b.m(m).secs {
            for &Sec { fx, chance } in l.list() {
                let Some(s) = fx else { continue };
                if matches!(s.status, cn::BRN | cn::FRZ) && b.has_type(t, b.m(m).ty) {
                    continue;
                }
                let kings_rock = std::ptr::eq(s, crate::handlers::items::k::kings_rock_g2());
                if s.volatile == cn::FLINCH && matches!(b.p(t).status, cn::SLP | cn::FRZ) && !kings_rock {
                    continue;
                }
                if b.m(m).multihit == Multihit::None || b.m(m).last_hit {
                    let n = (if chance == 0 { 100.0 } else { chance as f64 } * 255.0 / 100.0).floor();
                    if chance == 0 || b.random_chance(n, 256) {
                        b.move_hit(t, p, m, Some(s), true, is_self);
                    } else if n == 255.0 {
                        b.hint("In Gen 2, moves with a 100% secondary effect chance will not trigger in 1/256 uses.", false, NONE);
                    }
                }
            }
        }
    }
    if primary && t != NONE && b.p(t).hp > 0 && b.p(p).hp > 0 && b.m(m).is(mp::FORCE_SWITCH) && b.can_switch(b.p(t).side) > 0 {
        let r = b.run_event(ev::DRAG_OUT, t, p, fx, Val::U);
        if r.truthy() {
            b.drag_in(b.p(t).side, b.p(t).position);
        } else if r == Val::F {
            add!(b, "|-fail|{}", b.nm(t));
        }
    }
    if b.m(m).self_switch != SelfSwitch::No && b.p(p).hp > 0 && b.can_switch(b.p(p).side) > 0 {
        b.pm(p).switch_flag = id;
    }
    damage
}

/// `getDamage` (:478).
fn get_damage(b: &mut Battle, p: P, t: P, m: u8, quiet: bool) -> Val {
    if !b.run_immunity(t, m, true) {
        return Val::F;
    }
    let id = b.m(m).id;
    let d = b.md(id);
    let fx = b.mfx(m);
    if b.m(m).is(mp::OHKO) {
        return Val::N(b.p(t).maxhp as f64);
    }
    if d.hit.eff.has(ev::DAMAGE_CALLBACK, pre::ON) {
        return b.callback(Eff::mv(id), ev::DAMAGE_CALLBACK, p, t, fx);
    }
    if let Some(n) = b.m(m).damage.filter(|&n| n != 0) {
        return Val::N(n as f64);
    }
    match d.damage {
        FixedDamage::Level => return Val::N(b.p(p).level as f64),
        FixedDamage::N(n) if n > 0 => return Val::N(n as f64),
        _ => {}
    }
    let ty_ = b.m(m).ty;
    let mut bp = Val::N(b.m(m).bp as f64);
    if d.hit.eff.has(ev::BASE_POWER_CALLBACK, pre::ON) {
        bp = b.callback(Eff::mv(id), ev::BASE_POWER_CALLBACK, p, t, fx);
    }
    if !bp.truthy() {
        return if bp == Val::ZERO { Val::U } else { bp };
    }
    let bp = clamp(bp.n0(), 1.0, f64::MAX);
    let ratio = b.run_event(ev::MODIFY_CRIT_RATIO, p, t, fx, Val::N(b.m(m).crit_ratio as f64)).n0();
    let ratio = clamp(ratio, 0.0, 5.0) as usize;
    let crit = match b.m(m).will_crit {
        Some(x) => x,
        None => ratio > 0 && b.prng.random(256) < [0, 17, 32, 64, 85, 128][ratio],
    };
    if crit && b.run_event(ev::CRITICAL_HIT, t, NONE, fx, Val::U).truthy() {
        let slot = b.slot_ix(t) as usize;
        b.mm(m).hits[slot].crit = true;
    }
    // Confusion's hit has the type of the move it stopped, but only here.
    let base_type = b.m(m).base_move;
    if base_type != 0 && id == mv::NONE {
        b.mm(m).ty = base_type as u8;
    }
    let r = b.run_event_on(ev::BASE_POWER, p, t, fx, Val::N(bp));
    b.mm(m).ty = ty_;
    if !r.truthy() {
        return Val::ZERO;
    }
    let bp = clamp(r.n0(), 1.0, f64::MAX);
    let mut level = b.p(p).level as f64;
    let ally = b.m(m).allies.list().first().copied();
    if let Some(a) = ally {
        add!(b, "|-activate|{}|move: Beat Up|[of] {}", b.nm(p), b.nick(a));
        level = b.p(a).level as f64;
    }
    let k = *b.m(m);
    let attacker = if k.is(mp::OFF_FROM_TARGET) { t } else { p };
    let defender = if k.is(mp::DEF_FROM_SOURCE) { p } else { t };
    let phys = k.cat == Cat::Physical;
    let atk_stat = d.off_stat.map_or(if phys { ATK } else { SPA }, |s| s as usize);
    let def_stat = d.def_stat.map_or(if phys { DEF } else { SPD }, |s| s as usize);
    let mut plain = false;
    if crit {
        if !quiet {
            add!(b, "|-crit|{}", b.nm(t));
        }
        plain = b.p(attacker).boosts[atk_stat] <= b.p(defender).boosts[def_stat];
    }
    let mut atk = b.get_stat(attacker, atk_stat, plain, plain);
    let mut def = b.get_stat(defender, def_stat, plain, false);
    if let Some(a) = ally {
        let base = |b: &Battle, p: P, i: usize| b.dex.species[b.p(p).species as usize].base[i] as f64;
        atk = base(b, a, 1);
        def = base(b, defender, 2);
        b.mm(m).allies = Mons::of(&k.allies.list()[1..]);
    }
    if k.is(mp::IGNORE_OFFENSIVE) {
        atk = b.get_stat(attacker, atk_stat, true, true);
    }
    if k.is(mp::IGNORE_DEFENSIVE) {
        def = b.get_stat(t, def_stat, true, true);
    }
    if id == mv::PRESENT {
        let ix = |t: Types| -> f64 {
            match t.list().last().copied().unwrap_or(ty::UNKNOWN) {
                ty::FIGHTING => 1.0,
                ty::FLYING => 2.0,
                ty::POISON => 3.0,
                ty::GROUND => 4.0,
                ty::ROCK => 5.0,
                ty::BUG => 7.0,
                ty::GHOST => 8.0,
                ty::STEEL => 9.0,
                ty::FIRE => 20.0,
                ty::WATER => 21.0,
                ty::GRASS => 22.0,
                ty::ELECTRIC => 23.0,
                ty::PSYCHIC => 24.0,
                ty::ICE => 25.0,
                ty::DRAGON => 26.0,
                ty::DARK => 27.0,
                // Normal is 0, and `0 || 1` is 1.
                _ => 1.0,
            }
        };
        atk = 10.0;
        def = ix(b.types(attacker));
        level = ix(b.types(defender));
        b.hint("Gen 2 Present has a glitched damage calculation using the secondary types of the Pokemon for the Attacker's Level and Defender's Defense.", true, NONE);
    }
    if atk >= 256.0 || def >= 256.0 {
        if atk >= 1024.0 || def >= 1024.0 {
            b.hint("In Gen 2, a stat will roll over to a small number if it is larger than 1024.", false, NONE);
        }
        atk = trunc_bits((atk / 4.0).floor(), 8).max(1.0);
        def = trunc_bits((def / 4.0).floor(), 8).max(1.0);
    }
    if (d.selfdestruct != SelfDestruct::No || k.status_roll == SELFDESTRUCT_CONFUSED) && def_stat == DEF {
        def = (def / 2.0).floor().max(1.0);
    }
    let mut x = (level * 2.0 / 5.0).floor() + 2.0;
    x = (x * bp * atk / def).floor();
    x = (x / 50.0).floor();
    if crit {
        x *= 2.0;
    }
    x = b.run_event(ev::MODIFY_DAMAGE, attacker, defender, fx, Val::N(x)).n0().floor();
    x = clamp(x, 1.0, 997.0) + 2.0;
    let w = b.effective_weather();
    if (ty_ == ty::WATER && w == cn::RAINDANCE) || (ty_ == ty::FIRE && w == cn::SUNNYDAY) {
        x = (x * 1.5).floor();
    } else if ((ty_ == ty::FIRE || id == mv::SOLARBEAM) && w == cn::RAINDANCE) || (ty_ == ty::WATER && w == cn::SUNNYDAY) {
        x = (x / 2.0).floor();
    }
    if ty_ != ty::UNKNOWN && b.has_type(p, ty_) {
        x += (x / 2.0).floor();
    }
    let tm = b.run_effectiveness(t, m);
    if tm > 0 {
        if !quiet {
            add!(b, "|-supereffective|{}", b.nm(t));
        }
        x *= if tm >= 2 { 4.0 } else { 2.0 };
    }
    if tm < 0 {
        if !quiet {
            add!(b, "|-resisted|{}", b.nm(t));
        }
        x = (x / 2.0).floor();
        if tm <= -2 {
            x = (x / 2.0).floor();
        }
    }
    if !k.is(mp::NO_DAMAGE_VARIANCE) && x > 1.0 {
        x = (x * b.prng.range(217, 256) as f64 / 255.0).floor();
    }
    Val::N(if x == 0.0 { 1.0 } else { x })
}
/// `statusRoll` of a confusion hit whose stopped move has `selfdestruct`: it halves Defense too.
pub const SELFDESTRUCT_CONFUSED: u16 = u16::MAX;
