//! Handlers on abilities, and on their conditions: S.

use super::super::prelude::*;
use crate::ids::sp;

//= cc7b381f ability:serenegrace.onModifyMove
pub fn serenegrace_modify_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if k.id != mv::SECRETPOWER {
        if let Some(s) = k.secs.as_mut() {
            s.e.iter_mut().for_each(|x| x.chance *= 2);
        }
        k.self_chance *= 2;
    }
    Val::U
}
//= e5238144 ability:sandforce.onBasePower
pub fn sandforce_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.effective_weather() == cn::SANDSTORM && matches!(b.mt(a), ty::ROCK | ty::GROUND | ty::STEEL) { b.chain_modify(5325.0, 4096.0) } else { Val::U }
}
//= d80a5c3d ability:sandveil.onModifyAccuracy
pub fn sandveil_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) && b.effective_weather() == cn::SANDSTORM { b.chain_modify(3277.0, 4096.0) } else { Val::U }
}
//= 52925a81 ability:steadfast.onFlinch
pub fn steadfast_flinch(b: &mut Battle, _: &Args) -> Val {
    b.boost(Boosts::of(&[(SPE, 1)]), NONE, NONE, Fx::NONE, false, false);
    Val::U
}
//= 601791a0 ability:sturdy.onDamage
pub fn sturdy_damage(b: &mut Battle, a: &Args) -> Val {
    if !would_ko(b, a) {
        return Val::U;
    }
    add!(b, "|-ability|{}|Sturdy", b.nm(a.target));
    Val::N(b.p(a.target).hp as f64 - 1.0)
}
//= 85967e2e ability:superluck.onModifyCritRatio
pub fn superluck_modify_crit_ratio(_: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() + 1.0)
}
//= 02203c3d ability:sandstream.onStart
pub fn sandstream_start(b: &mut Battle, _: &Args) -> Val {
    b.set_weather(cn::SANDSTORM, NONE, Fx::NONE);
    Val::U
}
//= ce6fe79b ability:sandforce.onImmunity
pub fn sandveil_immunity(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::SANDSTORM)) { Val::F } else { Val::U }
}
//= a2c7e76c ability:sandveil.onModifyAccuracy
pub fn sandveil_modify_accuracy_g4(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) && b.effective_weather() == cn::SANDSTORM { b.chain_modify(0.8, 1.0) } else { Val::U }
}
//= b6d971a4 ability:serenegrace.onModifyMove
pub fn serenegrace_modify_move_g4(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if k.id != mv::CHATTER {
        if let Some(s) = k.secs.as_mut() {
            s.e.iter_mut().for_each(|x| x.chance *= 2);
        }
    }
    Val::U
}
//= f489e189 ability:stall.onFractionalPriority
pub fn stall_fractional_priority(_: &mut Battle, a: &Args) -> Val {
    if a.relay.n0() >= 0.0 { Val::N(-0.1) } else { Val::U }
}
//= 8b3d85eb ability:sturdy.onTryHit
pub fn sturdy_try_hit(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).is(mp::OHKO) {
        add!(b, "|-immune|{}|[from] ability: Sturdy", b.nm(a.target));
        return Val::Null;
    }
    Val::U
}
//= fd9d9941 ability:schooling.onStart
//= 790fc42a ability:schooling.onResidual
pub fn schooling_update(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = b.p(p);
    if b.base_base(p) != sp::WISHIWASHI || k.level < 20 || k.transformed || k.hp == 0 {
        return Val::U;
    }
    let to = if k.hp as u32 * 4 > k.maxhp as u32 { sp::WISHIWASHISCHOOL } else { sp::WISHIWASHI };
    if matches!(k.species, sp::WISHIWASHI | sp::WISHIWASHISCHOOL) && k.species != to {
        b.forme_change(p, to, Fx::NONE, false, "");
    }
    Val::U
}
//= 98c63c87 ability:shieldsdown.onStart
//= 7350d36a ability:shieldsdown.onResidual
pub fn shieldsdown_update(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = b.p(p);
    if b.base_base(p) != sp::MINIOR || k.transformed || k.hp == 0 {
        return Val::U;
    }
    let (meteor, high) = (k.species == sp::MINIORMETEOR, k.hp as u32 * 2 > k.maxhp as u32);
    if high != meteor {
        b.forme_change(p, if high { sp::MINIORMETEOR } else { b.p(p).set_species }, Fx::NONE, false, "");
    }
    Val::U
}
//= c5a4a658 ability:shieldsdown.onSetStatus
pub fn shieldsdown_set_status(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species != sp::MINIORMETEOR || b.p(a.target).transformed {
        return Val::U;
    }
    if gives_status(b, a) {
        add!(b, "|-immune|{}|[from] ability: Shields Down", b.nm(a.target));
    }
    Val::F
}
//= 37f5f126 ability:shieldsdown.onTryAddVolatile
pub fn shieldsdown_try_add_volatile(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species != sp::MINIORMETEOR || b.p(a.target).transformed || a.relay != Val::E(Eff::cn(cn::YAWN)) {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] ability: Shields Down", b.nm(a.target));
    Val::Null
}
//= 9da20285 ability:stancechange.onModifyMove
//= 8d65dd9b ability:stancechange.onBeforeMove
pub fn stancechange_move(b: &mut Battle, a: &Args) -> Val {
    let (p, k) = (a.target, b.m(a.fx.m));
    let shield = k.id == mv::KINGSSHIELD;
    if b.species(p).base_id != sp::AEGISLASH || b.p(p).transformed || (k.cat == Cat::Status && !shield) {
        return Val::U;
    }
    let to = if shield { sp::AEGISLASH } else { sp::AEGISLASHBLADE };
    if b.p(p).species != to {
        b.forme_change(p, to, Fx::NONE, false, "");
    }
    Val::U
}
//= 9e667020 ability:sandrush.onModifySpe
pub fn sandrush_modify_spe(b: &mut Battle, _: &Args) -> Val {
    if b.effective_weather() == cn::SANDSTORM { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 41b82415 ability:sandspit.onDamagingHit
pub fn sandspit_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    sandstream_start(b, a)
}
//= aacd5b9c ability:sapsipper.onTryHit
pub fn sapsipper_try_hit(b: &mut Battle, a: &Args) -> Val {
    super::l::absorb_boost(b, a, ty::GRASS, ATK)
}
//= 5bb61bf8 ability:sapsipper.onAllyTryHitSide
pub fn sapsipper_ally_try_hit_side(b: &mut Battle, a: &Args) -> Val {
    let me = b.st().target;
    if a.source != me && b.is_ally(a.target, a.source) && b.mt(a) == ty::GRASS {
        b.boost(Boosts::of(&[(ATK, 1)]), me, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= b1056f37 ability:scrappy.onModifyMove
/// `Some(false)` with types is an object in Showdown.
pub fn scrappy_modify_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if k.ignore_immunity != Some(true) {
        k.ignore_immunity = Some(false);
        k.ignore_immunity_types |= 1 << ty::FIGHTING | 1 << ty::NORMAL;
    }
    Val::U
}
//= b807eaf1 ability:scrappy.onTryBoost
pub fn scrappy_try_boost(b: &mut Battle, a: &Args) -> Val {
    super::i::innerfocus_try_boost(b, a)
}
//= aeff79f1 ability:screencleaner.onStart
pub fn screencleaner_start(b: &mut Battle, a: &Args) -> Val {
    let (own, mut activated) = (b.p(a.target).side, false);
    for id in [cn::REFLECT, cn::LIGHTSCREEN, cn::AURORAVEIL] {
        for s in [own, own ^ 1] {
            if b.sides[s as usize].conds.get(id).is_some() {
                if !activated {
                    add!(b, "|-activate|{}|ability: Screen Cleaner", b.nm(a.target));
                    activated = true;
                }
                b.remove_side_condition(s, id);
            }
        }
    }
    Val::U
}
//= 8e4f50c9 ability:serenegrace.onModifyMove
pub fn serenegrace_modify_move_g9(b: &mut Battle, a: &Args) -> Val {
    // The one `self` with a chance in gens 6-8 is Diamond Storm's.
    static SELF: std::sync::LazyLock<HitFx> =
        std::sync::LazyLock::new(|| HitFx { boosts: Boosts::of(&[(DEF, 2)]), chance: 100, ..Default::default() });
    let k = b.mm(a.fx.m);
    if let Some(s) = k.secs.as_mut() {
        s.e.iter_mut().for_each(|x| x.chance *= 2);
    }
    if let Some(s) = k.self_.filter(|s| s.chance != 0) {
        debug_assert!(s.chance == 50 && s.boosts == SELF.boosts);
        k.self_ = Some(&SELF);
    }
    Val::U
}
//= 325dafdf ability:shadowshield.onSourceModifyDamage
pub fn shadowshield_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.source).hp >= b.p(a.source).maxhp { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= 5d69ca7b ability:shadowtag.onFoeTrapPokemon
pub fn shadowtag_trap(b: &mut Battle, a: &Args) -> Val {
    if !b.has_ability(a.target, ab::SHADOWTAG) && b.is_adjacent(a.target, b.st().target) {
        b.try_trap(a.target, true);
    }
    Val::U
}
//= 436eb9bb ability:shadowtag.onFoeMaybeTrapPokemon
pub fn shadowtag_maybe_trap(b: &mut Battle, a: &Args) -> Val {
    let by = if is_poke(a.source) { a.source } else { b.st().target };
    if is_poke(by) && b.is_adjacent(a.target, by) && !b.has_ability(a.target, ab::SHADOWTAG) {
        b.pm(a.target).maybe_trapped = true;
    }
    Val::U
}
//= d55b0a4b ability:shadowtag.onFoeTrapPokemon
pub fn shadowtag_trap_g3(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).trapped = TRAPPED;
    Val::U
}
//= 2663f29d ability:shedskin.onResidual
pub fn shedskin_residual(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.hp != 0 && k.status != 0 && b.random_chance(33.0, 100) {
        add!(b, "|-activate|{}|ability: Shed Skin", b.nm(a.target));
        b.cure_status(a.target, false);
    }
    Val::U
}
/// `move.hasSheerForceBoost`: stronger with Sheer Force, and nothing is lost (gen 9).
const BOOSTED: [u16; 2] = [mv::ELECTROSHOT, mv::ORDERUP];
//= f0d50c2f ability:sheerforce.onModifyMove
pub fn sheerforce_modify_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if k.secs.is_some() && !BOOSTED.contains(&k.id) {
        k.secs = None;
        k.self_ = None;
        if k.id == mv::CLANGOROUSSOULBLAZE {
            k.self_boost = false;
        }
        k.sheer_force = true;
    }
    Val::U
}
//= 2562dd33 ability:sheerforce.onBasePower
pub fn sheerforce_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).sheer_force || BOOSTED.contains(&b.m(a.fx.m).id) { b.chain_modify(5325.0, 4096.0) } else { Val::U }
}
//= a12fa872 ability:shielddust.onModifySecondaries
pub fn shielddust_modify_secondaries(b: &mut Battle, _: &Args) -> Val {
    b.secs.retain(|f| f.self_.is_some());
    Val::S
}
//= 324be737 ability:simple.onChangeBoost
pub fn simple_change_boost(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e.slug() == "zpower" { Val::U } else { simple_modify_boost_g4(b, a) }
}
//= 434f7d7a ability:simple.onModifyBoost
/// It changes the table it is given and returns nothing.
pub fn simple_modify_boost_g4(_: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    x.iter().for_each(|(s, v)| x.set(s, v * 2));
    Val::B(x)
}
//= 0a60e6c5 ability:skilllink.onModifyMove
pub fn skilllink_modify_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if let Multihit::Range(_, most) = k.multihit {
        k.multihit = Multihit::Fixed(most);
    }
    k.props &= !mp::MULTIACCURACY;
    Val::U
}
//= 7573f7f3 ability:slowstart.onStart
/// `d[0]`: counter.
pub fn slowstart_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|ability: Slow Start", b.nm(a.target));
    b.stm().d[0] = 5;
    Val::U
}
//= 17842dc4 ability:slowstart.onResidual
pub fn slowstart_residual(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).active_turns != 0 && b.st().d[0] != 0 {
        b.stm().d[0] -= 1;
        if b.st().d[0] == 0 {
            add!(b, "|-end|{}|Slow Start", b.nm(a.target));
        }
    }
    Val::U
}
//= 6851f7b1 ability:slowstart.onModifyAtk
//= 66380235 ability:slowstart.onModifySpe
pub fn slowstart_halve(b: &mut Battle, _: &Args) -> Val {
    if b.st().d[0] != 0 { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= 281091b2 ability:slowstart.onModifyAtk
//= 4cbc1771 ability:slowstart.onModifySpA
/// The category is the one in the move's data, so a Z-Move counts as physical.
pub fn slowstart_halve_g7(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] != 0 && b.md(a.fx.e.id()).cat == Cat::Physical { b.chain_modify(0.5, 1.0) } else { Val::U }
}
//= ce686d4c ability:slowstart.onEnd
pub fn slowstart_end(b: &mut Battle, a: &Args) -> Val {
    if !b.p(a.target).being_called_back && b.st().d[0] != 0 {
        add!(b, "|-end|{}|Slow Start|[silent]", b.nm(a.target));
    }
    Val::U
}
//= fa134b37 ability:slushrush.onModifySpe
pub fn slushrush_modify_spe(b: &mut Battle, _: &Args) -> Val {
    if matches!(b.effective_weather(), cn::HAIL | cn::SNOWSCAPE) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 2acf4bfe ability:sniper.onModifyDamage
/// `onModifyDamage(damage, source, target, move)`: `a.source` is hit.
pub fn sniper_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.hit_data(a, a.source).crit { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 84ddfce4 ability:snowcloak.onModifyAccuracy
pub fn snowcloak_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) && matches!(b.effective_weather(), cn::HAIL | cn::SNOWSCAPE) { b.chain_modify(3277.0, 4096.0) } else { Val::U }
}
//= 050ea7e4 ability:snowcloak.onModifyAccuracy
pub fn snowcloak_modify_accuracy_g4(b: &mut Battle, a: &Args) -> Val {
    if matches!(a.relay, Val::N(_)) && b.effective_weather() == cn::HAIL { b.chain_modify(0.8, 1.0) } else { Val::U }
}
//= 9a558b0b ability:snowwarning.onStart
pub fn snowwarning_start_g8(b: &mut Battle, _: &Args) -> Val {
    b.set_weather(cn::HAIL, NONE, Fx::NONE);
    Val::U
}
//= 8236eec6 ability:solarpower.onModifySpA
pub fn solarpower_modify_spa(b: &mut Battle, a: &Args) -> Val {
    if sun_on(b, a.target) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 452912a4 ability:solarpower.onWeather
pub fn solarpower_weather(b: &mut Battle, a: &Args) -> Val {
    let (t, w) = (a.target, a.fx.e.id());
    if matches!(w, cn::SUNNYDAY | cn::DESOLATELAND) && b.weather_of(t) == w {
        b.damage(b.base_maxhp(t) / 8.0, t, t, Fx::NONE);
    }
    Val::U
}
//= fc099172 ability:solidrock.onSourceModifyDamage
pub fn solidrock_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.hit_data(a, a.source).type_mod > 0 { b.chain_modify(0.75, 1.0) } else { Val::U }
}
//= ee8211b9 ability:soulheart.onAnyFaint
pub fn soulheart_any_faint(b: &mut Battle, _: &Args) -> Val {
    b.boost(Boosts::of(&[(SPA, 1)]), b.st().target, NONE, Fx::NONE, false, false);
    Val::U
}
//= 2a0486f6 ability:soundproof.onTryHit
pub fn soundproof_try_hit(b: &mut Battle, a: &Args) -> Val {
    if a.target != a.source { soundproof_try_hit_g7(b, a) } else { Val::U }
}
//= 2eed54d1 ability:soundproof.onTryHit
pub fn soundproof_try_hit_g7(b: &mut Battle, a: &Args) -> Val {
    if !b.m(a.fx.m).flag(mf::SOUND) {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] ability: Soundproof", b.nm(a.target));
    Val::Null
}
//= 55ecd8d2 ability:soundproof.onAllyTryHitSide
pub fn soundproof_ally_try_hit_side(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::SOUND) {
        add!(b, "|-immune|{}|[from] ability: Soundproof", b.nm(b.st().target));
    }
    Val::U
}
//= edcf028c ability:speedboost.onResidual
pub fn speedboost_residual(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).active_turns != 0 {
        b.boost(Boosts::of(&[(SPE, 1)]), NONE, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 3dcb6b54 ability:stakeout.onModifyAtk
//= 0426f4ef ability:stakeout.onModifySpA
pub fn stakeout_boost(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.source).active_turns == 0 { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 769a71c2 ability:stamina.onDamagingHit
pub fn stamina_damaging_hit(b: &mut Battle, _: &Args) -> Val {
    b.boost(Boosts::of(&[(DEF, 1)]), NONE, NONE, Fx::NONE, false, false);
    Val::U
}
//= 4a5351c2 ability:static.onDamagingHit
pub fn static_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) && b.random_chance(3.0, 10) {
        b.try_set_status(a.source, cn::PAR, a.target, Fx::NONE);
    }
    Val::U
}
//= 383795d2 ability:static.onDamagingHit
pub fn static_damaging_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) && b.random_chance(3.0, 10) {
        b.try_set_status(a.source, cn::PAR, a.target, Fx::NONE);
    }
    Val::U
}
//= f8b47cfb ability:static.onDamagingHit
pub fn static_damaging_hit_g3(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) && b.random_chance(1.0, 3) {
        b.try_set_status(a.source, cn::PAR, a.target, Fx::NONE);
    }
    Val::U
}
//= d44cab84 ability:steamengine.onDamagingHit
pub fn steamengine_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.mt(a), ty::WATER | ty::FIRE) {
        b.boost(Boosts::of(&[(SPE, 6)]), NONE, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 5a8d9800 ability:steelworker.onModifyAtk
//= 401db50a ability:steelworker.onModifySpA
//= 68b228f9 ability:steelyspirit.onAllyBasePower
pub fn steel_boost(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) == ty::STEEL { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= a24e9255 ability:stench.onModifyMove
pub fn stench_modify_move(b: &mut Battle, a: &Args) -> Val {
    static FX: std::sync::LazyLock<HitFx> = std::sync::LazyLock::new(|| HitFx { volatile: cn::FLINCH, chance: 10, ..Default::default() });
    if b.mc(a) != Cat::Status {
        let l = b.mm(a.fx.m).secs.get_or_insert_default();
        if !l.list().iter().any(|s| s.fx.is_some_and(|f| f.volatile == cn::FLINCH)) {
            l.push(&FX, 10);
        }
    }
    Val::U
}
//= f1230b4f ability:stickyhold.onTakeItem
pub fn stickyhold_take_item(b: &mut Battle, a: &Args) -> Val {
    if b.active_move == NOMV {
        b.stop("ability:stickyhold.onTakeItem without an active move: Showdown throws");
        return Val::U;
    }
    let k = b.p(a.target);
    if k.hp == 0 || k.item == it::STICKYBARB { Val::U } else { stickyhold_take_item_g4(b, a) }
}
//= ac6ead7a ability:stickyhold.onTakeItem
pub fn stickyhold_take_item_g4(b: &mut Battle, a: &Args) -> Val {
    if (is_poke(a.source) && a.source != a.target) || (b.active_move != NOMV && b.m(b.active_move).id == mv::KNOCKOFF) {
        add!(b, "|-activate|{}|ability: Sticky Hold", b.nm(a.target));
        return Val::F;
    }
    Val::U
}
//= efa0558e ability:stormdrain.onTryHit
pub fn stormdrain_try_hit(b: &mut Battle, a: &Args) -> Val {
    super::l::absorb_boost(b, a, ty::WATER, SPA)
}
//= 9f41a8de ability:stormdrain.onAnyRedirectTarget
pub fn stormdrain_redirect_target(b: &mut Battle, a: &Args) -> Val {
    super::l::redirect_type(b, a, ty::WATER)
}
//= d3924162 ability:strongjaw.onBasePower
pub fn strongjaw_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::BITE) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= 1e1bb5cf ability:suctioncups.onDragOut
pub fn suctioncups_drag_out(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-activate|{}|ability: Suction Cups", b.nm(a.target));
    Val::Null
}
//= 9ebf832e ability:surgesurfer.onModifySpe
pub fn surgesurfer_modify_spe(b: &mut Battle, _: &Args) -> Val {
    if b.is_terrain(cn::ELECTRICTERRAIN) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 5fc0edcb ability:swarm.onModifyAtk
//= 1e21f1fa ability:swarm.onModifySpA
//= de5b5c47 ability:swarm.onBasePower
pub fn pinch_bug(b: &mut Battle, a: &Args) -> Val {
    pinch(b, a, ty::BUG)
}
//= 6bf576fa ability:sweetveil.onAllySetStatus
//= 6d70b59b ability:sweetveil.onAllyTryAddVolatile
/// Sleep is no volatile and Yawn no status, so one test does for both events.
pub fn sweetveil_block(b: &mut Battle, a: &Args) -> Val {
    if a.relay != Val::E(Eff::cn(cn::SLP)) && a.relay != Val::E(Eff::cn(cn::YAWN)) {
        return Val::U;
    }
    add!(b, "|-block|{}|ability: Sweet Veil|[of] {}", b.nm(a.target), b.nm(b.st().target));
    Val::Null
}
//= 62f37122 ability:swiftswim.onModifySpe
pub fn swiftswim_modify_spe(b: &mut Battle, a: &Args) -> Val {
    if matches!(b.weather_of(a.target), cn::RAINDANCE | cn::PRIMORDIALSEA) { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= a6d31858 ability:symbiosis.onAllyAfterUseItem
pub fn symbiosis_after_use_item(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).switch_flag != SW_NO { Val::U } else { symbiosis_after_use_item_g6(b, a) }
}
//= 7eed4fc8 ability:symbiosis.onAllyAfterUseItem
pub fn symbiosis_after_use_item_g6(b: &mut Battle, a: &Args) -> Val {
    let (p, me) = (a.target, b.st().target);
    let item = b.take_item(me, NONE);
    if item == 0 {
        return Val::U;
    }
    let e = Eff::it(item);
    let given = b.single(ev::TAKE_ITEM, crate::dex::pre::ON, e, b.iref(me), p, me, b.effect, Val::E(e)).truthy() && b.set_item(p, item, NONE, Fx::NONE);
    if !given {
        b.pm(me).item = item;
        b.touch();
        return Val::U;
    }
    add!(b, "|-activate|{}|ability: Symbiosis|{}|[of] {}", b.nm(me), b.name(e), b.nm(p));
    Val::U
}
/// The status Synchronize passes back.
fn synchronizes(a: &Args) -> Option<u16> {
    let Val::E(e) = a.relay else { return None };
    let skip = !is_poke(a.source) || a.source == a.target || a.fx.e.slug() == "toxicspikes" || matches!(e.id(), cn::SLP | cn::FRZ);
    (!skip).then_some(e.id())
}
//= edaf0a6a ability:synchronize.onAfterSetStatus
pub fn synchronize_after_set_status(b: &mut Battle, a: &Args) -> Val {
    let Some(id) = synchronizes(a) else { return Val::U };
    add!(b, "|-activate|{}|ability: Synchronize", b.nm(a.target));
    b.try_set_status(a.source, id, a.target, Fx::of(Eff::synchronize(id)));
    Val::U
}
//= b3211278 ability:synchronize.onAfterSetStatus
pub fn synchronize_after_set_status_g4(b: &mut Battle, a: &Args) -> Val {
    if let Some(id) = synchronizes(a) {
        b.try_set_status(a.source, if id == cn::TOX { cn::PSN } else { id }, a.target, Fx::NONE);
    }
    Val::U
}
//= 355e876d ability:specialorder.onStart
pub fn specialorder_start(b: &mut Battle, _: &Args) -> Val {
    raise(b, SPA)
}
//= c00a7f02 ability:spicyspray.onDamagingHit
pub fn spicyspray_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    b.try_set_status(a.source, cn::BRN, a.target, Fx::NONE);
    Val::U
}
//= 8172e9e6 ability:stalwart.onModifyMove
pub fn stalwart_modify_move(b: &mut Battle, a: &Args) -> Val {
    super::p::propellertail_modify_move(b, a);
    b.mm(a.fx.m).flags |= mf::BYPASSSUB;
    Val::U
}
//= f78a41f9 ability:swordofruin.onStart
pub fn swordofruin_start(b: &mut Battle, a: &Args) -> Val {
    ruin_start(b, a)
}
//= 819b8cf0 ability:swordofruin.onAnyModifyDef
pub fn swordofruin_modify_def(b: &mut Battle, a: &Args) -> Val {
    ruin(b, a, 1, true)
}
//= 8641799d ability:seedsower.onDamagingHit
pub fn seedsower_damaging_hit(b: &mut Battle, _: &Args) -> Val {
    b.set_terrain(cn::GRASSYTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= 919eef3f ability:sharpness.onBasePower
pub fn sharpness_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::SLICING) { b.chain_modify(1.5, 1.0) } else { Val::U }
}
//= a9b1b237 ability:snowwarning.onStart
pub fn snowwarning_start(b: &mut Battle, _: &Args) -> Val {
    b.set_weather(cn::SNOWSCAPE, NONE, Fx::NONE);
    Val::U
}
//= 2d1e7c1d ability:supersweetsyrup.onStart
pub fn supersweetsyrup_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.p(p).syrup_triggered {
        return Val::U;
    }
    b.pm(p).syrup_triggered = true;
    add!(b, "|-ability|{}|Supersweet Syrup", b.nm(p));
    for t in b.foes(p, false) {
        if b.has_vol(t, cn::SUBSTITUTE) {
            add!(b, "|-immune|{}", b.nm(t));
        } else {
            b.boost(Boosts::of(&[(EVA, -1)]), t, p, Fx::NONE, true, false);
        }
    }
    Val::U
}
//= 735b563d ability:supremeoverlord.onStart
/// `d[0]`: `fallen`.
pub fn supremeoverlord_start(b: &mut Battle, a: &Args) -> Val {
    let n = b.sides[b.p(a.target).side as usize].total_fainted.min(5);
    if n > 0 {
        add!(b, "|-activate|{}|ability: Supreme Overlord", b.nm(a.target));
        add!(b, "|-start|{}|fallen{n}|[silent]", b.nm(a.target));
        b.stm().d[0] = n as i16;
    }
    Val::U
}
//= 184cb766 ability:supremeoverlord.onEnd
pub fn supremeoverlord_end(b: &mut Battle, a: &Args) -> Val {
    let n = b.st().d[0];
    if n != 0 && !b.p(a.target).being_called_back {
        add!(b, "|-end|{}|fallen{n}|[silent]", b.nm(a.target));
    }
    Val::U
}
//= 31b389b2 ability:supremeoverlord.onBasePower
pub fn supremeoverlord_base_power(b: &mut Battle, _: &Args) -> Val {
    match b.st().d[0] {
        0 => Val::U,
        n => b.chain_modify([4096.0, 4506.0, 4915.0, 5325.0, 5734.0, 6144.0][n as usize], 4096.0),
    }
}
