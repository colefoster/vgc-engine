//! Handlers written on items.

use super::List;
use super::prelude::*;

pub const H: List = &[
    (0x9d1cca24, blacksludge_residual),
    (0x098e2196, half_more),
    (0x219057e3, choice_after_move),
    (0x6ca026e6, half_more),
    (0x21588b3f, half_more),
    (0xe8c92691, eat_nothing),
    (0xf114c07b, custapberry_before_turn),
    (0x93e5ac50, custapberry_custap),
    (0x04632d56, flameorb_residual),
    (0x51dfaee5, focussash_try_hit),
    (0xa3c68e98, leftovers_residual),
    (0xf838344a, lifeorb_base_power),
    (0x0589b190, lifeorb_modify_damage),
    (0x8a569e07, toxicorb_residual),
    (0xc211f7fc, sitrusberry_update),
    (0x8e52039d, sitrusberry_try_eat),
    (0x8de95f03, sitrusberry_eat),
    (0xf7c940d7, lumberry_after_set_status),
    (0x044ba2b7, lumberry_update),
    (0xbf9e7876, lumberry_eat),
    (0xba022485, shucaberry_modify_damage),
    (0x37db1e30, expertbelt_modify_damage),
];

fn blacksludge_residual(b: &mut Battle, a: &Args) -> Val {
    let hp = b.base_maxhp(a.target);
    if b.has_type(a.target, ty::POISON) {
        b.heal_t(hp / 16.0);
    } else {
        b.dmg(hp / 8.0);
    }
    Val::U
}
/// Choice Band, Specs and Scarf (the Dynamax check matters in gen 8 only).
fn half_more(b: &mut Battle, a: &Args) -> Val {
    if b.has_vol(a.target, cn::DYNAMAX) { Val::U } else { b.chain_modify(1.5, 1.0) }
}
fn choice_after_move(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::CHOICELOCK, NONE, Fx::NONE);
    Val::U
}
fn eat_nothing(_: &mut Battle, _: &Args) -> Val {
    Val::U
}
fn custapberry_before_turn(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = *b.p(p);
    let (hp, max) = (k.hp as f64, k.maxhp as f64);
    if hp <= max / 4.0 || (hp <= max / 2.0 && k.ability == ab::GLUTTONY) {
        let Some(i) = b.will_move(p) else { return Val::U };
        if !b.queue.list().iter().any(|x| x.ch == Ch::Move && x.pokemon != p) {
            return Val::U;
        }
        let m = b.queue.v[i];
        b.insert_choice(Action { event: ev::CUSTAP, priority: m.priority + 0.1, mv: m.mv, target_loc: m.target_loc, ..Action::new(Ch::Event, p) });
    }
    Val::U
}
fn custapberry_custap(b: &mut Battle, a: &Args) -> Val {
    let Some(i) = b.will_move(a.target) else { return Val::U };
    let action = b.queue.v[i];
    if b.eat_item(a.target, false, NONE, Fx::NONE) {
        b.cancel_action(a.target);
        add!(b, "|-activate|{}|item: Custap Berry|[consumed]", b.nm(a.target));
        b.rerun_action(action);
    }
    Val::U
}
fn flameorb_residual(b: &mut Battle, a: &Args) -> Val {
    b.try_set_status(a.target, cn::BRN, a.target, Fx::NONE);
    Val::U
}
fn toxicorb_residual(b: &mut Battle, a: &Args) -> Val {
    b.try_set_status(a.target, cn::TOX, a.target, Fx::NONE);
    Val::U
}
fn focussash_try_hit(b: &mut Battle, a: &Args) -> Val {
    if a.target != a.source && b.p(a.target).hp == b.p(a.target).maxhp {
        b.add_volatile(a.target, cn::FOCUSSASH, NONE, Fx::NONE);
    }
    Val::U
}
fn leftovers_residual(b: &mut Battle, a: &Args) -> Val {
    b.heal_t(b.base_maxhp(a.target) / 16.0);
    Val::U
}
fn lifeorb_base_power(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.source, cn::SUBSTITUTE) {
        b.add_volatile(a.target, cn::LIFEORB, NONE, Fx::NONE);
    }
    a.relay
}
fn lifeorb_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).flag(mf::FUTUREMOVE) { Val::U } else { Val::N(a.relay.n0() * 1.3) }
}
fn sitrusberry_update(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.hp as f64 <= k.maxhp as f64 / 2.0 {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
/// `onTryEatItem(item, pokemon)`
fn sitrusberry_try_eat(b: &mut Battle, a: &Args) -> Val {
    let x = b.base_maxhp(a.target) / 4.0;
    if b.run_event(ev::TRY_HEAL, a.target, NONE, b.effect, Val::N(x)).truthy() { Val::U } else { Val::F }
}
fn sitrusberry_eat(b: &mut Battle, a: &Args) -> Val {
    b.heal_t(b.base_maxhp(a.target) / 4.0);
    Val::U
}
fn lumberry_after_set_status(b: &mut Battle, a: &Args) -> Val {
    b.eat_item(a.target, false, NONE, Fx::NONE);
    Val::U
}
fn lumberry_update(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).status != 0 || b.has_vol(a.target, cn::CONFUSION) {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
fn lumberry_eat(b: &mut Battle, a: &Args) -> Val {
    b.cure_status(a.target, false);
    b.remove_volatile(a.target, cn::CONFUSION);
    Val::U
}
/// `onSourceModifyDamage(damage, source, target, move)`: `a.target` attacks, `a.source` holds the berry.
fn shucaberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    if b.mt(a) != ty::GROUND || b.hit_data(a, t).type_mod <= 0 {
        return Val::U;
    }
    let k = b.m(a.fx.m);
    if b.has_vol(t, cn::SUBSTITUTE) && !k.flag(mf::BYPASSSUB) && !(k.infiltrates && b.gen_ >= 6) {
        return Val::U;
    }
    if !b.eat_item(t, false, NONE, Fx::NONE) {
        return Val::U;
    }
    add!(b, "|-enditem|{}|{}|[weaken]", b.nm(t), b.name(b.effect.e));
    b.chain_modify(0.5, 1.0)
}
fn expertbelt_modify_damage(b: &mut Battle, a: &Args) -> Val {
    if b.hit_data(a, a.source).type_mod > 0 { b.chain_modify(4915.0, 4096.0) } else { Val::U }
}
