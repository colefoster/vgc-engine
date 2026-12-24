//! Handlers on moves, and on the conditions Showdown defines with them: H.

use super::super::prelude::*;

//= 61663fcc move:hiddenpower.onModifyType
pub fn hiddenpower_modify_type(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).ty = b.p(a.target).hp_type;
    Val::U
}
//= a0b962de move:hiddenpower.basePowerCallback
pub fn hiddenpower_base_power_g5(b: &mut Battle, a: &Args) -> Val {
    Val::N(b.p(a.target).hp_power as f64)
}
//= ec11d102 move:hiddenpower.onModifyMove
pub fn hiddenpower_modify_move_g3(b: &mut Battle, a: &Args) -> Val {
    let t = b.p(a.target).hp_type;
    let special = matches!(t, ty::FIRE | ty::WATER | ty::GRASS | ty::ICE | ty::ELECTRIC | ty::DARK | ty::PSYCHIC | ty::DRAGON);
    let k = b.mm(a.fx.m);
    k.ty = t;
    k.cat = if special { Cat::Special } else { Cat::Physical };
    Val::U
}

//= fa4a028a move:hurricane.onModifyMove
pub fn thunder_modify_move(b: &mut Battle, a: &Args) -> Val {
    if a.source == NONE {
        return Val::U;
    }
    if weather_on(b, a.source, cn::RAINDANCE) || weather_on(b, a.source, cn::PRIMORDIALSEA) {
        b.mm(a.fx.m).acc = None;
    } else if weather_on(b, a.source, cn::SUNNYDAY) || weather_on(b, a.source, cn::DESOLATELAND) {
        b.mm(a.fx.m).acc = Some(50.0);
    }
    Val::U
}
//= 7fabcc44 move:haze.onHitField
pub fn haze_hit_field(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-clearallboost");
    for p in b.all_active(false) {
        b.clear_boosts(p);
    }
    Val::U
}
//= 68772709 move:healbell.onHit
pub fn healbell_hit_g2(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-cureteam|{}|[from] move: Heal Bell", b.nm(a.source));
    for p in b.party(b.p(a.target).side) {
        b.clear_status(p);
    }
    Val::U
}
//= bab16d54 move:highjumpkick.onMoveFail
//= 6c158924 move:jumpkick.onMoveFail
pub fn highjumpkick_move_fail_g2(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    // `target.runImmunity('Fighting')`: the move's own type.
    if b.run_immunity(t, a.fx.m, false) {
        match b.get_damage(p, t, a.fx.m, true) {
            Val::N(d) => {
                b.damage(clamp(d / 8.0, 1.0, f64::MAX), p, p, a.fx);
            }
            _ => b.stop("Showdown throws here: Couldn't get Jump Kick recoil"),
        }
    }
    Val::U
}
//= bc4727e2 move:highjumpkick.onMoveFail
pub fn highjumpkick_move_fail_g1(b: &mut Battle, a: &Args) -> Val {
    b.direct_damage(1.0, a.source, a.target, Fx::NONE);
    Val::U
}
//= d320ccd1 move:haze.onHit
pub fn haze_hit_g1(b: &mut Battle, a: &Args) -> Val {
    const L: [(u16, &str); 8] = [
        (cn::DISABLE, ""),
        (cn::CONFUSION, ""),
        (cn::MIST, "Mist"),
        (cn::FOCUSENERGY, "move: Focus Energy"),
        (cn::LEECHSEED, "move: Leech Seed"),
        (cn::LIGHTSCREEN, "Light Screen"),
        (cn::REFLECT, "Reflect"),
        (cn::RESIDUALDMG, "Toxic counter"),
    ];
    add!(b, "|-activate|{}|move: Haze", b.nm(a.target));
    add!(b, "|-clearallboost|[silent]");
    for p in b.all_active(false) {
        b.clear_boosts(p);
        if p != a.source {
            if matches!(b.p(p).status, cn::FRZ | cn::SLP) {
                let s = &mut b.sides[b.pokes[p as usize].side as usize];
                s.last_selected_move = mv::CANNOTMOVE;
                s.last_enemy_selected_move = mv::CANNOTMOVE;
                if b.will_move(p).is_some() {
                    b.change_action(p, Action { mv: mv::CANNOTMOVE, ..Action::new(Ch::Move, p) });
                }
            }
            b.cure_status(p, true);
        }
        if b.p(p).status == cn::TOX {
            b.set_status(p, cn::PSN, NONE, Fx::NONE, true);
        }
        b.pm(p).speed = b.pokemon_action_speed(p) as f32;
        for (v, name) in L {
            if !b.remove_volatile(p, v) {
                continue;
            }
            if !name.is_empty() {
                add!(b, "|-end|{}|{name}|[silent]", b.nm(p));
            } else if let Some(l) = b.log.as_mut().and_then(|l| l.lines.last_mut()) {
                l.push_str("|[silent]");
            }
        }
    }
    Val::U
}
