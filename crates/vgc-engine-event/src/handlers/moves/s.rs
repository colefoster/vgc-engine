//! Handlers on moves, and on the conditions Showdown defines with them: S.

use super::super::prelude::*;

//= bb2e2c8c move:struggle.onModifyMove
pub fn struggle_modify_move(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).ty = ty::UNKNOWN;
    add!(b, "|-activate|{}|move: Struggle", b.nm(a.target));
    Val::U
}
/// A Substitute's HP from gen 3 on: a number that Psywave below level 100 and Metal Burst leave with a fraction.
fn sub_hp(b: &Battle, p: P) -> f64 {
    b.vol(p, cn::SUBSTITUTE).map_or(0.0, |s| f64::from_bits(s.d.iter().fold(0, |x, &w| x << 16 | w as u16 as u64)))
}
fn sub_state(hp: f64) -> [i16; 4] {
    let x = hp.to_bits();
    [48, 32, 16, 0].map(|n| (x >> n) as i16)
}
//= 0ba0d124 condition:substitute.onTryPrimaryHit
pub fn substitute_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    substitute_takes(b, a, "Substitute")
}
//= c8c69dfb condition:substitute.onTryPrimaryHit
pub fn substitute_try_primary_hit_g8(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).infiltrates { Val::U } else { substitute_takes(b, a, "move: Substitute") }
}
fn substitute_takes(b: &mut Battle, a: &Args, name: &str) -> Val {
    let (t, p, m) = (a.target, a.source, a.fx.m);
    if t == p || b.m(m).flag(mf::BYPASSSUB) {
        return Val::U;
    }
    let d = b.get_damage(p, t, m, false);
    if !d.hit() {
        b.fail_still(p);
        return Val::Null;
    }
    let hp = sub_hp(b, t);
    let d = d.n0().min(hp);
    if let Some(s) = b.vol_mut(t, cn::SUBSTITUTE) {
        s.d = sub_state(hp - d);
    }
    b.pm(p).last_damage = d as i32;
    let id = b.m(m).id;
    if hp - d <= 0.0 {
        if b.m(m).is(mp::OHKO) {
            add!(b, "|-ohko");
        }
        b.remove_volatile(t, cn::SUBSTITUTE);
    } else {
        add!(b, "|-activate|{}|{name}|[damage]", b.nm(t));
    }
    if d != 0.0 {
        b.apply_recoil(d, id, p);
    }
    if let Some((x, y)) = b.md(id).drain {
        b.heal((d * x as f64 / y as f64).ceil(), p, t, Fx::of(Eff::cn(cn::DRAIN)));
    }
    b.single_mv(ev::AFTER_SUB_DAMAGE, m, t, p, Val::N(d));
    b.run_event(ev::AFTER_SUB_DAMAGE, t, p, a.fx, Val::N(d));
    Val::ZERO
}
//= df11647c condition:spikes.onSwitchIn
pub fn spikes_switch_in(b: &mut Battle, a: &Args) -> Val {
    if !b.is_grounded(a.target, false).truthy() || b.has_item(a.target, it::HEAVYDUTYBOOTS) {
        return Val::U;
    }
    let n = [0.0, 3.0, 4.0, 6.0][b.st().d[0] as usize];
    b.dmg(n * b.p(a.target).maxhp as f64 / 24.0);
    Val::U
}
//= e559532a condition:stealthrock.onSwitchIn
pub fn stealthrock_switch_in(b: &mut Battle, a: &Args) -> Val {
    if b.has_item(a.target, it::HEAVYDUTYBOOTS) {
        return Val::U;
    }
    let m = b.new_move(mv::STEALTHROCK);
    let x = b.run_effectiveness(a.target, m).clamp(-6, 6);
    b.dmg(b.p(a.target).maxhp as f64 * 2f64.powi(x) / 8.0);
    Val::U
}
//= 232804a8 move:sleeptalk.onTry
pub fn sleeptalk_try(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.p(a.target).status == cn::SLP || b.has_ability(a.target, ab::COMATOSE))
}
//= 0fa6bd03 move:sleeptalk.onHit
pub fn sleeptalk_hit(b: &mut Battle, a: &Args) -> Val {
    let mut l = [0u16; 4];
    let mut n = 0;
    for s in b.p(a.target).slots() {
        let d = b.md(s.id);
        if s.id != 0 && !d.flag(mf::NOSLEEPTALK | mf::CHARGE) && !(d.is(mp::IS_Z) && d.bp != 1) && !d.is(mp::IS_MAX) {
            l[n] = s.id;
            n += 1;
        }
    }
    if n == 0 {
        return Val::F;
    }
    let id = l[b.prng.random(n as u32) as usize];
    b.use_move_id(id, a.target, None, Fx::NONE);
    Val::U
}
//= a0fc5e24 move:sleeptalk.onTryHit
pub fn sleeptalk_try_hit(b: &mut Battle, a: &Args) -> Val {
    Val::b(!b.has_vol(a.target, cn::CHOICELOCK) && !b.has_vol(a.target, cn::ENCORE))
}
//= d575ab00 move:struggle.onModifyMove
pub fn struggle_modify_move_g4(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).ty = ty::UNKNOWN;
    Val::U
}
//= d6d3e876 move:substitute.onTryHit
pub fn substitute_try_hit(b: &mut Battle, a: &Args) -> Val {
    let k = *b.p(a.target);
    if b.has_vol(a.target, cn::SUBSTITUTE) {
        add!(b, "|-fail|{}|move: Substitute", b.nm(a.target));
        return Val::NotFail;
    }
    if k.hp as f64 <= k.maxhp as f64 / 4.0 || k.maxhp == 1 {
        add!(b, "|-fail|{}|move: Substitute|[weak]", b.nm(a.target));
        return Val::NotFail;
    }
    Val::U
}
//= 5be98560 move:substitute.onHit
pub fn substitute_hit(b: &mut Battle, a: &Args) -> Val {
    b.direct_damage(b.p(a.target).maxhp as f64 / 4.0, NONE, NONE, Fx::NONE);
    Val::U
}
//= 3be4caf1 condition:substitute.onStart
/// `d`: the Substitute's HP, as `sub_state` holds it; in gen 2 `d[0]`.
pub fn substitute_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let from = if a.fx.e == Eff::mv(mv::SHEDTAIL) { "|[from] move: Shed Tail" } else { "" };
    add!(b, "|-start|{}|Substitute{from}", b.nm(p));
    let hp = b.p(p).maxhp / 4;
    b.stm().d = if b.gen_ == 2 { [hp as i16, 0, 0, 0] } else { sub_state(hp as f64) };
    if let Some(by) = b.vol(p, cn::PARTIALLYTRAPPED).map(|s| s.source_effect) {
        add!(b, "|-end|{}|{}|[partiallytrapped]|[silent]", b.nm(p), b.name(by));
        b.delete_vol(p, cn::PARTIALLYTRAPPED);
    }
    Val::U
}
//= ca552d97 condition:substitute.onTryPrimaryHit
pub fn substitute_try_primary_hit_g4(b: &mut Battle, a: &Args) -> Val {
    let (t, p, m) = (a.target, a.source, a.fx.m);
    if t == p || b.m(m).flag(mf::BYPASSSUB) {
        return Val::U;
    }
    let d = b.get_damage(p, t, m, false);
    if !d.hit() {
        b.fail_still(p);
        return Val::Null;
    }
    let hp = sub_hp(b, t);
    let d = d.n0().min(hp);
    if let Some(s) = b.vol_mut(t, cn::SUBSTITUTE) {
        s.d = sub_state(hp - d);
    }
    b.pm(p).last_damage = d as i32;
    let id = b.m(m).id;
    if hp - d <= 0.0 {
        b.remove_volatile(t, cn::SUBSTITUTE);
        b.add_volatile(t, cn::SUBSTITUTEBROKEN, NONE, Fx::NONE);
        if let Some(s) = b.vol_mut(t, cn::SUBSTITUTEBROKEN) {
            s.mv = id;
        }
    } else {
        add!(b, "|-activate|{}|Substitute|[damage]", b.nm(t));
    }
    if b.m(m).is(mp::OHKO) {
        add!(b, "|-ohko");
    }
    if d != 0.0 {
        b.apply_recoil(d, id, p);
    }
    if let Some((x, y)) = b.md(id).drain {
        b.heal((d * x as f64 / y as f64).ceil(), p, t, Fx::of(Eff::cn(cn::DRAIN)));
    }
    b.run_event(ev::AFTER_SUB_DAMAGE, t, p, a.fx, Val::N(d));
    Val::ZERO
}
//= 2cbc489c condition:substitute.onEnd
pub fn substitute_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Substitute", b.nm(a.target));
    Val::U
}
//= 19e6e3ca condition:spikes.onSideStart
/// `d[0]`: layers.
pub fn spikes_start(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] = 1;
    side_line(b, a, "-sidestart", "Spikes")
}
//= 242ea350 condition:spikes.onSideRestart
pub fn spikes_restart(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] >= 3 {
        return Val::F;
    }
    b.stm().d[0] += 1;
    side_line(b, a, "-sidestart", "Spikes")
}
//= fbe7a6a2 condition:spikes.onEntryHazard
pub fn spikes_entry_hazard(b: &mut Battle, a: &Args) -> Val {
    if !b.is_grounded(a.target, false).truthy() || b.has_item(a.target, it::HEAVYDUTYBOOTS) {
        return Val::U;
    }
    let n = [0.0, 3.0, 4.0, 6.0][b.st().d[0] as usize];
    b.dmg(n * b.p(a.target).maxhp as f64 / 24.0);
    Val::U
}
//= e4c9916e condition:stealthrock.onSideStart
pub fn stealthrock_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "move: Stealth Rock")
}
//= 910274cc condition:stealthrock.onEntryHazard
pub fn stealthrock_entry_hazard(b: &mut Battle, a: &Args) -> Val {
    if b.has_item(a.target, it::HEAVYDUTYBOOTS) {
        return Val::U;
    }
    let m = b.new_move(mv::STEALTHROCK);
    let x = b.run_effectiveness(a.target, m).clamp(-6, 6);
    b.dmg(b.p(a.target).maxhp as f64 * 2f64.powi(x) / 8.0);
    Val::U
}
//= 82b32554 move:skillswap.onHit
pub fn skillswap_hit(b: &mut Battle, a: &Args) -> Val {
    b.skill_swap(a.source, a.target)
}

