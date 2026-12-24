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
    add!(b, "|-activate|{}|item: Mystery Berry|{}", b.nm(p), b.name(Eff::mv(id)));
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
//= 31e9d5cf item:muscleband.onBasePower
pub fn muscleband_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Physical { b.chain_modify(4505.0, 4096.0) } else { Val::U }
}
