//! `sim/battle.ts`: the event system, damage and healing, fainting and the turn loop.

use crate::dex::{Args, Call, Dex, EffData, Et, FormatData, Hd, MoveData, SelfSwitch, Tg, pre};
use crate::formes::Power;
use crate::ids::{ab, cn, ev, it, mv};
use crate::log::Log;
use crate::prng::Prng;
use crate::state::*;
use crate::val::*;

/// `|a|b|...` to the log; nothing is formatted when no log is kept.
#[macro_export]
macro_rules! add {
    ($b:expr, $($arg:tt)*) => {
        if $b.log.is_some() {
            let s = format!($($arg)*);
            if let Some(l) = $b.log.as_mut() {
                l.lines.push(s);
            }
        }
    };
}

/// An event handler found for one event (`EventListener`).
#[derive(Clone, Copy)]
pub struct Hdl {
    pub hd: &'static Hd,
    pub eff: Eff,
    pub st: StRef,
    pub holder: P,
    pub order: u32,
    pub prio: f32,
    pub speed: f32,
    pub effect_order: u32,
    pub sub: u8,
    /// The index of the event's target in a multi-target event.
    pub index: u8,
    pub target: P,
    /// `handler.end` exists (fieldEvent's duration countdown).
    pub end: bool,
}
const NO_HDL: Hdl = Hdl {
    hd: &crate::dex::NO_HD,
    eff: Eff::NONE,
    st: StRef { loc: Loc::None, owner: 0, id: 0, serial: 0 },
    holder: NONE,
    order: 0,
    prio: 0.0,
    speed: 0.0,
    effect_order: 0,
    sub: 0,
    index: 0xFF,
    target: NONE,
    end: false,
};

/// The most handlers of one event: 45 (`tools/event-core/limit-counts.cjs`: every kind there is on every active Pokemon at
/// once, and three targets for the events that take several).
const EVENT_HDLS: usize = 48;
/// The most handlers of one field event: a residual has one for each volatile (`VOLS`) and at most 95 others (same count).
const FIELD_HDLS: usize = VOLS + 95;
// `speed_sort` numbers them with a u8.
const _: () = assert!(FIELD_HDLS <= 256 && EVENT_HDLS <= FIELD_HDLS);

/// Handlers in a fixed buffer.
pub struct Hdls<const N: usize> {
    pub n: usize,
    pub full: bool,
    pub v: [Hdl; N],
}
impl<const N: usize> Hdls<N> {
    fn new() -> Self {
        Hdls { n: 0, full: false, v: [NO_HDL; N] }
    }
    fn push(&mut self, h: Hdl) {
        if self.n == N {
            self.full = true;
            return;
        }
        self.v[self.n] = h;
        self.n += 1;
    }
    fn list(&mut self) -> &mut [Hdl] {
        &mut self.v[..self.n]
    }
}

/// `comparePriority`.
fn cmp_priority(a: &Hdl, b: &Hdl) -> f64 {
    if a.order != b.order {
        return a.order as f64 - b.order as f64;
    }
    if a.prio != b.prio {
        return (b.prio - a.prio) as f64;
    }
    if a.speed != b.speed {
        return (b.speed - a.speed) as f64;
    }
    if a.sub != b.sub {
        return a.sub as f64 - b.sub as f64;
    }
    a.effect_order as f64 - b.effect_order as f64
}

/// `speedSort`: a selection sort that shuffles ties.
pub fn speed_sort<T: Copy>(prng: &mut crate::prng::Prng, l: &mut [T], cmp: impl Fn(&T, &T) -> f64) {
    if l.len() < 2 {
        return;
    }
    if let [a, b] = l {
        let d = cmp(a, b);
        if d > 0.0 {
            l.swap(0, 1);
        } else if d == 0.0 {
            prng.shuffle(l);
        }
        return;
    }
    // Clearing room for the most there can be would cost more than sorting the usual few.
    if l.len() <= 16 { sort_in::<T, 16>(prng, l, cmp) } else { sort_in::<T, FIELD_HDLS>(prng, l, cmp) }
}
fn sort_in<T: Copy, const N: usize>(prng: &mut crate::prng::Prng, l: &mut [T], cmp: impl Fn(&T, &T) -> f64) {
    let mut sorted = 0;
    let mut next = [0u8; N];
    while sorted + 1 < l.len() {
        next[0] = sorted as u8;
        let mut n = 1;
        for i in sorted + 1..l.len() {
            let d = cmp(&l[next[0] as usize], &l[i]);
            if d < 0.0 {
                continue;
            }
            if d > 0.0 {
                n = 0;
            }
            next[n] = i as u8;
            n += 1;
        }
        for (i, &x) in next[..n].iter().enumerate() {
            l.swap(sorted + i, x as usize);
        }
        if n > 1 {
            prng.shuffle(&mut l[sorted..sorted + n]);
        }
        sorted += n;
    }
}

/// Stable insertion sort (`Array.sort` with a comparator).
fn stable_sort<T: Copy>(l: &mut [T], cmp: impl Fn(&T, &T) -> f64) {
    for i in 1..l.len() {
        let x = l[i];
        let mut j = i;
        while j > 0 && cmp(&l[j - 1], &x) > 0.0 {
            l[j] = l[j - 1];
            j -= 1;
        }
        l[j] = x;
    }
}

/// A short list of Pokemon.
#[derive(Clone, Copy, Debug)]
pub struct Mons {
    pub v: [P; 6],
    pub n: usize,
}
impl Mons {
    pub const EMPTY: Mons = Mons { v: [NONE; 6], n: 0 };
    pub fn of(l: &[P]) -> Mons {
        let mut m = Mons::EMPTY;
        l.iter().for_each(|&p| m.push(p));
        m
    }
    pub fn push(&mut self, p: P) {
        self.v[self.n] = p;
        self.n += 1;
    }
    pub fn list(&self) -> &[P] {
        &self.v[..self.n]
    }
    pub fn has(&self, p: P) -> bool {
        self.list().contains(&p)
    }
}
impl IntoIterator for Mons {
    type Item = P;
    type IntoIter = std::iter::Take<std::array::IntoIter<P, 6>>;
    fn into_iter(self) -> Self::IntoIter {
        self.v.into_iter().take(self.n)
    }
}

#[derive(Clone)]
pub struct Battle {
    pub dex: &'static Dex,
    pub format: &'static FormatData,
    pub gen_: u8,
    /// `activePerHalf`.
    pub per_half: u8,
    pub field: Field,
    pub sides: [Side; SIDES],
    pub pokes: [Pokemon; MONS],
    pub vols: Vols,
    pub queue: Queue,
    pub faint_queue: [FaintData; MONS],
    pub n_faint: u8,
    pub moves: [ActiveMove; ACTIVE_MOVES],
    pub next_move: u8,
    pub prng: Prng,
    pub req: Req,
    pub turn: u16,
    pub switch_requests: u8,
    pub mid_turn: bool,
    pub started: bool,
    pub ended: bool,
    /// The winning side; `NONE` for a tie.
    pub winner: u8,
    /// `this.effect`, `this.effectState`, `this.event`.
    pub effect: Fx,
    pub state: StRef,
    pub event: Event,
    pub depth: u8,
    pub active_move: u8,
    pub active_pokemon: P,
    pub active_target: P,
    pub last_move: u16,
    /// Of `lastMove`, an active move: `baseMove`, and whether Z-Power made it `isZ`.
    pub last_move_base: u16,
    pub last_move_z: bool,
    pub last_successful_move: u16,
    pub effect_order: u32,
    pub serial: u32,
    pub speed_order: [u8; 4],
    /// Writes to a state that no longer exists land here.
    pub scratch: EffectState,
    /// The relay variable of `ModifySecondaries`: `Val::S`.
    pub secs: Secs,
    /// Events some effect in play has a handler for; valid unless `mask_dirty`.
    pub mask: u128,
    /// The same for each active Pokemon alone, by `side * 2 + position`.
    pub poke_mask: [u128; 4],
    /// Their handlers for others' events: ally, foe, source and any.
    pub poke_other: [u128; 4],
    /// Events that reach a handler when their target is the Pokemon at `side * 2 + position`, whatever their source.
    pub reach: [u128; 4],
    /// What the masks lack: a bit for each active place (`side * 2 + position`) and `FIELD_DIRTY` for the rest.
    pub mask_dirty: u8,
    /// The parts `mask` and `reach` are made of: the field's and sides' handlers, and each place's own.
    pub field_mask: (u128, u128),
    pub side_on: [u128; 2],
    pub poke_on: [u128; 4],
    /// Requests are new since they were last sent.
    pub new_requests: bool,
    /// Why this battle can't go on: a handler or rule without a Rust port, or a full buffer. Empty while all is well.
    pub stop: &'static str,
    /// Active moves in use (a bit each), which `new_move` must not overwrite.
    pub held: u8,
    /// The number of the move in each slot.
    pub move_no: [u8; ACTIVE_MOVES],
    /// `battle.quickClawRoll` (gens 2-3) and `battle.lastDamage` (gen 1).
    pub quick_claw_roll: bool,
    pub last_damage: i32,
    /// The queued move's priority and `pranksterBoosted`, for the `run_move` that starts it.
    pub queued: Option<Queued>,
    /// `options.zMove` / `maxMove` for the next `use_move_inner`, which takes it.
    pub power: crate::formes::Power,
    pub log: Option<Box<Log>>,
}

/// See `Battle::mask_dirty`.
const FIELD_DIRTY: u8 = 1 << 4;

impl Battle {
    // ---- effects and their states ----

