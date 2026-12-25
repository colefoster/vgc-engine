//! Handlers on abilities, and on their conditions: V.

use super::super::prelude::*;

//= 1da72da4 ability:voltabsorb.onTryHit
pub fn voltabsorb_try_hit(b: &mut Battle, a: &Args) -> Val {
    absorb(b, a, ty::ELECTRIC)
}
//= 1e7c78e5 ability:victorystar.onAnyModifyAccuracy
pub fn victorystar_modify_accuracy(b: &mut Battle, a: &Args) -> Val {
    if b.is_ally(a.source, b.st().target) && matches!(a.relay, Val::N(_)) { b.chain_modify(4506.0, 4096.0) } else { Val::U }
}
//= 9a485432 ability:vitalspirit.onUpdate
pub fn vitalspirit_update(b: &mut Battle, a: &Args) -> Val {
    super::l::cure_own(b, a, &[cn::SLP])
}
//= dc4a385e ability:vitalspirit.onSetStatus
pub fn vitalspirit_set_status(b: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::SLP)) { super::l::no_status(b, a) } else { Val::U }
}
//= 0b695162 ability:vitalspirit.onTryAddVolatile
pub fn vitalspirit_try_add_volatile(b: &mut Battle, a: &Args) -> Val {
    if a.relay != Val::E(Eff::cn(cn::YAWN)) {
        return Val::U;
    }
    add!(b, "|-immune|{}|[from] ability: Vital Spirit", b.nm(a.target));
    Val::Null
}
//= a817e253 ability:voltabsorb.onTryHit
pub fn voltabsorb_try_hit_g3(b: &mut Battle, a: &Args) -> Val {
    if b.m(a.fx.m).id == mv::THUNDERWAVE { Val::U } else { absorb(b, a, ty::ELECTRIC) }
}
//= 9c8c22ef ability:vesselofruin.onStart
pub fn vesselofruin_start(b: &mut Battle, a: &Args) -> Val {
    ruin_start(b, a)
}
//= 528436ff ability:vesselofruin.onAnyModifySpA
pub fn vesselofruin_modify_sp_a(b: &mut Battle, a: &Args) -> Val {
    ruin(b, a, 2, false)
}