//= b3d6a326 move:splash.onTry
pub fn splash_try(b: &mut Battle, a: &Args) -> Val {
    if b.field.pseudo.get(cn::GRAVITY).is_some() {
        add!(b, "|cant|{}|move: Gravity|{}", b.nm(a.target), b.name(a.fx.e));
        return Val::Null;
    }
    Val::U
}
//= d8db0fea move:splash.onTryHit
//= 00791807 move:sketch.onHit
pub fn splash_try_hit(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-nothing");
    Val::U
}
//= 384d9b3e move:superfang.damageCallback
pub fn superfang_damage(b: &mut Battle, a: &Args) -> Val {
    Val::N(clamp(b.undynamaxed_hp(a.source) as f64 / 2.0, 1.0, f64::MAX))
}
//= bd3bfd35 move:skullbash.onTryMove
pub fn skullbash_try_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.end_charge(p, mv::SKULLBASH) {
        return Val::U;
    }
    add!(b, "|-prepare|{}|{}", b.nm(p), b.name(a.fx.e));
    b.boost(Boosts::of(&[(DEF, 1)]), p, p, a.fx, false, false);
    charge(b, a)
}
//= 66d9be5d move:solarbeam.onTryMove
pub fn solarbeam_try_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let id = b.m(a.fx.m).id;
    if b.end_charge(p, id) {
        return Val::U;
    }
    add!(b, "|-prepare|{}|{}", b.nm(p), b.name(a.fx.e));
    if matches!(b.weather_told(p), cn::SUNNYDAY | cn::DESOLATELAND) {
        b.attr_last_move("[still]");
        if b.log.is_some() {
            let line = format!("|-anim|{}|{}|{}", b.nm(p), b.name(a.fx.e), b.nm(a.source));
            b.add_move(line);
        }
        return Val::U;
    }
    charge(b, a)
}
//= 84be6361 move:spite.onHit
pub fn spite_hit_g3(b: &mut Battle, a: &Args) -> Val {
    let n = b.prng.range(2, 6) as u8;
    let id = b.p(a.target).last_move;
    if id != 0 && b.deduct_pp(a.target, id, n) != 0 {
        add!(b, "|-activate|{}|move: Spite|{}|{n}", b.nm(a.target), mv::NAMES[id as usize]);
        return Val::U;
    }
    Val::F
}
//= 25d33f0f move:sleeptalk.onHit
pub fn sleeptalk_hit_g2(b: &mut Battle, a: &Args) -> Val {
    let mut l = [0u16; 4];
    let mut n = 0;
    for s in b.p(a.target).slots() {
        if s.id != 0 && !b.md(s.id).flag(mf::NOSLEEPTALK | mf::CHARGE) {
            l[n] = s.id;
            n += 1;
        }
    }
    if n == 0 {
        return Val::F;
    }
    let id = l[b.prng.random(n as u32) as usize];
    b.use_move_id(id, a.target, None, Fx::NONE);
    Val::U
}
//= 6c38268b move:swagger.onTryHit
pub fn swagger_try_hit_g2(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).boosts[ATK] >= 6 || b.get_stat(a.target, ATK, false, true) == 999.0 {
        add!(b, "|-miss|{}", b.nm(a.source));
        return Val::Null;
    }
    Val::U
}
//= c85b9f86 condition:safeguard.durationCallback
pub fn safeguard_duration(b: &mut Battle, a: &Args) -> Val {
    if is_poke(a.source) && b.has_ability(a.source, ab::PERSISTENT) {
        add!(b, "|-activate|{}|ability: Persistent|[move] Safeguard", b.nm(a.source));
        return Val::N(7.0);
    }
    Val::N(5.0)
}
//= 9ff2c334 condition:safeguard.onSetStatus
/// `onSetStatus(status, target, source, effect)`
pub fn safeguard_set_status(b: &mut Battle, a: &Args) -> Val {
    let (t, p, e) = (a.target, a.source, a.fx.e);
    if a.fx.is_none() || p == NONE || e.slug() == "yawn" {
        return Val::U;
    }
    let is_move = b.is_move(a.fx);
    if is_move && a.fx.m != NOMV && b.m(a.fx.m).infiltrates && !b.is_ally(t, p) {
        return Val::U;
    }
    if t == p {
        return Val::U;
    }
    if e.slug() == "synchronize" || (is_move && !has_secondaries(b, a)) {
        add!(b, "|-activate|{}|move: Safeguard", b.nm(t));
    }
    Val::Null
}
//= d73f78b2 condition:safeguard.onTryAddVolatile
pub fn safeguard_try_add_volatile(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    if a.fx.is_none() || p == NONE {
        return Val::U;
    }
    let is_move = b.is_move(a.fx);
    if is_move && a.fx.m != NOMV && b.m(a.fx.m).infiltrates && !b.is_ally(t, p) {
        return Val::U;
    }
    if (a.relay == Val::E(Eff::cn(cn::CONFUSION)) || a.relay == Val::E(Eff::cn(cn::YAWN))) && t != p {
        if is_move && !has_secondaries(b, a) {
            add!(b, "|-activate|{}|move: Safeguard", b.nm(t));
        }
        return Val::Null;
    }
    Val::U
}
//= 30f54fe5 condition:safeguard.onSideStart
pub fn safeguard_side_start(b: &mut Battle, a: &Args) -> Val {
    let long = is_poke(a.source) && b.has_ability(a.source, ab::PERSISTENT);
    side_line(b, a, "-sidestart", if long { "Safeguard|[persistent]" } else { "Safeguard" })
}
//= 539a9701 condition:safeguard.onSideEnd
pub fn safeguard_side_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "Safeguard")
}
//= 60028a60 condition:substitute.onTryPrimaryHit
pub fn substitute_try_primary_hit_g2(b: &mut Battle, a: &Args) -> Val {
    let (t, p, m) = (a.target, a.source, a.fx.m);
    let k = *b.m(m);
    let d = b.md(k.id);
    if k.is(mp::STALLING_MOVE) {
        add!(b, "|-fail|{}", b.nm(p));
        return Val::Null;
    }
    if t == p {
        return Val::U;
    }
    if k.id == mv::TWINEEDLE {
        if let Some(s) = b.mm(m).secs.as_mut() {
            s.retain(|x| !std::ptr::eq(x, crate::handlers::items::k::kings_rock_g2()));
        }
    }
    if d.drain.is_some() {
        add!(b, "|-miss|{}", b.nm(p));
        b.hint("In Gen 2, draining moves always miss against Substitute.", false, NONE);
        return Val::Null;
    }
    if k.cat == Cat::Status {
        if k.id == mv::SWAGGER {
            b.mm(m).main.volatile = 0;
        }
        let v = b.m(m).main;
        if v.status != 0
            || (!v.boosts.is_empty() && k.id != mv::SWAGGER)
            || v.volatile == cn::CONFUSION
            || matches!(k.id, mv::LEECHSEED | mv::LOCKON | mv::MINDREADER | mv::NIGHTMARE | mv::PAINSPLIT | mv::SKETCH)
        {
            add!(b, "|-activate|{}|Substitute|[block] {}", b.nm(t), b.name(a.fx.e));
            return Val::Null;
        }
        return Val::U;
    }
    let x = b.get_damage(p, t, m, false);
    if !x.truthy() {
        return Val::Null;
    }
    let hp = b.vol(t, cn::SUBSTITUTE).map_or(0, |s| s.d[0]);
    let x = x.n0().min(hp as f64);
    if let Some(s) = b.vol_mut(t, cn::SUBSTITUTE) {
        s.d[0] -= x as i16;
    }
    b.pm(p).last_damage = x as i32;
    if hp as f64 <= x {
        b.remove_volatile(t, cn::SUBSTITUTE);
    } else {
        add!(b, "|-activate|{}|Substitute|[damage]", b.nm(t));
    }
    if d.recoil.is_some() {
        b.damage(1.0, p, t, Fx::of(Eff::cn(cn::RECOIL)));
    }
    b.run_event(ev::AFTER_SUB_DAMAGE, t, p, a.fx, Val::N(x));
    Val::ZERO
}
//= 23badcd3 move:substitute.onTryHit
pub fn substitute_try_hit_g1(b: &mut Battle, a: &Args) -> Val {
    let k = *b.p(a.target);
    if b.has_vol(a.target, cn::SUBSTITUTE) {
        add!(b, "|-fail|{}|move: Substitute", b.nm(a.target));
        return Val::Null;
    }
    if (k.hp as f64) < k.maxhp as f64 / 4.0 {
        add!(b, "|-fail|{}|move: Substitute|[weak]", b.nm(a.target));
        return Val::Null;
    }
    Val::U
}
//= 544b778f move:substitute.onHit
pub fn substitute_hit_g1(b: &mut Battle, a: &Args) -> Val {
    let max = b.p(a.target).maxhp;
    if max > 3 {
        b.direct_damage(max as f64 / 4.0, a.target, a.target, Fx::NONE);
    }
    Val::U
}
//= 0894923e condition:substitute.onStart
pub fn substitute_start_g1(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    add!(b, "|-start|{}|Substitute", b.nm(p));
    b.stm().d[0] = (b.p(p).maxhp / 4) as i16 + 1;
    if let Some(by) = b.vol(p, cn::PARTIALLYTRAPPED).map(|s| s.source_effect) {
        add!(b, "|-end|{}|{}|[partiallytrapped]|[silent]", b.nm(p), b.name(by));
        b.delete_vol(p, cn::PARTIALLYTRAPPED);
    }
    Val::U
}
//= ac6869b5 condition:substitute.onTryHit
pub fn substitute_try_hit_condition_g1(b: &mut Battle, a: &Args) -> Val {
    let (t, p, m) = (a.target, a.source, a.fx.m);
    let k = *b.m(m);
    let d = b.md(k.id);
    if k.cat == Cat::Status {
        let v = k.main;
        let blocked = matches!(v.status, cn::PSN | cn::TOX)
            || (!v.boosts.is_empty() && t != p)
            || v.volatile == cn::CONFUSION
            || matches!(k.id, mv::LOCKON | mv::MEANLOOK | mv::MINDREADER | mv::NIGHTMARE);
        return if blocked { Val::F } else { Val::U };
    }
    if k.main.volatile != 0 && t == p {
        return Val::U;
    }
    let x = if k.hit > 1 { Val::N(b.last_damage as f64) } else { b.get_damage(p, t, m, false) };
    if !x.hit() {
        return Val::Null;
    }
    let x = x.n0();
    b.last_damage = x as i32;
    let left = b.vol_mut(t, cn::SUBSTITUTE).map_or(0, |s| {
        s.d[0] -= x.min(s.d[0] as f64) as i16;
        s.d[0]
    });
    if left <= 0 {
        b.remove_volatile(t, cn::SUBSTITUTE);
        b.pm(t).sub_fainted = true;
    } else {
        add!(b, "|-activate|{}|Substitute|[damage]", b.nm(t));
        if x != 0.0 {
            b.apply_recoil(x, k.id, p);
        }
        if let Some((n, of)) = d.drain {
            let n = clamp(x * n as f64 / of as f64, 1.0, f64::MAX);
            b.last_damage = n as i32;
            b.heal(n, p, t, Fx::of(Eff::cn(cn::DRAIN)));
        }
        if let [s] = &d.secs[..] {
            let odds = (s.chance as f64 * 256.0 / 100.0).ceil() - 1.0;
            if s.volatile == cn::CONFUSION && (s.chance == 0 || b.random_chance(odds, 256)) {
                b.add_volatile(t, cn::CONFUSION, p, a.fx);
                b.hint("In Gen 1, moves that inflict confusion as a secondary effect can confuse targets with a Substitute, as long as the move does not break the Substitute.", false, NONE);
            }
        }
    }
    b.run_event(ev::AFTER_SUB_DAMAGE, t, p, a.fx, Val::N(x));
    // Showdown rewrites the last entry of `attackedBy`; no gen 1 effect reads it.
    b.got_attacked(t, k.id, Val::N(x), p);
    Val::ZERO
}
//= c3963284 move:splinteredstormshards.onHit
//= 608408fa move:splinteredstormshards.onAfterSubDamage
pub fn clear_terrain_hit(b: &mut Battle, _: &Args) -> Val {
    b.clear_terrain();
    Val::U
}

