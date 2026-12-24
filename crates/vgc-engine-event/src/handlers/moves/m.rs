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
    // `ppUps[i]` belongs to the user's own set: a slot past it counts none.
    let maxpp = if i < b.p(p).n_base_slots as usize { b.full_pp(id) } else { b.md(id).pp };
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
    b.pm(p).slots_mut()[i].no_target = true;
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
//= 71c133ca move:maxairstream.self.onHit
pub fn maxairstream_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.allies(b.p(a.target).side, false) {
        b.boost(Boosts::of(&[(SPE, 1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 2cef6614 move:maxdarkness.self.onHit
pub fn maxdarkness_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.foes(a.target, false) {
        b.boost(Boosts::of(&[(SPD, -1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= cce4d1f5 move:maxflare.self.onHit
pub fn maxflare_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_weather(cn::SUNNYDAY, NONE, Fx::NONE);
    Val::U
}
//= 78e1e3b6 move:maxflutterby.self.onHit
pub fn maxflutterby_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.foes(a.target, false) {
        b.boost(Boosts::of(&[(SPA, -1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 4a8a365e move:maxgeyser.self.onHit
pub fn maxgeyser_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_weather(cn::RAINDANCE, NONE, Fx::NONE);
    Val::U
}
//= add24cff move:maxhailstorm.self.onHit
pub fn maxhailstorm_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_weather(cn::HAIL, NONE, Fx::NONE);
    Val::U
}
//= 1a4d0c0f move:maxknuckle.self.onHit
pub fn maxknuckle_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.allies(b.p(a.target).side, false) {
        b.boost(Boosts::of(&[(ATK, 1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= dac90c65 move:maxlightning.self.onHit
pub fn maxlightning_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_terrain(cn::ELECTRICTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= 5dc53e25 move:maxmindstorm.self.onHit
pub fn maxmindstorm_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_terrain(cn::PSYCHICTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= c7fca62b move:maxooze.self.onHit
pub fn maxooze_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.allies(b.p(a.target).side, false) {
        b.boost(Boosts::of(&[(SPA, 1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 506151d1 move:maxovergrowth.self.onHit
pub fn maxovergrowth_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_terrain(cn::GRASSYTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= 8c619e2f move:maxphantasm.self.onHit
pub fn maxphantasm_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.foes(a.target, false) {
        b.boost(Boosts::of(&[(DEF, -1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 291b334c move:maxquake.self.onHit
pub fn maxquake_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.allies(b.p(a.target).side, false) {
        b.boost(Boosts::of(&[(SPD, 1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 892a02a3 move:maxrockfall.self.onHit
pub fn maxrockfall_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_weather(cn::SANDSTORM, NONE, Fx::NONE);
    Val::U
}
//= a2ec922c move:maxstarfall.self.onHit
pub fn maxstarfall_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_terrain(cn::MISTYTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= 6c7db498 move:maxsteelspike.self.onHit
pub fn maxsteelspike_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.allies(b.p(a.target).side, false) {
        b.boost(Boosts::of(&[(DEF, 1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 91036bfe move:maxstrike.self.onHit
pub fn maxstrike_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.foes(a.target, false) {
        b.boost(Boosts::of(&[(SPE, -1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= b61c6ae5 move:maxwyrmwind.self.onHit
pub fn maxwyrmwind_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.foes(a.target, false) {
        b.boost(Boosts::of(&[(ATK, -1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 02fbe4dc condition:maxguard.onStart
pub fn maxguard_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|Max Guard", b.nm(a.target));
    Val::U
}
//= 3b868128 condition:maxguard.onTryHit
pub fn maxguard_try_hit(b: &mut Battle, a: &Args) -> Val {
    const PASS: [u16; 27] = [
        mv::ACUPRESSURE, mv::AFTERYOU, mv::ALLYSWITCH, mv::AROMATHERAPY, mv::AROMATICMIST, mv::COACHING, mv::CONFIDE, mv::COPYCAT, mv::CURSE, mv::DECORATE, mv::DOOMDESIRE, mv::FEINT, mv::FUTURESIGHT, mv::GMAXONEBLOW, mv::GMAXRAPIDFLOW, mv::HEALBELL, mv::HOLDHANDS, mv::HOWL, mv::JUNGLEHEALING, mv::LIFEDEW, mv::MEANLOOK, mv::PERISHSONG, mv::PLAYNICE, mv::POWERTRICK, mv::ROAR, mv::ROLEPLAY, mv::TEARFULLOOK,
    ];
    if PASS.contains(&a.fx.e.id()) {
        return Val::U;
    }
    if !b.no_longer_smart(a.fx.m) {
        add!(b, "|-activate|{}|move: Max Guard", b.nm(a.target));
    }
    if b.vol(a.source, cn::LOCKEDMOVE).is_some_and(|s| s.duration == 2) {
        b.delete_vol(a.source, cn::LOCKEDMOVE);
    }
    Val::NotFail
}
//= f6b062f5 move:magicpowder.onHit
pub fn magicpowder_hit(b: &mut Battle, a: &Args) -> Val {
    let psychic = Types::of(&[ty::PSYCHIC]);
    if b.types(a.target) == psychic || !b.set_type(a.target, psychic, false) {
        return Val::F;
    }
    add!(b, "|-start|{}|typechange|Psychic", b.nm(a.target));
    Val::U
}
//= 1e22ab66 move:magneticflux.onHitSide
pub fn magneticflux_hit_side(b: &mut Battle, a: &Args) -> Val {
    let mut l = crate::battle::Mons::EMPTY;
    for p in b.allies(a.target - SIDE0, false) {
        let charged = b.has_ability(p, ab::PLUS) || b.has_ability(p, ab::MINUS);
        if charged && (!b.has_vol(p, cn::MAXGUARD) || b.run_event(ev::TRY_HIT, p, a.source, a.fx, Val::U).truthy()) {
            l.push(p);
        }
    }
    let mut did = false;
    for p in l {
        did |= b.boost(Boosts::of(&[(DEF, 1), (SPD, 1)]), p, a.source, a.fx, false, true).truthy();
    }
    Val::b(did)
}
//= c8b5735d move:magnetrise.onTry
/// `onTry(source, target, move)`
pub fn magnetrise_try(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.source, cn::SMACKDOWN) || b.has_vol(a.source, cn::INGRAIN) {
        return Val::F;
    }
    if b.field.pseudo.get(cn::GRAVITY).is_some() {
        add!(b, "|cant|{}|move: Gravity|{}", b.nm(a.target), b.name(a.fx.e));
        return Val::Null;
    }
    Val::U
}
//= 97bc6c98 condition:magnetrise.onStart
pub fn magnetrise_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Magnet Rise", b.nm(a.target));
    Val::U
}
//= 46847f86 condition:magnetrise.onStart
pub fn magnetrise_start_g4(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::INGRAIN) || b.p(a.target).ability == ab::LEVITATE { Val::F } else { magnetrise_start(b, a) }
}
//= 1c898481 condition:magnetrise.onImmunity +1
/// `if (type === 'Ground') return false`: only weathers, statuses and powder are ever asked for.
pub fn magnetrise_immunity(_: &mut Battle, _: &Args) -> Val {
    Val::U
}
//= 41b2864c condition:magnetrise.onEnd
pub fn magnetrise_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Magnet Rise", b.nm(a.target));
    Val::U
}
//= 701e335d move:matblock.onTry
pub fn matblock_try(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).active_move_actions > 1 {
        b.hint("Mat Block only works on your first turn out.", false, NONE);
        return Val::F;
    }
    Val::b(b.will_act())
}
//= 489d5e2f condition:matblock.onSideStart
pub fn matblock_side_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|Mat Block", b.nm(a.source));
    Val::U
}
//= 1319242a condition:matblock.onTryHit
pub fn matblock_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).tg == crate::dex::Tg::Self_ || b.bypasses(a.fx, a.source, a.target, false) {
        return Val::U;
    }
    add!(b, "|-activate|{}|move: Mat Block|{}", b.nm(a.target), b.name(a.fx.e));
    super::p::end_rampage(b, a.source);
    Val::NotFail
}
//= eca74c24 move:mefirst.onTryHit
pub fn mefirst_try_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    let Some(i) = b.will_move(t) else { return Val::F };
    let x = b.queue[i];
    let d = b.md(x.mv);
    if x.zmove != 0 || d.is(mp::IS_Z | mp::IS_MAX) || b.has_vol(t, cn::MUSTRECHARGE) || d.cat == Cat::Status || d.flag(mf::FAILMEFIRST) {
        return Val::F;
    }
    b.add_volatile(p, cn::MEFIRST, NONE, Fx::NONE);
    b.use_move_id(x.mv, p, Some(t), Fx::NONE);
    Val::Null
}
//= f8abdc1e condition:mefirst.onBasePower
pub fn mefirst_base_power(b: &mut Battle, _: &Args) -> Val {
    b.chain_modify(1.5, 1.0)
}
//= cf738ebe condition:mefirst.onModifyDamagePhase2
pub fn mefirst_modify_damage_g4(_: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() * 1.5)
}
//= 72449bac move:meteorbeam.onTryMove
pub fn meteorbeam_try_move(b: &mut Battle, a: &Args) -> Val {
    let id = b.m(a.fx.m).id;
    if b.end_charge(a.target, id) {
        return Val::U;
    }
    add!(b, "|-prepare|{}|{}", b.nm(a.target), b.name(a.fx.e));
    b.boost(Boosts::of(&[(SPA, 1)]), a.target, a.target, a.fx, false, false);
    charge(b, a)
}
//= 50b2cf65 move:metronome.onHit
pub fn metronome_hit(b: &mut Battle, a: &Args) -> Val {
    let pool = metronome_pool(b);
    let id = pool[b.prng.random(pool.len() as u32) as usize];
    b.use_move_id(id, a.target, None, Fx::NONE);
    Val::U
}
//= 3a1005b0 move:mimic.onHit
pub fn mimic_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    let id = b.p(t).last_move;
    if b.p(p).transformed || id == 0 || b.md(id).flag(mf::FAILMIMIC) || b.p(p).has_move(id) {
        return Val::F;
    }
    if b.p(t).last_move_z || b.md(id).is(mp::IS_Z | mp::IS_MAX) {
        return Val::F;
    }
    let Some(i) = b.p(p).slots().iter().position(|s| s.id == mv::MIMIC) else { return Val::F };
    learn(b, p, i, id, b.md(id).pp);
    b.pm(p).slots_mut()[i].maxpp = b.md(id).pp;
    add!(b, "|-start|{}|Mimic|{}", b.nm(p), b.name(Eff::mv(id)));
    Val::U
}
//= b36f2f64 move:mindblown.onMoveFail
pub fn mindblown_move_fail(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).multihit == Multihit::None {
        b.damage((b.p(a.source).maxhp as f64 / 2.0 + 0.5).floor(), a.source, a.source, Fx::of(Eff::cn(cn::MINDBLOWN)));
    }
    Val::U
}
//= 48d61b06 move:mirrorcoat.damageCallback
pub fn mirrorcoat_damage(b: &mut Battle, a: &Args) -> Val {
    super::c::returned_damage(b, a.target, cn::MIRRORCOAT)
}
//= e8786360 move:mirrorcoat.beforeTurnCallback
pub fn mirrorcoat_before_turn(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::MIRRORCOAT, NONE, Fx::NONE);
    Val::U
}
//= c8e21faa move:mirrorcoat.onTry
pub fn mirrorcoat_try(b: &mut Battle, a: &Args) -> Val {
    if b.vol(a.target, cn::MIRRORCOAT).is_some_and(|s| s.d[0] != 0) { Val::U } else { Val::F }
}
//= f913258d condition:mirrorcoat.onRedirectTarget
pub fn mirrorcoat_redirect(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).id == mv::MIRRORCOAT { super::c::counter_redirect_g3(b, a) } else { Val::U }
}
//= d658ba40 condition:mirrorcoat.onDamagingHit
pub fn mirrorcoat_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.is_ally(a.source, a.target) && b.mc(a) == Cat::Special {
        super::c::remember_hit(b, a);
    }
    Val::U
}
//= a6757ac7 condition:mirrorcoat.onDamage
pub fn mirrorcoat_on_damage_g3(b: &mut Battle, a: &Args) -> Val {
    if !b.is_move(a.fx) || !is_poke(a.source) || b.is_ally(a.source, a.target) {
        return Val::U;
    }
    let id = a.fx.e.id();
    let cat = if a.fx.m == NOMV { b.md(id).cat } else { b.mc(a) };
    if cat == Cat::Special && id != mv::HIDDENPOWER {
        super::c::remember_hit(b, a);
    }
    Val::U
}
//= 203cfa7a move:mirrormove.onTryHit
pub fn mirrormove_try_hit(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    let (id, z) = (k.last_move, k.last_move_z);
    let d = b.md(id);
    if id == 0 || !d.flag(mf::MIRROR) || z || d.is(mp::IS_Z | mp::IS_MAX) {
        return Val::F;
    }
    b.use_move_id(id, a.source, Some(a.target), Fx::NONE);
    Val::Null
}
/// Mirror Move of gens 3-4: the move that last hit the user, unless it is in `no`.
fn mirror_last_hit(b: &mut Battle, p: P, no: &[u16]) -> Val {
    let Some(h) = b.last_attacked_by(p) else { return Val::F };
    if b.p(h.source).last_move == 0 || h.mv == 0 || no.contains(&h.mv) || !b.p(h.source).has_move(h.mv) {
        return Val::F;
    }
    b.use_move_id(h.mv, p, None, Fx::NONE);
    Val::U
}
//= a77e9754 move:mirrormove.onHit
pub fn mirrormove_hit_g4(b: &mut Battle, a: &Args) -> Val {
    const NO: [u16; 46] = [
        mv::ACUPRESSURE, mv::AROMATHERAPY, mv::ASSIST, mv::CHATTER, mv::COPYCAT, mv::COUNTER, mv::CURSE, mv::DOOMDESIRE, mv::FEINT,
        mv::FOCUSPUNCH, mv::FUTURESIGHT, mv::GRAVITY, mv::HAIL, mv::HAZE, mv::HEALBELL, mv::HELPINGHAND, mv::LIGHTSCREEN, mv::LUCKYCHANT,
        mv::MAGICCOAT, mv::MEFIRST, mv::METRONOME, mv::MIMIC, mv::MIRRORCOAT, mv::MIRRORMOVE, mv::MIST, mv::MUDSPORT, mv::NATUREPOWER,
        mv::PERISHSONG, mv::PSYCHUP, mv::RAINDANCE, mv::REFLECT, mv::ROLEPLAY, mv::SAFEGUARD, mv::SANDSTORM, mv::SKETCH, mv::SLEEPTALK,
        mv::SNATCH, mv::SPIKES, mv::SPITUP, mv::STEALTHROCK, mv::STRUGGLE, mv::SUNNYDAY, mv::TAILWIND, mv::TOXICSPIKES, mv::TRANSFORM,
        mv::WATERSPORT,
    ];
    mirror_last_hit(b, a.target, &NO)
}
//= 79b13a54 move:mirrormove.onHit
pub fn mirrormove_hit_g3(b: &mut Battle, a: &Args) -> Val {
    const NO: [u16; 19] = [
        mv::ASSIST, mv::CURSE, mv::DOOMDESIRE, mv::FOCUSPUNCH, mv::FUTURESIGHT, mv::MAGICCOAT, mv::METRONOME, mv::MIMIC, mv::MIRRORMOVE,
        mv::NATUREPOWER, mv::PSYCHUP, mv::ROLEPLAY, mv::SKETCH, mv::SLEEPTALK, mv::SPIKES, mv::SPITUP, mv::TAUNT, mv::TEETERDANCE,
        mv::TRANSFORM,
    ];
    mirror_last_hit(b, a.target, &NO)
}
//= 05caf491 move:mistyexplosion.onBasePower
pub fn mistyexplosion_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.is_terrain(cn::MISTYTERRAIN) && b.is_grounded(a.target, false).truthy() { b.chain_modify(1.5, 1.0) } else { Val::U }
}
/// Moonlight, Morning Sun and Synthesis from gen 5 on; `fail` is what a heal without effect returns.
fn weather_heal(b: &mut Battle, p: P, fail: Val) -> Val {
    let factor = match b.weather_of(p) {
        cn::SUNNYDAY | cn::DESOLATELAND => 0.667,
        cn::RAINDANCE | cn::PRIMORDIALSEA | cn::SANDSTORM | cn::HAIL | cn::SNOWSCAPE => 0.25,
        _ => 0.5,
    };
    if b.heal_t(modify(b.p(p).maxhp as f64, factor)).truthy() {
        return Val::T;
    }
    add!(b, "|-fail|{}|heal", b.nm(p));
    fail
}
//= 7ffdde8f move:moonlight.onHit +2
pub fn moonlight_hit(b: &mut Battle, a: &Args) -> Val {
    weather_heal(b, a.target, Val::NotFail)
}
//= 580577d4 move:moonlight.onHit +2
pub fn moonlight_hit_g7(b: &mut Battle, a: &Args) -> Val {
    weather_heal(b, a.target, Val::Null)
}
//= 68ba95d6 move:moonlight.onHit +2
pub fn moonlight_hit_g4(b: &mut Battle, a: &Args) -> Val {
    let n = match b.effective_weather() {
        cn::SUNNYDAY | cn::DESOLATELAND => b.p(a.target).maxhp as f64 * 2.0 / 3.0,
        cn::RAINDANCE | cn::PRIMORDIALSEA | cn::SANDSTORM | cn::HAIL => b.base_maxhp(a.target) / 4.0,
        _ => b.base_maxhp(a.target) / 2.0,
    };
    b.heal_t(n);
    Val::U
}
//= 234bf0e0 move:multiattack.onModifyType
/// `runEvent('Memory')`: only Memories answer it, each with its type.
pub fn multiattack_modify_type(b: &mut Battle, a: &Args) -> Val {
    if !b.ignoring_item(a.target) {
        let t = b.dex.items[b.p(a.target).item as usize].memory;
        b.mm(a.fx.m).ty = if t == 0 { ty::NORMAL } else { t };
    }
    Val::U
}
//= 8e960fcd condition:magiccoat.onStart
/// `d[0]`: pranksterBoosted.
pub fn magiccoat_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Magic Coat", b.nm(a.target));
    b.stm().d[0] = (a.fx.m != NOMV && b.m(a.fx.m).prankster) as i16;
    Val::U
}
//= c6937841 condition:magiccoat.onTryHit
pub fn magiccoat_try_hit(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if a.target == a.source || k.has_bounced || !k.flag(mf::REFLECTABLE) || b.is_semi_invulnerable(a.target) {
        return Val::U;
    }
    let prankster = b.st().d[0] != 0;
    bounce_back(b, a, prankster)
}
//= 63b07589 condition:magiccoat.onTryHit
pub fn magiccoat_try_hit_g4(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if a.target == a.source || k.has_bounced || !k.flag(mf::REFLECTABLE) {
        return Val::U;
    }
    b.remove_volatile(a.target, cn::MAGICCOAT);
    bounce_back(b, a, false)
}
fn bounce_back(b: &mut Battle, a: &Args, prankster: bool) -> Val {
    let n = b.new_move(b.m(a.fx.m).id);
    let k = b.mm(n);
    k.has_bounced = true;
    k.prankster = prankster;
    b.use_move(n, a.target, Some(a.source), Fx::NONE);
    Val::Null
}
//= 54a30e87 condition:magicroom.durationCallback
/// `durationCallback(source, effect)`
pub fn magicroom_duration(b: &mut Battle, a: &Args) -> Val {
    if is_poke(a.target) && b.has_ability(a.target, ab::PERSISTENT) {
        add!(b, "|-activate|{}|ability: Persistent|[move] Magic Room", b.nm(a.target));
        return Val::N(7.0);
    }
    Val::N(5.0)
}
//= 270b3505 condition:magicroom.onFieldStart
pub fn magicroom_start(b: &mut Battle, a: &Args) -> Val {
    let tail = if is_poke(a.source) && b.has_ability(a.source, ab::PERSISTENT) { "|[persistent]" } else { "" };
    add!(b, "|-fieldstart|move: Magic Room|[of] {}{tail}", b.nm(a.source));
    for p in b.all_active(false) {
        b.single(ev::END, crate::dex::pre::ON, Eff::it(b.p(p).item), b.iref(p), p, NONE, Fx::NONE, Val::U);
    }
    Val::U
}
//= 545a84ee condition:magicroom.onFieldRestart
pub fn magicroom_restart(b: &mut Battle, _: &Args) -> Val {
    b.remove_pseudo_weather(cn::MAGICROOM);
    Val::U
}
//= 636d305d condition:magicroom.onFieldEnd
pub fn magicroom_end(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-fieldend|move: Magic Room|[of] {}", b.nm(b.st().source));
    Val::U
}
//= 5d972b23 condition:minimize.onAccuracy
pub fn minimize_accuracy(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::MINIMIZE) { Val::T } else { a.relay }
}
//= 4ca5e3f9 condition:miracleeye.onStart
pub fn miracleeye_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Miracle Eye", b.nm(a.target));
    Val::U
}
//= 8dec92a5 condition:miracleeye.onNegateImmunity
/// `onNegateImmunity(pokemon, type)`
pub fn miracleeye_negate_immunity(b: &mut Battle, a: &Args) -> Val {
    if b.has_type(a.target, ty::DARK) && a.source == TYPE0 + ty::PSYCHIC { Val::F } else { Val::U }
}
//= 063eca4e condition:mist.onTryBoost
pub fn mist_try_boost(b: &mut Battle, a: &Args) -> Val {
    if a.fx.m != NOMV && b.m(a.fx.m).infiltrates && !b.is_ally(a.target, a.source) { Val::U } else { mist_try_boost_g2(b, a) }
}
//= 511a4516 condition:mist.onSideStart
pub fn mist_side_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "Mist")
}
//= 6a10210a condition:mist.onSideEnd
pub fn mist_side_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "Mist")
}
//= 14b19231 condition:mudsport.onFieldStart
pub fn mudsport_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-fieldstart|move: Mud Sport|[of] {}", b.nm(a.source));
    Val::U
}
//= 80f271d4 condition:mudsport.onFieldEnd
pub fn mudsport_end(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-fieldend|move: Mud Sport");
    Val::U
}
//= 1a44b31c condition:mudsport.onBasePower
//= a83fab9c condition:mudsport.onAnyBasePower
pub fn mudsport_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::ELECTRIC { b.chain_modify(1352.0, 4096.0) } else { Val::U }
}
//= 9377bae7 condition:mudsport.onAnyBasePower
pub fn mudsport_base_power_g4(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::ELECTRIC { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= aa8a88f0 condition:mudsport.onStart
pub fn mudsport_start_g5(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Mud Sport", b.nm(a.target));
    Val::U
}
