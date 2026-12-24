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
//= 8a10e403 move:waterpledge.onPrepareHit
pub fn waterpledge_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    super::f::pledge_prepare_hit(b, a, [mv::FIREPLEDGE, mv::GRASSPLEDGE])
}
//= 1e82880f move:waterpledge.onModifyMove
pub fn waterpledge_modify_move(b: &mut Battle, a: &Args) -> Val {
    let by = b.m(a.fx.m).source_effect;
    if by == Eff::mv(mv::GRASSPLEDGE) {
        super::f::pledge_combine(b, a, ty::GRASS, cn::GRASSPLEDGE, false);
    }
    if by == Eff::mv(mv::FIREPLEDGE) {
        super::f::pledge_combine(b, a, ty::WATER, cn::WATERPLEDGE, true);
    }
    Val::U
}
//= b6edefd0 move:waterpledge.basePowerCallback
pub fn waterpledge_base_power(b: &mut Battle, a: &Args) -> Val {
    super::f::pledge_base_power(b, a, [mv::FIREPLEDGE, mv::GRASSPLEDGE], b.m(a.fx.m).bp as f64)
}
//= 85489776 move:waterpledge.basePowerCallback
pub fn waterpledge_base_power_g5(b: &mut Battle, a: &Args) -> Val {
    super::f::pledge_base_power(b, a, [mv::FIREPLEDGE, mv::GRASSPLEDGE], 50.0)
}
//= 57bed876 condition:waterpledge.onSideStart
pub fn waterpledge_side_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "Water Pledge")
}
//= cb3ebb3b condition:waterpledge.onSideEnd
pub fn waterpledge_side_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "Water Pledge")
}