// ---- Sky Drop ----

//= 81ee6fda move:skydrop.onModifyMove
pub fn skydrop_modify_move(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::SKYDROP) {
        let k = b.mm(a.fx.m);
        k.acc = None;
        k.flags &= !mf::CONTACT;
    }
    Val::U
}
//= 784686bf move:skydrop.onMoveFail
/// The state of a move's own event is empty, so Showdown's `target === this.effectState.target` never holds and its
/// `[interrupt]` line never shows.
pub fn skydrop_move_fail(b: &mut Battle, a: &Args) -> Val {
    let p = a.source;
    if b.vol(p, cn::TWOTURNMOVE).is_some_and(|s| s.duration == 1) {
        b.remove_volatile(p, cn::SKYDROP);
        b.remove_volatile(p, cn::TWOTURNMOVE);
    }
    Val::U
}
//= 457882d7 move:skydrop.onTry
/// `onTry(source, target)`
pub fn skydrop_try(b: &mut Battle, a: &Args) -> Val {
    Val::b(!b.p(a.source).fainted)
}
//= 62167c11 move:skydrop.onTryHit
pub fn skydrop_try_hit(b: &mut Battle, a: &Args) -> Val {
    skydrop_lift(b, a, false)
}
//= 143c7fdb move:skydrop.onTryHit
pub fn skydrop_try_hit_g5(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).fainted { Val::F } else { skydrop_lift(b, a, true) }
}
fn skydrop_lift(b: &mut Battle, a: &Args, gen5: bool) -> Val {
    let (t, p) = (a.target, a.source);
    if b.remove_volatile(p, cn::SKYDROP) {
        let Some(held) = b.vol(p, cn::TWOTURNMOVE).map(|s| s.source) else {
            b.stop("not ported: move:skydrop.onTryHit, without twoturnmove (Showdown throws)");
            return Val::F;
        };
        if t != held {
            return Val::F;
        }
        if b.has_type(t, ty::FLYING) {
            add!(b, "|-immune|{}", b.nm(t));
            if gen5 {
                add!(b, "|-end|{}|Sky Drop", b.nm(t));
            }
            return Val::Null;
        }
        return Val::U;
    }
    if b.has_vol(t, cn::SUBSTITUTE) || b.is_ally(t, p) {
        return Val::F;
    }
    if !gen5 && b.get_weight(t) >= 2000.0 {
        add!(b, "|-fail|{}|move: Sky Drop|[heavy]", b.nm(t));
        return Val::Null;
    }
    add!(b, "|-prepare|{}|{}|{}", b.nm(p), b.name(a.fx.e), b.nm(t));
    b.add_volatile(p, cn::TWOTURNMOVE, t, Fx::NONE);
    Val::Null
}
//= 9b7ac596 move:skydrop.onHit
pub fn skydrop_hit(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).hp != 0 {
        add!(b, "|-end|{}|Sky Drop", b.nm(a.target));
    }
    Val::U
}
/// `target` is the attacker or the Pokemon it carries, and this is not the attacker's own hit on that Pokemon.
/// `effectState.target` is the attacker, `effectState.source` the one it carries.
fn skydrop_shields(b: &Battle, target: P, source: P) -> bool {
    let s = b.st();
    (target == s.target || target == s.source) && !(source == s.target && target == s.source)
}
//= ca0ac272 condition:skydrop.onAnyDragOut
pub fn skydrop_drag_out(b: &mut Battle, a: &Args) -> Val {
    let s = b.st();
    if a.target == s.target || a.target == s.source { Val::F } else { Val::U }
}
//= 1e635690 condition:skydrop.onFoeTrapPokemon
pub fn skydrop_trap(b: &mut Battle, a: &Args) -> Val {
    if a.target == b.st().source {
        b.pm(a.target).trapped = TRAPPED;
    }
    Val::U
}
//= 66568fb9 condition:skydrop.onFoeBeforeMove
pub fn skydrop_before_move(b: &mut Battle, a: &Args) -> Val {
    if a.target != b.st().source {
        return Val::U;
    }
    let k = b.pm(a.target);
    k.active_move_actions = k.active_move_actions.wrapping_sub(1);
    Val::Null
}
//= 705d942e condition:skydrop.onRedirectTarget
/// `onRedirectTarget(target, source, source2)`: `a.target` is the user.
pub fn skydrop_redirect(b: &mut Battle, a: &Args) -> Val {
    let s = b.st();
    if a.target != s.target || b.p(s.source).fainted { Val::U } else { Val::P(s.source) }
}
//= b38f3768 condition:skydrop.onAnyInvulnerability
pub fn skydrop_invulnerability(b: &mut Battle, a: &Args) -> Val {
    if skydrop_shields(b, a.target, a.source) { super::b::fly_invulnerability(b, a) } else { Val::U }
}
//= 8498ffff condition:skydrop.onAnyBasePower
/// Showdown names the arguments `(basePower, target, source, move)`, but the event's target is the attacker.
pub fn skydrop_base_power(b: &mut Battle, a: &Args) -> Val {
    if skydrop_shields(b, a.target, a.source) && matches!(b.m(a.fx.m).id, mv::GUST | mv::TWISTER) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 3d7f7d90 condition:skydrop.onFaint
pub fn skydrop_faint(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::SKYDROP) {
        if let Some(t) = b.vol(a.target, cn::TWOTURNMOVE).map(|s| s.source).filter(|&t| is_poke(t)) {
            add!(b, "|-end|{}|Sky Drop|[interrupt]", b.nm(t));
        }
    }
    Val::U
}

