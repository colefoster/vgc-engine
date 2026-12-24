//! Handlers on moves, and on the conditions Showdown defines with them: D.

use super::super::prelude::*;

//= c7a2d42f condition:dig.onImmunity
pub fn dig_immunity(_: &mut Battle, a: &Args) -> Val {
    if a.relay == Val::E(Eff::cn(cn::SANDSTORM)) || a.relay == Val::E(Eff::cn(cn::HAIL)) { Val::F } else { Val::U }
}
