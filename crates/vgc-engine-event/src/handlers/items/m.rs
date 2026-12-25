//! Handlers on items, and on their conditions: M.

use super::super::prelude::*;

//= 20af9db4 item:mail.onTakeItem
pub fn mail_take_item(b: &mut Battle, _: &Args) -> Val {
    if b.active_move != NOMV && matches!(b.m(b.active_move).id, mv::KNOCKOFF | mv::THIEF | mv::COVET) { Val::U } else { Val::F }
}
//= fe6c5020 item:mysteryberry.onUpdate
pub fn mysteryberry_update(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = b.p(p);
    if k.hp == 0 || k.last_move == 0 {
        return Val::U;
    }
    let Some(i) = k.slots().iter().position(|s| s.id == k.last_move) else { return Val::U };
    if k.slots()[i].pp == 0 {
        b.add_volatile(p, cn::LEPPABERRY, NONE, Fx::NONE);
        if let Some(s) = b.vol_mut(p, cn::LEPPABERRY) {
            s.d[0] = i as i16;
        }
        b.eat_item(p, false, NONE, Fx::NONE);
    }
    Val::U
}
//= ec965e7c item:mysteryberry.onEat
pub fn mysteryberry_eat(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let i = match b.vol(p, cn::LEPPABERRY).map(|s| s.d[0] as usize) {
        Some(i) => {
            b.remove_volatile(p, cn::LEPPABERRY);
            i
        }
        None => {
            let (mut at, mut pp) = (0, 99);
            for (i, s) in b.p(p).slots().iter().enumerate() {
                if s.pp < pp {
                    (at, pp) = (i, s.pp);
                }
            }
            at
        }
    };
    let k = b.pm(p);
    let s = &mut k.slots_mut()[i];
    s.pp = (s.pp + 5).min(s.maxpp);
    let id = s.id;
    k.share_slot(i);
    add!(b, "|-activate|{}|item: Mystery Berry|{}", b.nm(p), b.slot_name(p, id));
    Val::U
}
//= 9ae7dfc9 item:magnet.onBasePower item:zapplate.onBasePower
pub fn magnet_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::ELECTRIC)
}
//= 86216c53 item:meadowplate.onBasePower item:miracleseed.onBasePower item:roseincense.onBasePower
pub fn meadowplate_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::GRASS)
}
//= fa78efc6 item:mindplate.onBasePower item:oddincense.onBasePower item:twistedspoon.onBasePower
pub fn mindplate_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::PSYCHIC)
}
//= 007de915 item:mysticwater.onBasePower item:splashplate.onBasePower item:waveincense.onBasePower
pub fn mysticwater_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::WATER)
}
//= 60afcd61 item:magnet.onModifySpA
pub fn magnet_modify_spa(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::ELECTRIC)
}
//= 4b1eefbd item:metalcoat.onModifyAtk
pub fn metalcoat_modify_atk(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::STEEL)
}
//= f668a516 item:miracleseed.onModifySpA
pub fn miracleseed_modify_spa(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::GRASS)
}
//= 43c7f30b item:mysticwater.onModifySpA
pub fn mysticwater_modify_spa(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::WATER)
}
//= 1c80c3b3 item:magoberry.onEat
pub fn magoberry_eat(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 3.0, SPE)
}
//= 24433047 item:magoberry.onEat
pub fn magoberry_eat_g7(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 2.0, SPE)
}
//= 7998a640 item:magoberry.onEat
pub fn magoberry_eat_g6(b: &mut Battle, a: &Args) -> Val {
    flavor_berry(b, a, 8.0, SPE)
}
//= 59959bef item:marangaberry.onAfterMoveSecondary
pub fn marangaberry_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Special {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
const MENTAL: [u16; 6] = [cn::ATTRACT, cn::TAUNT, cn::ENCORE, cn::TORMENT, cn::DISABLE, cn::HEALBLOCK];
/// Ends all of [`MENTAL`]; `attracted`: the first of them the Pokemon had was Attract.
fn clear_mind(b: &mut Battle, p: P, attracted: bool) {
    for c in MENTAL {
        b.remove_volatile(p, c);
        if attracted && c == cn::ATTRACT {
            add!(b, "|-end|{}|move: Attract|[from] item: Mental Herb", b.nm(p));
        }
    }
}
//= d60d2446 item:mentalherb.onUpdate
pub fn mentalherb_update(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if let Some(&first) = MENTAL.iter().find(|&&c| b.has_vol(p, c)) {
        if b.use_item(p, NONE, Fx::NONE) {
            clear_mind(b, p, first == cn::ATTRACT);
        }
    }
    Val::U
}
//= 36275b15 item:mentalherb.fling.effect
pub fn mentalherb_fling(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if let Some(&first) = MENTAL.iter().find(|&&c| b.has_vol(p, c)) {
        clear_mind(b, p, first == cn::ATTRACT);
    }
    Val::U
}
//= 8357543b item:mentalherb.onUpdate
pub fn mentalherb_update_g4(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.has_vol(p, cn::ATTRACT) && b.use_item(p, NONE, Fx::NONE) {
        b.remove_volatile(p, cn::ATTRACT);
        add!(b, "|-end|{}|move: Attract|[from] item: Mental Herb", b.nm(p));
    }
    Val::U
}
//= e69b129b item:mentalherb.fling.effect
pub fn mentalherb_fling_g4(b: &mut Battle, a: &Args) -> Val {
    if b.remove_volatile(a.target, cn::ATTRACT) {
        add!(b, "|-end|{}|move: Attract|[from] item: Mental Herb", b.nm(a.target));
    }
    Val::U
}
//= f9d3ddb1 item:metalpowder.onModifyDef
pub fn metalpowder_modify_def(b: &mut Battle, a: &Args) -> Val {
    untransformed_ditto(b, a)
}
//= 98d18b51 item:metronome.onStart
pub fn metronome_item_start(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::METRONOME, NONE, Fx::NONE);
    Val::U
}
//= d566f135 condition:metronome.onStart
/// `mv`: `lastMove`; `d[0]`: `numConsecutive`.
pub fn metronome_start(b: &mut Battle, _: &Args) -> Val {
    let s = b.stm();
    s.mv = 0;
    s.d[0] = 0;
    Val::U
}
//= c0b3c2d9 condition:metronome.onTryMove
pub fn metronome_try_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if !b.has_item(p, it::METRONOME) {
        b.remove_volatile(p, cn::METRONOME);
        return Val::U;
    }
    let k = b.m(a.fx.m);
    if k.is(mp::CALLS_MOVE) {
        return Val::U;
    }
    let id = k.id;
    let s = b.st();
    let n = if s.mv == id && b.p(p).move_last_turn_result == Tri::T {
        s.d[0] + 1
    } else if b.has_vol(p, cn::TWOTURNMOVE) {
        if s.mv != id { 1 } else { s.d[0] + 1 }
    } else {
        0
    };
    let s = b.stm();
    s.d[0] = n;
    s.mv = id;
    Val::U
}
//= 850009ce condition:metronome.onTryMove
pub fn metronome_try_move_g4(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if !b.has_item(p, it::METRONOME) {
        b.remove_volatile(p, cn::METRONOME);
        return Val::U;
    }
    let id = b.m(a.fx.m).id;
    let again = b.st().mv == id && b.p(p).move_last_turn_result == Tri::T;
    let s = b.stm();
    s.d[0] = if again { s.d[0] + 1 } else { 0 };
    s.mv = id;
    Val::U
}
//= 32ccc62d condition:metronome.onModifyDamage
pub fn metronome_modify_damage(b: &mut Battle, _: &Args) -> Val {
    let n = b.st().d[0].min(5) as usize;
    b.chain_modify([4096.0, 4915.0, 5734.0, 6553.0, 7372.0, 8192.0][n], 4096.0)
}
//= 6a75154e condition:metronome.onModifyDamagePhase2
pub fn metronome_modify_damage_g4(b: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() * (1.0 + b.st().d[0] as f64 / 10.0))
}
//= 2c621330 item:micleberry.onResidual
pub fn micleberry_residual(b: &mut Battle, a: &Args) -> Val {
    if b.pinch_berry(a.target) {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
//= 88712fda item:micleberry.onEat
pub fn micleberry_eat(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::MICLEBERRY, NONE, Fx::NONE);
    Val::U
}
//= d1777788 condition:micleberry.onSourceAccuracy
/// `onSourceAccuracy(accuracy, target, source, move)`
pub fn micleberry_accuracy(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).is(mp::OHKO) {
        return Val::U;
    }
    add!(b, "|-enditem|{}|Micle Berry", b.nm(a.source));
    b.remove_volatile(a.source, cn::MICLEBERRY);
    if matches!(a.relay, Val::N(_)) { b.chain_modify(4915.0, 4096.0) } else { Val::U }
}
//= 81074905 condition:micleberry.onSourceModifyAccuracy
pub fn micleberry_modify_accuracy_g4(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-enditem|{}|Micle Berry", b.nm(a.source));
    b.remove_volatile(a.source, cn::MICLEBERRY);
    if let Val::N(x) = a.relay { Val::N(x * 1.2) } else { Val::U }
}
//= 89bdca33 item:mistyseed.onStart
pub fn mistyseed_start(b: &mut Battle, a: &Args) -> Val {
    seed_start(b, a, cn::MISTYTERRAIN)
}
//= 60bcb057 item:mistyseed.onTerrainChange
pub fn mistyseed_terrain_change(b: &mut Battle, a: &Args) -> Val {
    seed_terrain_change(b, a, cn::MISTYTERRAIN)
}
//= 31e9d5cf item:muscleband.onBasePower
pub fn muscleband_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Physical { b.chain_modify(4505.0, 4096.0) } else { Val::U }
}
//= c78b62ad item:mirrorherb.onFoeAfterBoost
pub fn mirrorherb_after_boost(b: &mut Battle, a: &Args) -> Val {
    gather_boosts(b, a)
}
//= 6cddfbc3 item:mirrorherb.onAnySwitchIn
//= bf94ae4f item:mirrorherb.onAnyAfterMega
//= 4f37819f item:mirrorherb.onAnyAfterTerastallization
//= 23fe8455 item:mirrorherb.onAnyAfterMove
//= 98643edd item:mirrorherb.onResidual
/// `effectState.ready`: there is a raise to copy.
pub fn mirrorherb_use(b: &mut Battle, _: &Args) -> Val {
    let s = b.st();
    if gathered(s.d).is_some_and(|l| !l.is_empty()) {
        b.use_item(s.target, NONE, Fx::NONE);
    }
    Val::U
}
//= 0db6b0f8 item:mirrorherb.onUse
pub fn mirrorherb_on_use(b: &mut Battle, a: &Args) -> Val {
    if let Some(l) = gathered(b.st().d) {
        b.boost(l, a.target, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 9f309434 item:mirrorherb.onEnd
pub fn mirrorherb_end(b: &mut Battle, _: &Args) -> Val {
    b.stm().d = [0; 4];
    Val::U
}
