//! Handlers on moves, and on the conditions Showdown defines with them: F.

use super::super::prelude::*;

//= a01764b6 move:focuspunch.priorityChargeCallback
pub fn focuspunch_priority_charge(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::FOCUSPUNCH, NONE, Fx::NONE);
    Val::U
}
//= 8bf07dab move:focuspunch.beforeMoveCallback
pub fn focuspunch_before_move(b: &mut Battle, a: &Args) -> Val {
    if b.vol(a.target, cn::FOCUSPUNCH).is_some_and(|s| s.d[0] != 0) {
        add!(b, "|cant|{}|Focus Punch|Focus Punch", b.nm(a.target));
        return Val::T;
    }
    Val::U
}
//= d67d07ec move:fakeout.onTry
pub fn fakeout_try(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).active_move_actions > 1 {
        b.hint("Fake Out only works on your first turn out.", false, NONE);
        return Val::F;
    }
    Val::U
}
//= 8669a33c move:focuspunch.beforeTurnCallback
pub fn focuspunch_before_turn(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::FOCUSPUNCH, NONE, Fx::NONE);
    Val::U
}
//= 5c791feb move:focuspunch.onTry
pub fn focuspunch_try(b: &mut Battle, a: &Args) -> Val {
    if b.vol(a.target, cn::FOCUSPUNCH).is_some_and(|s| s.d[0] != 0) {
        b.attr_last_move("[still]");
        add!(b, "|cant|{}|Focus Punch|Focus Punch", b.nm(a.target));
        return Val::Null;
    }
    Val::U
}
//= c39b8d82 condition:focuspunch.onStart
pub fn focuspunch_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Focus Punch", b.nm(a.target));
    Val::U
}
//= 4cff32db condition:focuspunch.onHit
/// `d[0]`: lostFocus.
pub fn focuspunch_hit(b: &mut Battle, a: &Args) -> Val {
    if b.mc(a) != Cat::Status {
        b.stm().d[0] = 1;
    }
    Val::U
}
//= e49b69bd move:frustration.basePowerCallback
pub fn frustration_base_power(b: &mut Battle, a: &Args) -> Val {
    Val::N(crate::pokemon::happiness_power(255 - b.p(a.target).happiness) as f64)
}