// ---- Secret Power ----

//= f5cc707b move:secretpower.onModifyMove
pub fn secretpower_modify_move(b: &mut Battle, a: &Args) -> Val {
    use std::sync::LazyLock;
    static PAR: LazyLock<HitFx> = LazyLock::new(|| HitFx { status: cn::PAR, chance: 30, ..Default::default() });
    static SLP: LazyLock<HitFx> = LazyLock::new(|| HitFx { status: cn::SLP, chance: 30, ..Default::default() });
    static SPA1: LazyLock<HitFx> = LazyLock::new(|| HitFx { boosts: Boosts::of(&[(SPA, -1)]), chance: 30, ..Default::default() });
    static SPE1: LazyLock<HitFx> = LazyLock::new(|| HitFx { boosts: Boosts::of(&[(SPE, -1)]), chance: 30, ..Default::default() });
    if b.is_terrain(0) {
        return Val::U;
    }
    let mut l = Secs::default();
    for (id, fx) in [(cn::ELECTRICTERRAIN, &PAR), (cn::GRASSYTERRAIN, &SLP), (cn::MISTYTERRAIN, &SPA1), (cn::PSYCHICTERRAIN, &SPE1)] {
        if b.is_terrain(id) {
            l.push(fx, 30);
            break;
        }
    }
    b.mm(a.fx.m).secs = Some(l);
    Val::U
}

// ---- Stockpile, Spit Up, Swallow ----

