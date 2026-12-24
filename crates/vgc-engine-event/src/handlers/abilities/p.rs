//! Handlers on abilities, and on their conditions: P.

use super::super::prelude::*;
use crate::ids::sp;
use crate::battle::Mons;
use crate::dex::Tg;
use crate::ids::af;

//= 1aa21334 ability:parentalbond.onPrepareHit
pub fn parentalbond_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if k.cat == Cat::Status
        || k.multihit != Multihit::None
        || k.flag(mf::NOPARENTALBOND | mf::CHARGE | mf::FUTUREMOVE)
        || k.spread_hit
        || k.is(mp::OHKO | mp::IS_Z | mp::IS_MAX)
    {
        return Val::U;
    }
    k.multihit = Multihit::Fixed(2);
    k.parental_bond = true;
    Val::U
}
//= 91913eed ability:parentalbond.onSourceModifySecondaries
pub fn parentalbond_secondaries(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if k.parental_bond && k.id == mv::SECRETPOWER && k.hit < 2 {
        b.secs.retain(|f| f.volatile == cn::FLINCH);
        return Val::S;
    }
    Val::U
}
//= cf8ed82d ability:pastelveil.onAllySetStatus
pub fn pastelveil_ally_set_status(b: &mut Battle, a: &Args) -> Val {
    if !poisons(a) {
        return Val::U;
    }
    if super::l::by_status_move(b, a) {
        add!(b, "|-block|{}|ability: Pastel Veil|[of] {}", b.nm(a.target), b.nm(b.st().target));
    }
    Val::F
}
//= 01de4336 ability:pastelveil.onAnySwitchIn +1
/// `this.effect.onStart.call(this, holder)`: a plain call, not an event.
pub fn start_again(b: &mut Battle, _: &Args) -> Val {
    b.callback(b.effect.e, ev::START, b.st().target, NONE, Fx::NONE);
    Val::U
}
//= 2ab22ba3 ability:pastelveil.onSetStatus
pub fn pastelveil_set_status(b: &mut Battle, a: &Args) -> Val {
    if poisons(a) { super::l::no_status(b, a) } else { Val::U }
}
//= d8314253 ability:pastelveil.onStart
pub fn pastelveil_start(b: &mut Battle, a: &Args) -> Val {
    for t in b.allies(b.p(a.target).side, false) {
        if POISONED.contains(&b.p(t).status) {
            add!(b, "|-activate|{}|ability: Pastel Veil", b.nm(a.target));
            b.cure_status(t, false);
        }
    }
    Val::U
}
//= 52e6d955 ability:pastelveil.onUpdate
pub fn pastelveil_update(b: &mut Battle, a: &Args) -> Val {
    super::l::cure_own(b, a, &POISONED)
}
//= 8388d9bb ability:perishbody.onDamagingHit
pub fn perishbody_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.makes_contact(a.fx.m, a.source) || b.has_vol(a.source, cn::PERISHSONG) {
        return Val::U;
    }
    add!(b, "|-ability|{}|Perish Body", b.nm(a.target));
    b.add_volatile(a.source, cn::PERISHSONG, NONE, Fx::NONE);
    b.add_volatile(a.target, cn::PERISHSONG, NONE, Fx::NONE);
    Val::U
}
//= fb4d746e ability:pickpocket.onAfterMoveSecondary
pub fn pickpocket_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    if !is_poke(p) || p == t || !b.m(a.fx.m).flag(mf::CONTACT) {
        return Val::U;
    }
    let k = b.p(t);
    if k.item != 0 || k.switch_flag != SW_NO || k.force_switch_flag || b.p(p).switch_flag == SW_YES {
        return Val::U;
    }
    let i = b.take_item(p, t);
    if i == 0 {
        return Val::U;
    }
    if !b.set_item(t, i, NONE, Fx::NONE) {
        b.pm(p).item = i;
        b.touch();
        return Val::U;
    }
    let name = b.name(Eff::it(i));
    add!(b, "|-enditem|{}|{name}|[silent]|[from] ability: Pickpocket|[of] {}", b.nm(p), b.nm(p));
    add!(b, "|-item|{}|{name}|[from] ability: Pickpocket|[of] {}", b.nm(t), b.nm(p));
    Val::U
}
//= 23e1a5ab ability:pickup.onResidual
pub fn pickup_residual(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.p(p).item != 0 {
        return Val::U;
    }
    let mut l = Mons::EMPTY;
    b.all_active(false).into_iter().filter(|&t| b.p(t).last_item != 0 && b.p(t).used_item_this_turn && b.is_adjacent(p, t)).for_each(|t| l.push(t));
    if l.n == 0 {
        return Val::U;
    }
    let t = l.v[b.prng.random(l.n as u32) as usize];
    let i = std::mem::take(&mut b.pm(t).last_item);
    add!(b, "|-item|{}|{}|[from] ability: Pickup", b.nm(p), b.name(Eff::it(i)));
    b.set_item(p, i, NONE, Fx::NONE);
    Val::U
}
/// The moves an ability leaves their type: Z-Moves with power, and those in `keep` unless they are Max Moves.
pub fn keeps_type(b: &mut Battle, a: &Args, keep: &[u16]) -> bool {
    let k = *b.m(a.fx.m);
    if k.id == mv::TERABLAST {
        b.stop("not ported: engine.Terastallize, Tera Blast");
    }
    let max = b.active_move != NOMV && b.m(b.active_move).is(mp::IS_MAX);
    (keep.contains(&k.id) && !max) || (k.is(mp::IS_Z) && k.cat != Cat::Status)
}
/// Pixilate and the like: Normal moves become `t`.
pub fn normal_becomes(b: &mut Battle, a: &Args, t: u8) -> Val {
    const KEEP: [u16; 7] = [mv::JUDGMENT, mv::MULTIATTACK, mv::NATURALGIFT, mv::REVELATIONDANCE, mv::TECHNOBLAST, mv::TERRAINPULSE, mv::WEATHERBALL];
    if b.mt(a) == ty::NORMAL && !keeps_type(b, a, &KEEP) {
        let by = b.effect.e.id();
        let k = b.mm(a.fx.m);
        k.ty = t;
        k.type_changer = by;
    }
    Val::U
}
//= 85127985 ability:pixilate.onModifyType
pub fn pixilate_modify_type(b: &mut Battle, a: &Args) -> Val {
    normal_becomes(b, a, ty::FAIRY)
}
//= 156e3195 ability:plus.onModifySpA
pub fn plus_modify_spa_g4(b: &mut Battle, a: &Args) -> Val {
    super::m::plus_minus(b, super::m::other_allies(b, a.target), &[ab::MINUS])
}
//= 142d8979 ability:plus.onModifySpA
pub fn plus_modify_spa_g3(b: &mut Battle, _: &Args) -> Val {
    super::m::plus_minus(b, b.all_active(false), &[ab::MINUS])
}
fn poison_by_chance(b: &mut Battle, a: &Args, num: f64, den: u32) -> Val {
    if b.random_chance(num, den) {
        b.try_set_status(a.source, cn::PSN, a.target, Fx::NONE);
    }
    Val::U
}
//= 61458896 ability:poisonheal.onDamage
pub fn poisonheal_damage(b: &mut Battle, a: &Args) -> Val {
    if a.fx.e == Eff::cn(cn::PSN) || a.fx.e == Eff::cn(cn::TOX) {
        b.heal_t(b.base_maxhp(a.target) / 8.0);
        return Val::F;
    }
    Val::U
}
//= b08852bc ability:poisonpoint.onDamagingHit
pub fn poisonpoint_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) { poison_by_chance(b, a, 3.0, 10) } else { Val::U }
}
//= 3d5e793a ability:poisonpoint.onDamagingHit
pub fn poisonpoint_damaging_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) { poison_by_chance(b, a, 3.0, 10) } else { Val::U }
}
//= 399abe1b ability:poisonpoint.onDamagingHit
pub fn poisonpoint_damaging_hit_g3(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) { poison_by_chance(b, a, 1.0, 3) } else { Val::U }
}
//= b58b520b ability:poisontouch.onSourceDamagingHit
pub fn poisontouch_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    if b.has_ability(t, ab::SHIELDDUST) || b.has_item(t, it::COVERTCLOAK) {
        return Val::U;
    }
    // Showdown asks for the Protective Pads of the Pokemon that was hit.
    if b.makes_contact(a.fx.m, t) && b.random_chance(3.0, 10) {
        b.try_set_status(t, cn::PSN, a.source, Fx::NONE);
    }
    Val::U
}
//= b08f2e92 ability:powerconstruct.onResidual
pub fn powerconstruct_residual(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = b.p(p);
    if b.base_base(p) != sp::ZYGARDE || k.transformed || k.hp == 0 || k.species == sp::ZYGARDECOMPLETE || k.hp > k.maxhp / 2 {
        return Val::U;
    }
    add!(b, "|-activate|{}|ability: Power Construct", b.nm(p));
    b.forme_change(p, sp::ZYGARDECOMPLETE, b.effect, true, "");
    let mega = if b.sides[b.p(p).side as usize].mega_used { 0 } else { b.can_mega_evo(p) };
    let k = b.pm(p);
    k.can_mega = mega;
    k.forme_regression = true;
    Val::U
}
//= 9df2f793 ability:powerofalchemy.onAllyFaint +1
pub fn receiver_ally_faint(b: &mut Battle, a: &Args) -> Val {
    let (me, k) = (b.st().target, b.p(a.target).ability);
    if b.p(me).hp == 0 || b.dex.abilities[k as usize].flags & af::NORECEIVER != 0 || matches!(k, 0 | ab::NOABILITY) {
        return Val::U;
    }
    b.set_ability(me, k, a.target, Fx::NONE, false, false);
    Val::U
}
//= b7c22e67 ability:powerspot.onAllyBasePower
pub fn powerspot_base_power(b: &mut Battle, a: &Args) -> Val {
    if a.target != b.st().target { b.chain_modify(5325.0, 4096.0) } else { Val::U }
}
/// `move.category === 'Status'` of a queued move. Recharge has no category.
pub fn is_status(b: &Battle, a: &Args) -> bool {
    a.fx.m != NOMV && b.m(a.fx.m).id != mv::NONE && b.mc(a) == Cat::Status
}
//= e8cda21e ability:prankster.onModifyPriority
pub fn prankster_modify_priority(b: &mut Battle, a: &Args) -> Val {
    if !is_status(b, a) {
        return Val::U;
    }
    b.mm(a.fx.m).prankster = true;
    Val::N(a.relay.n0() + 1.0)
}
//= 994cf855 ability:pressure.onDeductPP
pub fn pressure_deduct_pp(b: &mut Battle, a: &Args) -> Val {
    if b.is_ally(a.target, a.source) { Val::U } else { Val::N(1.0) }
}
//= 722f31b9 ability:pressure.onDeductPP
pub fn pressure_deduct_pp_g4(_: &mut Battle, a: &Args) -> Val {
    if a.target == a.source { Val::U } else { Val::N(1.0) }
}
//= da10dbfd ability:pressure.onStart
pub fn pressure_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-ability|{}|Pressure", b.nm(a.target));
    Val::U
}
//= dc601a0b ability:pressure.onStart
pub fn pressure_start_g3(b: &mut Battle, a: &Args) -> Val {
    if b.log.is_some() {
        let line = format!("|-ability|{}|Pressure|[silent]", b.nm(a.target));
        b.split(b.p(a.target).side, line, String::new());
    }
    Val::U
}
//= 18883ae8 ability:primordialsea.onAnySetWeather
pub fn primordialsea_set_weather(b: &mut Battle, a: &Args) -> Val {
    let strong = matches!(a.fx.e.id(), cn::DESOLATELAND | cn::PRIMORDIALSEA | cn::DELTASTREAM);
    if b.field.weather == cn::PRIMORDIALSEA && !strong { Val::F } else { Val::U }
}
//= 76d0520e ability:primordialsea.onEnd
pub fn primordialsea_end(b: &mut Battle, a: &Args) -> Val {
    if b.field.weather_state.source != a.target {
        return Val::U;
    }
    if let Some(t) = b.all_active(false).into_iter().find(|&t| t != a.target && b.has_ability(t, ab::PRIMORDIALSEA)) {
        b.field.weather_state.source = t;
        return Val::U;
    }
    b.clear_weather();
    Val::U
}
//= f3eba526 ability:primordialsea.onStart
pub fn primordialsea_start(b: &mut Battle, _: &Args) -> Val {
    b.set_weather(cn::PRIMORDIALSEA, NONE, Fx::NONE);
    Val::U
}
//= 03a89bce ability:prismarmor.onSourceModifyDamage
pub fn prismarmor_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.hit_data(a, a.source).type_mod > 0 { b.chain_modify(0.75, 1.0) } else { Val::U }
}
//= 13a26b19 ability:propellertail.onModifyMove +1
pub fn propellertail_modify_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    k.props = if k.tg == Tg::Scripted { k.props & !mp::TRACKS_TARGET } else { k.props | mp::TRACKS_TARGET };
    Val::U
}
//= 77b5a1bf ability:protean.onPrepareHit
pub fn protean_prepare_hit_g8(b: &mut Battle, a: &Args) -> Val {
    super::l::become_move_type(b, a)
}
//= 1e9eb178 ability:psychicsurge.onStart
pub fn psychicsurge_start(b: &mut Battle, _: &Args) -> Val {
    b.set_terrain(cn::PSYCHICTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= 4fc6a75e ability:punkrock.onBasePower
pub fn punkrock_base_power(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::SOUND) { b.chain_modify(5325.0, 4096.0) } else { Val::U }
}
//= b7b903a4 ability:punkrock.onSourceModifyDamage
pub fn punkrock_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::SOUND) { b.chain_modify(0.5, 1.0) } else { Val::U }
}
const POISONED: [u16; 2] = [cn::PSN, cn::TOX];
fn poisons(a: &Args) -> bool {
    a.relay == Val::E(Eff::cn(cn::PSN)) || a.relay == Val::E(Eff::cn(cn::TOX))
}
//= 2d37cf33 ability:piercingdrill.onHitProtect +1
/// `onHitProtect(source, target, move)`: `a.target` attacks `a.source`.
pub fn piercingdrill_hit_protect(b: &mut Battle, a: &Args) -> Val {
    if !b.m(a.fx.m).flag(mf::CONTACT) {
        return Val::U;
    }
    let (at, by) = (b.slot_ix(a.source) as usize, b.effect.e.id());
    let h = &mut b.mm(a.fx.m).hits[at];
    h.bypass_protect = true;
    h.bypass_by = by;
    Val::F
}
//= 0873ce0b ability:poisonpuppeteer.onAnyAfterSetStatus
pub fn poisonpuppeteer_after_set_status(b: &mut Battle, a: &Args) -> Val {
    let p = a.source;
    if is_poke(p) && b.p(p).base_species == sp::PECHARUNT && p == b.st().target && p != a.target && b.et(a.fx.e) == Et::Move && poisons(a) {
        b.add_volatile(a.target, cn::CONFUSION, NONE, Fx::NONE);
    }
    Val::U
}
//= 7584a1ba ability:protosynthesis.onWeatherChange
pub fn protosynthesis_weather_change(b: &mut Battle, a: &Args) -> Val {
    if b.effective_weather() == cn::SUNNYDAY {
        b.add_volatile(a.target, cn::PROTOSYNTHESIS, NONE, Fx::NONE);
    } else if b.vol(a.target, cn::PROTOSYNTHESIS).is_none_or(|s| s.d[1] == 0) {
        b.remove_volatile(a.target, cn::PROTOSYNTHESIS);
    }
    Val::U
}
//= 8915919a ability:protosynthesis.onEnd
pub fn protosynthesis_end(b: &mut Battle, a: &Args) -> Val {
    b.delete_vol(a.target, cn::PROTOSYNTHESIS);
    add!(b, "|-end|{}|Protosynthesis|[silent]", b.nm(a.target));
    Val::U
}
//= 981968c0 ability:purifyingsalt.onSetStatus
pub fn purifyingsalt_set_status(b: &mut Battle, a: &Args) -> Val {
    if gives_status(b, a) {
        add!(b, "|-immune|{}|[from] ability: Purifying Salt", b.nm(a.target));
    }
    Val::F
}
//= 0466f8bd ability:purifyingsalt.onTryAddVolatile
pub fn purifyingsalt_try_add_volatile(b: &mut Battle, a: &Args) -> Val {
    if a.relay != Val::E(Eff::cn(cn::YAWN)) {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] ability: Purifying Salt", b.nm(a.target));
    Val::Null
}
//= 6ad86feb ability:purifyingsalt.onSourceModifyAtk
//= f58d62a9 ability:purifyingsalt.onSourceModifySpA
pub fn purifyingsalt_modify(b: &mut Battle, a: &Args) -> Val {
    of_type(b, a, ty::GHOST, 0.5, 1.0)
}