//= d41d9ba5 move:falseswipe.onDamage
pub fn falseswipe_damage(b: &mut Battle, a: &Args) -> Val {
    let hp = b.p(a.target).hp as f64;
    if a.relay.n0() >= hp { Val::N(hp - 1.0) } else { Val::U }
}
//= 2a45571e move:flail.basePowerCallback
pub fn flail_base_power(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    Val::N(match (k.hp as u32 * 48 / k.maxhp as u32).max(1) {
        0..2 => 200.0,
        2..5 => 150.0,
        5..10 => 100.0,
        10..17 => 80.0,
        17..33 => 40.0,
        _ => 20.0,
    })
}
//= 07499b3e move:furycutter.basePowerCallback
pub fn furycutter_base_power(b: &mut Battle, a: &Args) -> Val {
    let k = *b.m(a.fx.m);
    if !b.has_vol(a.target, cn::FURYCUTTER) || k.hit == 1 {
        b.add_volatile(a.target, cn::FURYCUTTER, NONE, Fx::NONE);
    }
    let n = b.vol(a.target, cn::FURYCUTTER).map_or(1, |s| s.d[0]) as f64;
    Val::N(clamp(k.bp as f64 * n, 1.0, 160.0))
}
//= c4245dc5 condition:furycutter.onStart
/// `d[0]`: multiplier.
pub fn furycutter_start(b: &mut Battle, _: &Args) -> Val {
    b.stm().d[0] = 1;
    Val::U
}
//= 89e81003 condition:furycutter.onRestart
pub fn furycutter_restart_g4(b: &mut Battle, _: &Args) -> Val {
    let s = b.stm();
    if s.d[0] < 16 {
        s.d[0] <<= 1;
    }
    s.duration = 2;
    Val::U
}
//= 56c4b3e9 move:furycutter.onHit
pub fn furycutter_hit_g3(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.source, cn::FURYCUTTER, NONE, Fx::NONE);
    Val::U
}
//= 629c5fa6 condition:focusenergy.onStart
pub fn focusenergy_start(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::DRAGONCHEER) {
        return Val::F;
    }
    let e = a.fx.e;
    let copied = [Eff::ab(ab::COSTAR), Eff::ab(ab::IMPOSTER), Eff::mv(mv::PSYCHUP), Eff::mv(mv::TRANSFORM)].contains(&e);
    let tail = if copied { "|[silent]" } else if e.slug() == "zpower" { "|[zeffect]" } else { "" };
    add!(b, "|-start|{}|move: Focus Energy{tail}", b.nm(a.target));
    Val::U
}
//= 5879065c condition:foresight.onStart
pub fn foresight_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Foresight", b.nm(a.target));
    Val::U
}
//= a1ca19da condition:foresight.onNegateImmunity
/// `onNegateImmunity(pokemon, type)`
pub fn foresight_negate_immunity(b: &mut Battle, a: &Args) -> Val {
    if (a.source == TYPE0 + ty::NORMAL || a.source == TYPE0 + ty::FIGHTING) && b.has_type(a.target, ty::GHOST) { Val::F } else { Val::U }
}
//= 470ba3d8 condition:foresight.onModifyBoost
pub fn foresight_modify_boost(_: &mut Battle, a: &Args) -> Val {
    if let Val::B(mut t) = a.relay {
        if t.get(EVA).is_some_and(|x| x > 0) {
            t.set(EVA, 0);
            return Val::B(t);
        }
    }
    Val::U
}
//= 200ce18d move:futuresight.onTry
pub fn futuresight_try_g4(b: &mut Battle, a: &Args) -> Val {
    let (p, t) = (a.target, a.source);
    let (side, pos) = (b.p(t).side, b.p(t).position);
    if !b.add_slot_condition(side, pos, cn::FUTUREMOVE, NONE, Fx::NONE).truthy() {
        return Val::F;
    }
    let m = b.new_move(mv::NONE);
    let k = b.mm(m);
    k.bp = 80;
    k.cat = Cat::Special;
    k.will_crit = Some(false);
    k.flags = mf::METRONOME | mf::FUTUREMOVE;
    k.ty = ty::UNKNOWN;
    let d = b.get_damage(p, t, m, true).n0();
    if let Some(s) = b.sides[side as usize].slot_conds[pos as usize].get_mut(cn::FUTUREMOVE) {
        s.duration = 3;
        s.mv = mv::FUTURESIGHT;
        s.source = p;
        s.d[1] = d as i16;
    }
    add!(b, "|-start|{}|Future Sight", b.nm(p));
    Val::Null
}
//= 218b8703 move:facade.onBasePower
pub fn facade_base_power(b: &mut Battle, a: &Args) -> Val {
    let s = b.p(a.target).status;
    if s != 0 && s != cn::SLP { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 554352c2 condition:fairylock.onFieldStart
pub fn fairylock_field_start(b: &mut Battle, _: &Args) -> Val {
    add!(b, "|-fieldactivate|move: Fairy Lock");
    Val::U
}
//= 03ca4f3d move:feint.onTry
pub fn feint_try_g4(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.source, cn::PROTECT) {
        return Val::U;
    }
    add!(b, "|-fail|{}", b.nm(a.target));
    Val::Null
}
fn fellstinger(b: &mut Battle, a: &Args, by: i8) -> Val {
    let (p, t) = (a.target, a.source);
    if t == NONE || b.p(t).fainted || b.p(t).hp == 0 {
        b.boost(Boosts::of(&[(ATK, by)]), p, p, a.fx, false, false);
    }
    Val::U
}
//= 98b370fb move:fellstinger.onAfterMoveSecondarySelf
pub fn fellstinger_after(b: &mut Battle, a: &Args) -> Val {
    fellstinger(b, a, 3)
}
//= 74712dc1 move:fellstinger.onAfterMoveSecondarySelf
pub fn fellstinger_after_g6(b: &mut Battle, a: &Args) -> Val {
    fellstinger(b, a, 2)
}
//= b376b9bb move:finalgambit.damageCallback
pub fn finalgambit_damage(b: &mut Battle, a: &Args) -> Val {
    let hp = b.p(a.target).hp as f64;
    b.faint(a.target, NONE, Fx::NONE);
    Val::N(hp)
}

// ---- the Pledge moves ----

/// `basePowerCallback`: 150 for the second of two different Pledges, else `alone`.
pub fn pledge_base_power(b: &mut Battle, a: &Args, others: [u16; 2], alone: f64) -> Val {
    let by = b.m(a.fx.m).source_effect;
    if others.iter().any(|&o| by == Eff::mv(o)) {
        add!(b, "|-combine");
        return Val::N(150.0);
    }
    Val::N(alone)
}
/// `onPrepareHit(target, source, move)`: the first Pledge waits for an ally's.
pub fn pledge_prepare_hit(b: &mut Battle, a: &Args, others: [u16; 2]) -> Val {
    let p = a.source;
    let i = b.queue.list().iter().position(|x| {
        x.ch == Ch::Move
            && x.pokemon != NONE
            && b.p(x.pokemon).is_active
            && !b.p(x.pokemon).fainted
            && x.max_move == 0
            && x.zmove == 0
            && b.is_ally(x.pokemon, p)
            && others.contains(&x.mv)
    });
    let Some(i) = i else { return Val::U };
    let ally = b.queue[i].pokemon;
    b.prioritize_action(i, a.fx.m);
    add!(b, "|-waiting|{}|{}", b.nm(p), b.nm(ally));
    Val::Null
}
/// `onModifyMove` of the second Pledge: its new type, and the condition it leaves, on the user's side (`own`) or the target's.
pub fn pledge_combine(b: &mut Battle, a: &Args, t: u8, cond: u16, own: bool) {
    static RAINBOW: std::sync::LazyLock<HitFx> = std::sync::LazyLock::new(|| HitFx { side_cond: cn::WATERPLEDGE, ..Default::default() });
    let k = b.mm(a.fx.m);
    k.ty = t;
    k.props |= mp::FORCE_STAB;
    if own {
        k.self_ = Some(&RAINBOW);
    } else {
        k.main.side_cond = cond;
    }
}
//= b74af419 move:firepledge.basePowerCallback
pub fn firepledge_base_power(b: &mut Battle, a: &Args) -> Val {
    pledge_base_power(b, a, [mv::GRASSPLEDGE, mv::WATERPLEDGE], b.m(a.fx.m).bp as f64)
}
//= a66d0299 move:firepledge.basePowerCallback
pub fn firepledge_base_power_g5(b: &mut Battle, a: &Args) -> Val {
    pledge_base_power(b, a, [mv::GRASSPLEDGE, mv::WATERPLEDGE], 50.0)
}
//= 6ca7c094 move:firepledge.onPrepareHit
pub fn firepledge_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    pledge_prepare_hit(b, a, [mv::GRASSPLEDGE, mv::WATERPLEDGE])
}
//= 3b0b573a move:firepledge.onModifyMove
pub fn firepledge_modify_move(b: &mut Battle, a: &Args) -> Val {
    let by = b.m(a.fx.m).source_effect;
    if by == Eff::mv(mv::WATERPLEDGE) {
        pledge_combine(b, a, ty::WATER, cn::WATERPLEDGE, true);
    } else if by == Eff::mv(mv::GRASSPLEDGE) {
        pledge_combine(b, a, ty::FIRE, cn::FIREPLEDGE, false);
    }
    Val::U
}
//= 4f6f7ece condition:firepledge.onSideStart
pub fn firepledge_side_start(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sidestart", "Fire Pledge")
}
//= cdb9315e condition:firepledge.onSideEnd
pub fn firepledge_side_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "Fire Pledge")
}
//= b16b80bb condition:firepledge.onResidual
pub fn firepledge_residual(b: &mut Battle, a: &Args) -> Val {
    if !b.has_type(a.target, ty::FIRE) {
        b.damage(b.base_maxhp(a.target) / 8.0, a.target, NONE, Fx::NONE);
    }
    Val::U
}

