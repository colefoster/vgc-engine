//! Handlers on moves, and on the conditions Showdown defines with them: S.

use super::super::prelude::*;

//= bb2e2c8c move:struggle.onModifyMove
pub fn struggle_modify_move(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).ty = ty::UNKNOWN;
    add!(b, "|-activate|{}|move: Struggle", b.nm(a.target));
    Val::U
}
//= 0ba0d124 condition:substitute.onTryPrimaryHit
pub fn substitute_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p, m) = (a.target, a.source, a.fx.m);
    if t == p || b.m(m).flag(mf::BYPASSSUB) {
        return Val::U;
    }
    let d = b.get_damage(p, t, m, false);
    if !d.hit() {
        b.fail_still(p);
        return Val::Null;
    }
    let hp = b.vol(t, cn::SUBSTITUTE).map_or(0, |s| s.d[0]);
    let d = d.n0().min(hp as f64);
    if let Some(s) = b.vol_mut(t, cn::SUBSTITUTE) {
        s.d[0] -= d as i16;
    }
    b.pm(p).last_damage = d as i32;
    let id = b.m(m).id;
    if hp as f64 - d <= 0.0 {
        if b.m(m).is(mp::OHKO) {
            add!(b, "|-ohko");
        }
        b.remove_volatile(t, cn::SUBSTITUTE);
    } else {
        add!(b, "|-activate|{}|Substitute|[damage]", b.nm(t));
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
/// `d[0]`: the Substitute's HP.
pub fn substitute_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let from = if a.fx.e == Eff::mv(mv::SHEDTAIL) { "|[from] move: Shed Tail" } else { "" };
    add!(b, "|-start|{}|Substitute{from}", b.nm(p));
    b.stm().d[0] = (b.p(p).maxhp / 4) as i16;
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
    let hp = b.vol(t, cn::SUBSTITUTE).map_or(0, |s| s.d[0]);
    let d = d.n0().min(hp as f64);
    if let Some(s) = b.vol_mut(t, cn::SUBSTITUTE) {
        s.d[0] -= d as i16;
    }
    b.pm(p).last_damage = d as i32;
    let id = b.m(m).id;
    if hp as f64 - d <= 0.0 {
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
//= c3963284 move:splinteredstormshards.onHit
//= 608408fa move:splinteredstormshards.onAfterSubDamage
pub fn clear_terrain_hit(b: &mut Battle, _: &Args) -> Val {
    b.clear_terrain();
    Val::U
}