    #[inline(always)]
    pub fn p(&self, p: P) -> &Pokemon {
        &self.pokes[p as usize]
    }
    #[inline(always)]
    pub fn pm(&mut self, p: P) -> &mut Pokemon {
        &mut self.pokes[p as usize]
    }
    /// An active move.
    #[inline(always)]
    pub fn m(&self, m: u8) -> &ActiveMove {
        self.check_move(m);
        &self.moves[m as usize % ACTIVE_MOVES]
    }
    #[inline(always)]
    pub fn mm(&mut self, m: u8) -> &mut ActiveMove {
        self.check_move(m);
        &mut self.moves[m as usize % ACTIVE_MOVES]
    }
    /// An active move's number is its slot and how often the slot was used. Using a move that is gone, or `NOMV`, is a
    /// bug in the caller, so it panics.
    #[inline(always)]
    fn check_move(&self, m: u8) {
        assert!(self.move_no[m as usize % ACTIVE_MOVES] == m, "active move {m:#x} is gone, or was none");
    }
    /// Keeps a move's slot from being used again. Put `self.held` back afterwards.
    #[must_use]
    pub fn hold(&mut self, m: u8) -> u8 {
        let old = self.held;
        self.held |= 1 << (m as usize % ACTIVE_MOVES);
        old
    }
    pub fn md(&self, id: u16) -> &'static MoveData {
        &self.dex.moves[id as usize]
    }
    /// `dex.getActiveMove(id)`: a new copy.
    pub fn new_move(&mut self, id: u16) -> u8 {
        let mut i = self.next_move;
        while self.held >> i & 1 != 0 || self.move_no[i as usize] == self.active_move {
            i = (i + 1) % ACTIVE_MOVES as u8;
            if i == self.next_move {
                self.stop("overflow: moves in use at once");
                break;
            }
        }
        self.next_move = (i + 1) % ACTIVE_MOVES as u8;
        self.moves[i as usize] = ActiveMove::of(id, self.md(id));
        let no = &mut self.move_no[i as usize];
        // 31 uses, then the numbers come round again; NOMV is never one.
        *no = if *no >> 3 >= 30 { i } else { *no + ACTIVE_MOVES as u8 };
        *no
    }
    pub fn mfx(&self, m: u8) -> Fx {
        Fx { e: Eff::mv(self.m(m).id), m }
    }
    pub fn et(&self, e: Eff) -> Et {
        self.dex.eff(e).et
    }
    pub fn is_move(&self, fx: Fx) -> bool {
        self.et(fx.e) == Et::Move
    }
    pub fn fullname(&self, e: Eff) -> &'static str {
        if e.kind() == Kind::Named { e.slug() } else { self.dex.eff(e).fullname }
    }
    pub fn name(&self, e: Eff) -> &'static str {
        if e.kind() == Kind::Named { e.slug() } else { self.dex.eff(e).name }
    }
    /// The name of a move that is used or fails: Recharge is no move, and Showdown shows its id.
    pub fn move_name(&self, id: u16) -> &'static str {
        if id == crate::ids::mv::NONE { "recharge" } else { self.name(Eff::mv(id)) }
    }

    /// Ends the battle with an error: something this core does not have. Name it as `kind:effect.callback` where one
    /// fits. The first reason stays.
    pub fn stop(&mut self, why: &'static str) {
        if self.stop.is_empty() {
            self.stop = why;
        }
    }
    /// Whether the battle ran into something this core lacks, and what.
    pub fn verdict(&self) -> Result<(), String> {
        if self.stop.is_empty() { Ok(()) } else { Err(format!("gen {} {}", self.gen_, self.stop)) }
    }
    fn fits(&mut self, ok: bool, why: &'static str) {
        if !ok {
            self.stop(why);
        }
    }
    pub fn put_vol(&mut self, p: P, s: EffectState) {
        let ok = self.vols.insert(p, s);
        self.fits(ok, "overflow: volatiles");
        self.touch_poke(p);
    }
    pub fn put_pseudo(&mut self, s: EffectState) {
        let ok = self.field.pseudo.insert(s);
        self.fits(ok, "overflow: field conditions");
        self.touch();
    }
    pub fn put_side(&mut self, side: u8, s: EffectState) {
        let ok = self.sides[side as usize].conds.insert(s);
        self.fits(ok, "overflow: conditions on one side");
        self.touch();
    }
    pub fn put_slot(&mut self, side: u8, pos: u8, s: EffectState) {
        let ok = self.sides[side as usize].slot_conds[pos as usize].insert(s);
        self.fits(ok, "overflow: conditions on one slot");
        self.touch();
    }

    /// The effects in play changed.
    #[inline(always)]
    pub fn touch(&mut self) {
        self.mask_dirty = 0xFF;
    }
    /// The effects on one Pokemon changed.
    #[inline]
    pub fn touch_poke(&mut self, p: P) {
        // A Pokemon that fainted keeps its place.
        let k = self.p(p);
        if k.position < self.per_half && self.sides[k.side as usize].active[k.position as usize] == p {
            self.mask_dirty |= 1 << (k.side * 2 + k.position);
        }
    }
    #[inline(always)]
    fn refresh_mask(&mut self) -> u128 {
        if self.mask_dirty != 0 {
            self.rebuild_mask();
        } else if cfg!(debug_assertions) {
            // A change that did not call `touch` or `touch_poke`.
            let old = (self.mask, self.reach, self.poke_mask, self.poke_other);
            self.mask_dirty = 0xFF;
            self.rebuild_mask();
            assert!(old == (self.mask, self.reach, self.poke_mask, self.poke_other), "stale event masks");
        }
        self.mask
    }
    fn rebuild_mask(&mut self) {
        let d = self.dex;
        if self.mask_dirty & FIELD_DIRTY != 0 {
            let (mut m, mut all) = (0u128, 0u128);
            let mut add = |e: &EffData| {
                m |= e.mask;
                all |= e.on;
            };
            for s in self.field.pseudo.list() {
                add(d.eff(pseudo_eff(s.id)));
            }
            add(&d.conds[self.field.weather as usize]);
            add(&d.conds[self.field.terrain as usize]);
            for (si, s) in self.sides.iter().enumerate() {
                self.side_on[si] = 0;
                for c in s.conds.list() {
                    let e = &d.conds[c.id as usize];
                    m |= e.mask;
                    all |= e.other;
                    self.side_on[si] |= e.on;
                }
            }
            self.field_mask = (m, all);
        }
        for (si, s) in self.sides.iter().enumerate() {
            for (i, &p) in s.active[..self.per_half as usize].iter().enumerate() {
                let at = si * 2 + i;
                if self.mask_dirty >> at & 1 == 0 {
                    continue;
                }
                let (mut one, mut on, mut other) = (0u128, 0u128, 0u128);
                if p != NONE {
                    let mut add = |e: &EffData| {
                        one |= e.mask;
                        on |= e.on;
                        other |= e.other;
                    };
                    for c in s.slot_conds[i].list() {
                        add(&d.conds[c.id as usize]);
                    }
                    let k = &self.pokes[p as usize];
                    add(&d.conds[k.status as usize]);
                    add(&d.abilities[k.ability as usize]);
                    add(&d.items[k.item as usize].eff);
                    add(&d.species[k.base_species as usize].eff);
                    for v in self.vols.list(p) {
                        add(&d.conds[v.id as usize]);
                    }
                }
                self.poke_mask[at] = one;
                self.poke_on[at] = on;
                self.poke_other[at] = other;
            }
        }
        let all = self.poke_other.iter().fold(self.field_mask.1, |a, x| a | x);
        for at in 0..4 {
            self.reach[at] = all | self.poke_on[at] | self.side_on[at >> 1];
        }
        self.mask = self.poke_mask.iter().fold(self.field_mask.0, |a, x| a | x);
        self.mask_dirty = 0;
    }

    pub fn vols(&self, p: P) -> &[EffectState] {
        self.vols.list(p)
    }
    pub fn vol(&self, p: P, id: u16) -> Option<&EffectState> {
        self.vols(p).iter().find(|s| s.id == id)
    }
    pub fn has_vol(&self, p: P, id: u16) -> bool {
        self.vol(p, id).is_some()
    }
    pub fn vol_mut(&mut self, p: P, id: u16) -> Option<&mut EffectState> {
        self.vols.get_mut(p, id)
    }
    pub fn drop_vols(&mut self, p: P) {
        if self.vols.clear(p) {
            self.touch_poke(p);
        }
    }
    /// `delete pokemon.volatiles[id]`.
    pub fn delete_vol(&mut self, p: P, id: u16) {
        if self.vols.remove(p, id) {
            self.touch_poke(p);
        }
    }

    /// `initEffectState({id, target})`.
    pub fn init_state(&mut self, id: u16, target: P) -> EffectState {
        self.serial += 1;
        let mut s = EffectState { id, target, source: NONE, serial: self.serial, ..Default::default() };
        if id != 0 && target != NONE && (!is_poke(target) || self.p(target).is_active) {
            s.effect_order = self.effect_order;
            self.effect_order += 1;
        }
        s
    }
    /// `clearEffectState`.
    pub fn clear_state(s: &mut EffectState) {
        *s = EffectState { target: s.target, serial: s.serial, source: NONE, ..Default::default() };
    }
    pub fn vref(&self, p: P, id: u16) -> StRef {
        StRef { loc: Loc::Vol, owner: p, id, serial: self.vol(p, id).map_or(0, |s| s.serial) }
    }
    pub fn aref(&self, p: P) -> StRef {
        let k = self.p(p);
        StRef { loc: Loc::Ability, owner: p, id: k.ability, serial: k.ability_state.serial }
    }
    pub fn iref(&self, p: P) -> StRef {
        let k = self.p(p);
        StRef { loc: Loc::Item, owner: p, id: k.item, serial: k.item_state.serial }
    }
    pub fn sref(&self, p: P) -> StRef {
        let k = self.p(p);
        StRef { loc: Loc::Status, owner: p, id: k.status, serial: k.status_state.serial }
    }
    pub fn lookup(&self, r: StRef) -> Option<&EffectState> {
        let o = r.owner as usize;
        match r.loc {
            Loc::None | Loc::Format | Loc::Species => None,
            Loc::Status => Some(&self.pokes[o].status_state),
            Loc::Vol => self.vol(r.owner, r.id),
            Loc::Ability => Some(&self.pokes[o].ability_state),
            Loc::Item => Some(&self.pokes[o].item_state),
            Loc::Slot => self.sides[o >> 1].slot_conds[o & 1].get(r.id),
            Loc::Side => self.sides[o].conds.get(r.id),
            Loc::Weather => Some(&self.field.weather_state),
            Loc::Terrain => Some(&self.field.terrain_state),
            Loc::Pseudo => self.field.pseudo.get(r.id),
        }
        .filter(|s| s.serial == r.serial)
    }
    pub fn lookup_mut(&mut self, r: StRef) -> &mut EffectState {
        let o = r.owner as usize;
        let s = match r.loc {
            Loc::None | Loc::Format | Loc::Species => None,
            Loc::Status => Some(&mut self.pokes[o].status_state),
            Loc::Vol => self.vols.get_mut(r.owner, r.id),
            Loc::Ability => Some(&mut self.pokes[o].ability_state),
            Loc::Item => Some(&mut self.pokes[o].item_state),
            Loc::Slot => self.sides[o >> 1].slot_conds[o & 1].get_mut(r.id),
            Loc::Side => self.sides[o].conds.get_mut(r.id),
            Loc::Weather => Some(&mut self.field.weather_state),
            Loc::Terrain => Some(&mut self.field.terrain_state),
            Loc::Pseudo => self.field.pseudo.get_mut(r.id),
        };
        match s {
            Some(s) if s.serial == r.serial => s,
            _ => &mut self.scratch,
        }
    }
    /// `this.effectState`.
    pub fn st(&self) -> EffectState {
        self.lookup(self.state).copied().unwrap_or(self.scratch)
    }
    pub fn stm(&mut self) -> &mut EffectState {
        self.lookup_mut(self.state)
    }

    // ---- sorting ----

    pub fn speed_sort<T: Copy>(&mut self, l: &mut [T], cmp: impl Fn(&T, &T) -> f64) {
        speed_sort(&mut self.prng, l, cmp);
    }

    // ---- finding handlers ----

    /// `resolvePriority`.
    #[allow(clippy::too_many_arguments)]
    fn resolve(&self, l: &mut impl Push, d: &'static EffData, eff: Eff, st: StRef, holder: P, e: u8, pr: u8, by_duration: bool, end: bool) {
        let own = d.find(e, pr);
        let mut call = own.filter(|h| h.callable());
        // `getCallback`: abilities and items Start during SwitchIn.
        if e == ev::SWITCH_IN && pr == pre::ON && is_poke(holder) && call.is_none() && matches!(d.et, Et::Ability | Et::Item) && !d.has(e, pre::ANY) {
            call = d.find(ev::START, pre::ON).filter(|h| h.callable());
        }
        // Gen 3: weather abilities, on turn 0 only. Later `switchIn` has already run them.
        if self.gen_ == 3 && e == ev::SWITCH_IN && pr == pre::ON && is_poke(holder) && d.et == Et::Ability {
            if let Some(h) = d.find(ev::AFTER_ENTRY_HAZARD, pre::ON) {
                call = (self.turn == 0).then_some(h);
            }
        }
        if call.is_none() && !by_duration {
            return;
        }
        let (order, prio, mut sub) = own.map_or((u32::MAX, 0.0, 0), |h| (h.order, h.prio, h.sub));
        let state = self.lookup(st);
        if sub == 0 {
            sub = match d.et {
                Et::Condition => match state.map_or(NONE, |s| s.target) {
                    t if (SIDE0..SIDE0 + SIDES as u8).contains(&t) => {
                        if state.is_some_and(|s| s.slot_condition) { 3 } else { 4 }
                    }
                    FIELD => 5,
                    _ => 2,
                },
                Et::Weather | Et::Rule => 5,
                Et::Ability => match eff.id() {
                    ab::POISONTOUCH | ab::PERISHBODY => 6,
                    ab::STALL => 9,
                    _ => 7,
                },
                Et::Item => 8,
                _ => 0,
            };
        }
        let mut h = Hdl { hd: call.unwrap_or(&crate::dex::NO_HD), eff, st, holder, order, prio, sub, end, ..NO_HDL };
        if e == ev::SWITCH_IN || e == ev::REDIRECT_TARGET {
            h.effect_order = state.map_or(0, |s| s.effect_order);
        }
        if is_poke(holder) {
            h.speed = self.p(holder).speed;
            if eff == Eff::ab(ab::MAGICBOUNCE) && e == ev::TRY_HIT_SIDE && pr == pre::ALLY {
                // `getStat('spe', true, true)`.
                h.speed = self.p(holder).stored[SPE] as f32;
            }
            if e == ev::SWITCH_IN {
                let n = self.per_half * 2;
                let at = self.speed_order[..n as usize].iter().position(|&x| x == self.field_position(holder)).map_or(-1.0, |i| i as f32);
                h.speed -= at / n as f32;
            }
        }
        l.push_h(h);
    }

    /// `findPokemonEventHandlers`.
    pub fn find_poke(&self, l: &mut impl Push, p: P, e: u8, pr: u8, dur: bool) {
        let d = self.dex;
        let k = self.p(p);
        // SwitchIn also runs ability and item Starts.
        let mut bits = 1u128 << e;
        if e == ev::SWITCH_IN {
            bits |= 1 << ev::START;
        }
        let masks = if pr == pre::ON { &self.poke_mask } else { &self.poke_other };
        if !dur && self.mask_dirty == 0 && k.is_active && masks[(k.side * 2 + k.position) as usize] & bits == 0 {
            return;
        }
        let want = |x: &EffData, st: &EffectState| x.mask & bits != 0 || (dur && st.duration != 0);
        if k.status != 0 {
            let x = &d.conds[k.status as usize];
            if want(x, &k.status_state) {
                self.resolve(l, x, Eff::cn(k.status), self.sref(p), p, e, pr, dur && k.status_state.duration != 0, true);
            }
        }
        for v in self.vols(p) {
            let x = &d.conds[v.id as usize];
            if want(x, v) {
                let st = StRef { loc: Loc::Vol, owner: p, id: v.id, serial: v.serial };
                self.resolve(l, x, Eff::cn(v.id), st, p, e, pr, dur && v.duration != 0, true);
            }
        }
        let x = &d.abilities[k.ability as usize];
        if want(x, &k.ability_state) {
            self.resolve(l, x, Eff::ab(k.ability), self.aref(p), p, e, pr, dur && k.ability_state.duration != 0, true);
        }
        let x = &d.items[k.item as usize].eff;
        if want(x, &k.item_state) {
            self.resolve(l, x, Eff::it(k.item), self.iref(p), p, e, pr, dur && k.item_state.duration != 0, true);
        }
        let x = &d.species[k.base_species as usize].eff;
        if x.mask & bits != 0 {
            self.resolve(l, x, Eff::sp(k.base_species), StRef { loc: Loc::Species, owner: p, ..StRef::default() }, p, e, pr, false, true);
        }
        if k.position < self.per_half {
            let o = k.side << 1 | k.position;
            for v in self.sides[k.side as usize].slot_conds[k.position as usize].list() {
                let x = &d.conds[v.id as usize];
                if want(x, v) {
                    let st = StRef { loc: Loc::Slot, owner: o, id: v.id, serial: v.serial };
                    self.resolve(l, x, Eff::cn(v.id), st, p, e, pr, dur && v.duration != 0, true);
                }
            }
        }
    }
    /// `findFieldEventHandlers`.
    fn find_field(&self, l: &mut impl Push, e: u8, pr: u8, dur: bool, custom: P) {
        let d = self.dex;
        let holder = if custom == NONE { FIELD } else { custom };
        for v in self.field.pseudo.list() {
            let eff = pseudo_eff(v.id);
            let st = StRef { loc: Loc::Pseudo, owner: 0, id: v.id, serial: v.serial };
            self.resolve(l, d.eff(eff), eff, st, holder, e, pr, dur && v.duration != 0, custom == NONE);
        }
        let f = &self.field;
        if f.weather != 0 {
            let st = StRef { loc: Loc::Weather, owner: 0, id: f.weather, serial: f.weather_state.serial };
            self.resolve(l, &d.conds[f.weather as usize], Eff::cn(f.weather), st, holder, e, pr, dur && f.weather_state.duration != 0, custom == NONE);
        }
        if f.terrain != 0 {
            let st = StRef { loc: Loc::Terrain, owner: 0, id: f.terrain, serial: f.terrain_state.serial };
            self.resolve(l, &d.conds[f.terrain as usize], Eff::cn(f.terrain), st, holder, e, pr, dur && f.terrain_state.duration != 0, custom == NONE);
        }
    }
    /// `findSideEventHandlers`.
    fn find_side(&self, l: &mut impl Push, s: u8, e: u8, pr: u8, dur: bool, custom: P) {
        for v in self.sides[s as usize].conds.list() {
            let st = StRef { loc: Loc::Side, owner: s, id: v.id, serial: v.serial };
            let holder = if custom == NONE { SIDE0 + s } else { custom };
            self.resolve(l, &self.dex.conds[v.id as usize], Eff::cn(v.id), st, holder, e, pr, dur && v.duration != 0, custom == NONE);
        }
    }

    /// `findEventHandlers` for one target.
    fn find(&self, l: &mut impl Push, target: P, e: u8, source: P) {
        // Events that only ever have `on` handlers.
        let prefixed = !matches!(e, ev::BEFORE_TURN | ev::UPDATE | ev::WEATHER | ev::WEATHER_CHANGE | ev::TERRAIN_CHANGE);
        let mut side = NONE;
        let down = (SIDE0..SIDE0 + SIDES as u8).contains(&target);
        if down {
            side = target - SIDE0;
        }
        if is_poke(target) && (self.p(target).is_active || (is_poke(source) && self.p(source).is_active)) {
            self.find_poke(l, target, e, pre::ON, false);
            let s = self.p(target).side;
            if prefixed {
                for a in self.allies(s, false) {
                    self.find_poke(l, a, e, pre::ALLY, false);
                    self.find_poke(l, a, e, pre::ANY, false);
                }
                for f in self.allies(s ^ 1, false) {
                    self.find_poke(l, f, e, pre::FOE, false);
                    self.find_poke(l, f, e, pre::ANY, false);
                }
            }
            side = s;
        }
        if is_poke(source) && prefixed {
            self.find_poke(l, source, e, pre::SOURCE, false);
        }
        // No side condition, weather, terrain or room has this event.
        let quiet = self.mask_dirty == 0 && self.field_mask.0 >> e & 1 == 0;
        if side != NONE && (down || !quiet) {
            for s in 0..SIDES as u8 {
                if down {
                    for &a in &self.sides[s as usize].active[..self.per_half as usize] {
                        if s == side {
                            self.find_poke(l, a, e, pre::ON, false);
                        } else if prefixed {
                            self.find_poke(l, a, e, pre::FOE, false);
                        }
                        if prefixed {
                            self.find_poke(l, a, e, pre::ANY, false);
                        }
                    }
                }
                if s == side {
                    self.find_side(l, s, e, pre::ON, false, NONE);
                } else if prefixed {
                    self.find_side(l, s, e, pre::FOE, false, NONE);
                }
                if prefixed {
                    self.find_side(l, s, e, pre::ANY, false, NONE);
                }
            }
        }
        if !quiet {
            self.find_field(l, e, pre::ON, false, NONE);
        }
    }

    // ---- running handlers ----

    #[inline]
    fn invoke(&mut self, hd: &'static Hd, a: &Args) -> Val {
        match hd.call {
            Call::Fn(f) => f(self, a),
            Call::Const(v) => v,
            Call::Order => Val::U,
            Call::Missing(i) => {
                self.stop(&self.dex.missing[i as usize].1);
                Val::U
            }
        }
    }

    /// `runEvent(event, target, source, effect, relayVar)`. `Val::U` as `relay` is `undefined`.
    #[inline]
    pub fn run_event(&mut self, e: u8, target: P, source: P, fx: Fx, relay: Val) -> Val {
        if self.no_handlers(e, target, source) {
            return if matches!(relay, Val::U | Val::Null) { Val::T } else { relay };
        }
        self.run_event_full(e, target, source, fx, relay, false, false, None)
    }
    /// `priorityEvent`: stops at the first handler that returns something.
    #[inline]
    pub fn priority_event(&mut self, e: u8, target: P, source: P, fx: Fx, relay: Val) -> Val {
        if self.no_handlers(e, target, source) {
            return if matches!(relay, Val::U | Val::Null) { Val::T } else { relay };
        }
        self.run_event_full(e, target, source, fx, relay, false, true, None)
    }
    /// `runEvent(..., onEffect = true)`: the source effect's own handler runs too.
    pub fn run_event_on(&mut self, e: u8, target: P, source: P, fx: Fx, relay: Val) -> Val {
        if !self.dex.eff(fx.e).has(e, pre::ON) {
            return self.run_event(e, target, source, fx, relay);
        }
        self.run_event_full(e, target, source, fx, relay, true, false, None)
    }
    /// `runEvent` on a list of targets: `vals` holds the relay variables and gets the results.
    pub fn run_event_multi(&mut self, e: u8, targets: &[P], source: P, fx: Fx, vals: &mut [Val], has_relay: bool) {
        if !has_relay {
            vals.fill(Val::T);
        }
        if targets.iter().all(|&t| self.no_handlers(e, t, source)) {
            return;
        }
        let relay = if has_relay { Val::T } else { Val::U };
        self.run_event_full(e, NONE, source, fx, relay, false, false, Some((targets, vals)));
    }

    /// Nothing in play handles this event.
    #[inline(always)]
    pub fn no_handlers(&mut self, e: u8, target: P, source: P) -> bool {
        if is_poke(source) && !self.p(source).is_active {
            return false;
        }
        let mask = self.refresh_mask();
        if !is_poke(target) {
            return mask >> e & 1 == 0;
        }
        let k = self.p(target);
        // SwitchIn runs Start handlers too.
        k.is_active && (mask >> e & 1 == 0 || (e != ev::SWITCH_IN && self.reach[(k.side * 2 + k.position) as usize] >> e & 1 == 0))
    }

    #[allow(clippy::too_many_arguments)]
    fn run_event_full(
        &mut self, e: u8, target: P, source: P, fx: Fx, relay: Val, on_effect: bool, fast_exit: bool,
        mut multi: Option<(&[P], &mut [Val])>,
    ) -> Val {
        // Nearly every event has at most three handlers. Clearing room for all that fit costs more than running them.
        let few = self.run_event_in::<3>(e, target, source, fx, relay, on_effect, fast_exit, &mut multi);
        few.unwrap_or_else(|| self.run_event_in::<EVENT_HDLS>(e, target, source, fx, relay, on_effect, fast_exit, &mut multi).unwrap_or(Val::U))
    }
    /// `None`, with nothing done, when there are more than `N` handlers.
    #[allow(clippy::too_many_arguments)]
    fn run_event_in<const N: usize>(
        &mut self, e: u8, target: P, source: P, fx: Fx, relay: Val, on_effect: bool, fast_exit: bool,
        multi: &mut Option<(&[P], &mut [Val])>,
    ) -> Option<Val> {
        let target = if target == NONE { BATTLE } else { target };
        self.refresh_mask();
        let mut l = Hdls::<N>::new();
        if on_effect {
            let d = self.dex.eff(fx.e);
            if let Some(h) = d.find(e, pre::ON).filter(|h| h.callable()) {
                let speed = if is_poke(target) { self.p(target).speed } else { 0.0 };
                l.push(Hdl { hd: h, eff: fx.e, holder: target, order: h.order, prio: h.prio, sub: h.sub, speed, ..NO_HDL });
            }
        }
        match &*multi {
            Some((targets, _)) => {
                for (i, &t) in targets.iter().enumerate() {
                    let from = l.n;
                    self.find(&mut l, t, e, source);
                    for h in &mut l.v[from..l.n] {
                        h.target = t;
                        h.index = i as u8;
                    }
                }
            }
            None => self.find(&mut l, target, e, source),
        }
        if l.full {
            if N < EVENT_HDLS {
                return None;
            }
            self.stop("overflow: handlers of one event");
        }
        let n = l.n;
        if matches!(e, ev::INVULNERABILITY | ev::TRY_HIT | ev::DAMAGING_HIT | ev::ENTRY_HAZARD) {
            stable_sort(l.list(), |a, b| {
                if a.order != b.order {
                    a.order as f64 - b.order as f64
                } else if a.prio != b.prio {
                    (b.prio - a.prio) as f64
                } else {
                    let ix = |h: &Hdl| if h.index == 0xFF { 0.0 } else { h.index as f64 };
                    ix(a) - ix(b)
                }
            });
        } else if fast_exit {
            let ao = |h: &Hdl| if is_poke(h.holder) { Some(self.p(h.holder).ability_state.effect_order as f64) } else { None };
            stable_sort(l.list(), |a, b| {
                if a.prio != b.prio {
                    (b.prio - a.prio) as f64
                } else if a.speed != b.speed {
                    (b.speed - a.speed) as f64
                } else {
                    ao(a).zip(ao(b)).map_or(0.0, |(x, y)| x - y)
                }
            });
        } else if n > 1 {
            self.speed_sort(l.list(), cmp_priority);
        }

        let has_relay = !matches!(relay, Val::U | Val::Null);
        let mut relay = if has_relay { relay } else { Val::T };
        let mut args = Args { relay, target, source, fx };
        let parent = self.event;
        self.event = Event { id: e, target, source, fx, modifier: 4096 };
        self.depth += 1;
        let is_switch_like = matches!(e, ev::START | ev::SWITCH_IN | ev::TAKE_ITEM);
        for i in 0..n {
            let h = l.v[i];
            if h.index != 0xFF {
                if let Some((_, vals)) = &*multi {
                    let v = vals[h.index as usize];
                    if !v.truthy() && !(matches!(v, Val::N(_)) && e == ev::DAMAGING_HIT) {
                        continue;
                    }
                    if h.target != NONE {
                        args.target = h.target;
                        self.event.target = h.target;
                    }
                    if has_relay {
                        args.relay = v;
                    }
                }
            }
            let d = self.dex.eff(h.eff);
            let holder = h.holder;
            match d.et {
                Et::Status if is_poke(holder) && self.p(holder).status != h.eff.id() => continue,
                Et::Ability => {
                    if d.flags & crate::ids::af::BREAKABLE != 0 && self.suppressing_ability(holder) {
                        continue;
                    }
                    if e != ev::END && is_poke(holder) && self.ignoring_ability(holder) {
                        continue;
                    }
                }
                Et::Item if !is_switch_like && is_poke(holder) && self.ignoring_item(holder) => continue,
                _ => {}
            }
            if (d.et == Et::Weather || e == ev::WEATHER) && e != ev::RESIDUAL && e != ev::END && self.suppressing_weather() {
                continue;
            }
            let ret = if let Call::Const(v) = h.hd.call {
                v
            } else {
                let (pe, ps) = (self.effect, self.state);
                self.effect = if on_effect && h.eff == fx.e { fx } else { Fx::of(h.eff) };
                self.state = h.st;
                if h.st.loc == Loc::None {
                    self.scratch = EffectState { source: NONE, ..Default::default() };
                }
                self.stm().target = holder;
                let r = self.invoke(h.hd, &args);
                self.effect = pe;
                self.state = ps;
                r
            };
            if ret != Val::U {
                relay = ret;
                if !relay.truthy() || fast_exit {
                    match &mut *multi {
                        Some((_, vals)) if h.index != 0xFF => {
                            vals[h.index as usize] = relay;
                            if vals.iter().all(|v| !v.truthy()) {
                                break;
                            }
                        }
                        _ => break,
                    }
                }
                if has_relay {
                    args.relay = relay;
                }
            }
        }
        self.depth -= 1;
        if let Val::N(x) = relay {
            if x >= 0.0 && x == x.floor() {
                relay = Val::N(modify4096(x, self.event.modifier as f64));
            }
        }
        self.event = parent;
        Some(relay)
    }

    /// `singleEvent(event, effect, state, target, source, sourceEffect, relayVar)`.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn single(&mut self, e: u8, pr: u8, eff: Eff, st: StRef, target: P, source: P, fx: Fx, relay: Val) -> Val {
        let d = self.dex.eff(eff);
        self.single_on(d, e, pr, eff, st, target, source, fx, relay)
    }
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn single_on(&mut self, d: &'static EffData, e: u8, pr: u8, eff: Eff, st: StRef, target: P, source: P, fx: Fx, relay: Val) -> Val {
        match d.find(e, pr).filter(|h| h.callable()) {
            None => if relay == Val::U { Val::T } else { relay },
            Some(h) => self.single_call(h, d, e, pr, eff, st, target, source, fx, relay),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn single_call(&mut self, h: &'static Hd, d: &'static EffData, e: u8, pr: u8, eff: Eff, st: StRef, target: P, source: P, fx: Fx, relay: Val) -> Val {
        let relay_out = if relay == Val::U { Val::T } else { relay };
        match d.et {
            Et::Status if is_poke(target) && self.p(target).status != eff.id() => return relay_out,
            Et::Ability => {
                if e == ev::SWITCH_IN && d.flags & crate::ids::af::BREAKABLE != 0 && self.suppressing_ability(target) {
                    return relay_out;
                }
                if e != ev::END && is_poke(target) && self.ignoring_ability(target) {
                    return relay_out;
                }
            }
            Et::Item if !matches!(e, ev::START | ev::TAKE_ITEM | ev::SET_ABILITY) && is_poke(target) && self.ignoring_item(target) => return relay_out,
            Et::Weather if !(pr == pre::FIELD && matches!(e, ev::START | ev::RESIDUAL | ev::END)) && self.suppressing_weather() => return relay_out,
            _ => {}
        }
        let (pe, ps, pv) = (self.effect, self.state, self.event);
        // A move's own handler has the active move as `this.effect`.
        self.effect = if eff.kind() == Kind::Move && fx.e == eff { fx } else { Fx::of(eff) };
        self.state = st;
        if st.loc == Loc::None {
            self.scratch = EffectState { source: NONE, ..Default::default() };
        }
        self.event = Event { id: e, target, source, fx, modifier: 4096 };
        self.depth += 1;
        let r = self.invoke(h, &Args { relay, target, source, fx });
        self.depth -= 1;
        self.effect = pe;
        self.state = ps;
        self.event = pv;
        if r == Val::U { relay_out } else { r }
    }
    /// `singleEvent('Hit')` of a move whose `onHit` a handler replaced.
    pub fn hit_call(&mut self, h: &'static Hd, eff: Eff, target: P, source: P, fx: Fx) -> Val {
        self.single_call(h, self.dex.eff(eff), ev::HIT, pre::ON, eff, StRef::default(), target, source, fx, Val::U)
    }
    /// `singleEvent` on a move in use.
    pub fn single_mv(&mut self, e: u8, m: u8, target: P, source: P, relay: Val) -> Val {
        self.single(e, pre::ON, Eff::mv(self.m(m).id), StRef::default(), target, source, self.mfx(m), relay)
    }
    /// A data callback (`durationCallback(target, source, effect)`, ...); `Val::U` when there is none.
    pub fn callback(&mut self, eff: Eff, e: u8, target: P, source: P, fx: Fx) -> Val {
        match self.dex.eff(eff).find(e, pre::ON).filter(|h| h.callable()) {
            Some(h) => self.invoke(h, &Args { relay: Val::U, target, source, fx }),
            None => Val::U,
        }
    }

    /// `eachEvent`.
    pub fn each_event(&mut self, e: u8, fx: Fx, relay: Val) {
        let mut l = self.all_active(false);
        let mut k = [(NONE, 0.0f32); SIDES * 2];
        for (k, p) in k.iter_mut().zip(l) {
            *k = (p, self.p(p).speed);
        }
        let k = &mut k[..l.n];
        let ties = (1..k.len()).any(|i| k[..i].iter().any(|x| x.1 == k[i].1));
        if ties {
            self.speed_sort(k, |a, b| (b.1 - a.1) as f64);
        } else {
            // Only ties draw random numbers. When nobody answers either, that is all.
            if e != ev::WEATHER && l.into_iter().all(|p| self.no_handlers(e, p, NONE)) {
                return;
            }
            k.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
        }
        let fx = if fx.is_none() { self.effect } else { fx };
        for (p, k) in l.v.iter_mut().zip(k) {
            *p = k.0;
        }
        for p in l {
            self.run_event(e, p, NONE, fx, relay);
        }
        if e == ev::WEATHER && self.gen_ >= 7 {
            self.each_event(ev::UPDATE, Fx::NONE, Val::U);
        }
    }

    /// `fieldEvent` ('Residual' and 'SwitchIn').
    pub fn field_event(&mut self, e: u8, targets: Option<&Mons>) {
        if !self.field_event_in::<12>(e, targets) && !self.field_event_in::<48>(e, targets) {
            self.field_event_in::<FIELD_HDLS>(e, targets);
        }
    }
    /// `false`, with nothing done, when there are more than `N` handlers.
    fn field_event_in<const N: usize>(&mut self, e: u8, targets: Option<&Mons>) -> bool {
        let dur = e == ev::RESIDUAL;
        let mut l = Hdls::<N>::new();
        self.find_field(&mut l, e, pre::FIELD, dur, NONE);
        for s in 0..SIDES as u8 {
            self.find_side(&mut l, s, e, pre::SIDE, dur, NONE);
            for i in 0..self.per_half as usize {
                let a = self.sides[s as usize].active[i];
                if a == NONE {
                    continue;
                }
                if e == ev::SWITCH_IN {
                    self.find_poke(&mut l, a, e, pre::ANY, false);
                }
                if targets.is_some_and(|t| !t.has(a)) {
                    continue;
                }
                self.find_poke(&mut l, a, e, pre::ON, dur);
                self.find_side(&mut l, s, e, pre::ON, false, a);
                self.find_field(&mut l, e, pre::ON, false, a);
            }
        }
        if l.full {
            if N < FIELD_HDLS {
                return false;
            }
            self.stop("overflow: handlers of one field event");
        }
        let n = l.n;
        self.speed_sort(l.list(), cmp_priority);
        for i in 0..n {
            let h = l.v[i];
            let state = self.lookup(h.st).copied();
            if is_poke(h.holder) && self.p(h.holder).fainted && !state.is_some_and(|s| s.slot_condition) {
                continue;
            }
            if dur && h.end && state.is_some_and(|s| s.duration > 0) {
                let s = self.lookup_mut(h.st);
                s.duration -= 1;
                if s.duration == 0 {
                    self.end_effect(&h);
                    if self.ended {
                        return true;
                    }
                    continue;
                }
            }
            // The effect may be gone since the handlers were collected.
            let Some(s) = state else {
                if h.st.loc != Loc::Species {
                    continue;
                }
                self.field_event_call(&h, e);
                if self.ended {
                    return true;
                }
                continue;
            };
            let there = match s.target {
                t if is_poke(t) => match h.st.loc {
                    Loc::Slot | Loc::Side | Loc::Pseudo | Loc::Weather | Loc::Terrain => false,
                    _ => h.st.owner == t,
                },
                // Showdown looks a slot condition up only by its Pokemon.
                _ => true,
            };
            if !there {
                continue;
            }
            self.field_event_call(&h, e);
            if self.ended {
                return true;
            }
        }
        true
    }
    fn field_event_call(&mut self, h: &Hdl, e: u8) {
        let pr = match h.holder {
            FIELD => pre::FIELD,
            t if t != NONE && !is_poke(t) => pre::SIDE,
            _ => pre::ON,
        };
        if h.hd.callable() {
            self.single_call(h.hd, self.dex.eff(h.eff), e, pr, h.eff, h.st, h.holder, NONE, Fx::NONE, Val::U);
        }
        self.resolve_faints(false, false, true);
    }
    /// `handler.end(...)` when a duration runs out.
    fn end_effect(&mut self, h: &Hdl) {
        match h.st.loc {
            Loc::Status => {
                self.clear_status(h.holder);
            }
            Loc::Vol => {
                self.remove_volatile(h.holder, h.st.id);
            }
            Loc::Slot => {
                self.remove_slot_condition(h.st.owner >> 1, h.st.owner & 1, h.st.id);
            }
            Loc::Side => {
                self.remove_side_condition(h.st.owner, h.st.id);
            }
            Loc::Weather => {
                self.clear_weather();
            }
            Loc::Terrain => {
                self.clear_terrain();
            }
            Loc::Pseudo => {
                self.remove_pseudo_weather(h.st.id);
            }
            Loc::Item => {
                self.set_item(h.holder, 0, NONE, Fx::NONE);
            }
            Loc::Ability => {
                self.set_ability(h.holder, 0, NONE, Fx::NONE, false, false);
            }
            _ => {}
        }
    }

    /// `suppressingAbility(target)` (Mold Breaker).
    pub fn suppressing_ability(&self, target: P) -> bool {
        let a = self.active_pokemon;
        a != NONE
            && self.active_move != NOMV
            && self.m(self.active_move).is(crate::dex::mp::IGNORE_ABILITY)
            && self.p(a).is_active
            && (a != target || self.gen_ < 8)
            && !(is_poke(target) && self.has_item(target, it::ABILITYSHIELD))
    }
    /// `suppressingSecondaries` (Sheer Force).
    pub fn suppressing_secondaries(&self) -> bool {
        self.active_move != NOMV
            && self.m(self.active_move).sheer_force
            && self.active_pokemon != NONE
            && self.has_ability(self.active_pokemon, ab::SHEERFORCE)
    }

    pub fn set_active_move(&mut self, m: u8, pokemon: P, target: P) {
        self.active_move = m;
        self.active_pokemon = pokemon;
        self.active_target = if target == NONE { pokemon } else { target };
    }
    pub fn clear_active_move(&mut self, failed: bool) {
        if self.active_move != NOMV {
            if !failed {
                let k = *self.m(self.active_move);
                self.last_move = k.id;
                self.last_move_base = k.base_move;
                self.last_move_z = k.is(crate::dex::mp::IS_Z);
            }
            self.set_active_move(NOMV, NONE, NONE);
        }
    }

    // ---- numbers ----

    /// `this.chainModify(num, den)`.
    pub fn chain_modify(&mut self, num: f64, den: f64) -> Val {
        let next = trunc(num * 4096.0 / den) as i32;
        self.event.modifier = self.event.modifier.wrapping_mul(next).wrapping_add(2048) >> 12;
        Val::U
    }
    /// `this.finalModify(relayVar)`.
    pub fn final_modify(&mut self, x: f64) -> f64 {
        let r = modify4096(x, self.event.modifier as f64);
        self.event.modifier = 4096;
        r
    }
    pub fn random_chance(&mut self, num: f64, den: u32) -> bool {
        self.prng.chance(num, den)
    }
    /// `randomizer(baseDamage)`.
    pub fn randomizer(&mut self, dmg: f64) -> f64 {
        let r = 100.0 - self.prng.random(16) as f64;
        trunc(trunc(dmg * r) / 100.0)
    }

    // ---- who is where ----

    /// `side.allies(all)`.
    pub fn allies(&self, side: u8, all: bool) -> Mons {
        let mut m = Mons::EMPTY;
        for &p in &self.sides[side as usize].active[..self.per_half as usize] {
            if p != NONE && (all || self.p(p).hp > 0) {
                m.push(p);
            }
        }
        m
    }
    pub fn foes(&self, p: P, all: bool) -> Mons {
        self.allies(self.p(p).side ^ 1, all)
    }
    pub fn is_ally(&self, a: P, b: P) -> bool {
        is_poke(a) && is_poke(b) && self.p(a).side == self.p(b).side
    }
    pub fn is_adjacent(&self, a: P, b: P) -> bool {
        !self.p(a).fainted && !self.p(b).fainted && a != b
    }
    /// `getAllActive(includeFainted)`.
    pub fn all_active(&self, fainted: bool) -> Mons {
        let mut m = Mons::EMPTY;
        for s in &self.sides {
            for &p in &s.active[..self.per_half as usize] {
                if p != NONE && (fainted || !self.p(p).fainted) {
                    m.push(p);
                }
            }
        }
        m
    }
    /// `getFieldPositionValue`.
    pub fn field_position(&self, p: P) -> u8 {
        let k = self.p(p);
        k.side + SIDES as u8 * k.position
    }
    /// `side * 2 + position`, for `moveHitData` and source slots.
    pub fn slot_ix(&self, p: P) -> u8 {
        let k = self.p(p);
        k.side * 2 + (k.position & 1)
    }
    /// `getSlot()`, as `at_slot` takes it. A benched source (Doom Desire) has a slot too, and nobody is there.
    pub fn get_slot(&self, p: P) -> u8 {
        if self.p(p).position < self.per_half { self.slot_ix(p) + 1 } else { NO_SLOT }
    }
    /// `getAtSlot(sourceSlot)`.
    pub fn at_slot(&self, slot: u8) -> P {
        if slot == 0 || slot == NO_SLOT { NONE } else { self.sides[(slot as usize - 1) >> 1].active[(slot as usize - 1) & 1] }
    }
    pub fn at_loc(&self, p: P, loc: i8) -> P {
        let side = if loc < 0 { self.p(p).side } else { self.p(p).side ^ 1 };
        let i = loc.unsigned_abs() as usize;
        if i == 0 || i > self.per_half as usize { NONE } else { self.sides[side as usize].active[i - 1] }
    }
    pub fn loc_of(&self, p: P, target: P) -> i8 {
        let pos = self.p(target).position as i8 + 1;
        if self.p(p).side == self.p(target).side { -pos } else { pos }
    }
    pub fn valid_target_loc(&self, loc: i8, source: P, tg: Tg) -> bool {
        if loc == 0 {
            return true;
        }
        let n = self.per_half as i8;
        let from = self.loc_of(source, source);
        if loc.abs() > n {
            return false;
        }
        let is_self = from == loc;
        let foe = loc > 0;
        let adjacent = if foe { (-(n + 1 - loc) - from).abs() <= 1 } else { (loc - from).abs() == 1 };
        match tg {
            Tg::RandomNormal | Tg::Scripted | Tg::Normal => adjacent,
            Tg::AdjacentAlly => adjacent && !foe,
            Tg::AdjacentAllyOrSelf => adjacent && !foe || is_self,
            Tg::AdjacentFoe => adjacent && foe,
            Tg::Any => !is_self,
            _ => false,
        }
    }
    /// `getTarget`.
    pub fn get_target(&mut self, p: P, id: u16, tg: Tg, loc: i8, original: P) -> P {
        let d = self.md(id);
        let tracks = d.is(crate::dex::mp::TRACKS_TARGET) || self.has_ability(p, ab::STALWART) || self.has_ability(p, ab::PROPELLERTAIL);
        if tracks && original != NONE && self.p(original).is_active {
            return original;
        }
        if d.is(crate::dex::mp::SMART_TARGET) {
            let t = self.at_loc(p, loc);
            return if t != NONE && !self.p(t).fainted { t } else { self.random_target(p, tg) };
        }
        if matches!(tg, Tg::AdjacentAlly | Tg::Any | Tg::Normal)
            && loc == self.loc_of(p, p)
            && ![cn::TWOTURNMOVE, cn::ICEBALL, cn::ROLLOUT].iter().any(|&v| self.has_vol(p, v))
        {
            return if d.flag(crate::ids::mf::FUTUREMOVE) { p } else { NONE };
        }
        // 'recharge' is no move, so it has no target type and aims anew each time it is asked.
        if id != mv::NONE && tg != Tg::RandomNormal && self.valid_target_loc(loc, p, tg) {
            let t = self.at_loc(p, loc);
            if t != NONE && self.p(t).fainted && self.is_ally(t, p) {
                return if tg == Tg::AdjacentAllyOrSelf && self.gen_ != 5 { p } else { t };
            }
            if t != NONE && !self.p(t).fainted {
                return t;
            }
        }
        self.random_target(p, tg)
    }
    /// `getRandomTarget`.
    pub fn random_target(&mut self, p: P, tg: Tg) -> P {
        let side = self.p(p).side;
        if matches!(tg, Tg::Self_ | Tg::All | Tg::AllySide | Tg::AllyTeam | Tg::AdjacentAllyOrSelf) {
            return p;
        }
        let singles = self.per_half == 1;
        if tg == Tg::AdjacentAlly {
            if singles {
                return NONE;
            }
            let mut l = Mons::EMPTY;
            self.allies(side, false).into_iter().filter(|&a| self.is_adjacent(p, a)).for_each(|a| l.push(a));
            return if l.n > 0 { l.v[self.prng.random(l.n as u32) as usize] } else { NONE };
        }
        if singles {
            return self.sides[side as usize ^ 1].active[0];
        }
        let l = self.foes(p, false);
        if l.n > 0 { l.v[self.prng.random(l.n as u32) as usize] } else { self.sides[side as usize ^ 1].active[0] }
    }

    /// `possibleSwitches(side)`: how many Pokemon can come in.
    pub fn possible_switches(&self, side: u8) -> Mons {
        let s = &self.sides[side as usize];
        let mut m = Mons::EMPTY;
        if s.pokemon_left == 0 {
            return m;
        }
        for &p in &s.order[self.per_half as usize..s.n_pokemon as usize] {
            let queued = self.queue.list().iter().any(|a| matches!(a.ch, Ch::Switch | Ch::Instaswitch) && a.target == p);
            if !self.p(p).fainted && !queued {
                m.push(p);
            }
        }
        m
    }
    pub fn can_switch(&self, side: u8) -> usize {
        self.possible_switches(side).n
    }

    // ---- damage, healing, boosts ----

    fn or_event_target(&self, p: P) -> P {
        if p != NONE { p } else if is_poke(self.event.target) { self.event.target } else { NONE }
    }
    fn or_event_source(&self, p: P) -> P {
        if p != NONE { p } else if is_poke(self.event.source) { self.event.source } else { NONE }
    }

    /// What `boost`, `damage` and the like fill in from `this.event`: target, source and effect.
    pub fn event_defaults(&self, target: P, source: P, fx: Fx) -> (P, P, Fx) {
        (self.or_event_target(target), self.or_event_source(source), if fx.is_none() { self.effect } else { fx })
    }

    /// `this.boost(boosts, target, source, effect, isSecondary, isSelf)`; `Fx::NONE` is `this.effect`.
    pub fn base_boost(&mut self, boost: Boosts, target: P, source: P, fx: Fx, secondary: bool, is_self: bool) -> Val {
        let target = self.or_event_target(target);
        let source = self.or_event_source(source);
        let fx = if fx.is_none() { self.effect } else { fx };
        if target == NONE || self.p(target).hp == 0 {
            return Val::ZERO;
        }
        if !self.p(target).is_active {
            return Val::F;
        }
        if self.gen_ > 5 && self.sides[self.p(target).side as usize ^ 1].pokemon_left == 0 {
            return Val::F;
        }
        let as_boosts = |v: Val| if let Val::B(b) = v { b } else { Boosts::EMPTY };
        let boost = as_boosts(self.run_event(ev::CHANGE_BOOST, target, source, fx, Val::B(boost)));
        let boost = self.capped_boost(target, boost);
        let boost = as_boosts(self.run_event(ev::TRY_BOOST, target, source, fx, Val::B(boost)));
        let mut success = Val::Null;
        let mut boosted = secondary;
        let et = self.et(fx.e);
        for (s, v) in boost.iter() {
            let mut by = self.boost_by(target, s, v);
            let mut msg = "-boost";
            if v < 0 || self.p(target).boosts[s] == -6 {
                msg = "-unboost";
                by = -by;
            }
            let stat = BOOST_NAMES[s];
            if by != 0 {
                success = Val::T;
                match fx.e {
                    e if e == Eff::mv(mv::BELLYDRUM) || e == Eff::ab(ab::ANGERPOINT) => {
                        add!(self, "|-setboost|{}|atk|{}|[from] {}", self.nm(target), self.p(target).boosts[ATK], self.fullname(e));
                    }
                    e if e == Eff::cn(cn::BELLYDRUM2) => {
                        add!(self, "|{msg}|{}|{stat}|{by}|[silent]", self.nm(target));
                        self.hint("In Gen 2, Belly Drum boosts by 2 when it fails.", false, NONE);
                    }
                    e if e == Eff::cn(cn::ZPOWER) => add!(self, "|{msg}|{}|{stat}|{by}|[zeffect]", self.nm(target)),
                    e => match et {
                        Et::Move => add!(self, "|{msg}|{}|{stat}|{by}", self.nm(target)),
                        Et::Item => add!(self, "|{msg}|{}|{stat}|{by}|[from] item: {}", self.nm(target), self.name(e)),
                        _ => {
                            if et == Et::Ability && !boosted {
                                add!(self, "|-ability|{}|{}|boost", self.nm(target), self.name(e));
                                boosted = true;
                            }
                            add!(self, "|{msg}|{}|{stat}|{by}", self.nm(target));
                        }
                    },
                }
                self.run_event(ev::AFTER_EACH_BOOST, target, source, fx, Val::B(Boosts::of(&[(s, v)])));
            } else if et == Et::Ability {
                if secondary || is_self {
                    add!(self, "|{msg}|{}|{stat}|{by}", self.nm(target));
                }
            } else if !secondary && !is_self {
                add!(self, "|{msg}|{}|{stat}|{by}", self.nm(target));
            }
        }
        self.run_event(ev::AFTER_BOOST, target, source, fx, Val::B(boost));
        if success == Val::T {
            if boost.iter().any(|(_, v)| v > 0) {
                self.pm(target).stats_raised = true;
            }
            if boost.iter().any(|(_, v)| v < 0) {
                self.pm(target).stats_lowered = true;
            }
        }
        success
    }

    /// `spreadDamage`: `dmg[i]` becomes the damage dealt to `targets[i]`.
    pub fn spread_damage(&mut self, dmg: &mut [Val], targets: &[P], source: P, fx: Fx, instafaint: bool) {
        let et = self.et(fx.e);
        for (v, &t) in dmg.iter_mut().zip(targets) {
            let cur = *v;
            if !cur.hit() {
                continue;
            }
            if !is_poke(t) || self.p(t).hp == 0 {
                *v = Val::ZERO;
                continue;
            }
            if !self.p(t).is_active {
                *v = Val::F;
                continue;
            }
            // `true` counts as 0 in clampIntRange, then the minimum applies.
            let mut d = match cur {
                Val::N(0.0) => 0.0,
                Val::N(x) => clamp(x, 1.0, f64::MAX),
                _ => 1.0,
            };
            if fx.e != Eff::cn(cn::STRUGGLERECOIL) {
                if et == Et::Weather && !self.run_status_immunity(t, fx.e.id(), false) {
                    *v = Val::ZERO;
                    continue;
                }
                let r = self.run_event_on(ev::DAMAGE, t, source, fx, Val::N(d));
                if !r.hit() {
                    *v = if cur == Val::T { Val::U } else { r };
                    continue;
                }
                d = r.n0();
            }
            if d != 0.0 {
                d = clamp(d, 1.0, f64::MAX);
            }
            let recovers = [cn::RECOIL, cn::DRAIN, cn::LEECHSEED].iter().any(|&c| fx.e == Eff::cn(c));
            if self.gen_ == 1 && !recovers && et != Et::Status {
                self.last_damage = d as i32;
            }
            let dealt = self.damage_hp(t, d, source, fx);
            *v = Val::N(dealt as f64);
            if dealt != 0 {
                self.pm(t).hurt_this_turn = self.p(t).hp as i16;
            }
            if source != NONE && et == Et::Move {
                self.pm(source).last_damage = dealt;
            }
            if self.log.is_some() {
                let mut name = self.fullname(fx.e);
                if name == "tox" {
                    name = "psn";
                }
                let tail = match fx.e {
                    e if e == Eff::cn(cn::PARTIALLYTRAPPED) => {
                        let by = self.vol(t, cn::PARTIALLYTRAPPED).map_or("", |s| self.fullname(s.source_effect));
                        format!("|[from] {by}|[partiallytrapped]")
                    }
                    e if e == Eff::cn(cn::POWDER) => "|[silent]".into(),
                    e if e == Eff::cn(cn::CONFUSED) => "|[from] confusion".into(),
                    _ if et == Et::Move || name.is_empty() => String::new(),
                    _ if source != NONE && (source != t || et == Et::Ability) => format!("|[from] {name}|[of] {}", self.nm(source)),
                    _ => format!("|[from] {name}"),
                };
                self.add_hp("|-damage", t, &tail);
            }
            if dealt != 0 && et == Et::Move && source != NONE && fx.e.kind() == Kind::Move {
                if let Some((a, b)) = self.md(fx.e.id()).drain {
                    let x = dealt as f64 * a as f64 / b as f64;
                    let x = if self.gen_ <= 4 { clamp(x, 1.0, f64::MAX) } else { (x + 0.5).floor() };
                    if self.gen_ == 1 {
                        self.last_damage = x as i32;
                    }
                    self.heal(x, source, t, Fx::of(Eff::cn(cn::DRAIN)));
                }
            }
        }
        if instafaint {
            for (v, &t) in dmg.iter().zip(targets) {
                if v.truthy() && is_poke(t) && self.p(t).hp == 0 {
                    self.resolve_faints(true, false, true);
                    if self.gen_ <= 2 {
                        self.faint(t, NONE, Fx::NONE);
                        if self.gen_ == 1 {
                            self.queue.clear();
                        }
                    }
                }
            }
        }
    }
    /// `this.damage(damage, target, source, effect)`.
    pub fn damage(&mut self, d: f64, target: P, source: P, fx: Fx) -> Val {
        let target = self.or_event_target(target);
        let source = self.or_event_source(source);
        let fx = if fx.is_none() { self.effect } else { fx };
        let mut v = [Val::N(d)];
        self.spread_damage(&mut v, &[target], source, fx, false);
        v[0]
    }
    /// `this.directDamage`.
    pub fn direct_damage(&mut self, d: f64, target: P, source: P, fx: Fx) -> i32 {
        let target = self.or_event_target(target);
        let source = self.or_event_source(source);
        let fx = if fx.is_none() { self.effect } else { fx };
        if target == NONE || self.p(target).hp == 0 || d == 0.0 {
            return 0;
        }
        let d = clamp(d, 1.0, f64::MAX);
        if self.gen_ == 1 && [Eff::cn(cn::CONFUSION), Eff::mv(mv::JUMPKICK), Eff::mv(mv::HIGHJUMPKICK)].contains(&fx.e) {
            self.last_damage = d as i32;
            if self.has_vol(target, cn::SUBSTITUTE) {
                let foe = self.sides[self.p(target).side as usize ^ 1].active[0];
                let Some(s) = self.vol_mut(foe, cn::SUBSTITUTE) else {
                    self.hint("In Gen 1, if a Pokemon with a Substitute hurts itself due to confusion or Jump Kick/Hi Jump Kick recoil and the target does not have a Substitute there is no damage dealt.", false, NONE);
                    return 0;
                };
                s.d[0] -= d as i16;
                if s.d[0] <= 0 {
                    self.remove_volatile(foe, cn::SUBSTITUTE);
                    self.pm(foe).sub_fainted = true;
                } else {
                    add!(self, "|-activate|{}|Substitute|[damage]", self.nm(foe));
                }
                self.hint("In Gen 1, if a Pokemon with a Substitute hurts itself due to confusion or Jump Kick/Hi Jump Kick recoil and the target has a Substitute, the target's Substitute takes the damage.", false, NONE);
                return d as i32;
            }
        }
        let d = self.damage_hp(target, d, source, fx);
        let tail = match fx.e {
            e if e == Eff::cn(cn::STRUGGLERECOIL) => "|[from] recoil",
            e if e == Eff::cn(cn::CONFUSION) => "|[from] confusion",
            _ => "",
        };
        self.add_hp("|-damage", target, tail);
        d
    }
    /// `this.heal(damage, target, source, effect)`.
    pub fn heal(&mut self, d: f64, target: P, source: P, fx: Fx) -> Val {
        let target = self.or_event_target(target);
        let source = self.or_event_source(source);
        let fx = if fx.is_none() { self.effect } else { fx };
        let d = trunc(if d != 0.0 && d <= 1.0 { 1.0 } else { d });
        let r = self.run_event(ev::TRY_HEAL, target, source, fx, Val::N(d));
        if !r.truthy() {
            return r;
        }
        if target == NONE || self.p(target).hp == 0 || !self.p(target).is_active || self.p(target).hp >= self.p(target).maxhp {
            return Val::F;
        }
        let done = self.heal_hp(target, r.n0());
        if self.log.is_some() {
            let et = self.et(fx.e);
            let e = fx.e;
            let tail = if e == Eff::cn(cn::LEECHSEED) || e == Eff::mv(mv::REST) || e == Eff::mv(mv::LEECHSEED) {
                Some("|[silent]".to_string())
            } else if e == Eff::cn(cn::DRAIN) {
                Some(format!("|[from] drain|[of] {}", self.nm(source)))
            } else if e == Eff::cn(cn::WISH) || e == Eff::mv(mv::WISH) {
                None
            } else if e == Eff::cn(cn::ZPOWER) {
                Some("|[zeffect]".into())
            } else if et == Et::Move {
                Some(String::new())
            } else if source != NONE && source != target {
                Some(format!("|[from] {}|[of] {}", self.fullname(e), self.nm(source)))
            } else {
                Some(format!("|[from] {}", self.fullname(e)))
            };
            if let Some(t) = tail {
                self.add_hp("|-heal", target, &t);
            }
        }
        self.run_event(ev::HEAL, target, source, fx, done.map_or(Val::F, |x| Val::N(x as f64)));
        done.map_or(Val::F, |x| Val::N(x as f64))
    }

    // ---- fainting ----

    /// `checkFainted`.
    pub fn base_check_fainted(&mut self) {
        for s in 0..SIDES as u8 {
            if self.can_switch(s) == 0 {
                continue;
            }
            for i in 0..self.per_half as usize {
                let p = self.sides[s as usize].active[i];
                if self.p(p).fainted {
                    self.pm(p).status = cn::FNT;
                    self.touch();
                    self.pm(p).switch_flag = SW_YES;
                    // Gen 4 asks for one replacement per side at a time (data/mods/gen4/scripts.ts).
                    if self.gen_ == 4 {
                        break;
                    }
                }
            }
        }
    }

    /// `resolveFaints`. `None`: the battle was already over.
    pub fn resolve_faints(&mut self, last_first: bool, win_if_none: bool, mut check_win: bool) -> Option<bool> {
        if self.ended {
            return None;
        }
        let gen_ = self.gen_;
        if gen_ <= 4 && self.all_active(false).into_iter().any(|p| !matches!(self.p(p).switch_flag, SW_NO | SW_YES)) {
            let p = self.active_pokemon;
            let hold = p == NONE
                || self.p(p).hp == 0
                || self.active_move == NOMV
                || self.m(self.active_move).id != self.p(p).switch_flag
                || !(0..SIDES as u8).all(|s| s == self.p(p).side || self.party(s).into_iter().all(|f| self.p(f).hp == 0));
            if hold {
                return Some(false);
            }
        }
        let length = self.n_faint;
        if length == 0 {
            return Some(win_if_none && self.check_win(None));
        }
        if last_first {
            self.faint_queue[..length as usize].rotate_right(1);
        }
        let mut data = None;
        while self.n_faint > 0 {
            let left = self.n_faint;
            let f = self.faint_queue[0];
            self.faint_queue.copy_within(1..left as usize, 0);
            self.n_faint -= 1;
            data = Some(f);
            let p = f.target;
            if self.p(p).fainted || !self.run_event(ev::BEFORE_FAINT, p, f.source, f.fx, Val::U).truthy() {
                continue;
            }
            if gen_ <= 4 && !f.event_done {
                self.run_event(ev::FAINT, p, f.source, f.fx, Val::U);
            }
            let shown = self.p(p).illusion == NONE;
            add!(self, "|faint|{}", self.nm(p));
            let side = self.p(p).side as usize;
            let s = &mut self.sides[side];
            s.pokemon_left = s.pokemon_left.saturating_sub(1);
            if s.total_fainted < 100 {
                s.total_fainted += 1;
            }
            if gen_ >= 5 && !f.event_done {
                self.run_event(ev::FAINT, p, f.source, f.fx, Val::U);
            }
            self.end_ability_and_item(p);
            let back = self.p(p).forme_regression;
            if back && !self.p(p).transformed {
                let k = self.pm(p);
                k.base_species = k.set_species;
                k.base_ability = k.set_ability;
            }
            self.clear_volatile(p, false);
            let k = self.pm(p);
            k.fainted = true;
            k.is_active = false;
            k.is_started = false;
            if back {
                if shown {
                    add!(self, "|detailschange|{}|{}|[silent]", self.nm(p), self.details(p));
                }
                self.update_max_hp(p);
                self.pm(p).forme_regression = false;
            }
            self.touch();
            self.sides[side].fainted_this_turn = p;
            if self.n_faint >= left {
                // Gen 2: Destiny Bond during Pursuit leaves the rest of the queue for later.
                if self.p(p).pursuit_activated && gen_ <= 2 {
                    break;
                }
                check_win |= !(self.p(p).pursuit_activated && gen_ <= 4);
            }
        }
        if gen_ <= 1 {
            self.queue.clear();
        } else if gen_ <= 3 && self.per_half == 1 {
            for p in self.all_active(false) {
                if gen_ == 2 {
                    self.cancel_move(p);
                } else {
                    self.cancel_action(p);
                }
            }
        }
        if check_win && self.check_win(data) {
            return Some(true);
        }
        if let Some(f) = data {
            self.run_event(ev::AFTER_FAINT, f.target, f.source, f.fx, Val::N(length as f64));
        }
        Some(false)
    }
    pub fn end_ability_and_item(&mut self, p: P) {
        let k = *self.p(p);
        self.single(ev::END, pre::ON, Eff::ab(k.ability), self.aref(p), p, NONE, Fx::NONE, Val::U);
        self.single(ev::END, pre::ON, Eff::it(self.p(p).item), self.iref(p), p, NONE, Fx::NONE, Val::U);
    }
    pub fn check_win(&mut self, f: Option<FaintData>) -> bool {
        if self.sides.iter().all(|s| s.pokemon_left == 0) {
            self.win(f.filter(|_| self.gen_ > 4).map_or(NONE, |f| self.p(f.target).side));
            return true;
        }
        for s in 0..SIDES {
            if self.sides[s ^ 1].pokemon_left == 0 {
                self.win(s as u8);
                return true;
            }
        }
        false
    }
    /// `win(side)`; `NONE` ties.
    pub fn win(&mut self, side: u8) -> bool {
        if self.ended {
            return false;
        }
        self.winner = side;
        add!(self, "|");
        if side == NONE {
            add!(self, "|tie");
        } else {
            add!(self, "|win|{}", self.log.as_ref().map_or("", |l| &l.sides[side as usize]));
        }
        self.ended = true;
        self.req = Req::None;
        for s in &mut self.sides {
            s.req = Req::None;
            s.wait = false;
        }
        true
    }

    // ---- requests ----

    /// `makeRequest(type)`.
    pub fn make_request(&mut self, r: Req) {
        if r == Req::Switch {
            self.switch_requests = self.switch_requests.saturating_add(1);
            if self.switch_requests > 100 {
                add!(self, "|message|More than 100 switches were forced this turn. The battle cannot progress!");
                self.win(NONE);
                return;
            }
        }
        self.req = r;
        for s in 0..SIDES as u8 {
            self.clear_choice(s);
        }
        if r == Req::TeamPreview {
            if self.format.picked > 0 {
                add!(self, "|teampreview|{}", self.format.picked);
            } else {
                add!(self, "|teampreview");
            }
        }
        for s in 0..SIDES {
            self.sides[s].req = Req::None;
            self.sides[s].wait = false;
        }
        let mut got = [Req::None; SIDES];
        for s in 0..SIDES {
            let act = self.sides[s].active;
            got[s] = match r {
                Req::Switch if self.sides[s].pokemon_left == 0 => Req::None,
                Req::Switch if !act[..self.per_half as usize].iter().any(|&p| p != NONE && self.p(p).switch_flag != SW_NO) => Req::None,
                Req::Move if self.sides[s].pokemon_left == 0 => Req::None,
                r => r,
            };
            if got[s] == Req::Move {
                for i in 0..self.per_half as usize {
                    self.sides[s].move_req[i] = if act[i] == NONE { MoveReq::default() } else { self.move_request(act[i]) };
                }
            }
        }
        for s in 0..SIDES {
            self.sides[s].req = got[s];
            self.sides[s].wait = got[s] == Req::None;
        }
        self.new_requests = true;
    }

    /// `endTurn`.
    fn end_turn(&mut self) {
        self.turn += 1;
        self.switch_requests = 0;
        self.last_successful_move = 0;
        if self.gen_ == 1 {
            self.end_partial_trapping();
        }
        if self.gen_ >= 8 {
            self.end_dynamax();
        }
        let mut trapped_by = [true; SIDES];
        let mut stale_by = [0u8; SIDES];
        for s in 0..SIDES {
            for i in 0..self.per_half as usize {
                let p = self.sides[s].active[i];
                if p == NONE {
                    continue;
                }
                let first = self.turn == 1;
                let k = self.pm(p);
                k.move_this_turn = 0;
                k.newly_switched = false;
                k.move_last_turn_result = k.move_this_turn_result;
                k.move_this_turn_result = Tri::U;
                if !first {
                    k.used_item_this_turn = false;
                    k.stats_raised = false;
                    k.stats_lowered = false;
                    k.hurt_this_turn = -1;
                }
                k.maybe_disabled = false;
                k.maybe_locked = false;
                for m in k.slots_mut() {
                    m.disabled = 0;
                    m.disabled_source = Eff::NONE;
                }
                self.run_event(ev::DISABLE_MOVE, p, NONE, Fx::NONE, Val::U);
                for j in 0..self.p(p).slots().len() {
                    let id = self.p(p).slots()[j].id;
                    self.single(ev::DISABLE_MOVE, pre::ON, Eff::mv(id), StRef::default(), p, NONE, Fx::NONE, Val::U);
                    if self.md(id).flag(crate::ids::mf::CANTUSETWICE) && self.p(p).last_move == id {
                        self.disable_move(p, id, false, Fx::NONE);
                    }
                }
                if self.p(p).n_attacked > 0 && self.gen_ >= 7 {
                    self.pm(p).known_type = true;
                }
                self.age_attacked_by(p);
                if self.gen_ >= 7 {
                    self.show_types(p);
                }
                let k = self.pm(p);
                k.trapped = 0;
                k.maybe_trapped = false;
                self.run_event(ev::TRAP_POKEMON, p, NONE, Fx::NONE, Val::U);
                if !self.p(p).known_type || self.run_trapping_immunity(p) {
                    self.run_event(ev::MAYBE_TRAP_POKEMON, p, NONE, Fx::NONE, Val::U);
                }
                if self.gen_ > 2 {
                    self.foe_maybe_trap(p);
                }
                if self.p(p).fainted {
                    continue;
                }
                let k = self.pm(p);
                trapped_by[s] = trapped_by[s] && k.trapped != 0;
                let st = if k.volatile_staleness != 0 { k.volatile_staleness } else { k.staleness };
                if st != 0 && stale_by[s] != 2 {
                    stale_by[s] = st;
                }
                k.active_turns += 1;
            }
            self.sides[s].fainted_last_turn = self.sides[s].fainted_this_turn;
            self.sides[s].fainted_this_turn = NONE;
        }
        if self.endless_battle(trapped_by, stale_by) {
            return;
        }
        add!(self, "|turn|{}", self.turn);
        match self.gen_ {
            2 => self.quick_claw_roll = self.random_chance(60.0, 256),
            3 => self.quick_claw_roll = self.random_chance(1.0, 5),
            _ => {}
        }
        self.make_request(Req::Move);
    }
    fn end_dynamax(&mut self) {
        let mut l = Mons::EMPTY;
        for p in self.all_active(false) {
            if self.vol(p, cn::DYNAMAX).is_some_and(|s| s.d[0] <= 0) {
                l.push(p);
            }
        }
        if l.n > 1 {
            self.update_speed();
            let mut k = l.v.map(|p| (p, if p == NONE { 0.0 } else { self.p(p).speed }));
            self.speed_sort(&mut k[..l.n], |a, b| (b.1 - a.1) as f64);
            l.v = k.map(|x| x.0);
        }
        for p in l {
            self.remove_volatile(p, cn::DYNAMAX);
        }
    }
    /// The abilities a foe's species could have (`onFoeMaybeTrapPokemon`).
    fn foe_maybe_trap(&mut self, p: P) {
        for f in self.foes(p, false) {
            let ill = self.p(f).illusion;
            let sp = self.species(if ill != NONE { ill } else { f });
            if !sp.may_trap {
                continue;
            }
            // Showdown means to pass over the ability the foe has, but compares its name with an id.
            for (i, &a) in sp.abilities.iter().enumerate() {
                if a == 0 || !self.dex.abilities[a as usize].has(ev::MAYBE_TRAP_POKEMON, pre::FOE) {
                    continue;
                }
                if self.format.hackmons || (i == 2 && sp.unreleased_hidden) || self.format.banned_abilities.contains(&a) {
                    continue;
                }
                if self.p(p).known_type && !self.run_trapping_immunity(p) {
                    continue;
                }
                self.single(ev::MAYBE_TRAP_POKEMON, pre::FOE, Eff::ab(a), StRef::default(), p, f, Fx::NONE, Val::U);
            }
        }
    }
    /// `maybeTriggerEndlessBattleClause` (gens 2 and later).
    fn endless_battle(&mut self, trapped: [bool; SIDES], stale: [u8; SIDES]) -> bool {
        if self.gen_ == 1 && self.no_progress() {
            add!(self, "|-message|This battle cannot progress. Endless Battle Clause activated!");
            self.win(NONE);
            return true;
        }
        let t = self.turn;
        if t <= 100 {
            return false;
        }
        if t > 1000 {
            add!(self, "|message|It is turn 1000. You have hit the turn limit!");
            self.win(NONE);
            return true;
        }
        if self.log.is_some() && ((t >= 500 && t % 100 == 0) || (t >= 900 && t % 10 == 0) || t >= 990) {
            let left = 1000 - t;
            let left = if left == 1 { "1 turn".to_string() } else { format!("{left} turns") };
            add!(self, "|bigerror|You will auto-tie if the battle doesn't end in {left} (on turn 1000).");
        }
        // 1 = internal, 2 = external.
        if !self.format.endless || !stale.iter().all(|&s| s != 0) || !stale.contains(&2) {
            return false;
        }
        let mut can = [false; SIDES];
        for s in 0..SIDES {
            if trapped[s] {
                break;
            }
            can[s] = self.party(s as u8).into_iter().any(|p| {
                let k = self.p(p);
                !k.fainted && k.volatile_staleness == 0 && k.staleness == 0
            });
        }
        if can.iter().all(|&c| c) {
            return false;
        }
        let mut losers = [false; SIDES];
        for s in 0..SIDES as u8 {
            let mut cycle = false;
            for p in self.party(s) {
                let k = self.p(p);
                // The last set read decides, unless one completes the pair.
                let berry = self.dex.items[k.set_item as usize].restorative;
                let recycle = k.base_slots[..k.n_base_slots as usize].iter().any(|m| m.id == mv::RECYCLE);
                cycle |= matches!(k.set_ability, ab::HARVEST | ab::PICKUP) || recycle;
                losers[s as usize] = berry && cycle;
                if berry && cycle {
                    break;
                }
            }
        }
        match losers.iter().filter(|&&l| l).count() {
            1 => {
                let loser = losers.iter().position(|&l| l).unwrap_or(0) as u8;
                add!(self, "|-message|{}'s team started with the rudimentary means to perform restorative berry-cycling and thus loses.", self.log.as_ref().map_or("", |l| &l.sides[loser as usize]));
                self.win(loser ^ 1);
            }
            0 => {
                self.win(NONE);
            }
            _ => {
                add!(self, "|-message|Each side's team started with the rudimentary means to perform restorative berry-cycling.");
                self.win(NONE);
            }
        }
        true
    }

    // ---- actions ----

    fn run_action(&mut self, a: Action) -> bool {
        let gen_ = self.gen_;
        let p = a.pokemon;
        let old_hp = if p != NONE { self.p(p).hp } else { 0 };
        let mut residual = Mons::EMPTY;
        let mut residual_hp = [0u16; 6];
        match a.ch {
            Ch::Start => {
                for s in 0..SIDES as u8 {
                    let n = self.sides[s as usize].n_pokemon;
                    self.sides[s as usize].pokemon_left = n;
                    add!(self, "|teamsize|p{}|{n}", s + 1);
                }
                add!(self, "|start");
                for s in 0..SIDES as u8 {
                    for k in self.party(s) {
                        // `conditions.getByID(species.id)`: a forme has none of its own.
                        let species = self.p(k).species;
                        if self.species(k).base_id != species {
                            continue;
                        }
                        self.single(ev::BATTLE_START, pre::ON, Eff::sp(species), StRef::default(), k, NONE, Fx::NONE, Val::U);
                    }
                }
                for s in 0..SIDES {
                    for i in 0..self.per_half {
                        let k = self.sides[s].order[i as usize];
                        self.switch_in(k, i, Eff::NONE, false);
                    }
                }
                self.mid_turn = true;
            }
            Ch::Move => {
                if !self.p(p).is_active || self.p(p).fainted {
                    return false;
                }
                let power = if a.zmove != 0 {
                    Power::Z
                } else if a.max_move != 0 {
                    Power::Max
                } else {
                    Power::None
                };
                self.queued = Some(Queued { prio: a.prio, prankster: a.prankster, power });
                let held = self.held;
                let mut source = Fx::NONE;
                if !a.source_effect.is_none() {
                    let m = self.new_move(a.source_effect.id());
                    if a.source_ignores_ability {
                        self.mm(m).props |= crate::dex::mp::IGNORE_ABILITY;
                    }
                    let _ = self.hold(m);
                    source = self.mfx(m);
                }
                self.run_move(a.mv, p, a.target_loc, source, false, a.original_target);
                self.held = held;
            }
            Ch::BeforeTurnMove => {
                if !self.p(p).is_active || self.p(p).fainted {
                    return false;
                }
                let t = self.get_target(p, a.mv, self.md(a.mv).tg, a.target_loc, NONE);
                if t == NONE {
                    return false;
                }
                self.callback(Eff::mv(a.mv), ev::BEFORE_TURN_CALLBACK, p, t, Fx::NONE);
            }
            Ch::MegaEvo => self.run_mega_evo(p),
            Ch::Dynamax => {
                self.add_volatile(p, cn::DYNAMAX, NONE, Fx::NONE);
                self.sides[self.p(p).side as usize].dynamax_used = true;
            }
            Ch::PriorityCharge => {
                if !self.p(p).is_active || self.p(p).fainted {
                    return false;
                }
                self.callback(Eff::mv(a.mv), ev::PRIORITY_CHARGE_CALLBACK, p, NONE, Fx::NONE);
            }
            Ch::Team => {
                let s = self.p(p).side as usize;
                let i = a.target_loc as u8;
                self.sides[s].order[i as usize] = p;
                self.sides[s].n_pokemon = i + 1;
                self.pm(p).position = i;
                return false;
            }
            Ch::Event => {
                self.run_event(a.event, p, NONE, Fx::NONE, Val::U);
            }
            Ch::Pass => return false,
            Ch::Revive => self.revive(p, a.target),
            Ch::Instaswitch | Ch::Switch => {
                if a.ch == Ch::Switch && self.p(p).status != 0 {
                    self.single(ev::CHECK_SHOW, pre::ON, Eff::ab(ab::NATURALCURE), StRef::default(), p, NONE, Fx::NONE, Val::U);
                }
                self.switch_in(a.target, self.p(p).position, a.source_effect, false);
            }
            Ch::RunSwitch => {
                self.run_switch(p);
            }
            Ch::BeforeTurn => self.each_event(ev::BEFORE_TURN, Fx::NONE, Val::U),
            Ch::Residual => {
                add!(self, "|");
                self.clear_active_move(true);
                self.update_speed();
                residual = self.all_active(false);
                for (i, k) in residual.into_iter().enumerate() {
                    residual_hp[i] = self.p(k).hp;
                }
                self.field_event(ev::RESIDUAL, None);
                if !self.ended {
                    add!(self, "|upkeep");
                }
            }
        }
        if gen_ <= 4 {
            self.clear_active_move(false);
        }
        for s in 0..SIDES {
            for i in 0..self.per_half {
                let k = self.sides[s].active[i as usize];
                if k != NONE && self.p(k).force_switch_flag {
                    if self.p(k).hp > 0 {
                        self.drag_in(s as u8, self.p(k).position);
                    }
                    self.pm(k).force_switch_flag = false;
                }
            }
        }
        if gen_ > 4 {
            self.clear_active_move(false);
        }

        let next = self.queue.list().first().map(|x| x.ch);
        let is_switch = matches!(a.ch, Ch::Switch | Ch::Instaswitch);
        let between = gen_ == 2 && is_switch && matches!(next, Some(Ch::Switch | Ch::Instaswitch));
        if !between {
            let batch = gen_ == 4 && a.ch == Ch::Instaswitch && next == Some(Ch::Instaswitch);
            let pivot = gen_ == 4 && a.ch == Ch::Instaswitch && !a.source_effect.is_none() && next == Some(Ch::RunSwitch);
            let win = !(batch || pivot);
            self.resolve_faints(false, win, win);
        }
        if self.ended {
            return true;
        }

        let next = self.queue.list().first().map(|x| x.ch);
        let last = self.queue.list().last().map(|x| x.ch);
        let after_switch = gen_ == 3 && is_switch;
        let after_moves = gen_ <= 3 && matches!(next, Some(Ch::Move | Ch::Residual));
        let batch_done = gen_ == 4 && a.ch == Ch::Instaswitch && next.is_some_and(|n| n != Ch::Instaswitch) && last == Some(Ch::RunSwitch);
        if next.is_none() || after_switch || after_moves || batch_done {
            self.check_fainted();
        } else if a.ch == Ch::MegaEvo && gen_ == 7 {
            self.each_event(ev::UPDATE, Fx::NONE, Val::U);
            // The Mega's own Speed decides when it moves.
            if let Some(i) = self.queue.list().iter().position(|x| x.pokemon == p && x.ch == Ch::Move) {
                let mut x = self.queue.remove(i);
                x.mega = Mega::Done;
                self.insert_action(x, true);
            }
            return false;
        }
        if gen_ >= 5 && a.ch != Ch::Start && next != Some(Ch::Instaswitch) {
            self.each_event(ev::UPDATE, Fx::NONE, Val::U);
            for (i, k) in residual.into_iter().enumerate() {
                self.run_event(ev::EMERGENCY_EXIT, k, NONE, Fx::NONE, Val::N(residual_hp[i] as f64));
            }
        }
        if a.ch == Ch::RunSwitch {
            self.run_event(ev::EMERGENCY_EXIT, p, NONE, Fx::NONE, Val::N(old_hp as f64));
        }

        let flagged = |b: &Battle, s: usize| b.sides[s].active[..b.per_half as usize].iter().any(|&k| k != NONE && b.p(k).switch_flag != SW_NO);
        let mut switches = [false; SIDES];
        for s in 0..SIDES {
            switches[s] = flagged(self, s);
        }
        for s in 0..SIDES {
            if !switches[s] {
                continue;
            }
            let act = Mons::of(&self.sides[s].active[..self.per_half as usize]);
            if self.can_switch(s as u8) == 0 {
                let mut revives = false;
                for k in act {
                    if self.reviving(k) {
                        revives = true;
                    } else {
                        self.pm(k).switch_flag = SW_NO;
                    }
                }
                switches[s] = revives;
            } else {
                for k in act {
                    if self.p(k).hp > 0 && !matches!(self.p(k).switch_flag, SW_NO | mv::REVIVALBLESSING) {
                        self.pursuit_activation(k);
                        if self.ended {
                            return true;
                        }
                        if self.p(k).fainted {
                            switches[s] = flagged(self, s);
                        }
                    }
                }
            }
        }
        if switches.contains(&true) {
            self.make_request(Req::Switch);
            return true;
        }
        if gen_ < 5 && a.ch != Ch::Start && !is_switch {
            self.each_event(ev::UPDATE, Fx::NONE, Val::U);
        }
        if gen_ >= 8 && matches!(self.queue.list().first().map(|x| x.ch), Some(Ch::Move | Ch::Dynamax)) {
            self.update_speed();
            for i in 0..self.queue.n as usize {
                let mut x = self.queue[i];
                if x.pokemon != NONE {
                    self.action_speed(&mut x);
                    self.queue[i] = x;
                }
            }
            self.sort_queue();
        }
        false
    }
    pub fn rerun_action(&mut self, a: Action) {
        self.run_action(a);
    }

    pub fn update_speed(&mut self) {
        for p in self.all_active(false) {
            self.pm(p).speed = self.pokemon_action_speed(p) as f32;
        }
    }

    /// `turnLoop`.
    pub fn turn_loop(&mut self) {
        add!(self, "|");
        add!(self, "|t:|{}", crate::log::now());
        self.req = Req::None;
        if !self.mid_turn {
            self.insert_choice(Action::new(Ch::BeforeTurn, NONE));
            self.add_choice(Action::new(Ch::Residual, NONE));
            self.mid_turn = true;
        }
        while let Some(a) = self.queue.shift() {
            self.run_action(a);
            self.fits(!self.queue.full, "overflow: action queue");
            if !self.stop.is_empty() {
                return;
            }
            if self.req != Req::None || self.ended {
                return;
            }
        }
        self.end_turn();
        self.mid_turn = false;
        self.queue.clear();
    }

    /// `commitChoices`. The error names a function that is not ported, or a full buffer: the game is worthless from there.
    pub fn commit_choices(&mut self) -> Result<(), String> {
        self.update_speed();
        let old = self.queue;
        self.queue.clear();
        if self.log.is_some() {
            for s in 0..SIDES as u8 {
                let c = self.choice_string(s);
                if !c.is_empty() {
                    if let Some(l) = self.log.as_mut() {
                        l.input.push(format!(">p{} {c}", s + 1));
                    }
                }
            }
        }
        for s in 0..SIDES {
            let mut c = self.sides[s].choice;
            for x in &mut c.acts[..c.n as usize] {
                if self.gen_ == 1 {
                    self.commit_gen1(s, x);
                }
                if x.a.ch != Ch::Pass {
                    self.add_choice(x.a);
                }
            }
        }
        self.req = Req::None;
        for s in 0..SIDES as u8 {
            self.sides[s as usize].req = Req::None;
            self.sides[s as usize].wait = false;
            self.clear_choice(s);
        }
        self.sort_queue();
        for &a in old.list() {
            self.queue.push(a);
        }
        self.turn_loop();
        self.verdict()
    }

    /// `start()`, after both teams are in.
    pub fn start(&mut self) {
        (self.dex.scripts.init)(self);
        for s in &mut self.sides {
            (s.last_selected_move, s.last_enemy_selected_move) = (mv::NOMOVE, mv::NOMOVE);
        }
        self.started = true;
        add!(self, "|gen|{}", self.gen_);
        add!(self, "|tier|{}", self.format.name);
        if let Some(r) = self.log.as_ref().and_then(|l| l.rated.clone()) {
            add!(self, "|rated|{r}");
        }
        for r in &self.format.rule_lines {
            add!(self, "|rule|{r}");
        }
        if !self.format.raw.is_empty() {
            add!(self, "|raw|{}", self.format.raw);
        }
        if self.format.team_preview {
            add!(self, "|clearpoke");
            for s in 0..SIDES as u8 {
                for p in self.party(s) {
                    let mail = self.gen_ <= 5 && it::NAMES[self.p(p).item as usize].contains("mail");
                    let item = if self.gen_ > 7 || self.p(p).item == 0 { "" } else if mail { "mail" } else { "item" };
                    add!(self, "|poke|p{}|{}|{item}", s + 1, self.preview_details(p));
                }
            }
            self.make_request(Req::TeamPreview);
        }
        self.add_choice(Action::new(Ch::Start, NONE));
        self.mid_turn = true;
        if self.req == Req::None {
            self.turn_loop();
        }
    }
    /// `getOverflowedTurnCount`.
    pub fn overflowed_turn(&self) -> i16 {
        if self.gen_ >= 8 { ((self.turn as i32 - 1) & 0xFF) as i16 } else { self.turn as i16 - 1 }
    }
    pub fn party(&self, side: u8) -> Mons {
        let s = &self.sides[side as usize];
        Mons::of(&s.order[..s.n_pokemon as usize])
    }
    pub fn self_switch(&self, e: Eff) -> SelfSwitch {
        if e.kind() == Kind::Move { self.md(e.id()).self_switch } else { SelfSwitch::No }
    }
}

/// Where the handler finders put what they find.
pub trait Push {
    fn push_h(&mut self, h: Hdl);
}
impl<const N: usize> Push for Hdls<N> {
    fn push_h(&mut self, h: Hdl) {
        self.push(h);
    }
}

/// A slot nobody can be in.
const NO_SLOT: u8 = 0xFF;
/// Format rules with handlers sit among the pseudo-weathers; their ids start here.
pub const RULE0: u16 = 0x800;
pub fn pseudo_eff(id: u16) -> Eff {
    if id >= RULE0 { Eff::ru(id - RULE0) } else { Eff::cn(id) }
}
