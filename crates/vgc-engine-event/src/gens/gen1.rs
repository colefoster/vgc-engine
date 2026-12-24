//! `data/mods/gen1/scripts.ts`. `init` is in the generated data.

use super::Scripts;
use crate::add;
use crate::battle::{Battle, Mons};
use crate::dex::{Cat, FixedDamage, HitFx, Multihit, SelfDestruct, SelfSwitch, Tg, mp, pre};
use crate::ids::{cn, ev, mv};
use crate::state::*;
use crate::val::*;

pub const SCRIPTS: Scripts = Scripts {
    deduct_pp: |b, p, _, amount| deduct_pp(b, p, amount as i32),
    get_stat,
    modify_stat,
    boost_by: |b, p, stat, by| if boost_by(b, p, stat, by) == Val::T { by } else { 0 },
    clear_boosts,
    run_move,
    use_move,
    use_move_inner,
    try_move_hit,
    move_hit,
    get_damage,
    boost,
    ..super::gen2::SCRIPTS
};

fn skips_last_damage(id: u16) -> bool {
    matches!(
        id,
        mv::CONFUSERAY | mv::CONVERSION | mv::COUNTER | mv::FOCUSENERGY | mv::GLARE | mv::HAZE | mv::LEECHSEED | mv::LIGHTSCREEN | mv::MIMIC
            | mv::MIST | mv::POISONGAS | mv::POISONPOWDER | mv::RECOVER | mv::REFLECT | mv::REST | mv::SOFTBOILED | mv::SPLASH | mv::STUNSPORE
            | mv::SUBSTITUTE | mv::SUPERSONIC | mv::TELEPORT | mv::THUNDERWAVE | mv::TOXIC | mv::TRANSFORM
    )
}
fn two_turns(id: u16) -> bool {
    matches!(id, mv::DIG | mv::FLY | mv::RAZORWIND | mv::SKULLBASH | mv::SKYATTACK | mv::SOLARBEAM)
}

/// `deductPP` (:31), from the slot the side last selected. The PP wraps at 64.
fn deduct_pp(b: &mut Battle, p: P, amount: i32) -> u8 {
    let side = b.p(p).side;
    let i = b.sides[side as usize].last_selected_slot as usize;
    let Some(s) = b.pm(p).slots_mut().get_mut(i) else { return 0 };
    s.used = true;
    let amount = if amount == 0 { 1 } else { amount };
    let pp = s.pp as i32 - amount;
    s.pp = (pp & 63) as u8;
    let s = *s;
    if pp < 0 {
        b.hint("In Gen 1, if a Pokémon is forced to use a move with 0 PP, the move will underflow to have 63 PP.", false, side);
    }
    let k = b.pm(p);
    if s.virtual_ && !k.transformed {
        k.base_slots[i].pp = s.pp;
    }
    k.share_slot(i);
    // The one caller that looks only asks whether it is 0.
    amount as u8
}

/// `getStat(statName, unmodified)` (:59): its second argument is `unboosted` in the calls of the other generations.
fn get_stat(b: &mut Battle, p: P, stat: usize, unmodified: bool, _: bool) -> f64 {
    let k = b.p(p);
    if unmodified { k.base_stored[stat] as f64 } else { k.modified[stat] as f64 }
}
/// `modifyStat` (:66).
fn modify_stat(b: &mut Battle, p: P, stat: usize, by: f64) {
    let k = b.pm(p);
    k.modified[stat] = clamp(k.modified[stat] as f64 * by, 1.0, 65535.0) as u16;
}
/// `boostBy` (:72): `true`, `false`, or 0 for a stat at its limit.
fn boost_by(b: &mut Battle, p: P, stat: usize, by: i8) -> Val {
    let cur = b.p(p).boosts[stat];
    if (by > 0 && cur >= 6) || (by < 0 && cur <= -6) {
        return Val::F;
    }
    let new = (cur + by).clamp(-6, 6);
    b.pm(p).boosts[stat] = new;
    if stat >= ACC {
        return Val::T;
    }
    let x = b.p(p).modified[stat];
    if by > 0 && x == 999 {
        b.pm(p).boosts[stat] -= 1;
        return Val::ZERO;
    }
    if by < 0 && x == 1 {
        b.pm(p).boosts[stat] += 1;
        return Val::ZERO;
    }
    if by == 0 {
        return Val::F;
    }
    let k = b.pm(p);
    k.modified[stat] = k.stored[stat];
    let m = if new >= 0 { [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0][new as usize] } else { [100.0, 66.0, 50.0, 40.0, 33.0, 28.0, 25.0][-new as usize] / 100.0 };
    b.modify_stat(p, stat, m);
    if by > 0 && b.p(p).modified[stat] > 999 {
        b.pm(p).modified[stat] = 999;
    }
    Val::T
}
/// `clearBoosts` (:148).
fn clear_boosts(b: &mut Battle, p: P) {
    let k = b.pm(p);
    k.boosts = [0; 7];
    k.modified = k.stored;
}

