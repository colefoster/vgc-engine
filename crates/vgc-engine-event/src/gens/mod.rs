//! Engine-script overrides (`data/mods/genN/scripts.ts`), one table per generation.

pub mod gen4;

use crate::battle::Battle;
use crate::val::*;

/// The engine functions a generation may replace.
pub struct Scripts {
    pub modify_damage: fn(&mut Battle, f64, P, P, u8, bool) -> f64,
    pub hit_step_invulnerability: fn(&mut Battle, &[P], P, u8, &mut [Val]) -> bool,
    pub hit_step_accuracy: fn(&mut Battle, &[P], P, u8, &mut [Val]) -> bool,
    pub recoil_round: fn(f64) -> f64,
}

pub static BASE: Scripts = Scripts {
    modify_damage: Battle::modify_damage,
    hit_step_invulnerability: Battle::hit_step_invulnerability,
    hit_step_accuracy: Battle::hit_step_accuracy,
    recoil_round: |x| (x + 0.5).floor(),
};

pub fn scripts(gen_: u8) -> &'static Scripts {
    match gen_ {
        4 => &gen4::SCRIPTS,
        _ => &BASE,
    }
}
