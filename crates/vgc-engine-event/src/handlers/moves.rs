//! Handlers written on moves.

use super::List;
use super::prelude::*;

pub const H: List = &[
    (0x03b71e59, protect_prepare_hit),
    (0x7a37fe7d, protect_hit),
    (0xd67d07ec, fakeout_try),
    (0x8669a33c, focuspunch_before_turn),
    (0x5c791feb, focuspunch_try),
    (0x15e08ee1, knockoff_after_hit),
    (0x76ac336a, leechseed_try_immunity),
    (0xc41d0b08, pursuit_base_power),
    (0xb3f75592, pursuit_before_turn),
    (0x1b64e952, pursuit_modify_move),
    (0x232804a8, sleeptalk_try),
    (0x0fa6bd03, sleeptalk_hit),
    (0xa0fc5e24, sleeptalk_try_hit),
    (0xd575ab00, struggle_modify_move),
    (0xd6d3e876, substitute_try_hit),
    (0x5be98560, substitute_hit),
    (0x3ce6fbda, gyroball_base_power),
    (0x26509a39, rest_try),
    (0xad17abba, rest_hit),
    (0x6efa939e, batonpass_hit),
    (0x5b427bf9, batonpass_self_hit),
    (0xc908fa77, attract_try_immunity),
];

fn protect_prepare_hit(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.will_act() && b.run_event(ev::STALL_MOVE, a.target, NONE, Fx::NONE, Val::U).truthy())
}
fn protect_hit(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::STALL, NONE, Fx::NONE);
    Val::U
}
fn fakeout_try(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).active_move_actions > 1 {
        b.hint("Fake Out only works on your first turn out.", false, NONE);
        return Val::F;
    }
    Val::U
}
fn focuspunch_before_turn(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::FOCUSPUNCH, NONE, Fx::NONE);
    Val::U
}
fn focuspunch_try(b: &mut Battle, a: &Args) -> Val {
    if b.vol(a.target, cn::FOCUSPUNCH).is_some_and(|s| s.d[0] != 0) {
        b.attr_last_move("[still]");
        add!(b, "|cant|{}|Focus Punch|Focus Punch", b.nm(a.target));
        return Val::Null;
    }
    Val::U
}
fn knockoff_after_hit(b: &mut Battle, a: &Args) -> Val {
    let item = Eff::it(b.p(a.target).item);
    if item.id() == 0 {
        return Val::U;
    }
    if b.run_event(ev::TAKE_ITEM, a.target, a.source, a.fx, Val::E(item)).truthy() {
        b.pm(a.target).item = 0;
        b.pm(a.target).item_knocked_off = true;
        b.touch();
        add!(b, "|-enditem|{}|{}|[from] move: Knock Off|[of] {}", b.nm(a.target), b.name(item), b.nm(a.source));
        if b.gen_ == 4 {
            b.hint("In Gen 4, Knock Off makes the Pok\u{e9}mon unable to obtain a new item.", true, NONE);
        }
    }
    Val::U
}
fn leechseed_try_immunity(b: &mut Battle, a: &Args) -> Val {
    Val::b(!b.has_type(a.target, ty::GRASS))
}
fn leaving(b: &Battle, t: P) -> bool {
    is_poke(t) && (b.p(t).being_called_back || b.p(t).switch_flag != SW_NO)
}
fn pursuit_base_power(b: &mut Battle, a: &Args) -> Val {
    let bp = b.m(a.fx.m).bp as f64;
    Val::N(if leaving(b, a.source) { bp * 2.0 } else { bp })
}
fn pursuit_before_turn(b: &mut Battle, a: &Args) -> Val {
    b.add_volatile(a.target, cn::PURSUIT, a.target, Fx::of(Eff::mv(mv::PURSUIT)));
    Val::U
}
/// `onModifyMove(move, source, target)`
fn pursuit_modify_move(b: &mut Battle, a: &Args) -> Val {
    if leaving(b, a.source) {
        let k = b.mm(a.fx.m);
        k.acc = None;
        k.props |= mp::TRACKS_TARGET;
    }
    Val::U
}
fn sleeptalk_try(b: &mut Battle, a: &Args) -> Val {
    Val::b(b.p(a.target).status == cn::SLP || b.has_ability(a.target, ab::COMATOSE))
}
fn sleeptalk_hit(b: &mut Battle, a: &Args) -> Val {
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
fn sleeptalk_try_hit(b: &mut Battle, a: &Args) -> Val {
    Val::b(!b.has_vol(a.target, cn::CHOICELOCK) && !b.has_vol(a.target, cn::ENCORE))
}
fn struggle_modify_move(b: &mut Battle, a: &Args) -> Val {
    b.mm(a.fx.m).ty = ty::UNKNOWN;
    Val::U
}
fn substitute_try_hit(b: &mut Battle, a: &Args) -> Val {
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
fn substitute_hit(b: &mut Battle, a: &Args) -> Val {
    b.direct_damage(b.p(a.target).maxhp as f64 / 4.0, NONE, NONE, Fx::NONE);
    Val::U
}
fn gyroball_base_power(b: &mut Battle, a: &Args) -> Val {
    let foe = b.get_stat(a.source, SPE, false, false);
    let own = b.get_stat(a.target, SPE, false, false);
    Val::N(((25.0 * foe / own.max(1.0)).floor() + 1.0).min(150.0))
}
fn rest_try(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    let k = *b.p(p);
    if k.status == cn::SLP || b.has_ability(p, ab::COMATOSE) {
        return Val::F;
    }
    if k.hp == k.maxhp {
        add!(b, "|-fail|{}|heal", b.nm(p));
        return Val::Null;
    }
    for i in [ab::INSOMNIA, ab::VITALSPIRIT] {
        if b.has_ability(p, i) {
            add!(b, "|-fail|{}|[from] ability: {}|[of] {}", b.nm(p), b.name(Eff::ab(i)), b.nm(p));
            return Val::Null;
        }
    }
    Val::U
}
fn rest_hit(b: &mut Battle, a: &Args) -> Val {
    let r = b.set_status(a.target, cn::SLP, a.source, a.fx, false);
    if !r.truthy() {
        return r;
    }
    b.pm(a.target).status_state.d = [3, 3, 0, 0];
    b.heal_t(b.p(a.target).maxhp as f64);
    Val::U
}
fn batonpass_hit(b: &mut Battle, a: &Args) -> Val {
    if b.can_switch(b.p(a.target).side) == 0 || b.has_vol(a.target, cn::COMMANDED) {
        b.attr_last_move("[still]");
        add!(b, "|-fail|{}", b.nm(a.target));
        return Val::NotFail;
    }
    Val::U
}
fn batonpass_self_hit(b: &mut Battle, a: &Args) -> Val {
    b.pm(a.target).skip_pursuit = true;
    Val::U
}
pub fn opposite(b: &Battle, x: P, y: P) -> bool {
    use crate::dex::Gender::{F, M};
    matches!((b.p(x).gender, b.p(y).gender), (M, F) | (F, M))
}
fn attract_try_immunity(b: &mut Battle, a: &Args) -> Val {
    Val::b(opposite(b, a.target, a.source))
}