/// `runMove` (:166).
fn run_move(b: &mut Battle, id: u16, p: P, loc: i8, source: Fx, _: bool, _: P) {
    let held = b.held;
    run_move_inner(b, id, p, loc, source);
    b.held = held;
}
fn run_move_inner(b: &mut Battle, id: u16, p: P, loc: i8, source: Fx) {
    b.queued = None;
    let mut source = source;
    let target = b.get_target(p, id, b.md(id).tg, loc, NONE);
    let mut m = b.new_move(id);
    if id != mv::STRUGGLE {
        if let Val::E(e) = b.run_event(ev::OVERRIDE_ACTION, p, target, b.mfx(m), Val::U) {
            m = b.new_move(e.id());
        }
    }
    let id = b.m(m).id;
    let _ = b.hold(m);
    let abort = |b: &mut Battle| {
        b.clear_active_move(true);
        b.run_event(ev::AFTER_MOVE_SELF, p, target, b.mfx(m), Val::U);
    };
    if id == mv::CANNOTMOVE {
        if b.p(p).status == cn::SLP {
            b.hint("In Gen 1, if a Pokémon spends a turn partially trapped and switches to a Pokémon that is asleep, the sleep counter will not decrease until you select a move with a different Pokémon.", false, NONE);
        } else if b.locked_move(p).is_some() {
            b.hint("In Gen 1, when Haze cures the sleep/freeze status of a Pokémon during a multi-turn move, that Pokémon will become soft-locked.", false, NONE);
        } else if b.semi_locked_move(p, false).is_some() {
            b.hint("In Gen 1, when Haze cures the sleep/freeze status of a Pokémon during Bide, the move execution will never resolve.", false, NONE);
        }
        return abort(b);
    }
    if target != NONE {
        b.pm(target).sub_fainted = false;
    }
    b.set_active_move(m, p, target);
    if b.p(p).move_this_turn != 0
        || !b.run_event(ev::BEFORE_MOVE, p, target, b.mfx(m), Val::U).truthy()
        || b.callback(Eff::mv(id), ev::BEFORE_MOVE_CALLBACK, p, target, b.mfx(m)).truthy()
    {
        return abort(b);
    }
    if id != mv::STRUGGLE {
        let locked = b.locked_move(p).is_some() || b.semi_locked_move(p, false).is_some();
        if locked {
            source = b.mfx(m);
        }
        if (!locked && !two_turns(id)) || b.has_vol(p, cn::TWOTURNMOVE) {
            deduct_pp(b, p, 0);
        }
        if !locked && id != b.sides[b.p(p).side as usize].last_enemy_selected_move {
            b.hint("Desync Clause Mod activated!", false, NONE);
            b.hint("In Gen 1, if both players would see the same Pokémon using different moves, the Pokemon defaults to the move shown from the perspective of the player controlling that Pokémon.", false, NONE);
        }
    }
    if id == mv::NOMOVE {
        b.hint("In Gen 1, if a Pokémon is thawed from freeze and no move has been selected yet, the Pokémon will use a move with Fissure's animation, 102 base power, ??? type, Special category, and around 31.6% accuracy.", false, NONE);
        m = b.new_move(mv::FISSURE);
        let _ = b.hold(m);
        let k = b.mm(m);
        k.bp = 102;
        k.props &= !mp::OHKO;
        k.flags = 0;
        k.ty = ty::UNKNOWN;
        k.cat = Cat::Special;
        k.acc = Some(100.0 * 81.0 / 256.0);
    }
    b.use_move(m, p, Some(target), source);
}

