//! `data/mods/gen4/scripts.ts`. (`getActionSpeed` and `checkFainted` are one-line branches in the core.)

use super::Scripts;
use crate::add;
use crate::battle::Battle;
use crate::dex::{Cat, mp};
use crate::ids::{ab, cn, ev};
use crate::val::*;

pub const SCRIPTS: Scripts = Scripts {
    modify_damage,
    hit_step_invulnerability: invulnerability,
    hit_step_accuracy: accuracy,
    recoil_round: f64::floor,
    ..super::BASE
};

fn modify_damage(b: &mut Battle, base: f64, p: P, t: P, m: u8, quiet: bool) -> f64 {
    let k = *b.m(m);
    let fx = b.mfx(m);
    let mut d = base;
    if b.p(p).status == cn::BRN && d != 0.0 && k.cat == Cat::Physical && !b.has_ability(p, ab::GUTS) {
        d = modify(d, 0.5);
    }
    d = b.run_event(ev::MODIFY_DAMAGE_PHASE1, p, t, fx, Val::N(d)).n0();
    if k.spread_hit {
        d = modify(d, 0.75);
    }
    d = b.priority_event(ev::WEATHER_MODIFY_DAMAGE, p, t, fx, Val::N(d)).n0();
    d += 2.0;
    if k.hits[b.slot_ix(t) as usize].crit {
        let x = b.md(k.id).crit_mod;
        d = modify(d, if x != 0.0 { x } else { 2.0 });
    }
    d = b.run_event(ev::MODIFY_DAMAGE_PHASE2, p, t, fx, Val::N(d)).n0().floor();
    d = b.randomizer(d);
    if k.ty != ty::UNKNOWN {
        let stab = if k.is(mp::FORCE_STAB) || b.has_type(p, k.ty) { 1.5 } else { 1.0 };
        let stab = b.run_event(ev::MODIFY_STAB, p, t, fx, Val::N(stab)).n0();
        d = modify(d, stab);
    }
    d = b.type_damage(d, t, m, quiet);
    d = b.run_event(ev::MODIFY_DAMAGE, p, t, fx, Val::N(d)).n0().floor();
    if d == 0.0 { 1.0 } else { d }
}

fn invulnerability(b: &mut Battle, targets: &[P], p: P, m: u8, res: &mut [Val]) -> bool {
    b.run_event_multi(ev::INVULNERABILITY, targets, p, b.mfx(m), res, false);
    for (i, &t) in targets.iter().enumerate() {
        if res[i] == Val::F {
            b.miss(p, t, m);
        }
    }
    true
}

fn accuracy(b: &mut Battle, targets: &[P], p: P, m: u8, res: &mut [Val]) -> bool {
    for (i, &t) in targets.iter().enumerate() {
        b.active_target = t;
        let k = *b.m(m);
        let mut acc = k.acc.map_or(Val::T, |a| Val::N(a as f64));
        if k.is(mp::OHKO) {
            if !b.is_semi_invulnerable(t) {
                let (x, y) = (b.p(p).level as f64, b.p(t).level as f64);
                if x < y {
                    add!(b, "|-immune|{}|[ohko]", b.nm(t));
                    res[i] = Val::F;
                    continue;
                }
                acc = Val::N(30.0 + x - y);
            }
        } else {
            if let Val::N(mut a) = acc {
                if !k.is(mp::IGNORE_ACCURACY) {
                    a = b.table_accuracy(a, p, ACC);
                }
                if !k.is(mp::IGNORE_EVASION) {
                    a = b.table_accuracy(a, t, EVA);
                }
                acc = Val::N(a);
            }
            acc = b.run_event(ev::MODIFY_ACCURACY, t, p, b.mfx(m), acc);
        }
        acc = b.run_event(ev::ACCURACY, t, p, b.mfx(m), acc);
        res[i] = Val::b(b.roll_accuracy(acc, t, p, m));
    }
    true
}
