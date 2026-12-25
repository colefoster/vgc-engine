//! Engine-script overrides (`data/mods/genN/scripts.ts`): one table per generation, each built on the next newer one's
//! as Showdown's mods inherit. A generation replaces a function by naming its own in its table; nothing outside `gens/`
//! changes. Every function that `scripts.ts` of gens 1-4 replaces has a place here.

pub mod champions;
pub mod gen1;
pub mod gen2;
pub mod gen3;
pub mod gen4;

use crate::battle::{Battle, Mons};
use crate::dex::HitFx;
use crate::val::*;

/// The engine functions a generation may replace.
pub struct Scripts {
    /// Runs once, before the battle's first event (`init` of gens 1-3 changes data; the generator has done that).
    pub init: fn(&mut Battle),
    /// `pokemon.getStat`.
    pub get_stat: fn(&mut Battle, P, usize, bool, bool) -> f64,
    /// `pokemon.getActionSpeed`.
    pub action_speed_of: fn(&mut Battle, P) -> f64,
    /// `pokemon.boostBy`, one stat.
    pub boost_by: fn(&mut Battle, P, usize, i8) -> i8,
    /// `pokemon.clearBoosts`.
    pub clear_boosts: fn(&mut Battle, P),
    /// `pokemon.modifyStat` (gen 1).
    pub modify_stat: fn(&mut Battle, P, usize, f64),
    /// `pokemon.deductPP`.
    pub deduct_pp: fn(&mut Battle, P, u16, u8) -> u8,
    /// `battle.boost`.
    pub boost: fn(&mut Battle, Boosts, P, P, Fx, bool, bool) -> Val,
    /// `battle.checkFainted`.
    pub check_fainted: fn(&mut Battle),
    /// `actions.runMove`.
    pub run_move: fn(&mut Battle, u16, P, i8, Fx, bool, P),
    /// `actions.useMove`.
    pub use_move: fn(&mut Battle, u8, P, Option<P>, Fx) -> Val,
    /// `actions.useMoveInner`.
    pub use_move_inner: fn(&mut Battle, u8, P, Option<P>, Fx) -> Val,
    /// `actions.tryMoveHit`. In gens 1-3 it takes one target.
    pub try_move_hit: fn(&mut Battle, &Mons, P, u8) -> Val,
    /// `actions.moveHit`.
    pub move_hit: fn(&mut Battle, P, P, u8, Option<&'static HitFx>, bool, bool) -> Val,
    /// `actions.getDamage`.
    pub get_damage: fn(&mut Battle, P, P, u8, bool) -> Val,
    /// `actions.modifyDamage`.
    pub modify_damage: fn(&mut Battle, f64, P, P, u8, bool) -> f64,
    /// `actions.hitStepInvulnerabilityEvent`.
    pub hit_step_invulnerability: fn(&mut Battle, &[P], P, u8, &mut [Val]) -> bool,
    /// `actions.hitStepAccuracy`.
    pub hit_step_accuracy: fn(&mut Battle, &[P], P, u8, &mut [Val]) -> bool,
    /// The rounding in `actions.applyRecoilDamage`.
    pub recoil_round: fn(f64) -> f64,
}

pub const BASE: Scripts = Scripts {
    init: |_| {},
    get_stat: Battle::base_get_stat,
    action_speed_of: Battle::base_action_speed_of,
    boost_by: Battle::base_boost_by,
    clear_boosts: Battle::base_clear_boosts,
    modify_stat: Battle::base_modify_stat,
    deduct_pp: Battle::base_deduct_pp,
    boost: Battle::base_boost,
    check_fainted: Battle::base_check_fainted,
    run_move: Battle::base_run_move,
    use_move: Battle::base_use_move,
    use_move_inner: Battle::base_use_move_inner,
    try_move_hit: Battle::base_try_move_hit,
    move_hit: Battle::base_move_hit,
    get_damage: Battle::base_get_damage,
    modify_damage: Battle::base_modify_damage,
    hit_step_invulnerability: Battle::base_hit_step_invulnerability,
    hit_step_accuracy: Battle::base_hit_step_accuracy,
    recoil_round: |x| (x + 0.5).floor(),
};

pub fn scripts(gen_: u8) -> &'static Scripts {
    static NEW: Scripts = BASE;
    static G4: Scripts = gen4::SCRIPTS;
    static G3: Scripts = gen3::SCRIPTS;
    static G2: Scripts = gen2::SCRIPTS;
    static G1: Scripts = gen1::SCRIPTS;
    match gen_ {
        1 => &G1,
        2 => &G2,
        3 => &G3,
        4 => &G4,
        _ => &NEW,
    }
}

