//! Small copyable values the event system passes around.

use crate::dex::HitFx;
use crate::ids::{ab, cn, it, mv, ru, sp};

/// A Pokemon (side * 6 + party index), or one of the constants below.
pub type P = u8;
/// `undefined` / no target.
pub const NONE: P = 0xFF;
/// JavaScript `false` in a target list: this target already failed.
pub const FAILED: P = 0xFE;
pub const SIDE0: P = 0x40;
pub const FIELD: P = 0x80;
pub const BATTLE: P = 0x81;
/// `TYPE0 + type`: events whose source is a type name (Effectiveness, NegateImmunity).
pub const TYPE0: P = 0xA0;
pub const PARTY: usize = 6;
pub const SIDES: usize = 2;
pub const MONS: usize = PARTY * SIDES;

#[inline(always)]
pub fn is_poke(p: P) -> bool {
    p < MONS as u8
}

/// Any effect: kind in the top 4 bits, id (`crate::ids`) in the rest.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Eff(pub u16);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum Kind {
    None = 0,
    Move = 1,
    Ability = 2,
    Item = 3,
    Cond = 4,
    Species = 5,
    Rule = 6,
    /// A move's `self` or secondary object: an effect with no id, name or type.
    Anon = 7,
    /// `dex.conditions.get(move.name)` of a move that defines no condition: only a name, the move's id.
    Named = 8,
}

impl Eff {
    pub const NONE: Eff = Eff(0);
    pub const ANON: Eff = Eff(7 << 12);
    pub const fn mv(id: u16) -> Eff {
        Eff(1 << 12 | id)
    }
    pub const fn ab(id: u16) -> Eff {
        Eff(2 << 12 | id)
    }
    pub const fn it(id: u16) -> Eff {
        Eff(3 << 12 | id)
    }
    pub const fn cn(id: u16) -> Eff {
        Eff(4 << 12 | id)
    }
    pub const fn sp(id: u16) -> Eff {
        Eff(5 << 12 | id)
    }
    pub const fn ru(id: u16) -> Eff {
        Eff(6 << 12 | id)
    }
    /// What Synchronize passes as the effect from gen 5 on: `{status, id: 'synchronize'}`, without a name or a type.
    pub const fn synchronize(status: u16) -> Eff {
        Eff(7 << 12 | status)
    }
    /// `dex.conditions.get(move.name)` of a move without a condition: what crash damage and Flame Burst's name as their effect.
    pub const fn named(id: u16) -> Eff {
        Eff(8 << 12 | id)
    }
    /// The `status` of [`Eff::synchronize`]; 0 for any other effect.
    pub fn synchronized(self) -> u16 {
        if self.kind() == Kind::Anon { self.id() } else { 0 }
    }
    #[inline(always)]
    pub fn id(self) -> u16 {
        self.0 & 0xFFF
    }
    #[inline(always)]
    pub fn kind(self) -> Kind {
        match self.0 >> 12 {
            1 => Kind::Move,
            2 => Kind::Ability,
            3 => Kind::Item,
            4 => Kind::Cond,
            5 => Kind::Species,
            6 => Kind::Rule,
            7 => Kind::Anon,
            8 => Kind::Named,
            _ => Kind::None,
        }
    }
    #[inline(always)]
    pub fn is_none(self) -> bool {
        self.0 == 0
    }
    /// Showdown's `effect.id`.
    pub fn slug(self) -> &'static str {
        let t: &[&'static str] = match self.kind() {
            Kind::Move | Kind::Named => &mv::NAMES,
            Kind::Ability => &ab::NAMES,
            Kind::Item => &it::NAMES,
            Kind::Cond => &cn::NAMES,
            Kind::Species => &sp::NAMES,
            Kind::Rule => &ru::NAMES,
            _ => return if self.synchronized() != 0 { "synchronize" } else { "" },
        };
        t[self.id() as usize]
    }
}

/// An effect as `sourceEffect`: when it is an active move, `m` says which (else [`NOMV`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fx {
    pub e: Eff,
    pub m: u8,
}
pub const NOMV: u8 = 0xFF;
impl Fx {
    pub const NONE: Fx = Fx { e: Eff::NONE, m: NOMV };
    pub const fn of(e: Eff) -> Fx {
        Fx { e, m: NOMV }
    }
    #[inline(always)]
    pub fn is_none(self) -> bool {
        self.e.is_none()
    }
}

/// Stats and boosts by index, in Showdown's order.
pub const ATK: usize = 0;
pub const DEF: usize = 1;
pub const SPA: usize = 2;
pub const SPD: usize = 3;
pub const SPE: usize = 4;
pub const ACC: usize = 5;
pub const EVA: usize = 6;
pub static BOOST_NAMES: [&str; 7] = ["atk", "def", "spa", "spd", "spe", "accuracy", "evasion"];

