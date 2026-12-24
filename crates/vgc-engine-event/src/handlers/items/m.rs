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