fn stockpiled(b: &Battle, p: P) -> i16 {
    b.vol(p, cn::STOCKPILE).map_or(0, |s| s.d[0])
}
//= e5c93ce3 move:stockpile.onTry
pub fn stockpile_try(b: &mut Battle, a: &Args) -> Val {
    if stockpiled(b, a.target) >= 3 { Val::F } else { Val::U }
}
/// One more layer; false at 3. `d[0]`: layers. `d[1]`, `d[2]`: Defense and Special Defense stages to take back, from gen 7 on.
fn stockpile_layer(b: &mut Battle, a: &Args) -> bool {
    if b.st().d[0] >= 3 {
        return false;
    }
    b.stm().d[0] += 1;
    add!(b, "|-start|{}|stockpile{}", b.nm(a.target), b.st().d[0]);
    true
}
fn stockpile_boost(b: &mut Battle, a: &Args, n: (i8, i8)) {
    b.boost(Boosts::of(&[(DEF, n.0), (SPD, n.1)]), a.target, a.target, Fx::NONE, false, false);
}
//= 9cff5c02 condition:stockpile.onStart
//= 16c172b5 condition:stockpile.onRestart
pub fn stockpile_start(b: &mut Battle, a: &Args) -> Val {
    if !stockpile_layer(b, a) {
        return Val::F;
    }
    let was = b.p(a.target).boosts;
    stockpile_boost(b, a, (1, 1));
    let now = b.p(a.target).boosts;
    for (i, s) in [(1, DEF), (2, SPD)] {
        if was[s] != now[s] {
            b.stm().d[i] -= 1;
        }
    }
    Val::U
}
//= 4040dd82 condition:stockpile.onEnd
pub fn stockpile_end(b: &mut Battle, a: &Args) -> Val {
    let d = b.st().d;
    if d[1] != 0 || d[2] != 0 {
        let mut x = Boosts::EMPTY;
        for (i, s) in [(1, DEF), (2, SPD)] {
            if d[i] != 0 {
                x.set(s, d[i] as i8);
            }
        }
        b.boost(x, a.target, a.target, Fx::NONE, false, false);
    }
    add!(b, "|-end|{}|Stockpile", b.nm(a.target));
    if d[1] != -d[0] || d[2] != -d[0] {
        b.hint("In Gen 7, Stockpile keeps track of how many times it successfully altered each stat individually.", false, NONE);
    }
    Val::U
}
//= c10fe98d condition:stockpile.onStart
//= f6ccf298 condition:stockpile.onRestart
pub fn stockpile_start_g6(b: &mut Battle, a: &Args) -> Val {
    if !stockpile_layer(b, a) {
        return Val::F;
    }
    stockpile_boost(b, a, (1, 1));
    Val::U
}
//= cc2d73ab condition:stockpile.onEnd
pub fn stockpile_end_g6(b: &mut Battle, a: &Args) -> Val {
    let n = -b.st().d[0] as i8;
    b.stm().d[0] = 0;
    stockpile_boost(b, a, (n, n));
    add!(b, "|-end|{}|Stockpile", b.nm(a.target));
    Val::U
}
//= 863fa8fa condition:stockpile.onStart
//= 2a4db392 condition:stockpile.onRestart
pub fn stockpile_start_g3(b: &mut Battle, a: &Args) -> Val {
    if stockpile_layer(b, a) { Val::U } else { Val::F }
}
//= 48976e49 condition:stockpile.onEnd
pub fn stockpile_end_g3(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] = 0;
    add!(b, "|-end|{}|Stockpile", b.nm(a.target));
    Val::U
}
//= 9ae5924d move:spitup.basePowerCallback
pub fn spitup_base_power(b: &mut Battle, a: &Args) -> Val {
    let n = stockpiled(b, a.target);
    if n == 0 { Val::F } else { Val::N(n as f64 * 100.0) }
}
//= 98abb105 move:spitup.onTry
pub fn spitup_try(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.has_vol(a.target, cn::STOCKPILE))
}
//= 2b34a787 move:spitup.onAfterMove
pub fn spitup_after_move(b: &mut Battle, a: &Args) -> Val {
    b.remove_volatile(a.target, cn::STOCKPILE);
    Val::U
}
//= c1c0ade7 move:swallow.onTry
pub fn swallow_try(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).source_effect.slug() == "snatch" { Val::U } else { spitup_try(b, a) }
}
//= 5bdeef41 move:swallow.onHit
pub fn swallow_hit(b: &mut Battle, a: &Args) -> Val {
    if swallow_heals(b, a) { Val::T } else { Val::NotFail }
}
//= b80228d0 move:swallow.onHit
pub fn swallow_hit_g7(b: &mut Battle, a: &Args) -> Val {
    if swallow_heals(b, a) { Val::T } else { Val::Null }
}
fn swallow_heals(b: &mut Battle, a: &Args) -> bool {
    let p = a.target;
    let part = [0.25, 0.25, 0.5, 1.0][stockpiled(b, p) as usize];
    let done = b.heal_t(modify(b.p(p).maxhp as f64, part)).truthy();
    if !done {
        add!(b, "|-fail|{}|heal", b.nm(p));
    }
    b.remove_volatile(p, cn::STOCKPILE);
    done
}

// ---- Shell Side Arm, Shell Trap, Spiky Shield, Spotlight, Snatch, Sticky Web, Smack Down ----

