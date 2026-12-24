//! Handlers on moves, and on the conditions Showdown defines with them: D.

#[allow(unused_imports)]
use super::super::prelude::*;
//= c7a2d42f condition:dig.onImmunity +2
pub fn dig_immunity(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::SANDSTORM)) || a.relay == Val::E(Eff::cn(cn::HAIL)) { Val::F } else { Val::U }
}
