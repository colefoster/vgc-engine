//! Handlers on moves, and on the conditions Showdown defines with them: W.

use super::super::prelude::*;

//= edc8f38d condition:wish.onStart
/// `d[0]`: twice the HP to heal (it may end in .5); `d[1]`: startingTurn.
pub fn wish_start(b: &mut Battle, a: &Args) -> Val {
    let hp = b.p(a.source).maxhp as i16;
    let t = b.overflowed_turn();
    b.stm().d = [hp, t, 0, 0];
    if b.gen_ >= 8 && t == 255 {
        // 255 comes round every 256 turns, and a battle has at most 1000.
        let text = match b.turn {
            256 => "In Gen 8+, Wish will never resolve when used on the 256th turn.",
            512 => "In Gen 8+, Wish will never resolve when used on the 512th turn.",
            _ => "In Gen 8+, Wish will never resolve when used on the 768th turn.",
        };
        b.hint(text, false, NONE);
    }
    Val::U
}
//= 789d9ce6 condition:wish.onRestart
pub fn wish_restart(b: &mut Battle, _: &Args) -> Val {
    if b.gen_ >= 8 && b.st().d[1] == 255 {
        b.hint("A previous Wish is stuck on this slot and will never resolve.", false, NONE);
    }
    Val::F
}
//= f7270ba7 condition:wish.onResidual
pub fn wish_residual(b: &mut Battle, a: &Args) -> Val {
    let s = b.st();
    if b.overflowed_turn() > s.d[1] {
        b.remove_slot_condition(b.p(a.target).side, (s.source_slot - 1) & 1, cn::WISH);
    }
    Val::U
}
//= 1bb315da condition:wish.onEnd
pub fn wish_end(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if is_poke(p) && !b.p(p).fainted {
        let s = b.st();
        if b.heal(s.d[0] as f64 / 2.0, p, p, Fx::NONE).truthy() && b.log.is_some() {
            let tail = format!("|[from] move: Wish|[wisher] {}", b.log.as_ref().map_or("", |l| &l.names[s.source as usize]));
            b.add_hp("|-heal", p, &tail);
        }
    }
    Val::U
}
//= b244940f condition:wish.onEnd
pub fn wish_end_g4(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if !b.p(p).fainted {
        let by = b.st().source;
        if b.heal(b.base_maxhp(p) / 2.0, p, p, Fx::NONE).truthy() && b.log.is_some() {
            let tail = format!("|[from] move: Wish|[wisher] {}", b.log.as_ref().map_or("", |l| &l.names[by as usize]));
            b.add_hp("|-heal", p, &tail);
        }
    }
    Val::U
}