//= b472e8d3 move:shellsidearm.onPrepareHit
pub fn shellsidearm_prepare(b: &mut Battle, a: &Args) -> Val {
    if !b.is_ally(a.source, a.target) {
        b.attr_last_move(match b.mc(a) {
            Cat::Physical => "[anim] Shell Side Arm Physical",
            _ => "[anim] Shell Side Arm Special",
        });
    }
    Val::U
}
//= 93b14073 move:shellsidearm.onModifyMove
/// `onModifyMove(move, pokemon, target)`
pub fn shellsidearm_modify_move(b: &mut Battle, a: &Args) -> Val {
    let (p, t) = (a.target, a.source);
    if !is_poke(t) {
        return Val::U;
    }
    let atk = b.get_stat(p, ATK, false, true);
    let spa = b.get_stat(p, SPA, false, true);
    let def = b.get_stat(t, DEF, false, true);
    let spd = b.get_stat(t, SPD, false, true);
    let n = (2.0 * b.p(p).level as f64 / 5.0 + 2.0).floor() * 90.0;
    let physical = ((n * atk).floor() / def).floor() / 50.0;
    let special = ((n * spa).floor() / spd).floor() / 50.0;
    let (physical, special) = (physical.floor(), special.floor());
    if physical > special || (physical == special && b.random_chance(1.0, 2)) {
        let k = b.mm(a.fx.m);
        k.cat = Cat::Physical;
        k.flags |= mf::CONTACT;
    }
    Val::U
}
//= 3424aa74 move:shellsidearm.onHit
//= 4eccfb66 move:shellsidearm.onAfterSubDamage
pub fn shellsidearm_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.is_ally(a.source, a.target) {
        let physical = b.mc(a) == Cat::Physical;
        b.hint(if physical { "Physical Shell Side Arm" } else { "Special Shell Side Arm" }, false, NONE);
    }
    Val::U
}
//= 4654ec75 move:shelltrap.priorityChargeCallback
pub fn shelltrap_priority_charge(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::SHELLTRAP, NONE, Fx::NONE);
    Val::U
}
//= 58d6c615 move:shelltrap.onTryMove
pub fn shelltrap_try_move(b: &mut Battle, a: &Args) -> Val {
    if b.vol(a.target, cn::SHELLTRAP).is_some_and(|s| s.d[0] != 0) {
        return Val::U;
    }
    b.attr_last_move("[still]");
    add!(b, "|cant|{}|Shell Trap|Shell Trap", b.nm(a.target));
    Val::Null
}
//= 724d47e9 condition:shelltrap.onStart
/// `d[0]`: `gotHit`.
pub fn shelltrap_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Shell Trap", b.nm(a.target));
    Val::U
}
//= b4e3f879 condition:shelltrap.onHit
pub fn shelltrap_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.is_ally(a.target, a.source) && b.mc(a) == Cat::Physical {
        b.stm().d[0] = 1;
        if let Some(i) = b.will_move(a.target) {
            // `queue.prioritizeAction(action)`
            let mut x = b.queue.remove(i);
            x.source_effect = Eff::NONE;
            x.order = 3;
            b.queue.insert(0, x);
        }
    }
    Val::U
}
fn spikes_hurt(b: &mut Battle, a: &Args) {
    if b.makes_contact(a.fx.m, a.source) {
        b.damage(b.base_maxhp(a.source) / 8.0, a.source, a.target, Fx::NONE);
    }
}
//= b04b6a50 condition:spikyshield.onTryHit
pub fn spikyshield_try_hit(b: &mut Battle, a: &Args) -> Val {
    let r = super::p::protect_try_hit(b, a);
    if r == Val::NotFail {
        spikes_hurt(b, a);
    }
    r
}
//= 37c1d5be condition:spikyshield.onHit
pub fn spikyshield_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).z_or_max {
        spikes_hurt(b, a);
    }
    Val::U
}
//= 1a70a5e5 move:spotlight.onTryHit
pub fn spotlight_try_hit(b: &mut Battle, _: &Args) -> Val {
    if b.per_half == 1 { Val::F } else { Val::U }
}
//= 5bcafa3d condition:spotlight.onStart
pub fn spotlight_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Spotlight", b.nm(a.target));
    Val::U
}
//= 50e57a2b condition:spotlight.onFoeRedirectTarget
/// `onFoeRedirectTarget(target, source, source2, move)`: `a.target` is the user.
pub fn spotlight_redirect(b: &mut Battle, a: &Args) -> Val {
    let me = b.st().target;
    if b.valid_target_loc(b.loc_of(a.target, me), a.target, b.m(a.fx.m).tg) { Val::P(me) } else { Val::U }
}
//= c7c8641b condition:snatch.onStart
pub fn snatch_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|Snatch", b.nm(a.target));
    Val::U
}
/// Takes the move: the snatcher, or `None` when it stays with its user.
fn snatch(b: &mut Battle, a: &Args) -> Option<P> {
    let by = b.st().source;
    if b.is_sky_dropped(by) || a.fx.m == NOMV {
        return None;
    }
    let k = b.m(a.fx.m);
    if k.is(mp::IS_Z | mp::IS_MAX) || !k.flag(mf::SNATCH) || (b.gen_ >= 5 && k.source_effect.slug() == "snatch") {
        return None;
    }
    b.remove_volatile(by, cn::SNATCH);
    add!(b, "|-activate|{}|move: Snatch|[of] {}", b.nm(by), b.nm(a.target));
    Some(by)
}
//= cc250f60 condition:snatch.onAnyPrepareHit
/// `onAnyPrepareHit(source, target, move)`: `a.target` is the user.
pub fn snatch_prepare(b: &mut Battle, a: &Args) -> Val {
    let id = a.fx.e.id();
    let Some(by) = snatch(b, a) else { return Val::U };
    b.use_move_id(id, by, None, Fx::NONE);
    Val::Null
}
//= 20d3edc7 condition:snatch.onAnyPrepareHit
pub fn snatch_prepare_g4(b: &mut Battle, a: &Args) -> Val {
    let id = a.fx.e.id();
    let own = b.st().source_effect;
    let Some(by) = snatch(b, a) else { return Val::U };
    let extra = b.run_event(ev::DEDUCT_PP, a.target, by, Fx::of(own), Val::U).n0();
    if extra > 0.0 {
        b.deduct_pp(by, own.id(), extra as u8);
    }
    b.use_move_id(id, by, None, Fx::NONE);
    Val::Null
}
//= 86bbbbbd condition:stickyweb.onSideStart
pub fn stickyweb_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "move: Sticky Web")
}
//= 2d3cc43f condition:stickyweb.onSwitchIn
pub fn stickyweb_switch_in(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if !b.is_grounded(p, false).truthy() || b.has_item(p, it::HEAVYDUTYBOOTS) {
        return Val::U;
    }
    add!(b, "|-activate|{}|move: Sticky Web", b.nm(p));
    let by = b.st().source;
    let m = b.new_move(mv::STICKYWEB);
    b.boost(Boosts::of(&[(SPE, -1)]), p, by, b.mfx(m), false, false);
    Val::U
}
/// `pokemon.removeVolatile('fly') || pokemon.removeVolatile('bounce')`, and the move is off.
fn knocked_down(b: &mut Battle, p: P) -> bool {
    let down = b.remove_volatile(p, cn::FLY) || b.remove_volatile(p, cn::BOUNCE);
    if down {
        b.cancel_move(p);
        b.remove_volatile(p, cn::TWOTURNMOVE);
    }
    down
}
//= 9b0531ae condition:smackdown.onStart
pub fn smackdown_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let mut applies = b.has_type(p, ty::FLYING) || b.has_ability(p, ab::LEVITATE) || b.has_ability(p, ab::EELEVATE);
    if b.has_item(p, it::IRONBALL) || b.has_vol(p, cn::INGRAIN) || b.field.pseudo.get(cn::GRAVITY).is_some() {
        applies = false;
    }
    applies |= knocked_down(b, p);
    for v in [cn::MAGNETRISE, cn::TELEKINESIS] {
        if b.has_vol(p, v) {
            applies = true;
            b.delete_vol(p, v);
        }
    }
    if !applies {
        return Val::F;
    }
    add!(b, "|-start|{}|Smack Down", b.nm(p));
    Val::U
}
//= d7247260 condition:smackdown.onRestart
pub fn smackdown_restart(b: &mut Battle, a: &Args) -> Val {
    if knocked_down(b, a.target) {
        add!(b, "|-start|{}|Smack Down", b.nm(a.target));
    }
    Val::U
}

// ---- the others ----

