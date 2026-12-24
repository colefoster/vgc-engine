//! Handlers on items, and on their conditions: D.

use super::super::prelude::*;
use crate::ids::sp;
//= d64f1c56 item:darkgem.onSourceTryPrimaryHit
pub fn darkgem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::DARK)
}
//= eaa4db74 item:deepseascale.onModifySpD
pub fn deepseascale_modify_spd(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).base_species == sp::CLAMPERL { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 2529bf72 item:deepseascale.onModifySpD
pub fn deepseascale_modify_spd_g4(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species == sp::CLAMPERL { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= ec698910 item:deepseatooth.onModifySpA
pub fn deepseatooth_modify_spa(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).base_species == sp::CLAMPERL { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= dec9d0ad item:deepseatooth.onModifySpA
pub fn deepseatooth_modify_spa_g4(b: &mut Battle, a: &Args) -> Val {
    if b.p(a.target).species == sp::CLAMPERL { b.chain_modify(2.0, 1.0) } else { Val::U }
}
//= 7012f30a item:destinyknot.onAttract
pub fn destinyknot_attract(b: &mut Battle, a: &Args) -> Val {
    if is_poke(a.source) && a.source != a.target && !b.has_vol(a.source, cn::ATTRACT) {
        b.add_volatile(a.source, cn::ATTRACT, a.target, Fx::NONE);
    }
    Val::U
}
//= f3916514 item:dracoplate.onBasePower
pub fn dracoplate_base_power(b: &mut Battle, a: &Args) -> Val {
    typed_item(b, a, ty::DRAGON)
}
//= c7884e02 item:dragonfang.onModifySpA
pub fn dragonfang_modify_spa(b: &mut Battle, a: &Args) -> Val {
    typed_item_g3(b, a, ty::DRAGON)
}
//= 7e5dcfe8 item:dracoplate.onTakeItem
pub fn plate_take(b: &mut Battle, a: &Args) -> Val {
    bound_to(b, a, 493)
}
//= 9c624923 item:dragongem.onSourceTryPrimaryHit
pub fn dragongem_try_primary_hit(b: &mut Battle, a: &Args) -> Val {
    use_gem(b, a, ty::DRAGON)
}