/// `useMove` (:267).
fn use_move(b: &mut Battle, m: u8, p: P, target: Option<P>, source: Fx) -> Val {
    let held = b.hold(m);
    let r = use_move_outer(b, m, p, target, source);
    b.held = held;
    r
}
/// What `useMove` and `useMoveInner` both start with: the source effect and the target.
fn begin(b: &mut Battle, m: u8, p: P, target: Option<P>, source: Fx) -> (P, Fx) {
    let source = if source.is_none() && !matches!(b.effect.e.kind(), Kind::None | Kind::Anon) { b.effect } else { source };
    let tg = b.m(m).tg;
    let mut target = target.unwrap_or_else(|| b.random_target(p, tg));
    if tg == Tg::Self_ {
        target = p;
    }
    if !source.is_none() {
        b.mm(m).source_effect = source.e;
    }
    (target, source)
}
fn modify_move(b: &mut Battle, m: u8, p: P, target: P) -> bool {
    // No move of this generation changes its target here.
    b.single_mv(ev::MODIFY_MOVE, m, p, target, Val::M(m));
    b.run_event(ev::MODIFY_MOVE, p, target, b.mfx(m), Val::M(m)).truthy()
}
fn use_move_outer(b: &mut Battle, m: u8, p: P, target: Option<P>, source: Fx) -> Val {
    let id = b.m(m).id;
    let side = b.p(p).side as usize;
    let (target, source) = begin(b, m, p, target, source);
    if source.e == Eff::mv(mv::METRONOME) || source.e == Eff::mv(mv::MIRRORMOVE) {
        if two_turns(id) {
            deduct_pp(b, p, -1);
        }
        let i = b.sides[side].last_selected_slot;
        let k = b.pm(p);
        if k.transformed && i < k.n_base_slots {
            let s = &mut k.base_slots[i as usize];
            s.pp = (s.pp + 1) % 64;
        }
    }
    modify_move(b, m, p, target);
    b.sides[side].last_move = id;
    b.sides[side].last_enemy_move = id;
    if !two_turns(id) || b.has_vol(p, cn::TWOTURNMOVE) {
        b.move_used(p, id, 0);
    }
    let r = b.use_move_inner(m, p, Some(target), source);
    if id != mv::METRONOME {
        let foe = b.sides[side ^ 1].active[0];
        if id != mv::MIRRORMOVE || matches!(b.p(foe).last_move, 0 | mv::MIRRORMOVE) {
            b.run_event(ev::AFTER_MOVE, p, target, b.mfx(m), Val::U);
            if target == NONE || b.p(target).hp > 0 {
                b.run_event(ev::AFTER_MOVE_SELF, p, target, b.mfx(m), Val::U);
            }
        }
    }
    r
}
/// `useMoveInner` (:331).
fn use_move_inner(b: &mut Battle, m: u8, p: P, target: Option<P>, source: Fx) -> Val {
    let id = b.m(m).id;
    let (target, source) = begin(b, m, p, target, source);
    b.set_active_move(m, p, target);
    if !modify_move(b, m, p, target) || b.p(p).fainted {
        return Val::F;
    }
    if b.log.is_some() {
        let from = if source.is_none() { String::new() } else { format!("|[from] {}", b.fullname(source.e)) };
        let line = format!("|move|{}|{}|{}{from}", b.nm(p), b.name(Eff::mv(id)), b.nm(target));
        b.add_move(line);
    }
    if !b.single_mv(ev::TRY, m, p, target, Val::U).truthy()
        || !b.single_mv(ev::TRY_MOVE, m, p, target, Val::U).truthy()
        || !b.run_event(ev::TRY_MOVE, p, target, b.mfx(m), Val::U).truthy()
    {
        return Val::T;
    }
    if b.m(m).ignore_immunity.is_none() {
        b.mm(m).ignore_immunity = Some(b.m(m).cat == Cat::Status);
    }
    if target == NONE || b.p(target).fainted {
        b.attr_last_move("[notarget]");
        add!(b, "|-notarget");
        return Val::T;
    }
    if !skips_last_damage(id) {
        b.last_damage = 0;
    }
    let damage = b.try_move_hit(&Mons::of(&[target]), p, m);
    let boom = b.md(id).selfdestruct != SelfDestruct::No;
    if b.p(target).boosts[ATK] < 6 && (boom || id == mv::DISABLE) && b.has_vol(target, cn::RAGE) {
        b.boost(Boosts::of(&[(ATK, 1)]), target, p, Fx::of(Eff::cn(cn::RAGE)), false, false);
        // `Using ${move.name}`
        b.hint(
            match id {
                mv::DISABLE => "In Gen 1, using Disable causes the target to build Rage, even if it misses or fails",
                mv::EXPLOSION => "In Gen 1, using Explosion causes the target to build Rage, even if it misses or fails",
                _ => "In Gen 1, using Self-Destruct causes the target to build Rage, even if it misses or fails",
            },
            true,
            NONE,
        );
    }
    if damage == Val::F {
        b.single_mv(ev::MOVE_FAIL, m, target, p, Val::U);
        return Val::T;
    }
    b.single_mv(ev::AFTER_MOVE_SECONDARY_SELF, m, p, target, Val::U);
    b.run_event(ev::AFTER_MOVE_SECONDARY_SELF, p, target, b.mfx(m), Val::U);
    Val::T
}

fn self_volatile(b: &Battle, m: u8) -> u16 {
    b.m(m).self_.map_or(0, |s| s.volatile)
}