//= 816f91ae move:sappyseed.onHit
pub fn sappyseed_hit(b: &mut Battle, a: &Args) -> Val {
    if b.has_type(a.target, ty::GRASS) {
        return Val::Null;
    }
    b.add_volatile(a.target, cn::LEECHSEED, a.source, Fx::NONE);
    Val::U
}
/// The heal of Shore Up: `fail` is what it returns when there is nothing to heal.
fn shoreup(b: &mut Battle, a: &Args, fail: Val) -> Val {
    let part = if b.effective_weather() == cn::SANDSTORM { 0.667 } else { 0.5 };
    if b.heal_t(modify(b.p(a.target).maxhp as f64, part)).truthy() {
        return Val::T;
    }
    add!(b, "|-fail|{}|heal", b.nm(a.target));
    fail
}
//= a4608800 move:shoreup.onHit
pub fn shoreup_hit(b: &mut Battle, a: &Args) -> Val {
    shoreup(b, a, Val::NotFail)
}
//= 843616d4 move:shoreup.onHit
pub fn shoreup_hit_g7(b: &mut Battle, a: &Args) -> Val {
    shoreup(b, a, Val::Null)
}
//= 9def1f93 move:simplebeam.onTryHit
pub fn simplebeam_try_hit(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target).ability;
    let fixed = b.dex.abilities[k as usize].flags & crate::ids::af::CANTSUPPRESS != 0;
    if fixed || k == ab::SIMPLE || k == ab::TRUANT { Val::F } else { Val::U }
}
//= 1a5e777d move:simplebeam.onHit
pub fn simplebeam_hit(b: &mut Battle, a: &Args) -> Val {
    let old = b.set_ability(a.target, ab::SIMPLE, NONE, Fx::NONE, false, false);
    if old.truthy() { Val::U } else { old }
}
/// `moveSlots[i] = baseMoveSlots[i] = sketchedMove`
fn learn_for_good(b: &mut Battle, p: P, i: usize, id: u16, tg: Option<crate::dex::Tg>) {
    // Gens 3 and 4 count the slot's PP Ups, and Sketch takes none.
    let pp = b.md(id).pp;
    let new = MoveSlot { id, pp, maxpp: pp, tg, ..Default::default() };
    let k = b.pm(p);
    k.base_slots[i] = new;
    k.sketched |= 1 << i;
    k.slots_mut()[i] = new;
}
//= 9666b611 move:sketch.onHit
pub fn sketch_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    let id = b.p(t).last_move;
    if b.p(p).transformed || id == 0 || b.p(p).has_move(id) {
        return Val::F;
    }
    let d = b.md(id);
    if d.flag(mf::NOSKETCH) || b.p(t).last_move_z || d.is(mp::IS_MAX) {
        return Val::F;
    }
    let Some(i) = b.p(p).slots().iter().position(|s| s.id == mv::SKETCH) else { return Val::F };
    learn_for_good(b, p, i, id, Some(b.p(t).last_move_tg));
    add!(b, "|-activate|{}|move: Sketch|{}", b.nm(p), b.name(Eff::mv(id)));
    Val::U
}
//= f9e18539 move:sketch.onHit
pub fn sketch_hit_g4(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    let id = b.p(t).last_move;
    if b.p(p).transformed || id == 0 || b.has_vol(t, cn::SUBSTITUTE) || b.md(id).flag(mf::NOSKETCH) || b.p(p).has_move(id) {
        return Val::F;
    }
    let Some(i) = b.p(p).slots().iter().position(|s| s.id == mv::SKETCH) else { return Val::F };
    learn_for_good(b, p, i, id, None);
    add!(b, "|-activate|{}|move: Mimic|{}", b.nm(p), b.name(Eff::mv(id)));
    Val::U
}
//= 5513018b move:sleeptalk.onHit
pub fn sleeptalk_hit_g3(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let mut l = [(0u16, 0u8); 4];
    let mut n = 0;
    for s in b.p(p).slots() {
        if s.id != 0 && !b.md(s.id).flag(mf::NOSLEEPTALK | mf::CHARGE) {
            l[n] = (s.id, s.pp);
            n += 1;
        }
    }
    if n == 0 {
        return Val::F;
    }
    let (id, pp) = l[b.prng.random(n as u32) as usize];
    if pp == 0 {
        add!(b, "|cant|{}|nopp|{}", b.nm(p), Eff::mv(id).slug());
    } else {
        b.use_move_id(id, p, None, Fx::NONE);
    }
    Val::U
}
//= 6a8f1df2 move:smellingsalts.basePowerCallback
pub fn smellingsalts_base_power(b: &mut Battle, a: &Args) -> Val {
    let bp = b.m(a.fx.m).bp as f64;
    Val::N(if b.p(a.source).status == cn::PAR { bp * 2.0 } else { bp })
}
//= 62d0d1e7 move:smellingsalts.onHit
pub fn smellingsalts_hit(b: &mut Battle, a: &Args) -> Val {
    cure_if(b, a, cn::PAR)
}
/// `setType('Water')` and its line.
fn soak(b: &mut Battle, t: P) -> Val {
    if !b.set_type(t, Types::of(&[ty::WATER]), false) {
        add!(b, "|-fail|{}", b.nm(t));
        return Val::Null;
    }
    add!(b, "|-start|{}|typechange|Water", b.nm(t));
    Val::U
}
//= 25daa1f9 move:soak.onHit
pub fn soak_hit(b: &mut Battle, a: &Args) -> Val {
    if b.types(a.target).list() == [ty::WATER] {
        add!(b, "|-fail|{}", b.nm(a.target));
        return Val::Null;
    }
    soak(b, a.target)
}
//= 3e7f7e62 move:soak.onHit
pub fn soak_hit_g5(b: &mut Battle, a: &Args) -> Val {
    soak(b, a.target)
}
//= fa25e0df move:solarbeam.onBasePower
pub fn solarbeam_base_power(b: &mut Battle, a: &Args) -> Val {
    let weak = matches!(b.weather_of(a.target), cn::RAINDANCE | cn::PRIMORDIALSEA | cn::SANDSTORM | cn::HAIL | cn::SNOWSCAPE);
    if weak { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= cd789a56 move:sparklingaria.onAfterMove
/// `onAfterMove(source, target, move)`
pub fn sparklingaria_after_move(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = b.m(a.fx.m);
    let (hit, sheer) = (k.hit_targets, k.sheer_force);
    if b.p(p).fainted || hit.n == 0 || sheer {
        for t in b.all_active(false) {
            b.delete_vol(t, cn::SPARKLINGARIA);
        }
        return Val::U;
    }
    let n = hit.n;
    for t in hit {
        if t != p && b.p(t).is_active && (b.remove_volatile(t, cn::SPARKLINGARIA) || n > 1) && b.p(t).status == cn::BRN {
            b.cure_status(t, false);
        }
    }
    Val::U
}
//= 6a4a6841 move:sparklyswirl.self.onHit
/// `onHit(pokemon, source, move)`
pub fn sparklyswirl_self_hit(b: &mut Battle, a: &Args) -> Val {
    let p = a.source;
    add!(b, "|-activate|{}|move: Aromatherapy", b.nm(p));
    for t in b.party(b.p(p).side) {
        if t == p || !b.has_vol(t, cn::SUBSTITUTE) || b.m(a.fx.m).infiltrates {
            b.cure_status(t, false);
        }
    }
    Val::U
}
//= 9d0eac8b move:speedswap.onHit
pub fn speedswap_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    let (x, y) = (b.p(t).stored[SPE], b.p(p).stored[SPE]);
    b.pm(t).stored[SPE] = y;
    b.pm(p).stored[SPE] = x;
    add!(b, "|-activate|{}|move: Speed Swap|[of] {}", b.nm(p), b.nm(t));
    Val::U
}
//= aed1432c move:spite.onHit
pub fn spite_hit(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    let mut id = k.last_move;
    if id == 0 || k.last_move_z {
        return Val::F;
    }
    if b.md(id).is(mp::IS_MAX) && k.last_move_base != 0 {
        id = k.last_move_base;
    }
    let n = b.deduct_pp(a.target, id, 4);
    if n == 0 {
        return Val::F;
    }
    add!(b, "|-activate|{}|move: Spite|{}|{n}", b.nm(a.target), b.name(Eff::mv(id)));
    Val::U
}
//= 44503979 move:steelbeam.onMoveFail
pub fn steelbeam_move_fail(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).multihit == Multihit::None {
        let p = a.source;
        b.damage((b.p(p).maxhp as f64 / 2.0 + 0.5).floor(), p, p, Fx::of(Eff::cn(cn::STEELBEAM)));
    }
    Val::U
}
//= 1f9cea37 move:steelroller.onTry
pub fn steelroller_try(b: &mut Battle, _: &Args) -> Val {
    Val::b(!b.is_terrain(0))
}
//= fed120a1 move:stompingtantrum.basePowerCallback
pub fn stompingtantrum_base_power(b: &mut Battle, a: &Args) -> Val {
    let bp = b.m(a.fx.m).bp as f64;
    Val::N(if b.p(a.target).move_last_turn_result == Tri::F { bp * 2.0 } else { bp })
}
//= 7df188f1 move:strengthsap.onHit
pub fn strengthsap_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    if b.p(t).boosts[ATK] == -6 {
        return Val::F;
    }
    let atk = b.get_stat(t, ATK, false, true);
    let lowered = b.boost(Boosts::of(&[(ATK, -1)]), t, p, Fx::NONE, false, true);
    let healed = b.heal(atk, p, t, Fx::NONE);
    Val::b(healed.truthy() || lowered.truthy())
}
fn holds_berry(b: &Battle, p: P) -> bool {
    b.dex.items[b.p(p).item as usize].is_berry
}
//= d46538ad move:stuffcheeks.onDisableMove
pub fn stuffcheeks_disable(b: &mut Battle, a: &Args) -> Val {
    if !holds_berry(b, a.target) {
        b.disable_move(a.target, mv::STUFFCHEEKS, false, Fx::NONE);
    }
    Val::U
}
//= a10f4c7e move:stuffcheeks.onTry
pub fn stuffcheeks_try(b: &mut Battle, a: &Args) -> Val {
    Val::b(holds_berry(b, a.target))
}
//= a9030d3f move:stuffcheeks.onHit
pub fn stuffcheeks_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.boost(Boosts::of(&[(DEF, 2)]), NONE, NONE, Fx::NONE, false, false).truthy() {
        return Val::Null;
    }
    b.eat_item(a.target, true, NONE, Fx::NONE);
    Val::U
}
//= 25221e91 move:suckerpunch.onTry
/// `onTry(source, target)`
pub fn suckerpunch_try(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    let id = b.will_move(t).map(|i| b.queue[i].mv);
    let attacks = id.is_some_and(|id| b.md(id).cat != Cat::Status || id == mv::MEFIRST);
    if !attacks || b.has_vol(t, cn::MUSTRECHARGE) { Val::F } else { Val::U }
}
//= 9c3b4abe move:suckerpunch.onTry
pub fn suckerpunch_try_g4(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    let attacks = b.will_move(t).is_some_and(|i| b.md(b.queue[i].mv).cat != Cat::Status);
    if attacks && !b.has_vol(t, cn::MUSTRECHARGE) {
        return Val::U;
    }
    add!(b, "|-fail|{}", b.nm(a.target));
    Val::Null
}
//= fed827f8 move:switcheroo.onTryImmunity
pub fn switcheroo_try_immunity(b: &mut Battle, a: &Args) -> Val {
    Val::b(!b.has_ability(a.target, ab::STICKYHOLD))
}
//= d1acca08 move:switcheroo.onHit
pub fn switcheroo_hit(b: &mut Battle, a: &Args) -> Val {
    trade_items(b, a, "Switcheroo")
}
/// Trick, and Switcheroo of gens 8 and 9: they fail when `takeItem` gives `false`.
pub fn trade_items(b: &mut Battle, a: &Args, name: &str) -> Val {
    let (yours, mine) = (try_take(b, a.target, a.source), try_take(b, a.source, a.source));
    swap_items(b, a, yours.unwrap_or(0), mine.unwrap_or(0), yours.is_err() || mine.is_err(), name)
}
//= daeb289c move:switcheroo.onHit
pub fn switcheroo_hit_g7(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    let (yours, mine) = (b.take_item(t, p), b.take_item(p, NONE));
    let kept = b.p(t).item != 0 || b.p(p).item != 0;
    swap_items(b, a, yours, mine, kept, "Switcheroo")
}
/// The rest of Trick and Switcheroo, with both items taken. `kept`: one of them stayed.
fn swap_items(b: &mut Battle, a: &Args, yours: u16, mine: u16, kept: bool, name: &str) -> Val {
    let (t, p) = (a.target, a.source);
    let may = |b: &mut Battle, item: u16, from: P, to: P| {
        let e = Eff::it(item);
        item == 0 || b.single(ev::TAKE_ITEM, crate::dex::pre::ON, e, b.iref(from), to, from, a.fx, Val::E(e)).truthy()
    };
    if kept || (yours == 0 && mine == 0) || !may(b, mine, p, t) || !may(b, yours, t, p) {
        for (who, item) in [(t, yours), (p, mine)] {
            if item != 0 {
                b.pm(who).item = item;
                b.touch_poke(who);
            }
        }
        return Val::F;
    }
    add!(b, "|-activate|{}|move: Trick|[of] {}", b.nm(p), b.nm(t));
    for (who, new, old) in [(t, mine, yours), (p, yours, mine)] {
        if new != 0 {
            b.set_item(who, new, NONE, Fx::NONE);
            add!(b, "|-item|{}|{}|[from] move: {name}", b.nm(who), b.name(Eff::it(new)));
        } else {
            add!(b, "|-enditem|{}|{}|[silent]|[from] move: {name}", b.nm(who), b.name(Eff::it(old)));
        }
    }
    Val::U
}
//= 03663b0c move:synchronoise.onTryImmunity
pub fn synchronoise_try_immunity(b: &mut Battle, a: &Args) -> Val {
    let mine = b.types(a.source);
    let theirs = b.types(a.target);
    Val::b(mine.list().iter().any(|&x| x != ty::UNKNOWN && theirs.has(x)))
}
//= 8355fb76 move:shedtail.onTryHit
pub fn shedtail_try_hit(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = b.p(p);
    let why = if b.can_switch(k.side) == 0 || b.has_vol(p, cn::COMMANDED) {
        ""
    } else if b.has_vol(p, cn::SUBSTITUTE) {
        "|move: Shed Tail"
    } else if k.hp <= k.maxhp.div_ceil(2) {
        "|move: Shed Tail|[weak]"
    } else {
        return Val::U;
    };
    add!(b, "|-fail|{}{why}", b.nm(p));
    Val::NotFail
}
//= 3af5bedf move:shedtail.onHit
pub fn shedtail_hit(b: &mut Battle, a: &Args) -> Val {
    b.direct_damage(b.p(a.target).maxhp.div_ceil(2) as f64, NONE, NONE, Fx::NONE);
    Val::U
}
//= a38fd297 move:stoneaxe.onAfterHit
pub fn stoneaxe_after_hit(b: &mut Battle, a: &Args) -> Val {
    super::c::leaves_hazard(b, a, cn::STEALTHROCK, false)
}
//= aa3553c8 move:stoneaxe.onAfterSubDamage
pub fn stoneaxe_after_sub_damage(b: &mut Battle, a: &Args) -> Val {
    super::c::leaves_hazard(b, a, cn::STEALTHROCK, true)
}
//= d94c6287 move:supercellslam.onMoveFail
pub fn supercellslam_move_fail(b: &mut Battle, a: &Args) -> Val {
    super::h::crash(b, a, mv::SUPERCELLSLAM)
}
//= b0deec20 condition:saltcure.onStart
pub fn saltcure_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Salt Cure", b.nm(a.target));
    Val::U
}
//= 5dd56f08 condition:saltcure.onResidual
pub fn saltcure_residual_champions(b: &mut Battle, a: &Args) -> Val {
    let more = b.has_type(a.target, ty::WATER) || b.has_type(a.target, ty::STEEL);
    b.dmg(b.base_maxhp(a.target) / if more { 8.0 } else { 16.0 });
    Val::U
}
//= 39dfd467 condition:saltcure.onEnd
pub fn saltcure_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Salt Cure", b.nm(a.target));
    Val::U
}
//= c4c96a53 condition:silktrap.onTryHit
pub fn silktrap_try_hit(b: &mut Battle, a: &Args) -> Val {
    let r = super::k::shield_try_hit(b, a);
    if r == Val::NotFail {
        silktrap_drop(b, a);
    }
    r
}
//= 8cc60cd1 condition:silktrap.onHit
pub fn silktrap_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).z_or_max {
        silktrap_drop(b, a);
    }
    Val::U
}
fn silktrap_drop(b: &mut Battle, a: &Args) {
    if b.makes_contact(a.fx.m, a.source) {
        let m = b.new_move(mv::SILKTRAP);
        b.boost(Boosts::of(&[(SPE, -1)]), a.source, a.target, b.mfx(m), false, false);
    }
}
//= 3d833055 condition:syrupbomb.onStart
pub fn syrupbomb_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Syrup Bomb", b.nm(a.target));
    Val::U
}
//= f10e02a5 condition:syrupbomb.onUpdate
pub fn syrupbomb_update(b: &mut Battle, a: &Args) -> Val {
    let s = b.st().source;
    if is_poke(s) && !b.p(s).is_active {
        b.remove_volatile(a.target, cn::SYRUPBOMB);
    }
    Val::U
}
//= 64c813b6 condition:syrupbomb.onResidual
pub fn syrupbomb_residual(b: &mut Battle, a: &Args) -> Val {
    let s = b.st().source;
    b.boost(Boosts::of(&[(SPE, -1)]), a.target, s, Fx::NONE, false, false);
    Val::U
}
//= 9812c54a condition:syrupbomb.onEnd
pub fn syrupbomb_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Syrup Bomb|[silent]", b.nm(a.target));
    Val::U
}
//= e0fadcb6 condition:stickyweb.onSwitchIn
pub fn stickyweb_switch_in_g9(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if !b.is_grounded(p, false).truthy() || b.has_item(p, it::HEAVYDUTYBOOTS) {
        return Val::U;
    }
    add!(b, "|-activate|{}|move: Sticky Web", b.nm(p));
    let by = b.sides[b.p(p).side as usize ^ 1].active[0];
    let m = b.new_move(mv::STICKYWEB);
    b.boost(Boosts::of(&[(SPE, -1)]), p, by, b.mfx(m), false, false);
    Val::U
}
