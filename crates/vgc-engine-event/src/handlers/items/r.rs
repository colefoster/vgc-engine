//! Handlers on items, and on their conditions: R.

use super::super::prelude::*;
use crate::ids::sp;

//= 8b2d8593 item:rawstberry.onUpdate
pub fn rawstberry_update(b: &mut Battle, a: &Args) -> Val {
    eat_for_status(b, a, &[cn::BRN])
}
//= 0b8661e8 item:rawstberry.onEat
pub fn rawstberry_eat(b: &mut Battle, a: &Args) -> Val {
    cure_of_status(b, a, &[cn::BRN])
}
//= 24a0c4cb item:redorb.onSwitchIn
pub fn redorb_switch_in(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.is_active && k.base_species == sp::GROUDON && !k.transformed {
        b.forme_change(a.target, sp::GROUDONPRIMAL, b.effect, true, "");
    }
    Val::U
}
//= f55159b7 item:redorb.onTakeItem
pub fn redorb_take_item(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.base_base(a.target) != sp::GROUDON)
}
//= 910207ab item:rindoberry.onSourceModifyDamage
pub fn rindoberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::GRASS)
}
//= bcf8c8b0 item:rockgem.onSourceTryPrimaryHit
pub fn rockgem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::ROCK)
}
//= 376f1ba9 item:rockincense.onBasePower item:stoneplate.onBasePower
pub fn rockincense_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::ROCK)
}
//= 8c984bd3 item:roseliberry.onSourceModifyDamage
pub fn roseliberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::FAIRY)
}
//= 341e5233 item:redcard.onAfterMoveSecondary
pub fn redcard_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    let (t, s) = (a.target, a.source);
    if !is_poke(s) || s == t || b.p(s).hp == 0 || b.p(t).hp == 0 || a.fx.m == NOMV || b.mc(a) == Cat::Status {
        return Val::U;
    }
    let k = b.p(s);
    if !k.is_active || b.can_switch(k.side) == 0 || k.force_switch_flag || b.p(t).force_switch_flag {
        return Val::U;
    }
    if b.use_item(t, s, Fx::NONE) && b.run_event(ev::DRAG_OUT, s, t, a.fx, Val::U).truthy() {
        b.pm(s).force_switch_flag = true;
    }
    Val::U
}
//= c6a009af item:rockyhelmet.onDamagingHit
pub fn rockyhelmet_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) {
        b.damage(b.base_maxhp(a.source) / 6.0, a.source, a.target, Fx::NONE);
    }
    Val::U
}
//= adfc1a53 item:rockyhelmet.onDamagingHit
pub fn rockyhelmet_damaging_hit_g6(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::CONTACT) {
        hurt_and_faint(b, a, 6.0);
    }
    Val::U
}
//= 81761b8f item:roomservice.onStart
pub fn roomservice_start(b: &mut Battle, a: &Args) -> Val {
    if !b.ignoring_item(a.target) && b.field.pseudo.get(cn::TRICKROOM).is_some() {
        b.use_item(a.target, NONE, Fx::NONE);
    }
    Val::U
}
//= 76d9c259 item:roomservice.onAnyPseudoWeatherChange
pub fn roomservice_pseudo_weather_change(b: &mut Battle, _: &Args) -> Val {
    let p = b.st().target;
    if b.field.pseudo.get(cn::TRICKROOM).is_some() {
        b.use_item(p, p, Fx::NONE);
    }
    Val::U
}
//= 8db33f14 item:rowapberry.onDamagingHit
pub fn rowapberry_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    retaliation_berry(b, a, Cat::Special)
}
//= 63016b52 item:rowapberry.onDamagingHit
pub fn rowapberry_damaging_hit_g6(b: &mut Battle, a: &Args) -> Val {
    retaliation_berry_g6(b, a, Cat::Special)
}
//= a9164fb8 item:rustedshield.onTakeItem
pub fn rustedshield_take(b: &mut Battle, a: &Args) -> Val {
    bound_to(b, a, 889)
}
//= 3645b4bd item:rustedsword.onTakeItem
pub fn rustedsword_take(b: &mut Battle, a: &Args) -> Val {
    bound_to(b, a, 888)
}