/// `tryMoveHit` (:414). `lockedmove` and `rage` keep `d[0]` (time) and `d[1]` (accuracy).
fn try_move_hit(b: &mut Battle, targets: &Mons, p: P, m: u8) -> Val {
    let t = targets.v[0];
    let id = b.m(m).id;
    let boom = b.md(id).selfdestruct != SelfDestruct::No;
    if self_volatile(b, m) == cn::LOCKEDMOVE {
        if let Some(s) = b.vol_mut(p, cn::LOCKEDMOVE) {
            s.d[0] -= 1;
            if s.d[0] == 0 {
                b.delete_vol(p, cn::CONFUSION);
                b.add_volatile(p, cn::CONFUSION, p, Fx::of(Eff::cn(cn::LOCKEDMOVE)));
            }
        } else {
            b.add_volatile(p, cn::LOCKEDMOVE, p, b.mfx(m));
        }
    }
    if b.run_event(ev::INVULNERABILITY, t, p, b.mfx(m), Val::U) == Val::F {
        b.attr_last_move("[miss]");
        add!(b, "|-miss|{}", b.nm(p));
        if boom {
            b.faint(p, p, b.mfx(m));
        }
        return Val::F;
    }
    if !b.run_immunity(t, m, true) {
        if boom {
            b.faint(p, p, b.mfx(m));
        }
        return Val::F;
    }
    if b.single_mv(ev::TRY_IMMUNITY, m, t, p, Val::U) == Val::F {
        add!(b, "|-immune|{}", b.nm(t));
        return Val::F;
    }
    let k = *b.m(m);
    let mut acc = k.acc.map_or(Val::T, |a| Val::N(a as f64));
    if k.main.status == cn::SLP && b.has_vol(t, cn::MUSTRECHARGE) {
        acc = Val::T;
    }
    let ohko = k.is(mp::OHKO);
    if ohko && b.get_stat(t, SPE, false, false) > b.get_stat(p, SPE, false, false) {
        add!(b, "|-immune|{}|[ohko]", b.nm(t));
        return Val::F;
    }
    if let Val::N(a) = acc {
        const TABLE: [f64; 13] = [25.0, 28.0, 33.0, 40.0, 50.0, 66.0, 100.0, 150.0, 200.0, 250.0, 300.0, 350.0, 400.0];
        let mut a = (a * 255.0 / 100.0).floor();
        for v in [cn::LOCKEDMOVE, cn::RAGE] {
            if let Some(s) = b.vol(p, v) {
                a = s.d[1] as f64;
            }
        }
        if !k.is(mp::IGNORE_ACCURACY) {
            a = (a * (TABLE[(b.p(p).boosts[ACC] + 6) as usize] / 100.0)).floor();
        }
        if !k.is(mp::IGNORE_EVASION) {
            a = (a * (TABLE[(6 - b.p(t).boosts[EVA]) as usize] / 100.0)).floor();
        }
        a = clamp(a, 1.0, 255.0);
        for v in [cn::LOCKEDMOVE, cn::RAGE] {
            if let Some(s) = b.vol_mut(p, v) {
                s.d[1] = a as i16;
            }
        }
        acc = Val::N(a);
    }
    acc = b.run_event(ev::ACCURACY, t, p, b.mfx(m), acc);
    if k.tg == Tg::Self_ && acc != Val::T {
        acc = Val::N(acc.n0() + 1.0);
    }
    let mut damage = Val::ZERO;
    if acc != Val::T && !b.random_chance(acc.n0(), 256) {
        b.attr_last_move("[miss]");
        add!(b, "|-miss|{}", b.nm(p));
        if acc == Val::N(255.0) {
            b.hint("In Gen 1, moves with 100% accuracy can still miss 1/256 of the time.", false, NONE);
        }
        damage = Val::F;
        b.last_damage = 0;
    }
    if damage != Val::F {
        if k.multihit != Multihit::None {
            let hits = match k.multihit {
                Multihit::Fixed(n) => n,
                Multihit::Range(2, 5) => [2, 2, 2, 3, 3, 3, 4, 5][b.prng.random(8) as usize],
                Multihit::Range(x, y) => b.prng.range(x as u32, y as u32 + 1) as u8,
                Multihit::None => 0,
            };
            let mut i = 0;
            while i < hits && b.p(t).hp > 0 && b.p(p).hp > 0 {
                b.mm(m).hit = i + 1;
                b.mm(m).last_hit = i + 1 == hits;
                let d = b.move_hit(t, p, m, None, false, false);
                if d == Val::F {
                    break;
                }
                damage = Val::N(d.n0());
                if i == 0 {
                    b.mm(m).damage = Some(d.n0() as i32);
                }
                i += 1;
                if b.p(t).sub_fainted {
                    break;
                }
            }
            b.mm(m).damage = None;
            if i == 0 {
                return Val::N(1.0);
            }
            add!(b, "|-hitcount|{}|{i}", b.nm(t));
        } else {
            damage = b.move_hit(t, p, m, None, false, false);
        }
    }
    if b.m(m).cat != Cat::Status {
        b.got_attacked(t, id, damage, p);
    }
    if boom {
        if !b.p(t).sub_fainted {
            b.faint(p, p, b.mfx(m));
        } else {
            b.hint(
                if id == mv::EXPLOSION {
                    "In Gen 1, the user of Explosion will not take damage if it breaks a Substitute."
                } else {
                    "In Gen 1, the user of Self-Destruct will not take damage if it breaks a Substitute."
                },
                false,
                NONE,
            );
        }
    }
    if damage == Val::F {
        b.delete_vol(p, cn::PARTIALTRAPPINGLOCK);
        return Val::F;
    }
    if ohko {
        add!(b, "|-ohko");
    }
    b.single_mv(ev::AFTER_MOVE_SECONDARY, m, t, p, Val::U);
    b.run_event(ev::AFTER_MOVE_SECONDARY, t, p, b.mfx(m), Val::U);
    damage
}