//= cc5e0fc3 condition:waterpledge.onModifyMove
pub fn waterpledge_side_modify_move(b: &mut Battle, a: &Args) -> Val {
    let k = *b.m(a.fx.m);
    let Some(mut l) = k.secs.filter(|_| k.id != mv::SECRETPOWER) else { return Val::U };
    for i in 0..l.list().len() {
        // Serene Grace doubles a flinch by itself.
        if l.e[i].fx.is_some_and(|f| f.volatile == cn::FLINCH) && b.has_ability(a.target, ab::SERENEGRACE) {
            continue;
        }
        l.e[i].chance *= 2;
    }
    let k = b.mm(a.fx.m);
    k.secs = Some(l);
    k.self_chance *= 2;
    Val::U
}
//= 1993e079 condition:wideguard.onSideStart
pub fn wideguard_side_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|Wide Guard", b.nm(a.source));
    Val::U
}
fn aims_wide(b: &Battle, a: &Args) -> bool {
    matches!(b.m(a.fx.m).tg, crate::dex::Tg::AllAdjacent | crate::dex::Tg::AllAdjacentFoes)
}
//= 1ba29a7a condition:wideguard.onTryHit
pub fn wideguard_try_hit(b: &mut Battle, a: &Args) -> Val {
    if !aims_wide(b, a) || b.bypasses_protect(a.fx, a.source, a.target) {
        return Val::U;
    }
    guarded(b, a, "Wide Guard");
    Val::NotFail
}
//= 8995efe5 condition:wideguard.onTryHit
pub fn wideguard_try_hit_g6(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) == Cat::Status || !aims_wide(b, a) || b.bypasses(a.fx, a.source, a.target, false) {
        return Val::U;
    }
    guarded(b, a, "Wide Guard");
    Val::Null
}
//= 823fd382 condition:wonderroom.durationCallback
/// `durationCallback(source, effect)`
pub fn wonderroom_duration(b: &mut Battle, a: &Args) -> Val {
    persistent_duration(b, a.target, "Wonder Room", 5.0)
}
//= 20c1aaf3 condition:wonderroom.onFieldStart
pub fn wonderroom_start(b: &mut Battle, a: &Args) -> Val {
    let tail = if is_poke(a.source) && b.has_ability(a.source, ab::PERSISTENT) { "|[persistent]" } else { "" };
    add!(b, "|-fieldstart|move: Wonder Room|[of] {}{tail}", b.nm(a.source));
    Val::U
}
//= ff48761d condition:wonderroom.onFieldRestart
pub fn wonderroom_restart(b: &mut Battle, _: &Args) -> Val {
    b.remove_pseudo_weather(cn::WONDERROOM);
    Val::U
}
//= 59fe26a4 condition:wonderroom.onFieldEnd
pub fn wonderroom_end(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-fieldend|move: Wonder Room");
    Val::U
}
//= 66bcb331 condition:wonderroom.onModifyMove
pub fn wonderroom_modify_move(b: &mut Battle, a: &Args) -> Val {
    let k = *b.m(a.fx.m);
    let to = match k.off_stat.map(usize::from) {
        Some(DEF) => SPD,
        Some(SPD) => DEF,
        _ => return Val::U,
    };
    b.mm(a.fx.m).off_stat = Some(to as u8);
    if k.id == mv::BODYPRESS {
        b.hint("Body Press uses Def boosts when Wonder Room is active.", false, NONE);
    } else {
        b.stop("not ported: condition:wonderroom.onModifyMove, the hint of another move than Body Press");
    }
    Val::U
}
//= 0d981ea4 condition:watersport.onStart
pub fn watersport_start_g5(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|move: Water Sport", b.nm(a.target));
    Val::U
}
//= 64ca7b59 condition:watersport.onFieldStart
pub fn watersport_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-fieldstart|move: Water Sport|[of] {}", b.nm(a.source));
    Val::U
}
//= 4a0ef7f2 condition:watersport.onFieldEnd
pub fn watersport_end(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-fieldend|move: Water Sport");
    Val::U
}
//= a91c7065 condition:watersport.onBasePower
//= 487a57d3 condition:watersport.onAnyBasePower
pub fn watersport_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE { b.chain_modify(1352.0, 4096.0) } else { Val::U }
}
//= 09cb9907 condition:watersport.onAnyBasePower
pub fn watersport_base_power_g4(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::FIRE { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= 033a1316 move:wakeupslap.basePowerCallback
/// `basePowerCallback(pokemon, target, move)`
pub fn wakeupslap_base_power(b: &mut Battle, a: &Args) -> Val {
    let asleep = b.p(a.source).status == cn::SLP || b.has_ability(a.source, ab::COMATOSE);
    let bp = b.m(a.fx.m).bp as f64;
    Val::N(if asleep { bp * 2.0 } else { bp })
}
//= 1b246cae move:wakeupslap.onHit
pub fn wakeupslap_hit(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status == cn::SLP {
        b.cure_status(a.target, false);
    }
    Val::U
}
//= e6fafa21 move:watershuriken.basePowerCallback
pub fn watershuriken_base_power(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let bonded = b.p(p).species == crate::ids::sp::GRENINJAASH && b.has_ability(p, ab::BATTLEBOND) && !b.p(p).transformed;
    Val::N(b.m(a.fx.m).bp as f64 + if bonded { 5.0 } else { 0.0 })
}
fn weather_type(w: u16) -> Option<u8> {
    match w {
        cn::SUNNYDAY | cn::DESOLATELAND => Some(ty::FIRE),
        cn::RAINDANCE | cn::PRIMORDIALSEA => Some(ty::WATER),
        cn::SANDSTORM => Some(ty::ROCK),
        cn::HAIL | cn::SNOWSCAPE => Some(ty::ICE),
        _ => None,
    }
}
//= 9593790f move:weatherball.onModifyType
pub fn weatherball_modify_type(b: &mut Battle, a: &Args) -> Val {
    if let Some(t) = weather_type(b.weather_of(a.target)) {
        b.mm(a.fx.m).ty = t;
    }
    Val::U
}
//= 61e41dbe move:weatherball.onModifyMove
pub fn weatherball_modify_move(b: &mut Battle, a: &Args) -> Val {
    if weather_type(b.weather_of(a.target)).is_some() {
        b.mm(a.fx.m).bp *= 2;
    }
    Val::U
}
//= d28760e3 move:weatherball.onModifyMove
pub fn weatherball_modify_move_g3(b: &mut Battle, a: &Args) -> Val {
    if let Some(t) = weather_type(b.effective_weather()) {
        let k = b.mm(a.fx.m);
        k.ty = t;
        if t != ty::ROCK {
            k.cat = Cat::Special;
        }
        k.bp *= 2;
    }
    Val::U
}
//= c3228bb1 move:worryseed.onTryImmunity
pub fn worryseed_try_immunity(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.p(a.target).ability, ab::TRUANT | ab::INSOMNIA) { Val::F } else { Val::U }
}
//= 847db333 move:worryseed.onTryHit
pub fn worryseed_try_hit(b: &mut Battle, a: &Args) -> Val {
    let flags = b.dex.abilities[b.p(a.target).ability as usize].flags;
    if flags & crate::ids::af::CANTSUPPRESS != 0 { Val::F } else { Val::U }
}
//= 4121b10b move:worryseed.onHit
pub fn worryseed_hit(b: &mut Battle, a: &Args) -> Val {
    let old = b.set_ability(a.target, ab::INSOMNIA, NONE, Fx::NONE, false, false);
    if !old.truthy() {
        return old;
    }
    wakeupslap_hit(b, a)
}
//= 709653b0 move:wringout.basePowerCallback
pub fn wringout_base_power(b: &mut Battle, a: &Args) -> Val {
    super::c::crushgrip_base_power(b, a)
}
