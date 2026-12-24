//! Handlers on abilities, and on their conditions: E.

use super::super::prelude::*;

//= baa24bde ability:effectspore.onDamagingHit
pub fn effectspore_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    if b.makes_contact(a.fx.m, a.source) && b.run_status_immunity(a.source, cn::POWDER, false) {
        let s = match b.prng.random(100) {
            0..11 => cn::SLP,
            11..21 => cn::PAR,
            21..30 => cn::PSN,
            _ => return Val::U,
        };
        b.try_set_status(a.source, s, a.target, Fx::NONE);
    }
    Val::U
}
//= 47ceeed9 ability:effectspore.onDamagingHit
pub fn effectspore_damaging_hit_g4(b: &mut Battle, a: &Args) -> Val {
    if touched(b, a) && b.random_chance(3.0, 10) {
        let s = [cn::SLP, cn::PAR, cn::PSN][b.prng.random(3) as usize];
        b.try_set_status(a.source, s, a.target, Fx::NONE);
    }
    Val::U
}