/// `moveHit` (:576).
fn move_hit(b: &mut Battle, target: P, p: P, m: u8, d: Option<&'static HitFx>, secondary: bool, is_self: bool) -> Val {
    let primary = d.is_none();
    let id = b.m(m).id;
    let d = d.unwrap_or(&b.md(id).hit);
    let eff = if primary { Eff::mv(id) } else { Eff::ANON };
    let fx = b.mfx(m);
    if !secondary && !is_self {
        b.set_active_move(m, p, target);
    }
    if b.m(m).ignore_immunity.is_none() {
        b.mm(m).ignore_immunity = Some(b.m(m).cat == Cat::Status);
    }
    let mut t = target;
    let had_sub = t != NONE && b.has_vol(t, cn::SUBSTITUTE);
    let mut has_sub = None;
    if t != NONE {
        let mut r = b.single_on(&d.eff, ev::TRY_HIT, pre::ON, eff, StRef::default(), t, p, fx, Val::U);
        if !r.truthy() {
            if r == Val::F {
                add!(b, "|-fail|{}", b.nm(t));
            }
            return Val::F;
        }
        if !is_self && !secondary {
            r = b.run_event(ev::TRY_HIT, t, p, fx, Val::U);
            if !r.truthy() {
                if r == Val::F {
                    add!(b, "|-fail|{}", b.nm(t));
                }
                if r != Val::ZERO {
                    return Val::F;
                }
            }
        }
        // Nothing handles `TryFieldHit` and `TrySecondaryHit`.
        if r == Val::ZERO {
            has_sub = Some(b.has_vol(t, cn::SUBSTITUTE));
            t = NONE;
        }
    }
    let mut damage = Val::ZERO;
    if t != NONE {
        let mut did = false;
        damage = if primary { b.get_damage(p, t, m, false) } else { Val::U };
        let hp = b.p(t).hp as f64;
        if damage.n0() > hp {
            damage = Val::N(hp);
        }
        if damage.hit() && !b.p(t).fainted {
            damage = b.damage(damage.n0(), t, p, fx);
            if damage.truthy() {
                b.apply_recoil(damage.n0(), id, p);
            }
            if !damage.hit() {
                return Val::F;
            }
            did = true;
        }
        if matches!(damage, Val::F | Val::Null) {
            return Val::F;
        }
        let v = if primary {
            b.m(m).main
        } else {
            Main { boosts: d.boosts, heal: d.heal, status: d.status, volatile: d.volatile, side_cond: d.side_cond }
        };
        if !v.boosts.is_empty() && b.p(t).hp > 0 {
            if !b.boost(v.boosts, t, p, fx, false, false).truthy() {
                add!(b, "|-fail|{}", b.nm(t));
                return Val::F;
            }
            did = true;
            let foe = b.sides[b.p(p).side as usize ^ 1].active[0];
            match b.p(foe).status {
                cn::PAR => b.modify_stat(foe, SPE, 0.25),
                cn::BRN => b.modify_stat(foe, ATK, 0.5),
                _ => {}
            }
        }
        if let Some((x, y)) = v.heal.filter(|_| !b.p(t).fainted) {
            if b.heal_hp(t, (b.p(t).maxhp as f64 * x as f64 / y as f64).floor()).is_none() {
                add!(b, "|-fail|{}", b.nm(t));
                return Val::F;
            }
            b.add_hp("|-heal", t, "");
            did = true;
        }
        if v.status != 0 {
            if v.status == cn::SLP && b.has_vol(t, cn::MUSTRECHARGE) {
                if b.set_status(t, v.status, p, fx, false).truthy() {
                    b.remove_volatile(t, cn::MUSTRECHARGE);
                    b.hint("In Gen 1, if a Pokémon that has just used Hyper Beam and has yet to recharge is targeted with a sleep inducing move, any other status it may already have will be ignored and sleep will be induced regardless.", false, NONE);
                }
            } else if b.p(t).status == 0 {
                set_status(b, t, v.status, p, fx);
            } else if !secondary {
                if b.p(t).status == v.status {
                    add!(b, "|-fail|{}|{}", b.nm(t), cn::NAMES[v.status as usize]);
                } else {
                    add!(b, "|-fail|{}", b.nm(t));
                }
            }
            did = true;
        }
        if d.force_status != 0 {
            did |= set_status(b, t, d.force_status, p, fx);
        }
        if v.volatile != 0 {
            did |= b.add_volatile(t, v.volatile, p, fx).truthy();
        }
        if v.side_cond != 0 {
            did |= b.add_side_condition(b.p(t).side, v.side_cond, p, fx).truthy();
        }
        if d.pseudo != 0 {
            did |= b.add_pseudo_weather(d.pseudo, p, fx).truthy();
        }
        let r = b.single_on(&d.eff, ev::HIT, pre::ON, eff, StRef::default(), t, p, fx, Val::U);
        if !is_self && !secondary {
            b.run_event(ev::HIT, t, p, fx, Val::U);
        }
        if !r.truthy() && !did {
            if r == Val::F {
                add!(b, "|-fail|{}", b.nm(t));
            }
            return Val::F;
        }
    }
    let has_sub = has_sub.unwrap_or(t != NONE && b.has_vol(t, cn::SUBSTITUTE));
    let own = if primary { b.m(m).self_ } else { d.self_.as_deref() };
    if let Some(s) = own {
        if s.volatile != cn::LOCKEDMOVE && (has_sub || !had_sub || s.volatile == cn::PARTIALTRAPPINGLOCK) {
            b.move_hit(p, p, m, Some(s), secondary, true);
        }
    }
    if primary && t != NONE && b.p(t).hp > 0 {
        if let Some(l) = b.m(m).secs {
            for &Sec { fx, chance } in l.list() {
                let Some(s) = fx else { continue };
                if b.m(m).multihit != Multihit::None && !b.m(m).last_hit {
                    continue;
                }
                if matches!(s.status, cn::PAR | cn::BRN | cn::FRZ) && b.has_type(t, b.m(m).ty) {
                    continue;
                }
                let n = (chance as f64 * 256.0 / 100.0).ceil() - if s.volatile == cn::CONFUSION { 1.0 } else { 0.0 };
                if chance == 0 || b.random_chance(n, 256) {
                    b.move_hit(t, p, m, Some(s), true, is_self);
                }
            }
        }
    }
    if b.m(m).self_switch != SelfSwitch::No && b.p(p).hp > 0 && b.can_switch(b.p(p).side) > 0 {
        b.pm(p).switch_flag = id;
    }
    damage
}
/// `setStatus`, with the stat drops this generation applies at once.
fn set_status(b: &mut Battle, t: P, status: u16, p: P, fx: Fx) -> bool {
    let ok = b.set_status(t, status, p, fx, false).truthy();
    if ok {
        match status {
            cn::BRN => b.modify_stat(t, ATK, 0.5),
            cn::PAR => b.modify_stat(t, SPE, 0.25),
            _ => {}
        }
    }
    ok
}