//= c5142a91 move:firstimpression.onTry
pub fn firstimpression_try(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).active_move_actions > 1 {
        b.hint("First Impression only works on your first turn out.", false, NONE);
        return Val::F;
    }
    Val::U
}
//= 9fe9cd97 move:flail.basePowerCallback
pub fn flail_base_power_g4(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    Val::N(match (k.hp as u32 * 64 / k.maxhp as u32).max(1) {
        0..2 => 200.0,
        2..6 => 150.0,
        6..13 => 100.0,
        13..22 => 80.0,
        22..43 => 40.0,
        _ => 20.0,
    })
}
//= 2948fbdf move:flameburst.onHit
//= 6179e679 move:flameburst.onAfterSubDamage
pub fn flameburst_hit(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    for ally in b.allies(b.p(t).side, false).into_iter() {
        if b.is_adjacent(t, ally) {
            b.damage(b.base_maxhp(ally) / 16.0, ally, a.source, Fx::of(Eff::named(mv::FLAMEBURST)));
        }
    }
    Val::U
}

// ---- Fling ----

/// What a flung item adds to the move, by its `fling.status` and `fling.volatileStatus`.
static FLUNG: std::sync::LazyLock<[HitFx; 5]> = std::sync::LazyLock::new(|| {
    let status = |s: u16| HitFx { status: s, ..Default::default() };
    [status(cn::BRN), status(cn::PAR), status(cn::PSN), status(cn::TOX), HitFx { volatile: cn::FLINCH, ..Default::default() }]
});
static FLUNG_BERRY: crate::dex::Hd = crate::dex::Hd { call: crate::dex::Call::Fn(fling_berry_hit), ..crate::dex::NO_HD };