/// The calls, by the names everything else uses.
#[allow(clippy::too_many_arguments)]
impl Battle {
    pub fn get_stat(&mut self, p: P, stat: usize, unboosted: bool, unmodified: bool) -> f64 {
        (self.dex.scripts.get_stat)(self, p, stat, unboosted, unmodified)
    }
    pub fn pokemon_action_speed(&mut self, p: P) -> f64 {
        (self.dex.scripts.action_speed_of)(self, p)
    }
    pub fn boost_by(&mut self, p: P, stat: usize, by: i8) -> i8 {
        (self.dex.scripts.boost_by)(self, p, stat, by)
    }
    pub fn clear_boosts(&mut self, p: P) {
        (self.dex.scripts.clear_boosts)(self, p)
    }
    pub fn modify_stat(&mut self, p: P, stat: usize, by: f64) {
        (self.dex.scripts.modify_stat)(self, p, stat, by)
    }
    pub fn deduct_pp(&mut self, p: P, id: u16, amount: u8) -> u8 {
        (self.dex.scripts.deduct_pp)(self, p, id, amount)
    }
    pub fn boost(&mut self, boost: Boosts, target: P, source: P, fx: Fx, secondary: bool, is_self: bool) -> Val {
        (self.dex.scripts.boost)(self, boost, target, source, fx, secondary, is_self)
    }
    pub fn check_fainted(&mut self) {
        (self.dex.scripts.check_fainted)(self)
    }
    pub fn run_move(&mut self, id: u16, p: P, loc: i8, source: Fx, external: bool, original: P) {
        (self.dex.scripts.run_move)(self, id, p, loc, source, external, original)
    }
    pub fn use_move(&mut self, m: u8, p: P, target: Option<P>, source: Fx) -> Val {
        (self.dex.scripts.use_move)(self, m, p, target, source)
    }
    pub fn use_move_inner(&mut self, m: u8, p: P, target: Option<P>, source: Fx) -> Val {
        (self.dex.scripts.use_move_inner)(self, m, p, target, source)
    }
    pub fn try_move_hit(&mut self, targets: &Mons, p: P, m: u8) -> Val {
        (self.dex.scripts.try_move_hit)(self, targets, p, m)
    }
    pub fn move_hit(&mut self, t: P, p: P, m: u8, d: Option<&'static HitFx>, secondary: bool, is_self: bool) -> Val {
        (self.dex.scripts.move_hit)(self, t, p, m, d, secondary, is_self)
    }
    pub fn get_damage(&mut self, p: P, t: P, m: u8, quiet: bool) -> Val {
        (self.dex.scripts.get_damage)(self, p, t, m, quiet)
    }
    pub fn modify_damage(&mut self, base: f64, p: P, t: P, m: u8, quiet: bool) -> f64 {
        (self.dex.scripts.modify_damage)(self, base, p, t, m, quiet)
    }
    pub fn hit_step_invulnerability(&mut self, targets: &[P], p: P, m: u8, res: &mut [Val]) -> bool {
        (self.dex.scripts.hit_step_invulnerability)(self, targets, p, m, res)
    }
    pub fn hit_step_accuracy(&mut self, targets: &[P], p: P, m: u8, res: &mut [Val]) -> bool {
        (self.dex.scripts.hit_step_accuracy)(self, targets, p, m, res)
    }
}