/// A sparse boosts table that keeps its key order (messages follow it).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Boosts {
    /// `stat << 5 | value + 16`
    e: [u8; 7],
    n: u8,
}
impl Boosts {
    pub const EMPTY: Boosts = Boosts { e: [0; 7], n: 0 };
    pub fn of(l: &[(usize, i8)]) -> Boosts {
        let mut b = Boosts::EMPTY;
        for &(s, v) in l {
            b.set(s, v);
        }
        b
    }
    /// A full table (`{...pokemon.boosts}`).
    pub fn full(t: &[i8; 7]) -> Boosts {
        let mut b = Boosts { e: [0; 7], n: 7 };
        for (i, v) in t.iter().enumerate() {
            b.e[i] = (i as u8) << 5 | (v + 16) as u8;
        }
        b
    }
    pub fn get(&self, s: usize) -> Option<i8> {
        self.iter().find(|x| x.0 == s).map(|x| x.1)
    }
    pub fn set(&mut self, s: usize, v: i8) {
        let c = (s as u8) << 5 | (v.clamp(-15, 15) + 16) as u8;
        for i in 0..self.n as usize {
            if self.e[i] >> 5 == s as u8 {
                self.e[i] = c;
                return;
            }
        }
        self.e[self.n as usize] = c;
        self.n += 1;
    }
    pub fn delete(&mut self, s: usize) {
        if let Some(i) = (0..self.n as usize).find(|&i| self.e[i] >> 5 == s as u8) {
            self.e.copy_within(i + 1..self.n as usize, i);
            self.n -= 1;
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = (usize, i8)> + use<> {
        let s = *self;
        (0..s.n as usize).map(move |i| ((s.e[i] >> 5) as usize, (s.e[i] & 31) as i8 - 16))
    }
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
}

pub mod ty {
    pub static NAMES: [&str; 21] = [
        "???", "Normal", "Fire", "Water", "Electric", "Grass", "Ice", "Fighting", "Poison", "Ground", "Flying", "Psychic", "Bug", "Rock",
        "Ghost", "Dragon", "Dark", "Steel", "Fairy", "Stellar", "Bird",
    ];
    pub const UNKNOWN: u8 = 0;
    pub const NORMAL: u8 = 1;
    pub const FIRE: u8 = 2;
    pub const WATER: u8 = 3;
    pub const ELECTRIC: u8 = 4;
    pub const GRASS: u8 = 5;
    pub const ICE: u8 = 6;
    pub const FIGHTING: u8 = 7;
    pub const POISON: u8 = 8;
    pub const GROUND: u8 = 9;
    pub const FLYING: u8 = 10;
    pub const PSYCHIC: u8 = 11;
    pub const BUG: u8 = 12;
    pub const ROCK: u8 = 13;
    pub const GHOST: u8 = 14;
    pub const DRAGON: u8 = 15;
    pub const DARK: u8 = 16;
    pub const STEEL: u8 = 17;
    pub const FAIRY: u8 = 18;
    pub fn id(name: &str) -> u8 {
        NAMES.iter().position(|n| *n == name).unwrap_or(0) as u8
    }
}

/// A Pokemon's types, in order.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Types {
    t: [u8; 4],
    n: u8,
}
impl Types {
    pub fn of(l: &[u8]) -> Types {
        let mut t = Types::default();
        l.iter().for_each(|&x| t.push(x));
        t
    }
    pub fn push(&mut self, x: u8) {
        if (self.n as usize) < self.t.len() {
            self.t[self.n as usize] = x;
            self.n += 1;
        }
    }
    pub fn list(&self) -> &[u8] {
        &self.t[..self.n as usize]
    }
    pub fn has(&self, x: u8) -> bool {
        self.list().contains(&x)
    }
    /// For a state's numbers (Roost's `typeWas`).
    pub fn to_d(&self) -> [i16; 4] {
        std::array::from_fn(|i| self.list().get(i).map_or(-1, |&t| t as i16))
    }
    pub fn from_d(d: [i16; 4]) -> Types {
        let mut t = Types::default();
        d.iter().filter(|&&x| x >= 0).for_each(|&x| t.push(x as u8));
        t
    }
    /// `types.join('/')`.
    pub fn join(&self) -> String {
        self.list().iter().map(|&t| ty::NAMES[t as usize]).collect::<Vec<_>>().join("/")
    }
    pub fn without(&self, x: u8) -> Types {
        let mut t = Types::default();
        self.list().iter().filter(|&&y| y != x).for_each(|&y| t.push(y));
        t
    }
}

/// The secondaries of an active move, which events change and add to.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Secs {
    pub e: [Sec; 5],
    pub n: u8,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Sec {
    pub fx: Option<&'static HitFx>,
    /// 0 = always.
    pub chance: u16,
}
impl PartialEq for Sec {
    fn eq(&self, o: &Sec) -> bool {
        self.chance == o.chance && self.fx.map(std::ptr::from_ref) == o.fx.map(std::ptr::from_ref)
    }
}
impl Secs {
    pub fn list(&self) -> &[Sec] {
        &self.e[..self.e.len().min(self.n as usize)]
    }
    /// `secondaries.push({chance, ...})`. What it does lives in a `static` (King's Rock) or in the data. No move of gens
    /// 1-8 has more than 2 of its own, and at most two effects add one. One too many is left out and counted, and
    /// `run_move_effects` ends the battle.
    pub fn push(&mut self, fx: &'static HitFx, chance: u16) {
        if let Some(e) = self.e.get_mut(self.n as usize) {
            *e = Sec { fx: Some(fx), chance };
        }
        self.n += 1;
    }
    pub fn overflowed(&self) -> bool {
        self.n as usize > self.e.len()
    }
    /// `secondaries.filter(f)`.
    pub fn retain(&mut self, f: impl Fn(&'static HitFx) -> bool) {
        let old = *self;
        *self = Secs::default();
        old.list().iter().for_each(|s| {
            if let Some(fx) = s.fx.filter(|&x| f(x)) {
                self.push(fx, s.chance);
            }
        });
    }
}

/// What handlers take and return: JavaScript's `undefined`, `null`, `false`, `true`, `''`, numbers
/// and the few objects Showdown passes as relay variables.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Val {
    /// `undefined`: no opinion.
    U,
    Null,
    F,
    T,
    /// `''`, `Battle.NOT_FAIL`.
    NotFail,
    N(f64),
    /// An effect: a status, volatile, weather, item, ability or species.
    E(Eff),
    /// A Pokemon.
    P(P),
    /// An active move.
    M(u8),
    B(Boosts),
    Ty(Types),
    /// A move's secondaries, in `Battle::secs`: they would make every value six times the size.
    S,
}
const _: () = assert!(std::mem::size_of::<Val>() == 16, "every event copies a few of these");
impl Val {
    pub const ZERO: Val = Val::N(0.0);
    #[inline(always)]
    pub fn truthy(self) -> bool {
        match self {
            Val::U | Val::Null | Val::F | Val::NotFail => false,
            Val::N(x) => x != 0.0 && !x.is_nan(),
            Val::P(p) => p != NONE,
            Val::E(e) => !e.is_none(),
            _ => true,
        }
    }
    /// `x || x === 0`
    #[inline(always)]
    pub fn hit(self) -> bool {
        self.truthy() || matches!(self, Val::N(_))
    }
    pub fn b(x: bool) -> Val {
        if x { Val::T } else { Val::F }
    }
    pub fn num(self) -> Option<f64> {
        if let Val::N(x) = self { Some(x) } else { None }
    }
    /// The number, or 0 (`clampIntRange` of a non-number).
    pub fn n0(self) -> f64 {
        self.num().unwrap_or(0.0)
    }
    /// `BattleActions.combineResults(self, right)`.
    pub fn combine(self, right: Val) -> Val {
        let rank = |v: Val| match v {
            Val::U => 0,
            Val::NotFail => 1,
            Val::Null => 2,
            Val::N(_) => 4,
            _ => 3,
        };
        if rank(self) > rank(right) || (self.truthy() && !right.hit()) {
            self
        } else if let (Val::N(a), Val::N(b)) = (self, right) {
            Val::N(a + b)
        } else {
            right
        }
    }
}
impl From<bool> for Val {
    fn from(x: bool) -> Val {
        Val::b(x)
    }
}

/// `dex.trunc(num)`: `num >>> 0`.
#[inline(always)]
pub fn trunc(x: f64) -> f64 {
    (x as i64 as u32) as f64
}
/// `dex.trunc(num, bits)`.
pub fn trunc_bits(x: f64, bits: u32) -> f64 {
    ((x as i64 as u32) as u64 % (1u64 << bits)) as f64
}
/// `clampIntRange`.
pub fn clamp(x: f64, min: f64, max: f64) -> f64 {
    // `max` may be less than `min` (half of Shedinja's HP), and wins.
    let x = x.floor();
    let x = if x < min { min } else { x };
    if x > max { max } else { x }
}
/// `battle.modify(value, numerator / denominator)`.
#[inline(always)]
pub fn modify(value: f64, m: f64) -> f64 {
    modify4096(value, trunc(m * 4096.0))
}
#[inline(always)]
pub fn modify4096(value: f64, m: f64) -> f64 {
    trunc((trunc(value * m) + 2048.0 - 1.0) / 4096.0)
}
