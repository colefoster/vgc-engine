//! The battle's state: fixed-size arrays and integers, no heap.

use crate::battle::Mons;
use crate::dex::{Cat, Gender, MoveData, SelfDestruct, Tg, Hd, HitFx, Multihit, SelfSwitch};
use crate::ids::mv;
use crate::val::*;

/// Showdown's `EffectState`: the common fields and four numbers each effect names for itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct EffectState {
    /// The effect's id in its own id space.
    pub id: u16,
    pub source_effect: Eff,
    /// The state's identity (Showdown compares the object).
    pub serial: u32,
    pub effect_order: u32,
    pub target: P,
    pub source: P,
    /// `side * 2 + position` + 1; 0 = unset.
    pub source_slot: u8,
    pub duration: u8,
    pub slot_condition: bool,
    pub started: bool,
    pub ending: bool,
    /// `linkedPokemon`, a bit each, and `linkedStatus` (`Battle::add_linked_volatile`).
    pub linked: u16,
    pub linked_status: u16,
    /// `effectState.targetLoc`; 0 = unset.
    pub target_loc: i8,
    /// A move id.
    pub mv: u16,
    /// Per-effect numbers; each handler file names its own indexes.
    pub d: [i16; 4],
}

/// Where an effect's state lives.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Loc {
    #[default]
    None,
    Status,
    Vol,
    Ability,
    Item,
    Species,
    Slot,
    Side,
    Weather,
    Terrain,
    Pseudo,
    Format,
}

/// A reference to an [`EffectState`]; it goes stale when that state is replaced.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct StRef {
    pub loc: Loc,
    /// The Pokemon, or the side (for `Slot`: `side * 2 + position`).
    pub owner: u8,
    pub id: u16,
    pub serial: u32,
}

/// Effects by id in insertion order, as Showdown iterates its objects.
#[derive(Clone, Copy, Debug)]
pub struct Set<const N: usize> {
    pub n: u8,
    pub v: [EffectState; N],
}
impl<const N: usize> Default for Set<N> {
    fn default() -> Self {
        Set { n: 0, v: [EffectState::default(); N] }
    }
}
impl<const N: usize> Set<N> {
    #[inline(always)]
    pub fn list(&self) -> &[EffectState] {
        &self.v[..self.n as usize]
    }
    #[inline(always)]
    pub fn get(&self, id: u16) -> Option<&EffectState> {
        self.list().iter().find(|s| s.id == id)
    }
    #[inline(always)]
    pub fn get_mut(&mut self, id: u16) -> Option<&mut EffectState> {
        self.v[..self.n as usize].iter_mut().find(|s| s.id == id)
    }
    /// False when the set is full; the caller reports it (`Battle::fits`).
    #[must_use]
    pub fn insert(&mut self, s: EffectState) -> bool {
        if let Some(x) = self.get_mut(s.id) {
            *x = s;
            return true;
        }
        if self.n as usize == N {
            return false;
        }
        self.v[self.n as usize] = s;
        self.n += 1;
        true
    }
    pub fn remove(&mut self, id: u16) -> bool {
        let n = self.n as usize;
        let Some(i) = self.v[..n].iter().position(|s| s.id == id) else { return false };
        self.v.copy_within(i + 1..n, i);
        self.n -= 1;
        true
    }
}

