//! Handlers on abilities, and on their conditions: K.

use super::super::prelude::*;
use crate::dex::pre;

//= 8bd4a368 ability:keeneye.onTryBoost
pub fn keeneye_try_boost(b: &mut Battle, a: &Args) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    if a.source == a.target || x.get(ACC).unwrap_or(0) >= 0 {
        return Val::U;
    }
    x.delete(ACC);
    if !has_secondaries(b, a) {
        let n = b.nm(a.target);
        add!(b, "|-fail|{n}|unboost|accuracy|[from] ability: Keen Eye|[of] {n}");
    }
    Val::B(x)
}
//= e9e6f22c ability:klutz.onStart
pub fn klutz_start(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    b.single(ev::END, pre::ON, Eff::it(b.p(p).item), b.iref(p), p, NONE, Fx::NONE, Val::U);
    Val::U
}