/// `getDamage` (:793).
fn get_damage(b: &mut Battle, p: P, t: P, m: u8, quiet: bool) -> Val {
    if !b.run_immunity(t, m, true) {
        return Val::F;
    }
    let id = b.m(m).id;
    let d = b.md(id);
    let fx = b.mfx(m);
    if b.m(m).is(mp::OHKO) {
        return Val::N(65535.0);
    }
    if d.hit.eff.has(ev::DAMAGE_CALLBACK, pre::ON) {
        return b.callback(Eff::mv(id), ev::DAMAGE_CALLBACK, p, t, fx);
    }
    match (b.m(m).damage, d.damage) {
        (Some(n), _) => return Val::N(n as f64),
        (_, FixedDamage::Level) => return Val::N(b.p(p).level as f64),
        (_, FixedDamage::N(n)) if n > 0 => return Val::N(n as f64),
        _ => {}
    }
    let k = *b.m(m);
    if self_volatile(b, m) == cn::PARTIALTRAPPINGLOCK && k.ty == ty::NORMAL && b.has_type(t, ty::GHOST) {
        return Val::ZERO;
    }
    if let Some(s) = b.vol(p, cn::PARTIALTRAPPINGLOCK).filter(|s| s.d[2] == t as i16) {
        return Val::N(s.d[1] as f64);
    }
    let mut bp = Val::N(k.bp as f64);
    if d.hit.eff.has(ev::BASE_POWER_CALLBACK, pre::ON) {
        bp = b.callback(Eff::mv(id), ev::BASE_POWER_CALLBACK, p, t, fx);
    }
    if !bp.truthy() {
        return if bp == Val::ZERO { Val::U } else { bp };
    }
    let bp = clamp(bp.n0(), 1.0, f64::MAX);
    let mut crit = k.will_crit == Some(true);
    if !crit {
        let mut c = (b.dex.species[b.p(p).base_species as usize].base[5] / 2) as u32;
        c = if b.has_vol(p, cn::FOCUSENERGY) { c / 2 } else { (c * 2).clamp(1, 255) };
        match k.crit_ratio {
            1 => c /= 2,
            2 => c = (c * 4).clamp(1, 255),
            _ => {}
        }
        crit = c > 0 && b.random_chance(c as f64, 256);
    }
    if crit {
        let slot = b.slot_ix(t) as usize;
        b.mm(m).hits[slot].crit = true;
    }
    let r = b.run_event(ev::BASE_POWER, p, t, fx, Val::N(bp));
    if !r.truthy() {
        return Val::ZERO;
    }
    let bp = clamp(r.n0(), 1.0, f64::MAX);
    let mut level = b.p(p).level as f64;
    let attacker = if k.is(mp::OFF_FROM_TARGET) { t } else { p };
    let defender = if k.is(mp::DEF_FROM_SOURCE) { p } else { t };
    let phys = k.cat == Cat::Physical;
    let atk_stat = d.off_stat.map_or(if phys { ATK } else { SPA }, |s| s as usize);
    let def_stat = d.def_stat.map_or(if phys { DEF } else { SPD }, |s| s as usize);
    let mut atk = b.get_stat(attacker, atk_stat, false, false);
    let mut def = b.get_stat(defender, def_stat, false, false);
    if (def_stat == DEF && b.has_vol(defender, cn::REFLECT)) || (def_stat == SPD && b.has_vol(defender, cn::LIGHTSCREEN)) {
        def *= 2.0;
    }
    if crit {
        b.mm(m).props |= mp::IGNORE_OFFENSIVE | mp::IGNORE_DEFENSIVE;
        level *= 2.0;
        if !quiet {
            add!(b, "|-crit|{}", b.nm(t));
        }
    }
    level = trunc_bits(level, 8);
    if b.m(m).is(mp::IGNORE_OFFENSIVE) {
        atk = b.get_stat(attacker, atk_stat, true, false);
    }
    if b.m(m).is(mp::IGNORE_DEFENSIVE) {
        def = b.get_stat(t, def_stat, true, false);
    }
    if atk >= 256.0 || def >= 256.0 {
        if atk >= 1024.0 || def >= 1024.0 {
            b.hint("In Gen 1, a stat will roll over to a small number if it is larger than 1024.", false, NONE);
        }
        atk = trunc_bits((atk / 4.0).floor(), 8).max(1.0);
        def = trunc_bits((def / 4.0).floor(), 8);
        if def == 0.0 {
            b.hint("Pokemon Showdown avoids division by zero by rounding defense up to 1. In game, the battle would have crashed.", false, NONE);
            def = 1.0;
        }
    }
    if d.selfdestruct != SelfDestruct::No && def_stat == DEF {
        def = (def / 2.0).floor().max(1.0);
    }
    let mut x = (level * 2.0 / 5.0).floor() + 2.0;
    x = (x * bp * atk / def).floor();
    x = clamp(x / 50.0, 0.0, 997.0) + 2.0;
    if k.ty != ty::UNKNOWN && b.has_type(p, k.ty) {
        x += (x / 2.0).floor();
    }
    // Nothing handles `Effectiveness` in this generation.
    for &tt in b.p(t).types.list() {
        let e = b.dex.effectiveness(k.ty, tt);
        if e > 0 {
            x = (x * 20.0 / 10.0).floor();
        }
        if e < 0 {
            x = (x * 5.0 / 10.0).floor();
        }
    }
    let total = b.run_effectiveness(t, m);
    if total != 0 && !quiet {
        add!(b, "|{}|{}", if total > 0 { "-supereffective" } else { "-resisted" }, b.nm(t));
    }
    if x > 1.0 {
        x = (x * b.prng.range(217, 256) as f64 / 255.0).floor();
    }
    Val::N(x)
}