//= 0636b9a9 move:fling.onPrepareHit
//= 0824b72e move:fling.onPrepareHit
pub fn fling_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    let p = a.source;
    if b.ignores_item(p, true) {
        return Val::F;
    }
    let item = Eff::it(b.p(p).item);
    if !b.single(ev::TAKE_ITEM, crate::dex::pre::ON, item, b.iref(p), p, p, a.fx, Val::E(item)).truthy() {
        return Val::F;
    }
    let d = &b.dex.items[item.id() as usize];
    let Some(f) = &d.fling else { return Val::F };
    b.mm(a.fx.m).bp = f.bp as i32;
    if d.is_berry {
        if b.has_ability(p, ab::CUDCHEW) {
            b.single(ev::EAT_ITEM, crate::dex::pre::ON, Eff::ab(b.p(p).ability), b.aref(p), p, p, a.fx, Val::E(item));
        }
        b.mm(a.fx.m).on_hit = OnHit::Other(&FLUNG_BERRY);
    } else if let Some(h) = &f.effect {
        b.mm(a.fx.m).on_hit = OnHit::Other(h);
    } else {
        let l = b.mm(a.fx.m).secs.get_or_insert_default();
        if f.status != 0 || f.volatile != 0 {
            let same = |x: &&HitFx| if f.status != 0 { x.status == f.status } else { x.volatile == f.volatile };
            match FLUNG.iter().find(same) {
                Some(x) => l.push(x, 0),
                None => b.stop("no item of gens 4-8 gives this: move:fling.onPrepareHit"),
            }
        }
    }
    b.add_volatile(p, cn::FLING, NONE, Fx::NONE);
    Val::U
}
/// The `onHit` Fling gives itself with a Berry: the target eats it. The user holds it until the next Update.
fn fling_berry_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    let i = b.p(p).item;
    let item = Eff::it(i);
    if b.single(ev::EAT, crate::dex::pre::ON, item, b.iref(p), t, p, a.fx, Val::U).truthy() {
        b.run_event(ev::EAT_ITEM, t, p, a.fx, Val::E(item));
        if i == it::LEPPABERRY {
            // 'external'
            b.pm(t).staleness = 2;
        }
    }
    if b.dex.items[i as usize].eff.truthy(ev::EAT, crate::dex::pre::ON) {
        b.pm(t).ate_berry = true;
    }
    Val::U
}
//= 06982e24 condition:fling.onUpdate
pub fn fling_update(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let item = Eff::it(b.p(p).item);
    b.set_item(p, 0, NONE, Fx::NONE);
    b.pm(p).last_item = item.id();
    b.pm(p).used_item_this_turn = true;
    add!(b, "|-enditem|{}|{}|[from] move: Fling", b.nm(p), b.name(item));
    b.run_event(ev::AFTER_USE_ITEM, p, NONE, Fx::NONE, Val::E(item));
    b.remove_volatile(p, cn::FLING);
    Val::U
}

