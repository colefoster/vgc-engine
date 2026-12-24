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

//= 59ef678e move:triplekick.basePowerCallback
pub fn triplekick_base_power(b: &mut Battle, a: &Args) -> Val {
    Val::N(10.0 * b.m(a.fx.m).hit as f64)
}
//= e2e8658d move:thief.secondaries[0].onHit
pub fn thief_hit_g2(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    if b.p(p).item != 0 || b.has_vol(p, cn::GEM) {
        return Val::U;
    }
    let i = b.take_item(t, p);
    if i == 0 {
        return Val::U;
    }
    if !b.set_item(p, i, NONE, Fx::NONE) {
        b.pm(t).item = i;
        b.touch();
        return Val::U;
    }
    add!(b, "|-item|{}|{}|[from] move: Thief|[of] {}", b.nm(p), b.name(Eff::it(i)), b.nm(t));
    Val::U
}
//= ff315aff move:triattack.onHit
pub fn triattack_hit_g2(b: &mut Battle, a: &Args) -> Val {
    let s = [cn::PAR, cn::FRZ, cn::BRN][b.prng.random(3) as usize];
    b.mm(a.fx.m).status_roll = s;
    Val::U
}
//= 4e0bc892 move:triattack.secondaries[0].onHit
pub fn triattack_secondary_g2(b: &mut Battle, a: &Args) -> Val {
    let s = b.m(a.fx.m).status_roll;
    if s != 0 {
        b.try_set_status(a.target, s, a.source, Fx::NONE);
    }
    Val::U
}
//= fb4614df condition:toxic.onSourceInvulnerability
pub fn toxic_source_invulnerability(b: &mut Battle, a: &Args) -> Val {
    if a.fx.m != NOMV && a.source == b.state.owner { Val::ZERO } else { Val::U }
}
//= f5a373b0 condition:toxic.onSourceAccuracy
pub fn toxic_source_accuracy(b: &mut Battle, a: &Args) -> Val {
    if a.fx.m != NOMV && a.source == b.st().target { Val::T } else { Val::U }
}
//= 5ab94b2d move:toxic.onPrepareHit
pub fn toxic_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    if b.has_type(a.source, ty::POISON) {
        b.add_volatile(a.source, cn::TOXIC, NONE, Fx::NONE);
    }
    Val::U
}
//= f5cfccce condition:torment.onStart
pub fn torment_start(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::DYNAMAX) {
        b.delete_vol(a.target, cn::TORMENT);
        return Val::F;
    }
    if a.fx.e == Eff::mv(mv::GMAXMELTDOWN) {
        b.stm().duration = 3;
    }
    add!(b, "|-start|{}|Torment", b.nm(a.target));
    Val::U
}
//= 2c6d5c91 condition:torment.onDisableMove
pub fn torment_disable_move(b: &mut Battle, a: &Args) -> Val {
    let id = b.p(a.target).last_move;
    if id != 0 && id != mv::STRUGGLE {
        b.disable_move(a.target, id, false, Fx::NONE);
    }
    Val::U
}
//= 3a140376 condition:torment.onEnd
pub fn torment_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Torment", b.nm(a.target));
    Val::U
}
//= f6c56879 move:thief.onAfterHit
pub fn thief_after_hit(b: &mut Battle, a: &Args) -> Val {
    let (t, p) = (a.target, a.source);
    if b.p(p).item != 0 || b.has_vol(p, cn::GEM) {
        return Val::U;
    }
    let i = b.take_item(t, p);
    if i != 0 && super::b::hand_over(b, i, t, p, a.fx) {
        let name = b.name(Eff::it(i));
        add!(b, "|-enditem|{}|{name}|[silent]|[from] move: Thief|[of] {}", b.nm(t), b.nm(p));
        add!(b, "|-item|{}|{name}|[from] move: Thief|[of] {}", b.nm(p), b.nm(t));
    }
    Val::U
}
//= ee38a6df move:triattack.secondaries[0].onHit
pub fn triattack_secondary(b: &mut Battle, a: &Args) -> Val {
    let s = [cn::BRN, cn::PAR, cn::FRZ][b.prng.random(3) as usize];
    b.try_set_status(a.target, s, a.source, Fx::NONE);
    Val::U
}
//= 8d10ac92 move:trick.onHit
pub fn trick_hit(b: &mut Battle, a: &Args) -> Val {
    swap_items(b, a, "Trick")
}
/// Trick and Switcheroo.
pub fn swap_items(b: &mut Battle, a: &Args, name: &str) -> Val {
    let (t, p) = (a.target, a.source);
    let yours = try_take(b, t, p);
    let mine = try_take(b, p, p);
    let (y, m) = (yours.unwrap_or(0), mine.unwrap_or(0));
    let ok = yours.is_ok() && mine.is_ok() && (y != 0 || m != 0) && {
        let mut may = |i: u16, from: P, to: P| {
            let e = Eff::it(i);
            i == 0 || b.single(ev::TAKE_ITEM, crate::dex::pre::ON, e, b.iref(from), to, from, a.fx, Val::E(e)).truthy()
        };
        may(m, p, t) && may(y, t, p)
    };
    if !ok {
        for (p, i) in [(t, y), (p, m)] {
            if i != 0 {
                b.pm(p).item = i;
                b.touch_poke(p);
            }
        }
        return Val::F;
    }
    add!(b, "|-activate|{}|move: {name}|[of] {}", b.nm(p), b.nm(t));
    for (to, got, lost) in [(t, m, y), (p, y, m)] {
        if got != 0 {
            b.set_item(to, got, NONE, Fx::NONE);
            add!(b, "|-item|{}|{}|[from] move: {name}", b.nm(to), b.name(Eff::it(got)));
        } else {
            add!(b, "|-enditem|{}|{}|[silent]|[from] move: {name}", b.nm(to), b.name(Eff::it(lost)));
        }
    }
    Val::U
}
//= e1ca6346 condition:tailwind.durationCallback
pub fn tailwind_duration(b: &mut Battle, a: &Args) -> Val {
    persistent_duration(b, a.source, "Tailwind", 4.0)
}
//= 233c5dc5 condition:tailwind.durationCallback
pub fn tailwind_duration_g4(b: &mut Battle, a: &Args) -> Val {
    persistent_duration(b, a.source, "Tailwind", 3.0)
}
//= 18cba0dd condition:tailwind.onSideStart
pub fn tailwind_side_start(b: &mut Battle, a: &Args) -> Val {
    let long = is_poke(a.source) && b.has_ability(a.source, ab::PERSISTENT);
    side_line(b, a, "-sidestart", if long { "move: Tailwind|[persistent]" } else { "move: Tailwind" })
}
//= 3db00bdd condition:tailwind.onSideEnd
pub fn tailwind_side_end(b: &mut Battle, a: &Args) -> Val {
    side_line(b, a, "-sideend", "move: Tailwind")
}
//= aaf83a8b condition:tailwind.onModifySpe
pub fn tailwind_modify_spe(b: &mut Battle, _: &Args) -> Val {
    b.chain_modify(2.0, 1.0)
}
//= a1fdbf28 condition:tailwind.onModifySpe
pub fn tailwind_modify_spe_g4(_: &mut Battle, a: &Args) -> Val {
    Val::N(a.relay.n0() * 2.0)
}
//= 36d0ed72 condition:toxicspikes.onSideStart
/// `d[0]`: layers.
pub fn toxicspikes_start(b: &mut Battle, a: &Args) -> Val {
    b.stm().d[0] = 1;
    side_line(b, a, "-sidestart", "move: Toxic Spikes")
}
//= 45f0e97f condition:toxicspikes.onSideRestart
pub fn toxicspikes_restart(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] >= 2 {
        return Val::F;
    }
    b.stm().d[0] += 1;
    side_line(b, a, "-sidestart", "move: Toxic Spikes")
}
fn toxic_spikes(b: &mut Battle, p: P, safe: impl Fn(&mut Battle) -> bool) -> Val {
    if !b.is_grounded(p, false).truthy() {
        return Val::U;
    }
    let side = b.p(p).side;
    if b.has_type(p, ty::POISON) {
        add!(b, "|-sideend|{}|move: Toxic Spikes|[of] {}", b.side_nm(side), b.nm(p));
        b.remove_side_condition(side, cn::TOXICSPIKES);
    } else if !safe(b) {
        let s = if b.st().d[0] >= 2 { cn::TOX } else { cn::PSN };
        let by = b.sides[side as usize ^ 1].active[0];
        b.try_set_status(p, s, by, Fx::NONE);
    }
    Val::U
}
//= a465e581 condition:toxicspikes.onSwitchIn
pub fn toxicspikes_switch_in(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    toxic_spikes(b, p, |b| b.has_type(p, ty::STEEL) || b.has_item(p, it::HEAVYDUTYBOOTS))
}
//= fc0e1616 condition:toxicspikes.onEntryHazard
pub fn toxicspikes_entry_hazard_g4(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    toxic_spikes(b, p, |b| b.has_vol(p, cn::SUBSTITUTE) || b.has_type(p, ty::STEEL) || b.has_ability(p, ab::MAGICGUARD))
}
//= e53a3eb0 move:trumpcard.basePowerCallback
pub fn trumpcard_base_power(b: &mut Battle, a: &Args) -> Val {
    let k = *b.m(a.fx.m);
    let by = k.source_effect;
    // The PP of the move that called it. Instruct uses the target's own slot.
    let slot = if by.is_none() || by == Eff::mv(mv::INSTRUCT) {
        b.p(a.target).slot(k.id)
    } else if by.kind() == Kind::Move {
        b.p(a.target).slot(by.id())
    } else {
        None
    };
    Val::N(match slot.map(|s| s.pp) {
        Some(0) => 200.0,
        Some(1) => 80.0,
        Some(2) => 60.0,
        Some(3) => 50.0,
        _ => 40.0,
    })
}
//= 29c304ea move:telekinesis.onTry
pub fn telekinesis_try(b: &mut Battle, a: &Args) -> Val {
    if b.field.pseudo.get(cn::GRAVITY).is_some() {
        b.attr_last_move("[still]");
        add!(b, "|cant|{}|move: Gravity|{}", b.nm(a.target), b.name(a.fx.e));
        return Val::Null;
    }
    Val::U
}
//= 002650d4 condition:telekinesis.onStart
pub fn telekinesis_start(b: &mut Battle, a: &Args) -> Val {
    use crate::ids::sp;
    let p = a.target;
    if matches!(b.base_base(p), sp::DIGLETT | sp::DUGTRIO | sp::PALOSSAND | sp::SANDYGAST) || b.p(p).base_species == sp::GENGARMEGA {
        add!(b, "|-immune|{}", b.nm(p));
        return Val::Null;
    }
    if b.has_vol(p, cn::SMACKDOWN) || b.has_vol(p, cn::INGRAIN) {
        return Val::F;
    }
    add!(b, "|-start|{}|Telekinesis", b.nm(p));
    Val::U
}
//= 9dd56484 condition:telekinesis.onAccuracy
pub fn telekinesis_accuracy(b: &mut Battle, a: &Args) -> Val {
    if a.fx.m != NOMV && !b.m(a.fx.m).is(mp::OHKO) { Val::T } else { Val::U }
}
//= fb24195b condition:telekinesis.onUpdate
pub fn telekinesis_update(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).base_species == crate::ids::sp::GENGARMEGA {
        b.delete_vol(a.target, cn::TELEKINESIS);
        add!(b, "|-end|{}|Telekinesis|[silent]", b.nm(a.target));
    }
    Val::U
}
//= 391a093e condition:telekinesis.onEnd
pub fn telekinesis_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Telekinesis", b.nm(a.target));
    Val::U
}
//= f1e7506e move:technoblast.onModifyType
/// `runEvent('Drive')`: only Drives answer it, each with its type.
pub fn technoblast_modify_type(b: &mut Battle, a: &Args) -> Val {
    if !b.ignoring_item(a.target) {
        let t = b.dex.items[b.p(a.target).item as usize].drive;
        b.mm(a.fx.m).ty = if t == 0 { ty::NORMAL } else { t };
    }
    Val::U
}
//= 13da3926 move:thousandarrows.onEffectiveness
pub fn thousandarrows_effectiveness(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) != ty::GROUND || !is_poke(a.target) || b.run_immunity_to(a.target, ty::GROUND) || !b.has_type(a.target, ty::FLYING) {
        return Val::U;
    }
    Val::ZERO
}
//= d599d7b2 move:thousandwaves.onHit
pub fn thousandwaves_hit(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.source).is_active {
        b.add_linked_volatile(a.target, cn::TRAPPED, a.source, a.fx, cn::TRAPPER);
    }
    Val::U
}
//= 2e82b9cc move:topsyturvy.onHit
pub fn topsyturvy_hit(b: &mut Battle, a: &Args) -> Val {
    let l = &mut b.pm(a.target).boosts;
    if l.iter().all(|&x| x == 0) {
        return Val::F;
    }
    l.iter_mut().for_each(|x| *x = -*x);
    add!(b, "|-invertboost|{}|[from] move: Topsy-Turvy", b.nm(a.target));
    Val::U
}
//= f1533de3 move:trickortreat.onHit
pub fn trickortreat_hit(b: &mut Battle, a: &Args) -> Val {
    let t = a.target;
    if b.has_type(t, ty::GHOST) || !b.add_type(t, ty::GHOST) {
        return Val::F;
    }
    add!(b, "|-start|{}|typeadd|Ghost|[from] move: Trick-or-Treat", b.nm(t));
    if b.per_half == 2 && b.p(t).position == 1 {
        if let Some(i) = b.will_move(t) {
            if b.queue[i].mv == mv::CURSE {
                b.queue[i].target_loc = -1;
            }
        }
    }
    Val::U
}
/// A sound move that Throat Chop stops.
fn chopped(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if k.z_or_max || !k.flag(mf::SOUND) {
        return Val::U;
    }
    add!(b, "|cant|{}|move: Throat Chop", b.nm(a.target));
    Val::F
}
//= e8fd1be0 condition:throatchop.onBeforeMove
pub fn throatchop_before_move(b: &mut Battle, a: &Args) -> Val {
    chopped(b, a)
}
//= 1bfc532d condition:throatchop.onModifyMove
pub fn throatchop_modify_move(b: &mut Battle, a: &Args) -> Val {
    chopped(b, a)
}
//= 45b872bf condition:throatchop.onDisableMove
pub fn throatchop_disable_move(b: &mut Battle, a: &Args) -> Val {
    for i in 0..b.p(a.target).slots().len() {
        let id = b.p(a.target).slots()[i].id;
        if b.md(id).flag(mf::SOUND) {
            b.disable_move(a.target, id, false, Fx::NONE);
        }
    }
    Val::U
}
//= 9be564f3 condition:throatchop.onStart
pub fn throatchop_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Throat Chop|[silent]", b.nm(a.target));
    Val::U
}
//= 37721f02 condition:throatchop.onEnd
pub fn throatchop_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Throat Chop|[silent]", b.nm(a.target));
    Val::U
}
//= ebaf2fc8 move:throatchop.secondaries[0].onHit
pub fn throatchop_secondary(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::THROATCHOP, NONE, Fx::NONE);
    Val::U
}
//= a5948b9c condition:tarshot.onStart
pub fn tarshot_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Tar Shot", b.nm(a.target));
    Val::U
}
//= 34d304c6 condition:tarshot.onEffectiveness
pub fn tarshot_effectiveness(b: &mut Battle, a: &Args) -> Val {
    if b.mt(a) != ty::FIRE || !is_poke(a.target) || b.types(a.target).list().first().is_none_or(|&t| a.source != TYPE0 + t) {
        return Val::U;
    }
    Val::N(a.relay.n0() + 1.0)
}
//= fa001d00 condition:taunt.onEnd
pub fn taunt_end_g3(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|move: Taunt|[silent]", b.nm(a.target));
    Val::U
}
//= 5e2b592a move:teatime.onHitField
pub fn teatime_hit_field(b: &mut Battle, a: &Args) -> Val {
    let mut l = crate::battle::Mons::EMPTY;
    for p in b.all_active(false) {
        if b.run_event(ev::INVULNERABILITY, p, a.source, a.fx, Val::U) == Val::F {
            add!(b, "|-miss|{}|{}", b.nm(a.source), b.nm(p));
        } else if b.run_event(ev::TRY_HIT, p, a.source, a.fx, Val::U).truthy() && b.dex.items[b.p(p).item as usize].is_berry {
            l.push(p);
        }
    }
    add!(b, "|-fieldactivate|move: Teatime");
    if l.n == 0 {
        add!(b, "|-fail|{}|move: Teatime", b.nm(a.source));
        b.attr_last_move("[still]");
        return Val::NotFail;
    }
    for p in l {
        b.eat_item(p, true, NONE, Fx::NONE);
    }
    Val::U
}
//= 515fd116 move:teleport.onTry
pub fn teleport_try(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.can_switch(b.p(a.target).side) > 0)
}
//= ae8219a1 move:terrainpulse.onModifyMove
pub fn terrainpulse_modify_move(b: &mut Battle, a: &Args) -> Val {
    if b.field.terrain != 0 && b.is_grounded(a.target, false).truthy() {
        b.mm(a.fx.m).bp *= 2;
    }
    Val::U
}
//= a696d498 move:terrainpulse.onModifyType
pub fn terrainpulse_modify_type(b: &mut Battle, a: &Args) -> Val {
    if b.is_grounded(a.target, false).truthy() {
        let t = match b.field.terrain {
            cn::ELECTRICTERRAIN => ty::ELECTRIC,
            cn::GRASSYTERRAIN => ty::GRASS,
            cn::MISTYTERRAIN => ty::FAIRY,
            cn::PSYCHICTERRAIN => ty::PSYCHIC,
            _ => return Val::U,
        };
        b.mm(a.fx.m).ty = t;
    }
    Val::U
}
//= eed167d8 move:tripleaxel.basePowerCallback
pub fn tripleaxel_base_power(b: &mut Battle, a: &Args) -> Val {
    Val::N(20.0 * b.m(a.fx.m).hit as f64)
}
//= 12b83835 move:takeheart.onHit
pub fn takeheart_hit(b: &mut Battle, a: &Args) -> Val {
    let success = b.boost(Boosts::of(&[(SPA, 1), (SPD, 1)]), NONE, NONE, Fx::NONE, false, false).truthy();
    Val::b(b.cure_status(a.target, false) || success)
}
//= 26183268 move:terablast.basePowerCallback
pub fn terablast_base_power(b: &mut Battle, a: &Args) -> Val {
    Val::N(b.m(a.fx.m).bp as f64)
}
//= ffd8b518 move:terablast.onPrepareHit
//= 92d8bb9f move:terablast.onModifyType
//= e2efcde0 move:terablast.onModifyMove
//= b3cbc4d6 move:terastarstorm.onModifyType
//= 53e88b9a move:terastarstorm.onModifyMove
/// Terapagos-Stellar is a Tera form too.
pub fn terablast_nothing(b: &mut Battle, a: &Args) -> Val {
    needs_tera(b, a)
}
//= 052e9cac move:temperflare.basePowerCallback
pub fn temperflare_base_power(b: &mut Battle, a: &Args) -> Val {
    super::s::stompingtantrum_base_power(b, a)
}
//= 6fb0c11a move:tidyup.onHit
pub fn tidyup_hit(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let mut success = false;
    for q in b.all_active(false) {
        success |= b.remove_volatile(q, cn::SUBSTITUTE);
    }
    let own = b.p(p).side;
    for side in [own, own ^ 1] {
        for c in [cn::SPIKES, cn::TOXICSPIKES, cn::STEALTHROCK, cn::STICKYWEB, cn::GMAXSTEELSURGE] {
            if b.remove_side_condition(side, c) {
                add!(b, "|-sideend|{}|{}", b.side_nm(side), b.name(Eff::cn(c)));
                success = true;
            }
        }
    }
    if success {
        add!(b, "|-activate|{}|move: Tidy Up", b.nm(p));
    }
    let up = b.boost(Boosts::of(&[(ATK, 1), (SPE, 1)]), p, p, Fx::NONE, false, true).truthy();
    Val::b(up || success)
}