/// `boost` (:976).
fn boost(b: &mut Battle, boost: Boosts, target: P, source: P, fx: Fx, _: bool, _: bool) -> Val {
    let (target, source, fx) = b.event_defaults(target, source, fx);
    if target == NONE || b.p(target).hp == 0 {
        return Val::ZERO;
    }
    let mut success = Val::Null;
    let Val::B(mut boost) = b.run_event(ev::TRY_BOOST, target, source, fx, Val::B(boost)) else { return success };
    let from = if fx.is_none() || b.is_move(fx) || b.log.is_none() { String::new() } else { format!("|[from] {}", b.fullname(fx.e)) };
    for (s, v) in boost.iter() {
        if v == 0 {
            continue;
        }
        let r = boost_by(b, target, s, v);
        if r == Val::F {
            continue;
        }
        let stat = BOOST_NAMES[s];
        let (msg, other) = if v < 0 { ("-unboost", "-boost") } else { ("-boost", "-unboost") };
        boost.set(s, v.abs());
        add!(b, "|{msg}|{}|{stat}|{}{from}", b.nm(target), v.abs());
        if r == Val::T {
            success = Val::T;
        } else {
            // At 999, or 1: no success, so the paralysis and burn drops are not applied again.
            add!(b, "|{other}|{}|{stat}|1", b.nm(target));
            b.hint(
                if v > 0 {
                    "In Gen 1, boosting a stat at 999 will apply a -1 drop afterwards, and the stat remains at 999."
                } else {
                    "In Gen 1, dropping a stat at 1 will apply a +1 boost afterwards, and the stat remains at 1."
                },
                true,
                NONE,
            );
        }
        b.run_event(ev::AFTER_EACH_BOOST, target, source, fx, Val::B(Boosts::of(&[(s, v)])));
    }
    b.run_event(ev::AFTER_BOOST, target, source, fx, Val::B(boost));
    success
}