/// `!!this.heal(amount)` on the target: true, or its failure line and `failed`.
pub fn heal_other(b: &mut Battle, a: &Args, amount: f64, failed: Val) -> Val {
    let success = b.heal_t(amount).truthy();
    if !success {
        add!(b, "|-fail|{}|heal", b.nm(a.target));
        return failed;
    }
    if !b.is_ally(a.target, a.source) {
        // 'external'
        b.pm(a.target).staleness = 2;
    }
    Val::T
}
fn floralhealing(b: &mut Battle, a: &Args, failed: Val) -> Val {
    let max = b.base_maxhp(a.target);
    let x = if b.is_terrain(cn::GRASSYTERRAIN) { modify(max, 0.667) } else { (max * 0.5).ceil() };
    heal_other(b, a, x, failed)
}
//= 6dd2bf1e move:floralhealing.onHit
pub fn floralhealing_hit(b: &mut Battle, a: &Args) -> Val {
    floralhealing(b, a, Val::NotFail)
}
//= 22128942 move:floralhealing.onHit
pub fn floralhealing_hit_g7(b: &mut Battle, a: &Args) -> Val {
    floralhealing(b, a, Val::Null)
}
//= b96e1d7b move:flowershield.onHitField
pub fn flowershield_hit_field(b: &mut Battle, a: &Args) -> Val {
    let mut l = crate::battle::Mons::EMPTY;
    for p in b.all_active(false) {
        if b.has_type(p, ty::GRASS) && (!b.has_vol(p, cn::MAXGUARD) || b.run_event(ev::TRY_HIT, p, a.source, a.fx, Val::U).truthy()) {
            l.push(p);
        }
    }
    let mut success = Val::F;
    for p in l {
        let r = b.boost(Boosts::of(&[(DEF, 1)]), p, a.source, a.fx, false, false);
        if r.truthy() {
            success = r;
        }
    }
    success
}
//= ad346a31 move:flyingpress.onEffectiveness
/// `onEffectiveness(typeMod, target, type, move)`
pub fn flyingpress_effectiveness(b: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() + b.dex.effectiveness(ty::FLYING, a.source - TYPE0) as f64)
}
//= 485900cf move:freezedry.onEffectiveness
pub fn freezedry_effectiveness(_: &mut Battle, a: &Args) -> Val {
    if a.source == TYPE0 + ty::WATER { Val::N(1.0) } else { Val::U }
}
//= 1b8fb50f condition:focusenergy.onModifyCritRatio
pub fn focusenergy_crit(_: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() + 2.0)
}
//= a06d4496 move:followme.onTry
pub fn followme_try(b: &mut Battle, _: &Args) -> Val {
    Val::b(b.per_half > 1)
}
//= f239c4de condition:followme.onStart
pub fn followme_start(b: &mut Battle, a: &Args) -> Val {
    let tail = if a.fx.e == Eff::cn(cn::ZPOWER) { "|[zeffect]" } else { "" };
    add!(b, "|-singleturn|{}|move: Follow Me{tail}", b.nm(a.target));
    Val::U
}
/// `this.validTarget(to, source, move.target)` for `onFoeRedirectTarget(target, source, source2, move)`: `a.target` attacks.
fn can_draw(b: &Battle, a: &Args, to: P) -> bool {
    b.valid_target_loc(b.loc_of(a.target, to), a.target, b.m(a.fx.m).tg)
}
//= 13cda7bf condition:followme.onFoeRedirectTarget
pub fn followme_redirect(b: &mut Battle, a: &Args) -> Val {
    let me = b.st().target;
    if b.is_sky_dropped(me) || !can_draw(b, a, me) {
        return Val::U;
    }
    b.mm(a.fx.m).props &= !mp::SMART_TARGET;
    Val::P(me)
}
//= 6080c5af condition:followme.onStart
/// `d[0]`: slot (`Battle::get_slot`).
pub fn followme_start_g3(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|move: Follow Me", b.nm(a.target));
    b.stm().d[0] = b.get_slot(a.target) as i16;
    Val::U
}
//= be278dd3 condition:followme.onFoeRedirectTarget
pub fn followme_redirect_g3(b: &mut Battle, a: &Args) -> Val {
    let to = b.at_slot(b.st().d[0] as u8);
    if can_draw(b, a, to) { Val::P(to) } else { Val::U }
}
//= 637002b5 move:foresight.onTryHit
pub fn foresight_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::MIRACLEEYE) { Val::F } else { Val::U }
}
//= d88efc95 move:forestscurse.onHit
pub fn forestscurse_hit(b: &mut Battle, a: &Args) -> Val {
    if b.has_type(a.target, ty::GRASS) || !b.add_type(a.target, ty::GRASS) {
        return Val::F;
    }
    add!(b, "|-start|{}|typeadd|Grass|[from] move: Forest's Curse", b.nm(a.target));
    Val::U
}
fn furycutter_restart_to(b: &mut Battle, most: i16) -> Val {
    let s = b.stm();
    if s.d[0] < most {
        s.d[0] <<= 1;
    }
    s.duration = 2;
    Val::U
}
//= 6c717366 condition:furycutter.onRestart
pub fn furycutter_restart(b: &mut Battle, _: &Args) -> Val {
    furycutter_restart_to(b, 4)
}
//= 6c5dbdbc condition:furycutter.onRestart
pub fn furycutter_restart_g5(b: &mut Battle, _: &Args) -> Val {
    furycutter_restart_to(b, 8)
}
//= 9d6121a5 move:fusionbolt.onBasePower
pub fn fusionbolt_base_power(b: &mut Battle, _: &Args) -> Val {
    if b.last_successful_move == mv::FUSIONFLARE { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 73f981bf move:fusionflare.onBasePower
pub fn fusionflare_base_power(b: &mut Battle, _: &Args) -> Val {
    if b.last_successful_move == mv::FUSIONBOLT { b.chain_modify(2.0, 1.0) } else { Val::U }
}
/// Future Sight from gen 5 on; its hit reads the move's data two turns later. `duration` 0 leaves the condition's own.
fn futuresight(b: &mut Battle, a: &Args, duration: u8) -> bool {
    let (p, t) = (a.target, a.source);
    let (side, pos) = (b.p(t).side, b.p(t).position);
    if !b.add_slot_condition(side, pos, cn::FUTUREMOVE, NONE, Fx::NONE).truthy() {
        return false;
    }
    if let Some(s) = b.sides[side as usize].slot_conds[pos as usize].get_mut(cn::FUTUREMOVE) {
        s.mv = mv::FUTURESIGHT;
        s.source = p;
        if duration != 0 {
            s.duration = duration;
        }
    }
    add!(b, "|-start|{}|move: Future Sight", b.nm(p));
    true
}
//= e66230c1 move:futuresight.onTry
pub fn futuresight_try(b: &mut Battle, a: &Args) -> Val {
    if futuresight(b, a, 0) { Val::NotFail } else { Val::F }
}
//= 1e116559 move:futuresight.onTry
pub fn futuresight_try_g5(b: &mut Battle, a: &Args) -> Val {
    if futuresight(b, a, 3) { Val::Null } else { Val::F }
}
//= c28a3a05 move:fakeout.onDisableMove
//= 482315a2 move:firstimpression.onDisableMove
pub fn fakeout_disable_move(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).active_move_actions != 0 {
        b.disable_move(a.target, b.effect.e.id(), false, Fx::NONE);
    }
    Val::U
}
//= 8a2d58e6 move:filletaway.onTry
pub fn filletaway_try(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.hp as f64 <= k.maxhp as f64 / 2.0 || k.maxhp == 1 { Val::F } else { Val::U }
}
//= 0a01f920 move:filletaway.onHit
pub fn filletaway_hit(b: &mut Battle, a: &Args) -> Val {
    b.direct_damage(b.p(a.target).maxhp as f64 / 2.0, NONE, NONE, Fx::NONE);
    Val::U
}
//= cb175902 move:ficklebeam.onBasePower
pub fn ficklebeam_base_power(b: &mut Battle, a: &Args) -> Val {
    if !b.random_chance(3.0, 10) {
        return Val::U;
    }
    b.attr_last_move("[anim] Fickle Beam All Out");
    add!(b, "|-activate|{}|move: Fickle Beam", b.nm(a.target));
    b.chain_modify(2.0, 1.0)
}
