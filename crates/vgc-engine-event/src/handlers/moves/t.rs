//! Handlers on moves, and on the conditions Showdown defines with them: T.

use super::super::prelude::*;

//= 092feb96 condition:taunt.onStart
pub fn taunt_start(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).active_turns > 0 && b.will_move(a.target).is_none() {
        b.stm().duration += 1;
    }
    add!(b, "|-start|{}|move: Taunt", b.nm(a.target));
    Val::U
}
//= 871cc528 condition:taunt.onBeforeMove
pub fn taunt_before_move(b: &mut Battle, a: &Args) -> Val {
    let k = *b.m(a.fx.m);
    if !(k.is(mp::IS_Z) && k.z_or_max) && taunted(b, k.id) {
        add!(b, "|cant|{}|move: Taunt|{}", b.nm(a.target), b.name(a.fx.e));
        return Val::F;
    }
    Val::U
}
//= 6067a43c condition:taunt.onStart
pub fn taunt_start_g4(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|move: Taunt", b.nm(a.target));
    Val::U
}
//= 7108fd39 condition:taunt.onEnd
pub fn taunt_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|move: Taunt", b.nm(a.target));
    Val::U
}
//= 5acd94be condition:taunt.onDisableMove
pub fn taunt_disable_move_g4(b: &mut Battle, a: &Args) -> Val {
    for i in 0..b.p(a.target).slots().len() {
        let id = b.p(a.target).slots()[i].id;
        if b.md(id).cat == Cat::Status {
            b.disable_move(a.target, id, false, Fx::NONE);
        }
    }
    Val::U
}
//= 44584447 condition:taunt.onBeforeMove
pub fn taunt_before_move_g4(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Status {
        add!(b, "|cant|{}|move: Taunt|{}", b.nm(a.target), b.name(a.fx.e));
        return Val::F;
    }
    Val::U
}
//= 712370a2 condition:taunt.durationCallback
pub fn taunt_duration(b: &mut Battle, _: &Args) -> Val {
    Val::N(b.prng.range(3, 6) as f64)
}
//= c23811f4 condition:trickroom.durationCallback
pub fn trickroom_duration(b: &mut Battle, a: &Args) -> Val {
    if is_poke(a.target) && b.has_ability(a.target, ab::PERSISTENT) {
        add!(b, "|-activate|{}|ability: Persistent|[move] Trick Room", b.nm(a.target));
        return Val::N(7.0);
    }
    Val::N(5.0)
}
//= cff3dbcb condition:trickroom.onFieldStart
pub fn trickroom_start(b: &mut Battle, a: &Args) -> Val {
    let tail = if is_poke(a.source) && b.has_ability(a.source, ab::PERSISTENT) { "|[persistent]" } else { "" };
    add!(b, "|-fieldstart|move: Trick Room|[of] {}{tail}", b.nm(a.source));
    Val::U
}
//= 94b582c2 condition:trickroom.onFieldRestart
pub fn trickroom_restart(b: &mut Battle, _: &Args) -> Val {
    b.remove_pseudo_weather(cn::TRICKROOM);
    Val::U
}
//= 996354dc condition:trickroom.onFieldEnd
pub fn trickroom_end(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-fieldend|move: Trick Room");
    Val::U
}
//= fcfe1a05 move:transform.onHit
pub fn transform_hit(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.transform_into(a.source, a.target, Fx::NONE))
}
