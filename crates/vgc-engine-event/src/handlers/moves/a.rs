//! Handlers on moves, and on the conditions Showdown defines with them: A.

use super::super::prelude::*;

//= c908fa77 move:attract.onTryImmunity
pub fn attract_try_immunity(b: &mut Battle, a: &Args) -> Val {
    Val::b(opposite(b, a.target, a.source))
}
//= dbad1c02 condition:attract.onStart
pub fn attract_start(b: &mut Battle, a: &Args) -> Val {
    if !opposite(b, a.target, a.source) || !b.run_event(ev::ATTRACT, a.target, a.source, Fx::NONE, Val::U).truthy() {
        return Val::F;
    }
    let from = match a.fx.e {
        e if e == Eff::ab(ab::CUTECHARM) => "ability: Cute Charm",
        e if e == Eff::it(it::DESTINYKNOT) => "item: Destiny Knot",
        _ => "",
    };
    if from.is_empty() {
        add!(b, "|-start|{}|Attract", b.nm(a.target));
    } else {
        add!(b, "|-start|{}|Attract|[from] {from}|[of] {}", b.nm(a.target), b.nm(a.source));
    }
    Val::U
}
//= 6a324764 condition:attract.onUpdate
pub fn attract_update(b: &mut Battle, a: &Args) -> Val {
    let s = b.st().source;
    if is_poke(s) && !b.p(s).is_active {
        b.remove_volatile(a.target, cn::ATTRACT);
    }
    Val::U
}
//= b97bde4d condition:attract.onBeforeMove
pub fn attract_before_move(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Attract|[of] {}", b.nm(a.target), b.nm(b.st().source));
    if b.random_chance(1.0, 2) {
        add!(b, "|cant|{}|Attract", b.nm(a.target));
        return Val::F;
    }
    Val::U
}
//= fc666ca7 condition:attract.onEnd
pub fn attract_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Attract|[silent]", b.nm(a.target));
    Val::U
}
//= a10556f2 condition:auroraveil.durationCallback
pub fn reflect_duration(b: &mut Battle, a: &Args) -> Val {
    five_or_eight(b, a.source, it::LIGHTCLAY)
}
//= 0ab663a4 move:allyswitch.onHit
pub fn allyswitch_hit(b: &mut Battle, a: &Args) -> Val {
    let (side, to) = (b.p(a.target).side as usize, 1 - b.p(a.target).position as usize);
    let ally = b.sides[side].active[to];
    if b.per_half < 2 || ally == NONE || b.p(ally).fainted {
        add!(b, "|-fail|{}|move: Ally Switch", b.nm(a.target));
        b.attr_last_move("[still]");
        return Val::NotFail;
    }
    b.swap_position(a.target, to, "[from] move: Ally Switch");
    Val::U
}