/// Room for the volatiles of all Pokemon together. Showdown has no limit, and one Pokemon can have 17 in a legal game
/// (tests/gate/limits.txt). For gens 1-8: at most 29 kinds last until something ends them, so 116 on four active Pokemon.
/// The timed ones take a move each to keep up: four moves a turn hold up at most 26, and items, abilities and extra moves
/// add at most 4 a Pokemon. National Dex has more kinds, but it is singles only: two active Pokemon, so 80 each.
pub const VOLS: usize = 160;
/// The volatiles of every Pokemon, each one's together and in insertion order, with no gaps.
#[derive(Clone, Copy, Debug)]
pub struct Vols {
    n: u8,
    at: [u8; MONS],
    len: [u8; MONS],
    v: [EffectState; VOLS],
}
impl Default for Vols {
    fn default() -> Self {
        Vols { n: 0, at: [0; MONS], len: [0; MONS], v: [EffectState::default(); VOLS] }
    }
}
impl Vols {
    #[inline(always)]
    pub fn list(&self, p: P) -> &[EffectState] {
        let at = self.at[p as usize] as usize;
        &self.v[at..at + self.len[p as usize] as usize]
    }
    pub fn get_mut(&mut self, p: P, id: u16) -> Option<&mut EffectState> {
        let at = self.at[p as usize] as usize;
        self.v[at..at + self.len[p as usize] as usize].iter_mut().find(|s| s.id == id)
    }
    /// False when there is no room; the caller reports it (`Battle::fits`).
    #[must_use]
    pub fn insert(&mut self, p: P, s: EffectState) -> bool {
        if let Some(x) = self.get_mut(p, s.id) {
            *x = s;
            return true;
        }
        let (n, i) = (self.n as usize, p as usize);
        if n == VOLS {
            return false;
        }
        if self.len[i] == 0 {
            self.at[i] = self.n;
        }
        let end = self.at[i] + self.len[i];
        self.v.copy_within(end as usize..n, end as usize + 1);
        self.v[end as usize] = s;
        for q in (0..MONS).filter(|&q| q != i) {
            self.at[q] += (self.len[q] > 0 && self.at[q] >= end) as u8;
        }
        self.len[i] += 1;
        self.n += 1;
        true
    }
    /// Takes out `count` entries of `p`'s from place `from` on.
    fn cut(&mut self, p: P, from: usize, count: u8) {
        self.v.copy_within(from + count as usize..self.n as usize, from);
        for q in 0..MONS {
            if self.len[q] > 0 && self.at[q] as usize > from {
                self.at[q] -= count;
            }
        }
        self.len[p as usize] -= count;
        self.n -= count;
    }
    pub fn remove(&mut self, p: P, id: u16) -> bool {
        let Some(i) = self.list(p).iter().position(|s| s.id == id) else { return false };
        self.cut(p, self.at[p as usize] as usize + i, 1);
        true
    }
    /// False when there were none.
    pub fn clear(&mut self, p: P) -> bool {
        let n = self.len[p as usize];
        if n > 0 {
            self.cut(p, self.at[p as usize] as usize, n);
        }
        n > 0
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MoveSlot {
    pub id: u16,
    pub pp: u8,
    pub maxpp: u8,
    /// 0 no, 1 hidden, 2 yes.
    pub disabled: u8,
    pub used: bool,
    pub virtual_: bool,
    /// `target`: Mimic and Sketch take it from the active move they copy. Those of gens 2-4 leave it out.
    pub tg: Option<Tg>,
    pub disabled_source: Eff,
}

/// Showdown's `boolean | null | undefined` results.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tri {
    #[default]
    U,
    Null,
    F,
    T,
}
impl From<Val> for Tri {
    fn from(v: Val) -> Tri {
        match v {
            Val::U => Tri::U,
            Val::Null => Tri::Null,
            v if v.truthy() => Tri::T,
            _ => Tri::F,
        }
    }
}

/// `switchFlag`: no, yes, or the pivot move's id.
pub const SW_NO: u16 = 0;
pub const SW_YES: u16 = 0xFFFF;
pub const TRAP_HIDDEN: u8 = 1;
pub const TRAPPED: u8 = 2;

#[derive(Clone, Copy, Debug, Default)]
pub struct Attacker {
    pub source: P,
    /// `Battle::get_slot`.
    pub slot: u8,
    pub mv: u16,
    /// -1: not a number.
    pub damage: i16,
    pub this_turn: bool,
    /// This source did damage this turn, by this hit or an earlier one.
    pub hurt: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Pokemon {
    pub hp: u16,
    pub maxhp: u16,
    pub base_maxhp: u16,
    pub species: u16,
    pub base_species: u16,
    pub ability: u16,
    pub base_ability: u16,
    pub item: u16,
    pub last_item: u16,
    /// A condition id; 0 = none.
    pub status: u16,
    pub level: u8,
    pub gender: Gender,
    pub shiny: bool,
    pub nature: u8,
    pub evs: [u8; 6],
    pub ivs: [u8; 6],
    pub side: u8,
    pub position: u8,
    pub boosts: [i8; 7],
    pub types: Types,
    pub added_type: u8,
    pub base_stored: [u16; 5],
    pub stored: [u16; 5],
    pub speed: f32,
    pub weighthg: u32,
    /// Hidden Power's type and power.
    pub hp_type: u8,
    pub hp_power: u8,
    pub base_hp: (u8, u8),
    pub happiness: u8,
    /// `apparentType`: the types the players were shown.
    pub apparent: Types,
    pub base_slots: [MoveSlot; 4],
    pub n_base_slots: u8,
    /// A bit for each base slot Sketch filled: its `ppUps` stays Sketch's 0.
    pub sketched: u8,
    /// The moves after Transform / Mimic; the base moves otherwise.
    pub own_slots: Option<([MoveSlot; 4], u8)>,
    pub status_state: EffectState,
    pub ability_state: EffectState,
    pub item_state: EffectState,
    pub switch_flag: u16,
    pub last_move: u16,
    /// Of `lastMove`, an active move: `baseMove`, and whether Z-Power made it `isZ`.
    pub last_move_base: u16,
    pub last_move_z: bool,
    /// `lastMove.target`, which the move's use may change, and that active move's number until its use is over.
    pub last_move_tg: Tg,
    pub last_move_m: u8,
    pub last_move_used: u16,
    /// `lastMoveUsed.type`, which the move's use may change, and that active move's number.
    pub last_used_ty: u8,
    pub last_used_m: u8,
    pub last_move_target_loc: i8,
    pub move_this_turn: u16,
    pub move_this_turn_result: Tri,
    pub move_last_turn_result: Tri,
    /// HP after this turn's damage; -1 = not hurt.
    pub hurt_this_turn: i16,
    pub last_damage: i32,
    /// `attackedBy`, without the entries nothing can read: see `Battle::got_attacked`. At most two
    /// for each other Pokemon.
    pub attacked_by: [Attacker; 2 * (MONS - 1)],
    pub n_attacked: u8,
    pub times_attacked: u8,
    pub active_turns: u16,
    pub active_move_actions: u16,
    pub previously_switched_in: u16,
    pub trapped: u8,
    pub staleness: u8,
    pub pending_staleness: u8,
    pub volatile_staleness: u8,
    pub fainted: bool,
    pub faint_queued: bool,
    pub is_active: bool,
    pub is_started: bool,
    pub transformed: bool,
    pub force_switch_flag: bool,
    pub being_called_back: bool,
    pub pursuit_activated: bool,
    /// Gen 1: `modifiedStats`. Gen 2: `lastMoveEncore`.
    pub modified: [u16; 5],
    pub last_move_encore: u16,
    /// `subFainted` (gen 1).
    pub sub_fainted: bool,
    /// `showCure`: whether Natural Cure may be shown; not decided yet if `None`.
    pub show_cure: Option<bool>,
    pub skip_pursuit: bool,
    pub newly_switched: bool,
    pub maybe_trapped: bool,
    pub maybe_disabled: bool,
    pub maybe_locked: bool,
    pub item_knocked_off: bool,
    pub used_item_this_turn: bool,
    pub ate_berry: bool,
    pub stats_raised: bool,
    pub stats_lowered: bool,
    pub known_type: bool,
    /// The set's species and ability, which a forme change that ends with fainting goes back to.
    pub set_species: u16,
    pub set_ability: u16,
    pub set_item: u16,
    pub forme_regression: bool,
    /// `canMegaEvo`: the forme, or 0.
    pub can_mega: u16,
    pub can_ultra: bool,
    /// `gigantamax`, `canGigantamax` (the G-Max Move, or 0) and `dynamaxLevel`.
    pub gigantamax: bool,
    pub gmax: u16,
    pub dynamax_level: u8,
    /// `illusion`: the Pokemon it looks like, or `NONE`.
    pub illusion: P,
    pub bond_triggered: bool,
    /// `shieldBoost`, `swordBoost`, `syrupTriggered`, `heroMessageDisplayed`: once per battle.
    pub shield_boost: bool,
    pub sword_boost: bool,
    pub syrup_triggered: bool,
    pub hero_shown: bool,
    /// `truantTurn` (gen 3).
    pub truant_turn: bool,
}
impl Pokemon {
    pub fn slots(&self) -> &[MoveSlot] {
        match &self.own_slots {
            Some((s, n)) => &s[..*n as usize],
            None => &self.base_slots[..self.n_base_slots as usize],
        }
    }
    pub fn slots_mut(&mut self) -> &mut [MoveSlot] {
        match &mut self.own_slots {
            Some((s, n)) => &mut s[..*n as usize],
            None => &mut self.base_slots[..self.n_base_slots as usize],
        }
    }
    /// `getMoveData`.
    pub fn slot(&self, id: u16) -> Option<&MoveSlot> {
        self.slots().iter().find(|s| s.id == id)
    }
    /// Mimic replaces one slot; Showdown's list still holds the base slots themselves in the other places, so PP spent
    /// there is spent on the base moves. Call it after changing slot `i`.
    pub fn share_slot(&mut self, i: usize) {
        if let Some((s, n)) = &self.own_slots {
            if i < *n as usize && !s[i].virtual_ {
                self.base_slots[i].pp = s[i].pp;
                self.base_slots[i].used = s[i].used;
            }
        }
    }
    pub fn has_move(&self, id: u16) -> bool {
        id != 0 && self.slot(id).is_some()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Ch {
    #[default]
    Pass,
    Start,
    Instaswitch,
    Revive,
    BeforeTurn,
    BeforeTurnMove,
    /// `team`: a party place filled at Team Preview (`target_loc` is its index).
    Team,
    MegaEvo,
    Dynamax,
    PriorityCharge,
    RunSwitch,
    Switch,
    Move,
    /// `{choice: 'event', event}`: `Action::event`.
    Event,
    Residual,
}

/// A queued action.
#[derive(Clone, Copy, Debug)]
pub struct Action {
    pub ch: Ch,
    pub order: u16,
    pub pokemon: P,
    /// The Pokemon switching in.
    pub target: P,
    pub original_target: P,
    pub target_loc: i8,
    pub mv: u16,
    pub event: u8,
    /// The pivot move behind a switch, or the Pledge move that brought this one forward.
    pub source_effect: Eff,
    /// `sourceEffect.ignoreAbility`.
    pub source_ignores_ability: bool,
    pub priority: f32,
    /// The move's priority and `pranksterBoosted` as `getActionSpeed` left them on the queued move.
    pub prio: i8,
    pub prankster: bool,
    pub fractional: f32,
    pub speed: f32,
    pub mega: Mega,
    /// `zmove`, `maxMove`: move ids, or 0.
    pub zmove: u16,
    pub max_move: u16,
}
/// `action.mega`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mega {
    #[default]
    No,
    Yes,
    /// The Pokemon has Mega Evolved and its move is back in the queue (gen 7).
    Done,
}
/// What `run_move` takes over from a queued move: its priority and `pranksterBoosted`, and how it is powered up.
#[derive(Clone, Copy, Debug)]
pub struct Queued {
    pub prio: i8,
    pub prankster: bool,
    pub power: crate::formes::Power,
}
impl Action {
    pub fn new(ch: Ch, pokemon: P) -> Action {
        Action {
            ch,
            order: 0,
            pokemon,
            target: NONE,
            original_target: NONE,
            target_loc: 0,
            mv: 0,
            event: 0,
            source_effect: Eff::NONE,
            source_ignores_ability: false,
            priority: 0.0,
            prio: 0,
            prankster: false,
            fractional: 0.0,
            speed: 0.0,
            mega: Mega::No,
            zmove: 0,
            max_move: 0,
        }
    }
}

pub const QUEUE: usize = 16;
#[derive(Clone, Copy, Debug)]
pub struct Queue {
    pub n: u8,
    /// Where the first action is in `v`: taking it off the front moves nothing.
    at: u8,
    /// An action did not fit; the turn loop stops the battle.
    pub full: bool,
    v: [Action; QUEUE],
}
impl Queue {
    pub fn new() -> Queue {
        Queue { n: 0, at: 0, full: false, v: [Action::new(Ch::Pass, NONE); QUEUE] }
    }
    pub fn clear(&mut self) {
        (self.n, self.at) = (0, 0);
    }
    pub fn list(&self) -> &[Action] {
        &self.v[self.at as usize..(self.at + self.n) as usize]
    }
    pub fn list_mut(&mut self) -> &mut [Action] {
        &mut self.v[self.at as usize..(self.at + self.n) as usize]
    }
    pub fn insert(&mut self, i: usize, a: Action) {
        let n = self.n as usize;
        if n == QUEUE {
            self.full = true;
            return;
        }
        if self.at > 0 {
            let at = self.at as usize;
            self.v.copy_within(at..at + i, at - 1);
            self.at -= 1;
        } else {
            self.v.copy_within(i..n, i + 1);
        }
        self.v[self.at as usize + i] = a;
        self.n += 1;
    }
    pub fn push(&mut self, a: Action) {
        let end = (self.at + self.n) as usize;
        if end < QUEUE {
            self.v[end] = a;
            self.n += 1;
        } else {
            self.insert(self.n as usize, a);
        }
    }
    pub fn remove(&mut self, i: usize) -> Action {
        let l = self.list_mut();
        let a = l[i];
        if i == 0 {
            self.at += 1;
        } else {
            l.copy_within(i + 1.., i);
        }
        self.n -= 1;
        a
    }
    pub fn shift(&mut self) -> Option<Action> {
        (self.n > 0).then(|| self.remove(0))
    }
}
impl std::ops::Index<usize> for Queue {
    type Output = Action;
    fn index(&self, i: usize) -> &Action {
        &self.list()[i]
    }
}
impl std::ops::IndexMut<usize> for Queue {
    fn index_mut(&mut self, i: usize) -> &mut Action {
        &mut self.list_mut()[i]
    }
}
impl Default for Queue {
    fn default() -> Self {
        Queue::new()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HitData {
    pub crit: bool,
    pub type_mod: i8,
    pub bypass_protect: bool,
    /// The ability that got through (Piercing Drill, Unseen Fist), or 0 for a Z-Move or Max Move.
    pub bypass_by: u16,
}

/// The parts of a move's own `HitEffect` that handlers change.
#[derive(Clone, Copy, Debug, Default)]
pub struct Main {
    pub boosts: Boosts,
    pub heal: Option<(u8, u8)>,
    pub status: u16,
    pub volatile: u16,
    pub side_cond: u16,
}
#[derive(Clone, Copy, Debug, Default)]
pub enum OnHit {
    #[default]
    Own,
    Deleted,
    Other(&'static Hd),
}

/// Showdown's `ActiveMove`: every field a handler or script of gens 1-8 writes
/// (scan of `data/`, `data/mods/gen1-8` and `sim/` for writes to `move.x`, 2026-12-24).
/// A move in use and what the events changed on it. Everything else is read
/// from the move's data.
#[derive(Clone, Copy, Debug)]
pub struct ActiveMove {
    /// `ruinedAtk`, `ruinedDef`, `ruinedSpA`, `ruinedSpD`: whose Ruin ability lowers the stat; 0 or the Pokemon + 1.
    pub ruined: [P; 4],
    pub id: u16,
    pub ty: u8,
    pub cat: Cat,
    pub tg: Tg,
    /// `None` = `true`.
    pub acc: Option<f32>,
    pub bp: i32,
    pub prio: i8,
    pub crit_ratio: u8,
    pub will_crit: Option<bool>,
    pub flags: u64,
    pub props: u32,
    /// What the move itself does to a target, from the data until a handler changes it.
    pub main: Main,
    /// `delete move.onHit`, or another function in its place (Fling).
    pub on_hit: OnHit,
    /// `move.self`, and its `chance` (0 = always), which Serene Grace and the rainbow double.
    pub self_: Option<&'static HitFx>,
    pub self_chance: u16,
    /// `overrideOffensiveStat`, which Wonder Room changes.
    pub off_stat: Option<u8>,
    pub self_boost: bool,
    pub secs: Option<Secs>,
    pub self_switch: SelfSwitch,
    pub multihit: Multihit,
    /// `multihitType === 'parentalbond'`.
    pub parental_bond: bool,
    /// `move.allies` (Beat Up).
    pub allies: Mons,
    /// `move.hitTargets`, empty when not set.
    pub hit_targets: Mons,
    pub ignore_immunity: Option<bool>,
    /// `ignoreImmunity[type]`, a bit each.
    pub ignore_immunity_types: u32,
    /// `typeChangerBoosted`: the ability that changed the type.
    pub type_changer: u16,
    pub aura_booster: P,
    pub aura_break: bool,
    pub magnitude: u8,
    pub crash_damage: bool,
    /// Gen 2 Tri Attack's `statusRoll`.
    pub status_roll: u16,
    /// The hit of Future Sight or Doom Desire two turns later: the move without its functions (`moveData`).
    pub delayed: bool,
    /// `isZOrMaxPowered` and `baseMove`.
    pub z_or_max: bool,
    pub base_move: u16,
    /// `damage` given on the move object itself (Bide, Future Sight).
    pub damage: Option<i32>,
    pub hit: u8,
    pub last_hit: bool,
    pub total_damage: i32,
    pub source_effect: Eff,
    pub spread_hit: bool,
    pub self_dropped: bool,
    pub has_bounced: bool,
    pub external: bool,
    pub prankster: bool,
    pub sheer_force: bool,
    pub infiltrates: bool,
    pub hits: [HitData; 4],
}
impl ActiveMove {
    pub fn of(id: u16, d: &'static MoveData) -> ActiveMove {
        let mut secs = Secs::default();
        d.secs.iter().for_each(|s| secs.push(s, s.chance.into()));
        ActiveMove {
            ruined: [0; 4],
            id,
            ty: d.ty,
            cat: d.cat,
            tg: d.tg,
            acc: (d.acc != 0).then_some(d.acc as f32),
            bp: d.bp as i32,
            prio: d.prio,
            crit_ratio: d.crit_ratio,
            will_crit: d.will_crit,
            flags: d.hit.eff.flags,
            props: d.props,
            secs: (secs.n > 0).then_some(secs),
            main: Main { boosts: d.hit.boosts, heal: d.hit.heal, status: d.hit.status, volatile: d.hit.volatile, side_cond: d.hit.side_cond },
            on_hit: OnHit::Own,
            self_: d.hit.self_.as_deref(),
            self_chance: d.hit.self_.as_deref().map_or(0, |s| s.chance.into()),
            off_stat: d.off_stat,
            self_boost: true,
            self_switch: d.self_switch,
            multihit: d.multihit,
            parental_bond: false,
            allies: Mons::EMPTY,
            hit_targets: Mons::EMPTY,
            ignore_immunity: d.ignore_immunity,
            ignore_immunity_types: d.ignore_immunity_types,
            type_changer: 0,
            aura_booster: NONE,
            aura_break: false,
            magnitude: 0,
            crash_damage: false,
            status_roll: 0,
            delayed: false,
            z_or_max: false,
            base_move: 0,
            damage: None,
            hit: 0,
            last_hit: false,
            total_damage: 0,
            source_effect: Eff::NONE,
            spread_hit: false,
            self_dropped: false,
            has_bounced: false,
            external: false,
            prankster: false,
            sheer_force: false,
            infiltrates: false,
            hits: [HitData::default(); 4],
        }
    }
    pub fn blank() -> ActiveMove {
        static NOTHING: std::sync::LazyLock<MoveData> = std::sync::LazyLock::new(MoveData::default);
        ActiveMove::of(mv::NONE, &NOTHING)
    }
    pub fn is(&self, p: u32) -> bool {
        self.props & p != 0
    }
    pub fn flag(&self, f: u64) -> bool {
        self.flags & f != 0
    }
}
/// At most five are held at once. In gen 3 three moves that call a move can follow each other (tools/event-core/limit-counts.cjs),
/// then come the called move and the copy that Magic Coat sends back. From gen 5 on it is one such move, the called one, and
/// its Z-Move or bounced copy; a damaging Z-Move holds three by itself but calls none. That leaves three for moves made in
/// passing, like the one a King's Shield hands to its boost.
pub const ACTIVE_MOVES: usize = 8;

/// Every kind there is: 5, 9, 14, 17, 18 and 22 in gens 3-8, 23 in National Dex. A legal game had 17 (tests/gate/limits.txt).
pub type SideConds = Set<24>;
/// Every kind there is: Wish, a delayed attack, Healing Wish, Lunar Dance and the heal of a Z-Move in gens 3-8, and Revival
/// Blessing in National Dex.
pub type SlotConds = Set<6>;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Req {
    #[default]
    None,
    TeamPreview,
    Move,
    Switch,
}

/// One entry of a move request.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReqMove {
    pub id: u16,
    pub pp: u8,
    pub maxpp: u8,
    pub disabled: bool,
    /// Not in a new request: only a refused choice adds it.
    /// Refused as disabled: the request then has an empty `disabledSource`.
    pub refused: bool,
    /// None: `target: undefined`.
    pub tg: Option<Tg>,
}
/// `getMoveRequestData`.
#[derive(Clone, Copy, Debug, Default)]
pub struct MoveReq {
    pub moves: [ReqMove; 4],
    pub n: u8,
    /// Locked: only the move's name and id are listed.
    pub locked: bool,
    pub struggle: bool,
    pub trapped: bool,
    /// Learned from a refused switch, so the last key of the request.
    pub late_trapped: bool,
    pub maybe_trapped: bool,
    pub maybe_disabled: bool,
    pub maybe_locked: bool,
    /// `Some(false)` after a refused choice took it back.
    pub can_mega: Option<bool>,
    pub can_ultra: Option<bool>,
    /// `canZMove`: per move, the Z-Move or 0.
    pub can_z: bool,
    pub z: [u16; 4],
    pub can_dynamax: Option<bool>,
    /// `maxMoves`: per move, the Max Move and whether it is disabled.
    pub has_max: bool,
    pub max: [(u16, bool); 4],
}
impl MoveReq {
    pub fn list(&self) -> &[ReqMove] {
        &self.moves[..self.n as usize]
    }
}

/// One chosen action of a side.
#[derive(Clone, Copy, Debug)]
pub struct Chosen {
    pub a: Action,
    /// The move id the player sent, when a lock replaced it.
    pub original: Option<(u16, i8, Extra)>,
    /// Gen 1: the move slot, unless a lock chose.
    pub slot: Option<u8>,
}
/// The word after a move choice.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Extra {
    #[default]
    None,
    Mega,
    MegaX,
    MegaY,
    Ultra,
    Z,
    Dynamax,
    Tera,
}
impl Extra {
    pub fn word(self) -> &'static str {
        ["", "mega", "megax", "megay", "ultra", "zmove", "dynamax", "terastallize"][self as usize]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Choice {
    pub acts: [Chosen; 6],
    pub n: u8,
    pub cant_undo: bool,
    pub error: bool,
    pub forced_switches: u8,
    pub forced_passes: u8,
    /// Bit per party slot.
    pub switch_ins: u8,
    pub mega: bool,
    pub ultra: bool,
    pub zmove: bool,
    pub dynamax: bool,
}
impl Default for Choice {
    fn default() -> Self {
        Choice {
            acts: [Chosen { a: Action::new(Ch::Pass, NONE), original: None, slot: None }; 6],
            n: 0,
            cant_undo: false,
            error: false,
            forced_switches: 0,
            forced_passes: 0,
            switch_ins: 0,
            mega: false,
            ultra: false,
            zmove: false,
            dynamax: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Side {
    /// `side.pokemon`: the Pokemon by current position.
    pub order: [P; PARTY],
    pub n_pokemon: u8,
    pub active: [P; 2],
    pub pokemon_left: u8,
    pub total_fainted: u8,
    /// Gen 1 (sim/side.ts:205): the move and slot last selected, the same move as the opponent's game sees it, the last
    /// move used, and that one as the opponent's game sees it.
    pub last_selected_move: u16,
    pub last_selected_slot: u8,
    pub last_enemy_selected_move: u16,
    pub last_move: u16,
    pub last_enemy_move: u16,
    pub fainted_this_turn: P,
    pub fainted_last_turn: P,
    pub conds: SideConds,
    pub slot_conds: [SlotConds; 2],
    /// `requestState` (`None` while waiting).
    pub req: Req,
    pub wait: bool,
    pub move_req: [MoveReq; 2],
    pub choice: Choice,
    pub mega_used: bool,
    pub z_move_used: bool,
    pub dynamax_used: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Field {
    pub weather: u16,
    pub weather_state: EffectState,
    pub terrain: u16,
    pub terrain_state: EffectState,
    pub pseudo: Set<9>,
}

#[derive(Clone, Copy, Debug)]
pub struct FaintData {
    pub target: P,
    pub source: P,
    pub fx: Fx,
    pub event_done: bool,
}

/// `battle.event`.
#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub id: u8,
    pub target: P,
    pub source: P,
    pub fx: Fx,
    /// `modifier * 4096`.
    pub modifier: i32,
}
impl Event {
    pub const NONE: Event = Event { id: 0xFF, target: NONE, source: NONE, fx: Fx::NONE, modifier: 4096 };
}

pub fn selfdestructs(d: &MoveData) -> bool {
    d.selfdestruct == SelfDestruct::Always
}