impl Battle {
    /// Frozen, asleep, or partially trapped: the request holds `Fight` alone (sim/pokemon.ts:1120, sim/side.ts:690).
    pub fn only_fight(&self, p: P) -> bool {
        self.gen_ == 1 && (matches!(self.p(p).status, cn::FRZ | cn::SLP) || self.has_vol(p, cn::PARTIALLYTRAPPED))
    }
    /// `side.commitChoices` in gen 1 (sim/side.ts:1149): the move that is really used is the side's last selected one.
    pub fn commit_gen1(&mut self, s: usize, c: &mut Chosen) {
        if c.a.ch != Ch::Move {
            return;
        }
        let p = c.a.pokemon;
        let id = c.a.mv;
        if id == mv::FIGHT {
            if matches!(self.p(p).status, cn::FRZ | cn::SLP) {
                self.sides[s].last_enemy_selected_move = self.selected_slot_move(s, p);
            } else if self.has_vol(p, cn::PARTIALLYTRAPPED) {
                self.sides[s].last_selected_move = mv::CANNOTMOVE;
                self.sides[s].last_enemy_selected_move = mv::CANNOTMOVE;
            }
        } else if id == mv::STRUGGLE {
            self.sides[s].last_selected_move = id;
            self.sides[s].last_enemy_selected_move = id;
        } else {
            if let Some(i) = c.slot {
                self.sides[s].last_selected_move = id;
                self.sides[s].last_selected_slot = i;
                self.sides[s].last_move = id;
            }
            self.sides[s].last_enemy_selected_move = self.selected_slot_move(s, p);
        }
        c.a.mv = self.sides[s].last_selected_move;
    }
    fn selected_slot_move(&mut self, s: usize, p: P) -> u16 {
        match self.p(p).slots().get(self.sides[s].last_selected_slot as usize) {
            Some(m) => m.id,
            None => {
                self.stop("Showdown throws here: moveSlot is null which shouldn't happen");
                0
            }
        }
    }
    /// Partial trapping ends when either Pokemon, or one that switched in, fainted to residual damage (sim/battle.ts:1675).
    pub fn end_partial_trapping(&mut self) {
        for p in self.all_active(false) {
            let check = |b: &mut Battle, own: u16, other: Option<P>, theirs: u16| {
                if let Some(o) = other {
                    if b.p(o).hp == 0 || !b.has_vol(o, theirs) {
                        b.delete_vol(p, own);
                    }
                }
            };
            let o = self.vol(p, cn::PARTIALTRAPPINGLOCK).map(|s| s.d[2] as P);
            check(self, cn::PARTIALTRAPPINGLOCK, o, cn::PARTIALLYTRAPPED);
            let o = self.vol(p, cn::PARTIALLYTRAPPED).map(|s| s.source);
            check(self, cn::PARTIALLYTRAPPED, o, cn::PARTIALTRAPPINGLOCK);
            let o = self.vol(p, cn::FAKEPARTIALLYTRAPPED).map(|s| s.d[0] as P);
            check(self, cn::FAKEPARTIALLYTRAPPED, o, cn::FAKEPARTIALLYTRAPPED);
        }
    }
    /// The gen 1 part of `maybeTriggerEndlessBattleClause` (sim/battle.ts:1842): neither side can make progress.
    pub fn no_progress(&mut self) -> bool {
        (0..SIDES as u8).all(|s| {
            let foes = self.party(s ^ 1);
            let transform = |b: &Battle, p: P| b.p(p).slots().iter().all(|m| m.id == mv::TRANSFORM);
            let ghosts = foes.into_iter().all(|p| self.p(p).fainted || self.has_type(p, ty::GHOST));
            let transforms = foes.into_iter().all(|p| self.p(p).fainted || transform(self, p));
            self.party(s).into_iter().all(|p| {
                let k = self.p(p);
                k.fainted || k.status == cn::FRZ || (transforms && transform(self, p)) || (ghosts && k.slots().iter().all(|m| m.pp == 0))
            })
        })
    }
}
