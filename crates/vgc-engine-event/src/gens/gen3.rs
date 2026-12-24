//! `data/mods/gen3/scripts.ts`. `init` is in the generated data.
//!
//! Not ported yet: `tryMoveHit`, `modifyDamage` (gen 3 only; gen 2 has its own). Until then gen 3's games differ there.

use super::Scripts;
use crate::add;
use crate::battle::{Battle, Mons};
use crate::dex::{Cat, SelfDestruct, Tg, mp};
use crate::ids::{cn, ev, it, mv};
use crate::state::*;
use crate::val::*;

pub const SCRIPTS: Scripts = Scripts { check_fainted, action_speed_of, use_move_inner, ..super::gen4::SCRIPTS };

/// `checkFainted` (:18).
fn check_fainted(b: &mut Battle) {
    let queued = |b: &Battle, p: P| b.queue.list().iter().any(|a| matches!(a.ch, Ch::Switch | Ch::Instaswitch) && a.pokemon == p);
    let mut l = [Mons::EMPTY; SIDES];
    for (s, l) in l.iter_mut().enumerate() {
        if b.can_switch(s as u8) > 0 {
            for &p in &b.sides[s].active[..b.per_half as usize] {
                if p != NONE && b.p(p).fainted && !queued(b, p) {
                    l.push(p);
                }
            }
        }
    }
    let one_per_side = l.iter().filter(|l| l.n > 0).count() == 1;
    for l in l {
        for p in l {
            b.pm(p).status = cn::FNT;
            b.pm(p).switch_flag = SW_YES;
            if one_per_side {
                break;
            }
        }
    }
}

/// `getActionSpeed` (:41).
fn action_speed_of(b: &mut Battle, p: P) -> f64 {
    let s = b.get_stat(p, SPE, false, false);
    if b.quick_claw_roll && b.has_item(p, it::QUICKCLAW) {
        return 65535.0;
    }
    if b.field.pseudo.get(cn::TRICKROOM).is_some() { -s } else { s }
}

/// `useMoveInner` (:155).
fn use_move_inner(b: &mut Battle, m: u8, p: P, target: Option<P>, source: Fx) -> Val {
    let mut source = source;
    if source.is_none() && !matches!(b.effect.e.kind(), Kind::None | Kind::Anon) {
        source = b.effect;
    }
    if source.e == Eff::mv(mv::INSTRUCT) {
        source = Fx::NONE;
    }
    let id = b.m(m).id;
    b.pm(p).last_move_used = id;
    if b.active_move != NOMV {
        b.mm(m).prio = b.m(b.active_move).prio;
    }
    let base_tg = b.m(m).tg;
    let mut target = target.unwrap_or_else(|| b.random_target(p, base_tg));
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
    if b.m(m).tg != base_tg {
        target = b.random_target(p, b.m(m).tg);
    }
    if !ok || b.p(p).fainted {
        return Val::F;
    }
    if b.log.is_some() {
        let from = match source.e {
            Eff::NONE => String::new(),
            e if e == Eff::mv(mv::PURSUIT) || e == Eff::cn(cn::PURSUIT) => "|[from] Pursuit".into(),
            e => format!("|[from] {}", b.fullname(e)),
        };
        let name = if id == mv::HIDDENPOWER { "Hidden Power" } else { b.name(Eff::mv(id)) };
        let line = format!("|move|{}|{name}|{}{from}", b.nm(p), b.nm(target));
        b.add_move(line);
    }
    if target == NONE {
        return no_target(b, p);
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
    if b.m(m).ignore_immunity.is_none() {
        b.mm(m).ignore_immunity = Some(b.m(m).cat == Cat::Status);
    }
    if b.md(id).selfdestruct == SelfDestruct::Always {
        b.faint(p, p, b.mfx(m));
    }
    let mut did = false;
    match b.m(m).tg {
        Tg::All | Tg::FoeSide | Tg::AllySide | Tg::AllyTeam => {
            let r = b.try_move_hit(&Mons::of(&[target]), p, m);
            if r == Val::NotFail {
                b.pm(p).move_this_turn_result = Tri::Null;
            }
            did = r.hit() || r == Val::U;
        }
        Tg::AllAdjacent | Tg::AllAdjacentFoes => {
            if targets.n == 0 {
                return no_target(b, p);
            }
            if targets.n > 1 {
                b.mm(m).spread_hit = true;
            }
            let mut damage = Val::F;
            let mut slots = Mons::EMPTY;
            for t in targets {
                let r = b.try_move_hit(&Mons::of(&[t]), p, m);
                if r.hit() || r == Val::U {
                    did = true;
                    slots.push(t);
                }
                if damage.truthy() {
                    damage = Val::N(damage.n0() + r.n0());
                } else if damage != Val::F || r != Val::NotFail {
                    damage = r;
                }
                if damage == Val::NotFail {
                    b.pm(p).move_this_turn_result = Tri::Null;
                }
            }
            if b.m(m).spread_hit && b.log.is_some() {
                let l: Vec<String> = slots.list().iter().map(|&x| format!("p{}{}", b.p(x).side + 1, (b'a' + b.p(x).position) as char)).collect();
                b.attr_last_move(&format!("[spread] {}", l.join(",")));
            }
        }
        tg => {
            let t = targets.v[0];
            let mut lacks = targets.n == 0 || b.p(t).fainted;
            if !lacks && matches!(tg, Tg::AdjacentFoe | Tg::AdjacentAlly | Tg::Normal | Tg::RandomNormal) {
                lacks = !b.is_adjacent(t, p);
            }
            if lacks && !b.m(m).flag(crate::ids::mf::FUTUREMOVE) {
                return no_target(b, p);
            }
            target = t;
            let r = b.try_move_hit(&Mons::of(&[t]), p, m);
            if r == Val::NotFail {
                b.pm(p).move_this_turn_result = Tri::Null;
            }
            did = r.hit() || r == Val::U;
        }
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
fn no_target(b: &mut Battle, p: P) -> Val {
    b.attr_last_move("[notarget]");
    add!(b, "|-notarget|{}", b.nm(p));
    Val::F
}
