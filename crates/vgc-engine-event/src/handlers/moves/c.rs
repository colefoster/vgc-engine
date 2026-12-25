//! Handlers on moves, and on the conditions Showdown defines with them: C.

use super::super::prelude::*;
use crate::ids::sp;

//= 23f04a7f move:curse.onTryHit
pub fn curse_try_hit(b: &mut Battle, a: &Args) -> Val {
    let has = b.m(a.fx.m).main.volatile != 0;
    if !b.has_type(a.source, ty::GHOST) {
        plain_curse(b, a.fx.m);
    } else if has && b.has_vol(a.target, cn::CURSE) {
        return Val::F;
    }
    Val::U
}
/// `delete move.volatileStatus; delete move.onHit; move.self = {boosts}`.
fn plain_curse(b: &mut Battle, m: u8) {
    static SELF: std::sync::LazyLock<[HitFx; 2]> = std::sync::LazyLock::new(|| {
        let of = |l: &[(usize, i8)]| HitFx { boosts: Boosts::of(l), ..Default::default() };
        [of(&[(SPE, -1), (ATK, 1), (DEF, 1)]), of(&[(ATK, 1), (DEF, 1), (SPE, -1)])]
    });
    let old = b.gen_ <= 4 && b.effect.e == Eff::mv(mv::CURSE) && b.event.id == ev::MODIFY_MOVE;
    let k = b.mm(m);
    k.main.volatile = 0;
    k.on_hit = OnHit::Deleted;
    k.self_ = Some(&SELF[old as usize]);
}
//= 2fda7972 move:curse.onHit
pub fn curse_hit(b: &mut Battle, a: &Args) -> Val {
    b.direct_damage(b.p(a.source).maxhp as f64 / 2.0, a.source, a.source, Fx::NONE);
    Val::U
}
//= 1dd0f795 move:curse.onModifyMove
pub fn curse_modify_move_g4(b: &mut Battle, a: &Args) -> Val {
    if !b.has_type(a.target, ty::GHOST) {
        plain_curse(b, a.fx.m);
        b.mm(a.fx.m).tg = crate::dex::Tg::Self_;
    } else if a.source != NONE && b.has_vol(a.source, cn::SUBSTITUTE) {
        let k = b.mm(a.fx.m);
        k.main.volatile = 0;
        k.on_hit = OnHit::Deleted;
    }
    Val::U
}
//= 071dc40f condition:curse.onStart
pub fn curse_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Curse|[of] {}", b.nm(a.target), b.nm(a.source));
    Val::U
}
//= 72fb7791 condition:curse.onAfterMoveSelf
pub fn curse_after_move_self_g2(b: &mut Battle, a: &Args) -> Val {
    b.dmg(b.base_maxhp(a.target) / 4.0);
    Val::U
}
//= 80ff14b6 move:conversion.onHit
pub fn conversion_hit_g3(b: &mut Battle, a: &Args) -> Val {
    type_of_a_move(b, a, &[mv::CURSE])
}
//= 0d2eddd2 move:conversion.onHit
pub fn conversion_hit_g4(b: &mut Battle, a: &Args) -> Val {
    type_of_a_move(b, a, &[mv::CONVERSION, mv::CURSE])
}
//= aada08be move:conversion.onHit
pub fn conversion_hit_g5(b: &mut Battle, a: &Args) -> Val {
    type_of_a_move(b, a, &[mv::CONVERSION])
}
/// The type of a random move, except those in `skip` and of types the user has.
fn type_of_a_move(b: &mut Battle, a: &Args, skip: &[u16]) -> Val {
    let mut l = [0u8; 4];
    let mut n = 0;
    let own = b.types(a.target);
    for s in b.p(a.target).slots() {
        let t = b.md(s.id).ty;
        if !skip.contains(&s.id) && !own.has(t) {
            l[n] = t;
            n += 1;
        }
    }
    if n == 0 {
        return Val::F;
    }
    let t = l[b.prng.random(n as u32) as usize];
    change_type(b, a.target, t)
}
fn change_type(b: &mut Battle, p: P, t: u8) -> Val {
    if !b.set_type(p, Types::of(&[t]), false) {
        return Val::F;
    }
    add!(b, "|-start|{}|typechange|{}", b.nm(p), ty::NAMES[t as usize]);
    Val::U
}
//= 939359d0 move:conversion2.onHit
pub fn conversion2_hit_g2(b: &mut Battle, a: &Args) -> Val {
    // `dex.types.names()` of gen 2.
    const ORDER: [u8; 17] = [
        ty::FIRE, ty::ICE, ty::STEEL, ty::ELECTRIC, ty::GRASS, ty::DARK, ty::BUG, ty::DRAGON, ty::FIGHTING, ty::FLYING, ty::GHOST, ty::GROUND,
        ty::NORMAL, ty::POISON, ty::PSYCHIC, ty::ROCK, ty::WATER,
    ];
    let k = *b.p(a.target);
    // `lastMove.type` is the used move's, which its own handlers may have changed.
    let t = match k.last_move {
        0 => return Val::F,
        mv::STRUGGLE => ty::NORMAL,
        mv::HIDDENPOWER => k.hp_type,
        mv::BEATUP => ty::UNKNOWN,
        id => b.md(id).ty,
    };
    let mut l = [0u8; 17];
    let mut n = 0;
    for x in ORDER {
        if t != ty::UNKNOWN && matches!(b.dex.chart[x as usize][t as usize], 2 | 3) {
            l[n] = x;
            n += 1;
        }
    }
    if n == 0 {
        return Val::F;
    }
    let t = l[b.prng.random(n as u32) as usize];
    change_type(b, a.source, t)
}
//= 80462bb0 move:counter.damageCallback
pub fn counter_damage_g2(b: &mut Battle, a: &Args) -> Val {
    return_hit_g2(b, a.target, Cat::Physical)
}
/// Counter and Mirror Coat: twice the last hit, if it is of this turn and was its user's last move.
pub fn return_hit_g2(b: &Battle, p: P, cat: Cat) -> Val {
    match b.last_attacked_by(p) {
        Some(h) if h.mv != 0 && h.this_turn && h.mv == b.p(h.source).last_move && b.md(h.mv).cat == cat => Val::N(2.0 * h.damage.max(0) as f64),
        _ => Val::F,
    }
}
//= 2ce3473b move:conversion.onHit
pub fn conversion_hit_g1(b: &mut Battle, a: &Args) -> Val {
    let t = b.own_types(a.target);
    b.set_type(a.source, t, false);
    add!(b, "|-start|{}|typechange|{}|[from] move: Conversion|[of] {}", b.nm(a.source), t.join(), b.nm(a.target));
    Val::U
}
//= e030c658 move:counter.damageCallback
pub fn counter_damage_g1(b: &mut Battle, a: &Args) -> Val {
    const BOTH: &str = "Desync Clause Mod activated!";
    const LAST: &str = "In Gen 1, from the Counter user's perspective, Counter uses the last announced move by the target's team to determine if it will succeed.";
    let side = b.p(a.source).side;
    let s = b.sides[side as usize];
    let counterable = |id: u16| id != 0 && matches!(b.md(id).ty, ty::NORMAL | ty::FIGHTING) && b.md(id).bp > 0;
    let enemy_selected = s.last_enemy_selected_move != mv::COUNTER;
    let enemy_move = counterable(s.last_enemy_move);
    let selected = s.last_selected_move != mv::COUNTER;
    let last_move = counterable(s.last_move);
    let hurt = b.last_damage > 0;
    if !(enemy_selected && enemy_move && hurt) {
        if hurt {
            if !enemy_selected && selected {
                if enemy_move {
                    b.hint(BOTH, false, NONE);
                    b.hint("In Gen 1, if Counter is used against a target that switched in and spent the turn sleeping, from the Counter user's perspective, it will fail if the move in the target's first slot is also Counter.", false, NONE);
                }
            } else if !enemy_move && last_move {
                b.hint(BOTH, false, side);
                b.hint(LAST, false, side);
            }
        }
        add!(b, "|-fail|{}", b.nm(a.target));
        return Val::F;
    }
    if selected && !last_move {
        b.hint(BOTH, false, side);
        b.hint(LAST, false, side);
    }
    Val::N(2.0 * b.last_damage as f64)
}
//= 3441ce95 move:camouflage.onHit
pub fn camouflage_hit(b: &mut Battle, a: &Args) -> Val {
    let mut t = ty::NORMAL;
    for (c, x) in [(cn::ELECTRICTERRAIN, ty::ELECTRIC), (cn::GRASSYTERRAIN, ty::GRASS), (cn::MISTYTERRAIN, ty::FAIRY), (cn::PSYCHICTERRAIN, ty::PSYCHIC)] {
        if b.is_terrain(c) {
            t = x;
            break;
        }
    }
    if b.types(a.target).list() == [t] { Val::F } else { change_type(b, a.target, t) }
}
//= 88fabfc1 move:camouflage.onHit
pub fn camouflage_hit_g5(b: &mut Battle, a: &Args) -> Val {
    change_type(b, a.target, ty::GROUND)
}
//= dd194b31 move:camouflage.onHit
pub fn camouflage_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if b.has_type(a.target, ty::NORMAL) { Val::F } else { change_type(b, a.target, ty::NORMAL) }
}
//= 3dfc0c45 move:celebrate.onTryHit
pub fn celebrate_try_hit(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|move: Celebrate", b.nm(a.target));
    Val::U
}
//= 6af8d5e8 move:clangoroussoul.onTry
pub fn clangoroussoul_try(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.hp as f64 <= k.maxhp as f64 * 33.0 / 100.0 || k.maxhp == 1 { Val::F } else { Val::U }
}
//= a72add7c move:clangoroussoul.onTryHit
pub fn clangoroussoul_try_hit(b: &mut Battle, a: &Args) -> Val {
    let up = b.m(a.fx.m).main.boosts;
    if !b.boost(up, NONE, NONE, Fx::NONE, false, false).truthy() {
        return Val::Null;
    }
    b.mm(a.fx.m).main.boosts = Boosts::EMPTY;
    Val::U
}
//= 75f159ec move:clangoroussoul.onHit
pub fn clangoroussoul_hit(b: &mut Battle, a: &Args) -> Val {
    b.direct_damage(b.p(a.target).maxhp as f64 * 33.0 / 100.0, NONE, NONE, Fx::NONE);
    Val::U
}
//= 743f4c21 move:clearsmog.onHit
pub fn clearsmog_hit(b: &mut Battle, a: &Args) -> Val {
    b.clear_boosts(a.target);
    add!(b, "|-clearboost|{}", b.nm(a.target));
    Val::U
}
//= 324f9aaf move:comeuppance.damageCallback
pub fn metalburst_damage(b: &mut Battle, a: &Args) -> Val {
    match b.last_damaged_by(a.target, true) {
        Some(h) if h.damage != 0 => Val::N(h.damage as f64 * 1.5),
        Some(_) => Val::N(1.0),
        None => Val::ZERO,
    }
}
//= fef1863b move:comeuppance.onTry
pub fn metalburst_try(b: &mut Battle, a: &Args) -> Val {
    if b.last_damaged_by(a.target, true).is_some_and(|h| h.this_turn) { Val::U } else { Val::F }
}
//= 87fe9e4b move:comeuppance.onModifyTarget
/// `onModifyTarget(targetRelayVar, source, target, move)`: what it returns is `targetRelayVar.target`.
pub fn metalburst_modify_target(b: &mut Battle, a: &Args) -> Val {
    b.last_damaged_by(a.target, true).map_or(Val::U, |h| whoever_is_at(b, h.slot))
}
/// `getAtSlot(slot)`: `undefined` for the slot of a Pokemon that was on the bench.
fn whoever_is_at(b: &Battle, slot: u8) -> Val {
    match b.at_slot(slot) {
        NONE => Val::U,
        p => Val::P(p),
    }
}
//= c3764525 move:conversion.onHit
pub fn conversion_hit(b: &mut Battle, a: &Args) -> Val {
    let t = b.md(b.p(a.target).slots()[0].id).ty;
    if b.has_type(a.target, t) { Val::F } else { change_type(b, a.target, t) }
}
/// A random type that resists the move the target used last. `dex.types.names()` has its own order in each generation.
fn resisting_type(b: &mut Battle, a: &Args, new_only: bool) -> Val {
    const G3: [u8; 17] = [
        ty::ELECTRIC, ty::GRASS, ty::STEEL, ty::DARK, ty::BUG, ty::DRAGON, ty::FIGHTING, ty::FIRE, ty::FLYING, ty::GHOST, ty::GROUND, ty::ICE,
        ty::NORMAL, ty::POISON, ty::PSYCHIC, ty::ROCK, ty::WATER,
    ];
    const G6: [u8; 18] = [
        ty::DARK, ty::BUG, ty::DRAGON, ty::ELECTRIC, ty::FAIRY, ty::FIGHTING, ty::FIRE, ty::FLYING, ty::GHOST, ty::GRASS, ty::GROUND, ty::ICE,
        ty::NORMAL, ty::POISON, ty::PSYCHIC, ty::ROCK, ty::STEEL, ty::WATER,
    ];
    const G7: [u8; 18] = [
        ty::BUG, ty::DARK, ty::DRAGON, ty::ELECTRIC, ty::FAIRY, ty::FIGHTING, ty::FIRE, ty::FLYING, ty::GHOST, ty::GRASS, ty::GROUND, ty::ICE,
        ty::NORMAL, ty::POISON, ty::PSYCHIC, ty::ROCK, ty::STEEL, ty::WATER,
    ];
    let order: &[u8] = match b.gen_ {
        ..=5 => &G3,
        6 => &G6,
        _ => &G7,
    };
    let k = *b.p(a.target);
    if k.last_move_used == 0 {
        return Val::F;
    }
    let t = if b.gen_ <= 4 && k.last_move_used == mv::STRUGGLE { ty::NORMAL } else { k.last_used_ty };
    let own = if new_only { b.types(a.source) } else { Types::default() };
    let mut l = [0u8; 18];
    let mut n = 0;
    for &x in order {
        if !own.has(x) && t != ty::UNKNOWN && matches!(b.dex.chart[x as usize][t as usize], 2 | 3) {
            l[n] = x;
            n += 1;
        }
    }
    if n == 0 {
        return Val::F;
    }
    let t = l[b.prng.random(n as u32) as usize];
    change_type(b, a.source, t)
}
//= 16cd0993 move:conversion2.onHit
//= fc2f6e6d move:conversion2.onHit
pub fn conversion2_hit(b: &mut Battle, a: &Args) -> Val {
    resisting_type(b, a, true)
}
//= 04d3315f move:conversion2.onHit
pub fn conversion2_hit_g3(b: &mut Battle, a: &Args) -> Val {
    resisting_type(b, a, false)
}
//= 9b182c50 move:copycat.onHit
pub fn copycat_hit(b: &mut Battle, a: &Args) -> Val {
    if b.last_move == 0 {
        return Val::U;
    }
    let mut id = b.last_move;
    let mut z = b.last_move_z;
    if b.md(id).is(mp::IS_MAX) && b.last_move_base != 0 {
        id = b.last_move_base;
        z = b.md(id).is(mp::IS_Z);
    }
    if z || b.md(id).is(mp::IS_MAX) || b.md(id).flag(mf::FAILCOPYCAT) {
        return Val::F;
    }
    b.use_move_id(id, a.target, None, Fx::NONE);
    Val::U
}
//= f7b99d64 move:copycat.onHit
pub fn copycat_hit_g5(b: &mut Battle, a: &Args) -> Val {
    let id = b.last_move;
    if id == 0 || b.md(id).flag(mf::FAILCOPYCAT) {
        return Val::F;
    }
    b.use_move_id(id, a.target, None, Fx::NONE);
    Val::U
}
//= 935860ae move:copycat.onHit
pub fn copycat_hit_g4(b: &mut Battle, a: &Args) -> Val {
    let id = b.last_move;
    if id == 0 {
        return Val::U;
    }
    if b.md(id).flag(mf::FAILCOPYCAT | super::a::barred_g4(b, a.target)) {
        return Val::F;
    }
    b.use_move_id(id, a.target, None, Fx::NONE);
    Val::U
}
//= 02f4dcc0 move:coreenforcer.onHit
//= 134888d7 move:coreenforcer.onAfterSubDamage
pub fn coreenforcer_hit(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    let fixed = b.dex.abilities[b.p(t).ability as usize].flags & crate::ids::af::CANTSUPPRESS != 0;
    if !fixed && !b.p(t).newly_switched && b.will_move(t).is_none() {
        b.add_volatile(t, cn::GASTROACID, NONE, Fx::NONE);
    }
    Val::U
}
//= 31004a5c move:corrosivegas.onHit
pub fn corrosivegas_hit(b: &mut Battle, a: &Args) -> Val {
    let i = b.take_item(a.target, a.source);
    if i != 0 {
        add!(b, "|-enditem|{}|{}|[from] move: Corrosive Gas|[of] {}", b.nm(a.target), b.name(Eff::it(i)), b.nm(a.source));
    } else {
        add!(b, "|-fail|{}|move: Corrosive Gas", b.nm(a.target));
    }
    Val::U
}
//= 45e9f49b condition:counter.onStart
/// Counter and Mirror Coat. `d[0]`: slot (`Battle::get_slot`), or 0 for `null`; `d[1]`: damage.
pub fn counter_start(b: &mut Battle, _: &Args) -> Val {
    b.stm().d = [0; 4];
    Val::U
}
//= 15a0005f move:counter.damageCallback
pub fn counter_damage(b: &mut Battle, a: &Args) -> Val {
    returned_damage(b, a.target, cn::COUNTER)
}
pub fn returned_damage(b: &Battle, p: P, c: u16) -> Val {
    b.vol(p, c).map_or(Val::ZERO, |s| Val::N(s.d[1].max(1) as f64))
}
//= a13e8421 move:counter.beforeTurnCallback
pub fn counter_before_turn(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::COUNTER, NONE, Fx::NONE);
    Val::U
}
//= 3c8f3b30 move:counter.onTry
pub fn counter_try(b: &mut Battle, a: &Args) -> Val {
    if b.vol(a.target, cn::COUNTER).is_some_and(|s| s.d[0] != 0) { Val::U } else { Val::F }
}
//= eefa2f65 condition:counter.onRedirectTarget
/// `onRedirectTarget(target, source, source2, move)`: `a.target` is the user.
pub fn counter_redirect_g3(b: &mut Battle, a: &Args) -> Val {
    let s = b.st();
    if a.target != s.target || s.d[0] == 0 { Val::U } else { whoever_is_at(b, s.d[0] as u8) }
}
//= 9380b33b condition:counter.onRedirectTarget
pub fn counter_redirect(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).id == mv::COUNTER { counter_redirect_g3(b, a) } else { Val::U }
}
/// `effectState.slot = source.getSlot(); effectState.damage = 2 * damage`.
pub fn remember_hit(b: &mut Battle, a: &Args) {
    let slot = b.get_slot(a.source) as i16;
    let s = b.stm();
    s.d[0] = slot;
    s.d[1] = (2.0 * a.relay.n0()) as i16;
}
//= 313da428 condition:counter.onDamagingHit
pub fn counter_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.is_ally(a.source, a.target) && b.mc(a) == Cat::Physical {
        remember_hit(b, a);
    }
    Val::U
}
//= 77f8b31e condition:counter.onDamage
pub fn counter_on_damage_g3(b: &mut Battle, a: &Args) -> Val {
    if !b.is_move(a.fx) || !is_poke(a.source) || b.is_ally(a.source, a.target) {
        return Val::U;
    }
    let id = a.fx.e.id();
    let cat = if a.fx.m == NOMV { b.md(id).cat } else { b.mc(a) };
    if cat == Cat::Physical || id == mv::HIDDENPOWER {
        remember_hit(b, a);
    }
    Val::U
}
//= 222d6d0d move:courtchange.onHitField
pub fn courtchange_hit_field(b: &mut Battle, a: &Args) -> Val {
    const SWAPS: [u16; 19] = [
        cn::MIST, cn::LIGHTSCREEN, cn::REFLECT, cn::SPIKES, cn::SAFEGUARD, cn::TAILWIND, cn::TOXICSPIKES, cn::STEALTHROCK, cn::WATERPLEDGE,
        cn::FIREPLEDGE, cn::GRASSPLEDGE, cn::STICKYWEB, cn::AURORAVEIL, cn::LUCKYCHANT, cn::GMAXSTEELSURGE, cn::GMAXCANNONADE, cn::GMAXVINELASH,
        cn::GMAXWILDFIRE, cn::GMAXVOLCALITH,
    ];
    let own = b.p(a.source).side;
    let old = [b.sides[own as usize].conds, b.sides[own as usize ^ 1].conds];
    let mut success = false;
    for (i, l) in old.iter().enumerate() {
        for s in l.list().iter().filter(|s| SWAPS.contains(&s.id)) {
            b.sides[own as usize ^ i].conds.remove(s.id);
            success = true;
        }
    }
    for (i, l) in old.iter().enumerate() {
        let to = own ^ 1 ^ i as u8;
        for s in l.list().iter().filter(|s| SWAPS.contains(&s.id)) {
            b.put_side(to, EffectState { target: SIDE0 + to, ..*s });
        }
    }
    if !success {
        return Val::F;
    }
    b.touch();
    add!(b, "|-swapsideconditions");
    add!(b, "|-activate|{}|move: Court Change", b.nm(a.source));
    Val::U
}
//= a17f14b2 move:covet.onAfterHit
pub fn covet_after_hit(b: &mut Battle, a: &Args) -> Val {
    steal_item(b, a, "Covet")
}
/// Covet and Thief.
pub fn steal_item(b: &mut Battle, a: &Args, name: &str) -> Val {
    let (t, p) = (a.target, a.source);
    if b.p(p).item != 0 || b.has_vol(p, cn::GEM) {
        return Val::U;
    }
    let i = b.take_item(t, p);
    if i != 0 && super::b::hand_over(b, i, t, p, a.fx) {
        add!(b, "|-item|{}|{}|[from] move: {name}|[of] {}", b.nm(p), b.name(Eff::it(i)), b.nm(t));
    }
    Val::U
}
//= d4f0a518 move:craftyshield.onTry
pub fn someone_acts(b: &mut Battle, _: &Args) -> Val {
    Val::b(b.will_act())
}
//= d55ba753 condition:craftyshield.onSideStart
pub fn craftyshield_side_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|Crafty Shield", b.nm(a.source));
    Val::U
}
//= 8473ca85 condition:craftyshield.onTryHit
pub fn craftyshield_try_hit(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if matches!(k.tg, crate::dex::Tg::Self_ | crate::dex::Tg::All) || k.cat != Cat::Status {
        return Val::U;
    }
    add!(b, "|-activate|{}|move: Crafty Shield", b.nm(a.target));
    Val::NotFail
}
//= 69102d8e move:crushgrip.basePowerCallback
pub fn crushgrip_base_power(b: &mut Battle, a: &Args) -> Val {
    let t = b.p(a.source);
    let part = (t.hp as f64 * 4096.0 / t.maxhp as f64).floor();
    Val::N((((120.0 * (100.0 * part) + 2048.0 - 1.0) / 4096.0).floor() / 100.0).floor().max(1.0))
}
//= e26b4c4c move:crushgrip.basePowerCallback
pub fn crushgrip_base_power_g4(b: &mut Battle, a: &Args) -> Val {
    let t = b.p(a.source);
    Val::N((t.hp as f64 * 120.0 / t.maxhp as f64).floor() + 1.0)
}
//= 24736426 move:curse.onModifyMove
/// `onModifyMove(move, source, target)`: `a.target` is the user.
pub fn curse_modify_move(b: &mut Battle, a: &Args) -> Val {
    if !b.has_type(a.target, ty::GHOST) {
        b.mm(a.fx.m).tg = crate::dex::Tg::Self_;
    } else if a.source == NONE {
        b.mm(a.fx.m).tg = crate::dex::Tg::RandomNormal;
    }
    Val::U
}
//= 537afedf condition:curse.onResidual
pub fn curse_residual(b: &mut Battle, a: &Args) -> Val {
    b.dmg(b.base_maxhp(a.target) / 4.0);
    Val::U
}
//= b13b258f move:chatter.onModifyMove
pub fn chatter_modify_move_g5(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species != sp::CHATOT {
        if let Some(l) = &mut b.mm(a.fx.m).secs {
            // `chance = 0`: rolled, and never met. The core reads 0 as "always", and a secondary without data as this.
            if let Some(s) = l.e.iter_mut().find(|s| s.fx.is_some_and(|x| x.volatile == cn::CONFUSION)) {
                s.fx = None;
            }
        }
    }
    Val::U
}
//= 6fe93d00 condition:charge.onStart
//= 89b76258 condition:charge.onRestart
pub fn charge_start(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::ab(ab::ELECTROMORPHOSIS) || a.fx.e == Eff::ab(ab::WINDPOWER) {
        add!(b, "|-start|{}|Charge|{}|[from] ability: {}", b.nm(a.target), b.name(b.mfx(b.active_move).e), b.name(a.fx.e));
    } else {
        add!(b, "|-start|{}|Charge", b.nm(a.target));
    }
    Val::U
}
//= dacfa62e condition:charge.onBasePower
pub fn charge_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::ELECTRIC { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= b09b288a condition:charge.onEnd
pub fn charge_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Charge|[silent]", b.nm(a.target));
    Val::U
}
//= 0e2f54ea condition:charge.onMoveAborted
//= 835034bd condition:charge.onAfterMove
pub fn charge_after_move_g8(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e != Eff::mv(mv::CHARGE) {
        b.remove_volatile(a.target, cn::CHARGE);
    }
    Val::U
}
//= c5712049 move:collisioncourse.onBasePower
//= 83104ed9 move:electrodrift.onBasePower
pub fn collisioncourse_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.run_effectiveness(a.source, a.fx.m) > 0 { b.chain_modify(5461.0, 4096.0) } else { Val::U }
}
//= fa9b6823 move:curse.onModifyMove
/// `onModifyMove(move, source, target)`: `a.target` is the user.
pub fn curse_modify_move_champions(b: &mut Battle, a: &Args) -> Val {
    if !b.has_type(a.target, ty::GHOST) {
        b.mm(a.fx.m).tg = crate::dex::Tg::Self_;
    } else if a.source == NONE || (a.source != a.target && b.is_ally(a.target, a.source)) {
        b.mm(a.fx.m).tg = crate::dex::Tg::RandomNormal;
    }
    Val::U
}
//= 55ea799e move:curse.onTryHit
pub fn curse_try_hit_champions(b: &mut Battle, a: &Args) -> Val {
    if b.has_type(a.source, ty::GHOST) && b.has_vol(a.target, cn::CURSE) { Val::F } else { Val::U }
}
//= 90a9b0ce move:curse.onHit
pub fn curse_hit_champions(b: &mut Battle, a: &Args) -> Val {
    let (mut t, p) = (a.target, a.source);
    if !b.has_type(p, ty::GHOST) {
        return Val::b(b.boost(Boosts::of(&[(SPE, -1), (ATK, 1), (DEF, 1)]), p, p, Fx::NONE, false, false).truthy());
    }
    b.direct_damage(b.p(p).maxhp as f64 / 2.0, p, p, Fx::NONE);
    if b.is_ally(p, t) {
        t = b.random_target(p, b.md(mv::CURSE).tg);
        if t == NONE {
            return Val::F;
        }
    }
    b.delete_vol(t, cn::CURSE);
    b.add_volatile(t, cn::CURSE, NONE, Fx::NONE);
    Val::U
}
/// `for (const side of source.side.foeSidesWithConditions()) side.addSideCondition(id)`.
pub fn leaves_hazard(b: &mut Battle, a: &Args, id: u16, alive: bool) -> Val {
    if !b.m(a.fx.m).sheer_force && (!alive || b.p(a.source).hp > 0) {
        b.add_side_condition(b.p(a.source).side ^ 1, id, NONE, Fx::NONE);
    }
    Val::U
}
//= 96be5523 move:ceaselessedge.onAfterHit
pub fn ceaselessedge_after_hit(b: &mut Battle, a: &Args) -> Val {
    leaves_hazard(b, a, cn::SPIKES, false)
}
//= 644da589 move:ceaselessedge.onAfterSubDamage
pub fn ceaselessedge_after_sub_damage(b: &mut Battle, a: &Args) -> Val {
    leaves_hazard(b, a, cn::SPIKES, true)
}
//= 91a116b3 move:chillyreception.priorityChargeCallback
pub fn chillyreception_charge(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::CHILLYRECEPTION, NONE, Fx::NONE);
    Val::U
}
//= fd883424 condition:chillyreception.onBeforeMove
pub fn chillyreception_before_move(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).id == mv::CHILLYRECEPTION {
        add!(b, "|-prepare|{}|Chilly Reception|[premajor]", b.nm(a.target));
    }
    Val::U
}
//= f5f8e16f condition:charge.onMoveAborted
//= f353ce14 condition:charge.onAfterMove
pub fn charge_after_move(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::ELECTRIC && b.m(a.fx.m).id != mv::CHARGE {
        b.remove_volatile(a.target, cn::CHARGE);
    }
    Val::U
}
