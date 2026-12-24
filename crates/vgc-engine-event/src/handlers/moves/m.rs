//! Handlers on moves, and on the conditions Showdown defines with them: M.

use super::super::prelude::*;

//= 9c4945cd condition:minimize.onSourceModifyDamage
pub fn minimize_source_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::MINIMIZE) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 954588a8 move:magnitude.onModifyMove
pub fn magnitude_modify_move(b: &mut Battle, a: &Args) -> Val {
    let (n, bp) = match b.prng.random(100) {
        0..5 => (4, 10),
        5..15 => (5, 30),
        15..35 => (6, 50),
        35..65 => (7, 70),
        65..85 => (8, 90),
        85..95 => (9, 110),
        _ => (10, 150),
    };
    let k = b.mm(a.fx.m);
    k.magnitude = n;
    k.bp = bp;
    Val::U
}
//= 41d0bb7b move:magnitude.onUseMoveMessage
pub fn magnitude_message(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Magnitude|{}", b.nm(a.target), b.m(a.fx.m).magnitude);
    Val::U
}
//= 61a519d7 move:miracleeye.onTryHit
pub fn miracleeye_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::FORESIGHT) { Val::F } else { Val::U }
}
/// The moves Metronome can call before what the user knows is left out, by number.
fn metronome_pool(b: &Battle) -> &'static [u16] {
    static POOL: [std::sync::OnceLock<Vec<u16>>; 10] = [const { std::sync::OnceLock::new() }; 10];
    let dex = b.dex;
    POOL[b.gen_ as usize].get_or_init(|| {
        let mut l: Vec<u16> = (1..dex.moves.len() as u16).filter(|&i| dex.moves[i as usize].flag(mf::METRONOME) && !dex.moves[i as usize].is(mp::NONSTANDARD)).collect();
        l.sort_by_key(|&i| dex.moves[i as usize].num);
        l
    })
}
//= b26bd72c move:metronome.onHit
pub fn metronome_hit_g4(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let gravity = b.field.pseudo.get(cn::GRAVITY).is_some();
    let healblock = b.has_vol(p, cn::HEALBLOCK);
    let own = matches!(b.gen_, 2 | 4);
    let pool = metronome_pool(b);
    let ok = |b: &Battle, id: u16| {
        let d = b.md(id);
        !(own && b.p(p).has_move(id) || gravity && d.flag(mf::GRAVITY) || healblock && d.flag(mf::HEAL))
    };
    let n = pool.iter().filter(|&&id| ok(b, id)).count();
    if n == 0 {
        return Val::F;
    }
    let i = b.prng.random(n as u32) as usize;
    let id = pool.iter().copied().filter(|&id| ok(b, id)).nth(i).unwrap_or(0);
    b.use_move_id(id, p, None, Fx::NONE);
    Val::U
}
//= 68be0e45 move:metronome.onHit
pub fn metronome_hit_g1(b: &mut Battle, a: &Args) -> Val {
    let pool = metronome_pool(b);
    let id = pool[b.prng.random(pool.len() as u32) as usize];
    call_g1(b, a.target, id)
}
fn call_g1(b: &mut Battle, p: P, id: u16) -> Val {
    let s = &mut b.sides[b.pokes[p as usize].side as usize];
    s.last_selected_move = id;
    s.last_enemy_selected_move = id;
    b.use_move_id(id, p, None, Fx::NONE);
    Val::U
}
//= dade4fdd move:mirrormove.onHit
pub fn mirrormove_hit_g1(b: &mut Battle, a: &Args) -> Val {
    let id = b.p(b.sides[b.p(a.target).side as usize ^ 1].active[0]).last_move;
    if id == 0 || id == mv::MIRRORMOVE { Val::F } else { call_g1(b, a.target, id) }
}
//= f6030458 move:mirrormove.onHit
pub fn mirrormove_hit_g2(b: &mut Battle, a: &Args) -> Val {
    let id = b.p(b.sides[b.p(a.target).side as usize ^ 1].active[0]).last_move;
    let no = matches!(id, 0 | mv::METRONOME | mv::MIMIC | mv::MIRRORMOVE | mv::SKETCH | mv::SLEEPTALK | mv::TRANSFORM);
    if no || b.p(a.target).has_move(id) {
        return Val::F;
    }
    b.use_move_id(id, a.target, None, Fx::NONE);
    Val::U
}
/// `source.moveSlots[i] = {...}`: the other slots stay the base ones.
fn learn(b: &mut Battle, p: P, i: usize, id: u16, pp: u8) {
    let maxpp = b.full_pp(id);
    let k = b.pm(p);
    if k.own_slots.is_none() {
        k.own_slots = Some((k.base_slots, k.n_base_slots));
    }
    k.slots_mut()[i] = MoveSlot { id, pp, maxpp, virtual_: true, ..Default::default() };
}
//= 194474cf move:mimic.onHit
pub fn mimic_hit_g4(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    let id = b.p(t).last_move;
    if b.p(p).transformed || id == 0 || b.has_vol(t, cn::SUBSTITUTE) || b.md(id).flag(mf::FAILMIMIC) || b.p(p).has_move(id) {
        return Val::F;
    }
    let Some(i) = b.p(p).slots().iter().position(|s| s.id == mv::MIMIC) else { return Val::F };
    learn(b, p, i, id, b.md(id).pp.min(5));
    add!(b, "|-activate|{}|move: Mimic|{}", b.nm(p), b.name(Eff::mv(id)));
    Val::U
}
//= bfa8ac73 move:mimic.onHit
pub fn mimic_hit_g1(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    let i = b.sides[b.p(p).side as usize].last_selected_slot as usize;
    let n = b.p(t).slots().len();
    if n == 0 {
        return Val::F;
    }
    let j = b.prng.random(n as u32) as usize;
    let id = b.p(t).slots()[j].id;
    learn(b, p, i, id, b.p(p).slots()[i].pp);
    add!(b, "|-start|{}|Mimic|{}", b.nm(p), b.name(Eff::mv(id)));
    Val::U
}
//= d765a4a0 move:mirrorcoat.damageCallback
pub fn mirrorcoat_damage_g2(b: &mut Battle, a: &Args) -> Val {
    super::c::return_hit_g2(b, a.target, Cat::Special)
}
//= c69bae61 move:moonlight.onHit
pub fn moonlight_hit_g2(b: &mut Battle, a: &Args) -> Val {
    let n = match b.effective_weather() {
        cn::SUNNYDAY | cn::DESOLATELAND => b.p(a.target).maxhp as f64,
        cn::RAINDANCE | cn::PRIMORDIALSEA | cn::SANDSTORM | cn::HAIL => b.base_maxhp(a.target) / 4.0,
        _ => b.base_maxhp(a.target) / 2.0,
    };
    b.heal_t(n);
    Val::U
}
//= 73638cb0 condition:mist.onStart
pub fn mist_start_g2(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Mist", b.nm(a.target));
    Val::U
}
//= 42b6788c condition:mist.onTryBoost
pub fn mist_try_boost_g2(b: &mut Battle, a: &Args) -> Val {
    let Val::B(mut t) = a.relay else { return Val::U };
    if a.source == NONE || a.target == a.source {
        return Val::U;
    }
    let mut show = false;
    for (s, v) in t.iter() {
        if v < 0 {
            t.delete(s);
            show = true;
        }
    }
    if show && !has_secondaries(b, a) {
        add!(b, "|-activate|{}|move: Mist", b.nm(a.target));
    }
    Val::B(t)
}
//= cdac6b4d condition:mist.onTryBoost
pub fn mist_try_boost_g1(b: &mut Battle, a: &Args) -> Val {
    if a.fx.m != NOMV && b.mc(a) != Cat::Status { Val::U } else { mist_try_boost_g2(b, a) }
}
