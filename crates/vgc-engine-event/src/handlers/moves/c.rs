//! Handlers on moves, and on the conditions Showdown defines with them: C.

use super::super::prelude::*;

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
    let mut l = [0u8; 4];
    let mut n = 0;
    let own = b.types(a.target);
    for s in b.p(a.target).slots() {
        let t = b.md(s.id).ty;
        if s.id != mv::CURSE && !own.has(t) {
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
