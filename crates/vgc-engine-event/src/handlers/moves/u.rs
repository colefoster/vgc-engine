//! Handlers on moves, and on the conditions Showdown defines with them: U.

use super::super::prelude::*;

//= 93859de6 condition:uproar.durationCallback
pub fn uproar_duration_g4(b: &mut Battle, _: &Args) -> Val {
    Val::N(b.prng.range(3, 7) as f64)
}
