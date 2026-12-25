//! `data/mods/champions/scripts.ts`: a mod of gen 9. The branches inside long functions (`hitStepMoveHitLoop`,
//! `spreadMoveHit`, `modifyDamage`) ask `dex.champions` where they are.

use super::Scripts;
use crate::battle::Battle;
use crate::dex::mp;
use crate::ids::cn;
use crate::val::*;

pub const SCRIPTS: Scripts = Scripts { action_speed_of, ..super::BASE };

/// How a format turns a set into stats (`statModify`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spread {
    /// EVs and IVs.
    Evs,
    /// Stat Points at level 50.
    Points,
    /// Stat Points with the Level Clause Mod.
    PointsByLevel,
}

/// Trick Room negates the Speed, without the 13 bits of the other formats.
fn action_speed_of(b: &mut Battle, p: P) -> f64 {
    let s = b.get_stat(p, SPE, false, false);
    if b.field.pseudo.get(cn::TRICKROOM).is_some() { -s } else { s }
}

impl Spread {
    /// One stat before its nature; `i` 0 is HP.
    pub fn raw(self, i: usize, base: u8, iv: u8, ev: u8, level: u8) -> u32 {
        let (base, ev, lv) = (base as u32, ev as u32, level as u32);
        match self {
            Spread::Points => base + ev + if i == 0 { 75 } else { 20 },
            // The first point gives 4 EVs and the others 8.
            Spread::PointsByLevel => (2 * base + 31 + (2 * ev).saturating_sub(1)) * lv / 100 + if i == 0 { lv + 10 } else { 5 },
            Spread::Evs => {
                let x = 2 * base + iv as u32 + ev / 4;
                if i == 0 { (x + 100) * lv / 100 + 10 } else { x * lv / 100 + 5 }
            }
        }
    }
}

impl Battle {
    /// `calculatePP`: PP Ups are always there.
    pub fn champions_pp(&self, id: u16) -> u8 {
        let d = self.md(id);
        if d.is(mp::NO_PP_BOOSTS) { d.pp } else { (d.pp / 5 + 1) * 4 }
    }
}
