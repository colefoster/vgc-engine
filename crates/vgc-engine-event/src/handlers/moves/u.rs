//! Handlers on moves, and on the conditions Showdown defines with them: U.

use super::super::prelude::*;

//= 93859de6 condition:uproar.durationCallback
pub fn uproar_duration_g4(b: &mut Battle, _: &Args) -> Val {
    Val::N(b.prng.range(3, 7) as f64)
}
//= 65658d0f move:uproar.onTryHit
pub fn uproar_try_hit(b: &mut Battle, a: &Args) -> Val {
    let s = b.p(a.target).side as usize;
    for i in 0..b.per_half as usize {
        for s in [s, s ^ 1] {
            let p = b.sides[s].active[i];
            if p != NONE && b.p(p).status == cn::SLP {
                b.cure_status(p, false);
            }
        }
    }
    Val::U
}
//= 79ac1e8f condition:uproar.onStart
pub fn uproar_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-start|{}|Uproar", b.nm(a.target));
    Val::U
}
//= cf68f907 condition:uproar.onResidual
pub fn uproar_residual(b: &mut Battle, a: &Args) -> Val {
    let p = a.target;
    if b.has_vol(p, cn::THROATCHOP) {
        b.remove_volatile(p, cn::UPROAR);
        return Val::U;
    }
    if b.p(p).last_move == mv::STRUGGLE {
        b.delete_vol(p, cn::UPROAR);
    }
    add!(b, "|-start|{}|Uproar|[upkeep]", b.nm(p));
    Val::U
}
//= 842bd720 condition:uproar.onEnd
pub fn uproar_end(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-end|{}|Uproar", b.nm(a.target));
    Val::U
}
//= 724bf3e9 condition:uproar.onAnySetStatus
pub fn uproar_any_set_status(b: &mut Battle, a: &Args) -> Val {
    if a.relay != Val::E(Eff::cn(cn::SLP)) {
        return Val::U;
    }
    let tail = if a.target == b.st().target { "|[msg]" } else { "" };
    add!(b, "|-fail|{}|slp|[from] Uproar{tail}", b.nm(a.target));
    Val::Null
}
//= e1bc6d9c move:upperhand.onTry
/// `onTry(source, target)`: `a.source` is the target.
pub fn upperhand_try(b: &mut Battle, a: &Args) -> Val {
    let Some(i) = b.will_move(a.source) else { return Val::F };
    let q = b.queue[i];
    if q.prio <= 0 || b.md(q.mv).cat == Cat::Status { Val::F } else { Val::U }
}
