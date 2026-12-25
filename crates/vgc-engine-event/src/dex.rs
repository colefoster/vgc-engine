//! A generation's data, resolved by Showdown's own Dex (tools/event-core/gen-data.cjs) and joined with
//! the Rust handlers by source hash. Built once per generation, then only read.

use crate::handlers;
use crate::ids::{ab, af, cn, ev, it, mf, mv, ru, sp};
use crate::val::*;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

/// An event handler: Showdown's `onX(relayVar, target, source, effect)`, with `this` as `b`.
pub type HFn = fn(&mut crate::battle::Battle, &Args) -> Val;

/// A handler's arguments, by the position Showdown's `runEvent` gives them.
#[derive(Clone, Copy, Debug)]
pub struct Args {
    pub relay: Val,
    pub target: P,
    pub source: P,
    pub fx: Fx,
}

/// Callback prefixes: `on`, `onAlly`, `onFoe`, `onSource`, `onAny`, `onSide`, `onField`.
pub mod pre {
    pub const ON: u8 = 0;
    pub const ALLY: u8 = 1;
    pub const FOE: u8 = 2;
    pub const SOURCE: u8 = 3;
    pub const ANY: u8 = 4;
    pub const SIDE: u8 = 5;
    pub const FIELD: u8 = 6;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Et {
    #[default]
    None,
    Move,
    Ability,
    Item,
    Condition,
    Status,
    Weather,
    Terrain,
    Species,
    Rule,
    Other,
}

#[derive(Clone, Copy, Debug)]
pub enum Call {
    Fn(HFn),
    Const(Val),
    /// No callback: the entry only orders the effect's duration countdown.
    Order,
    /// A handler with no Rust function yet: an index into `Dex::missing`.
    Missing(u16),
}

/// One handler of an effect.
#[derive(Clone, Copy, Debug)]
pub struct Hd {
    /// `event * 8 + prefix`
    pub key: u16,
    pub call: Call,
    /// `onXOrder`; `u32::MAX` when unset (Showdown sorts those last).
    pub order: u32,
    pub prio: f32,
    pub sub: u8,
}
impl Hd {
    pub fn callable(&self) -> bool {
        !matches!(self.call, Call::Order)
    }
}
pub static NO_HD: Hd = Hd { key: 0, call: Call::Order, order: u32::MAX, prio: 0.0, sub: 0 };

#[derive(Default, Debug)]
pub struct EffData {
    pub name: &'static str,
    pub fullname: &'static str,
    pub et: Et,
    pub duration: u8,
    pub counter_max: i16,
    pub no_copy: bool,
    pub affects_fainted: bool,
    pub flags: u64,
    pub exists: bool,
    /// Bit per event: some handler (any prefix) exists.
    pub mask: u128,
    /// The same for `on` handlers that run something, and for ally, foe, source and any handlers that do.
    pub on: u128,
    pub other: u128,
    pub h: Vec<Hd>,
}
impl EffData {
    #[inline(always)]
    pub fn find(&self, ev: u8, pre: u8) -> Option<&Hd> {
        if self.mask >> ev & 1 == 0 {
            return None;
        }
        let key = (ev as u16) << 3 | pre as u16;
        self.h.iter().find(|h| h.key == key)
    }
    /// `effect['on' + event]` exists.
    #[inline(always)]
    pub fn has(&self, ev: u8, pre: u8) -> bool {
        self.find(ev, pre).is_some_and(Hd::callable)
    }
    /// `effect['on' + event]` is truthy: a Berry with nothing to eat it for has `onEat: false`.
    pub fn truthy(&self, ev: u8, pre: u8) -> bool {
        self.find(ev, pre).is_some_and(|h| h.callable() && !matches!(h.call, Call::Const(v) if !v.truthy()))
    }
}

/// `HitEffect`: what a move, its `self` or a secondary does to a target.
#[derive(Default, Debug)]
pub struct HitFx {
    pub eff: EffData,
    pub boosts: Boosts,
    pub status: u16,
    pub force_status: u16,
    pub volatile: u16,
    pub side_cond: u16,
    pub slot_cond: u16,
    pub weather: u16,
    pub terrain: u16,
    pub pseudo: u16,
    pub ability: u16,
    pub heal: Option<(u8, u8)>,
    /// 0 = undefined.
    pub chance: u8,
    pub dustproof: bool,
    pub self_: Option<Box<HitFx>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Cat {
    #[default]
    Status,
    Physical,
    Special,
    /// Recharge is no move, and so of no category.
    None,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tg {
    #[default]
    Normal,
    Self_,
    All,
    AllAdjacent,
    AllAdjacentFoes,
    AllySide,
    FoeSide,
    AllyTeam,
    Allies,
    AdjacentAlly,
    AdjacentAllyOrSelf,
    AdjacentFoe,
    Any,
    RandomNormal,
    Scripted,
}
pub static TG_NAMES: [&str; 15] = [
    "normal", "self", "all", "allAdjacent", "allAdjacentFoes", "allySide", "foeSide", "allyTeam", "allies", "adjacentAlly",
    "adjacentAllyOrSelf", "adjacentFoe", "any", "randomNormal", "scripted",
];
const TGS: [Tg; 15] = [
    Tg::Normal, Tg::Self_, Tg::All, Tg::AllAdjacent, Tg::AllAdjacentFoes, Tg::AllySide, Tg::FoeSide, Tg::AllyTeam, Tg::Allies,
    Tg::AdjacentAlly, Tg::AdjacentAllyOrSelf, Tg::AdjacentFoe, Tg::Any, Tg::RandomNormal, Tg::Scripted,
];
impl Tg {
    pub fn name(self) -> &'static str {
        TG_NAMES[self as usize]
    }
    /// `CHOOSABLE_TARGETS`.
    pub fn choosable(self) -> bool {
        matches!(self, Tg::Normal | Tg::Any | Tg::AdjacentAlly | Tg::AdjacentAllyOrSelf | Tg::AdjacentFoe)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Multihit {
    #[default]
    None,
    Fixed(u8),
    Range(u8, u8),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FixedDamage {
    #[default]
    None,
    Level,
    N(u16),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SelfSwitch {
    #[default]
    No,
    Yes,
    CopyVolatile,
    ShedTail,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SelfDestruct {
    #[default]
    No,
    Always,
    IfHit,
}

/// Move properties that are only true or false.
pub mod mp {
    pub const NO_PP_BOOSTS: u32 = 1;
    pub const IGNORE_ABILITY: u32 = 1 << 1;
    pub const IGNORE_ACCURACY: u32 = 1 << 2;
    pub const IGNORE_EVASION: u32 = 1 << 3;
    pub const IGNORE_DEFENSIVE: u32 = 1 << 4;
    pub const IGNORE_OFFENSIVE: u32 = 1 << 5;
    pub const IGNORE_NEG_OFF: u32 = 1 << 6;
    pub const IGNORE_POS_DEF: u32 = 1 << 7;
    pub const BREAKS_PROTECT: u32 = 1 << 8;
    pub const SLEEP_USABLE: u32 = 1 << 9;
    pub const STRUGGLE_RECOIL: u32 = 1 << 10;
    pub const HALF_RECOIL: u32 = 1 << 11;
    pub const OFF_FROM_TARGET: u32 = 1 << 12;
    pub const DEF_FROM_SOURCE: u32 = 1 << 13;
    pub const TRACKS_TARGET: u32 = 1 << 14;
    pub const SMART_TARGET: u32 = 1 << 15;
    pub const THAWS_TARGET: u32 = 1 << 16;
    pub const MULTIACCURACY: u32 = 1 << 17;
    pub const STEALS_BOOSTS: u32 = 1 << 18;
    pub const FORCE_STAB: u32 = 1 << 19;
    pub const OHKO: u32 = 1 << 20;
    pub const FORCE_SWITCH: u32 = 1 << 21;
    pub const CALLS_MOVE: u32 = 1 << 22;
    pub const STALLING_MOVE: u32 = 1 << 23;
    pub const HAS_CRASH_DAMAGE: u32 = 1 << 24;
    pub const NO_DAMAGE_VARIANCE: u32 = 1 << 25;
    pub const IS_Z: u32 = 1 << 26;
    pub const IS_MAX: u32 = 1 << 27;
    /// `isNonstandard`: Metronome and the like leave it out.
    pub const NONSTANDARD: u32 = 1 << 28;
    pub static NAMES: [(&str, u32); 24] = [
        ("callsMove", CALLS_MOVE), ("stallingMove", STALLING_MOVE), ("hasCrashDamage", HAS_CRASH_DAMAGE), ("noDamageVariance", NO_DAMAGE_VARIANCE),
        ("noPPBoosts", NO_PP_BOOSTS), ("ignoreAbility", IGNORE_ABILITY), ("ignoreAccuracy", IGNORE_ACCURACY),
        ("ignoreEvasion", IGNORE_EVASION), ("ignoreDefensive", IGNORE_DEFENSIVE), ("ignoreOffensive", IGNORE_OFFENSIVE),
        ("ignoreNegativeOffensive", IGNORE_NEG_OFF), ("ignorePositiveDefensive", IGNORE_POS_DEF), ("breaksProtect", BREAKS_PROTECT),
        ("sleepUsable", SLEEP_USABLE), ("struggleRecoil", STRUGGLE_RECOIL), ("mindBlownRecoil", HALF_RECOIL),
        ("chloroblastRecoil", HALF_RECOIL), ("tracksTarget", TRACKS_TARGET), ("smartTarget", SMART_TARGET), ("thawsTarget", THAWS_TARGET),
        ("multiaccuracy", MULTIACCURACY), ("stealsBoosts", STEALS_BOOSTS), ("forceSTAB", FORCE_STAB), ("forceSwitch", FORCE_SWITCH),
    ];
}

#[derive(Default, Debug)]
pub struct MoveData {
    pub hit: HitFx,
    /// `move.num`, the order random moves are drawn in.
    pub num: i16,
    pub secs: Vec<HitFx>,
    pub self_boost: Option<Box<HitFx>>,
    pub ty: u8,
    pub cat: Cat,
    pub bp: u16,
    /// 0 = `true`.
    pub acc: u8,
    pub pp: u8,
    pub tg: Tg,
    pub prio: i8,
    pub crit_ratio: u8,
    pub will_crit: Option<bool>,
    pub props: u32,
    pub ohko_type: u8,
    pub multihit: Multihit,
    pub damage: FixedDamage,
    pub recoil: Option<(u8, u8)>,
    pub drain: Option<(u8, u8)>,
    pub selfdestruct: SelfDestruct,
    pub self_switch: SelfSwitch,
    /// `None`: undefined / the category's default.
    pub ignore_immunity: Option<bool>,
    /// `ignoreImmunity: {Type: true}`, a bit per type.
    pub ignore_immunity_types: u32,
    pub crit_mod: f64,
    pub off_stat: Option<u8>,
    pub def_stat: Option<u8>,
    /// `zMove`: the Z-Move's base power, and what the Z-Power of a status move does.
    pub z_bp: u16,
    pub z_boost: Boosts,
    pub z_effect: ZEffect,
    /// `maxMove.basePower`.
    pub max_bp: u16,
}
/// `zMove.effect`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ZEffect {
    #[default]
    None,
    ClearNegativeBoost,
    Crit2,
    Curse,
    Heal,
    HealReplacement,
    Redirect,
}
impl MoveData {
    pub fn is(&self, p: u32) -> bool {
        self.props & p != 0
    }
    pub fn flag(&self, f: u64) -> bool {
        self.hit.eff.flags & f != 0
    }
}

#[derive(Default, Debug)]
pub struct ItemData {
    pub eff: EffData,
    pub is_berry: bool,
    pub is_gem: bool,
    pub is_choice: bool,
    pub ignore_klutz: bool,
    pub restorative: bool,
    pub boosts: Boosts,
    pub num: u16,
    pub nonstandard: bool,
    pub fling: Option<Fling>,
    /// Natural Gift: (base power, type).
    pub natural_gift: Option<(u8, u8)>,
    /// `onPlate`, `onMemory`, `onDrive`: a type, or 0.
    pub plate: u8,
    pub memory: u8,
    pub drive: u8,
    pub mega_stone: bool,
    pub z_crystal: bool,
    /// `megaStone`: (species, its Mega forme).
    pub mega: Vec<(u16, u16)>,
    /// `zMove`: the one move, or 0 for every move of `z_type`; `zMoveFrom` is `z_from`.
    pub z_move: u16,
    pub z_type: u8,
    pub z_from: u16,
    /// `itemUser`: species; empty when unset.
    pub users: Vec<u16>,
    pub primal: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Fling {
    pub bp: u8,
    pub status: u16,
    pub volatile: u16,
    /// `fling.effect`.
    pub effect: Option<Hd>,
}

#[derive(Default, Debug)]
pub struct SpeciesData {
    pub eff: EffData,
    pub num: u16,
    pub base_name: &'static str,
    pub base: [u8; 6],
    pub types: Types,
    pub weighthg: u32,
    /// `None`: either, by the PRNG.
    pub gender: Option<Gender>,
    pub abilities: [u16; 4],
    pub unreleased_hidden: bool,
    /// One of its abilities has `onFoeMaybeTrapPokemon`.
    pub may_trap: bool,
    pub max_hp: u16,
    /// Not fully evolved (Eviolite).
    pub nfe: bool,
    /// `baseSpecies`; the species itself when it is one.
    pub base_id: u16,
    /// `otherFormes[0]`.
    pub alt: u16,
    /// The first of `battleOnly`.
    pub battle_only: u16,
    pub required_item: &'static str,
    pub required_move: u16,
    pub is_mega: bool,
    pub is_primal: bool,
    /// `forme === 'Ultra'`.
    pub is_ultra: bool,
    pub cannot_dynamax: bool,
    /// `canGigantamax`: the G-Max move.
    pub gmax: u16,
}
impl SpeciesData {
    /// Mega, Primal or Ultra.
    pub fn is_burst(&self) -> bool {
        self.is_mega || self.is_primal || self.is_ultra
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Gender {
    #[default]
    None,
    M,
    F,
}

#[derive(Debug, Default)]
pub struct FormatData {
    pub id: &'static str,
    pub name: &'static str,
    pub gen_: u8,
    pub rule_lines: Vec<&'static str>,
    /// The `|raw|` line about custom rules, or empty.
    pub raw: &'static str,
    pub rules: Vec<u16>,
    pub doubles: bool,
    pub team_preview: bool,
    pub picked: u8,
    pub debug: bool,
    pub cancel: bool,
    pub percentages: bool,
    pub endless: bool,
    pub hackmons: bool,
    /// Illusion Level Mod: a disguise has the level of the Pokemon it shows.
    pub illusion_level: bool,
    /// Dynamax Clause and Mega Rayquaza Clause.
    pub no_dynamax: bool,
    pub no_mega_rayquaza: bool,
    /// Level Clause Mod (Champions): stats depend on the level.
    pub level_clause: bool,
    /// `-ability:x` in the rule table.
    pub banned_abilities: Vec<u16>,
}

pub struct Dex {
    pub scripts: &'static crate::gens::Scripts,
    /// `dex.gen`: 9 for Champions too.
    pub gen_: u8,
    /// `currentMod === 'champions'`.
    pub champions: bool,
    pub moves: Vec<MoveData>,
    pub abilities: Vec<EffData>,
    pub items: Vec<ItemData>,
    pub conds: Vec<EffData>,
    pub species: Vec<SpeciesData>,
    pub rules: Vec<EffData>,
    /// `damageTaken[attacking]` by defending type: 1 weak, 2 resists, 3 immune.
    pub chart: [[u8; 21]; 21],
    /// Types immune to a status, weather or volatile, by condition id.
    pub immune: Vec<u32>,
    pub formats: Vec<FormatData>,
    /// Handlers without a Rust function: (source hash, `not ported: effect.callback (hash)`).
    pub missing: Vec<(u32, String)>,
    pub empty: EffData,
    /// The moves Metronome can call before what its handler leaves out, by number.
    pub metronome: Vec<u16>,
    /// What every [`Eff::named`] has in common.
    pub named: EffData,
}

/// Gen 9 whole, then each older generation as changes to the next newer one.
/// The Champions mod (`data/mods/champions`), a delta on gen 9.
pub const CHAMPIONS: u8 = 10;

const FILES: [&str; 9] = [
    include_str!("../data/gen9.json"),
    include_str!("../data/gen8.json"),
    include_str!("../data/gen7.json"),
    include_str!("../data/gen6.json"),
    include_str!("../data/gen5.json"),
    include_str!("../data/gen4.json"),
    include_str!("../data/gen3.json"),
    include_str!("../data/gen2.json"),
    include_str!("../data/gen1.json"),
];

/// Applies a delta (`gen-data.cjs`): entries change field by field, `null` removes.
fn apply(base: &mut Value, delta: Value) {
    let (Value::Object(base), Value::Object(delta)) = (base, delta) else { return };
    for (table, d) in delta {
        let (Some(Value::Object(t)), Value::Object(_)) = (base.get_mut(&table), &d) else {
            base.insert(table, d);
            continue;
        };
        let Value::Object(d) = d else { continue };
        for (id, e) in d {
            match (t.get_mut(&id), e) {
                (_, Value::Null) => {
                    t.remove(&id);
                }
                (Some(Value::Object(old)), Value::Object(new)) => {
                    for (k, v) in new {
                        if v.is_null() {
                            old.remove(&k);
                        } else {
                            old.insert(k, v);
                        }
                    }
                }
                (_, e) => {
                    t.insert(id, e);
                }
            }
        }
    }
}

impl Dex {
    /// Generation `g`'s data (1 to 9), or [`CHAMPIONS`].
    pub fn get(g: u8) -> Option<&'static Dex> {
        static D: [OnceLock<Dex>; 11] = [const { OnceLock::new() }; 11];
        if !(1..=CHAMPIONS).contains(&g) {
            return None;
        }
        Some(D[g as usize].get_or_init(|| {
            let parse = |s: &str| serde_json::from_str::<Value>(s).expect("generated data");
            let mut v = parse(FILES[0]);
            if g == CHAMPIONS {
                apply(&mut v, parse(include_str!("../data/champions.json")));
            } else {
                FILES[1..=9 - g as usize].iter().for_each(|s| apply(&mut v, parse(s)));
            }
            let mut d = build(&v);
            if g == CHAMPIONS {
                d.champions = true;
                d.scripts = &crate::gens::champions::SCRIPTS;
            }
            d
        }))
    }
    /// The generation and format with this id. Custom rules after `@@@` are part of the id: the generator lists the
    /// combinations this core knows (tools/allgens/rows.json).
    pub fn format(id: &str) -> Option<(&'static Dex, &'static FormatData)> {
        let g = Dex::gen_of(id)?;
        let id = if id.contains("@@@") { id.trim().to_string() } else { vgc_engine_core::ps_teams::to_id(id) };
        let d = Dex::get(g)?;
        d.formats.iter().find(|f| f.id == id).map(|f| (d, f))
    }
    /// The data a format id is played with, if this core plays it: gens 1 to 8, and Champions National Dex. The
    /// other Gen 9 formats belong to `vgc-engine-core`.
    pub fn gen_of(id: &str) -> Option<u8> {
        let id = vgc_engine_core::ps_teams::to_id(id);
        if matches!(id.as_str(), "gen9championsnationaldex" | "gen9championsnatdexdraft") {
            return Some(CHAMPIONS);
        }
        id.strip_prefix("gen")?.bytes().next()?.checked_sub(b'0').filter(|g| (1..=8).contains(g))
    }
    #[inline(always)]
    pub fn eff(&self, e: Eff) -> &EffData {
        let i = e.id() as usize;
        match e.kind() {
            Kind::Move => &self.moves[i].hit.eff,
            Kind::Ability => &self.abilities[i],
            Kind::Item => &self.items[i].eff,
            Kind::Cond => &self.conds[i],
            Kind::Species => &self.species[i].eff,
            Kind::Rule => &self.rules[i],
            Kind::Named => &self.named,
            _ => &self.empty,
        }
    }
    pub fn effectiveness(&self, atk: u8, def: u8) -> i32 {
        match self.chart[def as usize][atk as usize] {
            1 => 1,
            2 => -1,
            _ => 0,
        }
    }
    pub fn type_immune(&self, atk: u8, def: Types) -> bool {
        def.list().iter().any(|&t| self.chart[t as usize][atk as usize] == 3)
    }
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}
fn index(names: &'static [&'static str]) -> HashMap<&'static str, u16> {
    names.iter().enumerate().map(|(i, n)| (*n, i as u16)).collect()
}

struct Loader {
    missing: Vec<(u32, String)>,
    cn: HashMap<&'static str, u16>,
    mv: HashMap<&'static str, u16>,
    ab: HashMap<&'static str, u16>,
    ev: HashMap<&'static str, u16>,
}

fn pair(v: &Value) -> Option<(u8, u8)> {
    let a = v.as_array()?;
    Some((a[0].as_u64()? as u8, a[1].as_u64()? as u8))
}

impl Loader {
    fn key(&self, cb: &str) -> u16 {
        if let Some(rest) = cb.strip_prefix("on") {
            for (p, name) in [(1, "Ally"), (2, "Foe"), (3, "Source"), (4, "Any"), (5, "Side"), (6, "Field")] {
                // `SideConditionStart` is an event of its own.
                let e = rest.strip_prefix(name).filter(|e| e.starts_with(|c: char| c.is_ascii_uppercase()) && rest != "SideConditionStart");
                if let Some(e) = e {
                    return self.ev.get(e).unwrap_or_else(|| panic!("event {cb}")) << 3 | p;
                }
            }
            return self.ev.get(rest).unwrap_or_else(|| panic!("event {cb}")) << 3;
        }
        self.ev.get(cb).unwrap_or_else(|| panic!("event {cb}")) << 3
    }
    fn eff(&mut self, v: &Value, who: &str, et: Et, flag_names: &[&str]) -> EffData {
        let name = leak(v["n"].as_str().unwrap_or(""));
        let mut e = EffData {
            name,
            fullname: v["fn"].as_str().map_or(name, leak),
            et: match v["et"].as_str() {
                Some("Status") => Et::Status,
                Some("Weather") => Et::Weather,
                Some("Terrain") => Et::Terrain,
                Some("Recoil") | Some("Drain") => Et::Other,
                _ => et,
            },
            duration: v["duration"].as_u64().unwrap_or(0) as u8,
            counter_max: v["counterMax"].as_i64().unwrap_or(0) as i16,
            no_copy: v["noCopy"].as_bool().unwrap_or(false),
            affects_fainted: v["affectsFainted"].as_bool().unwrap_or(false),
            exists: true,
            ..Default::default()
        };
        for f in v["fl"].as_array().into_iter().flatten() {
            if let Some(i) = flag_names.iter().position(|n| Some(*n) == f.as_str()) {
                e.flags |= 1 << i;
            }
        }
        for h in v["h"].as_array().into_iter().flatten() {
            let cb = h[0].as_str().expect("callback");
            let key = self.key(cb);
            let call = match &h[1] {
                Value::Null => Call::Order,
                Value::String(s) => self.call(s, who, cb),
                o => Call::Const(match &o["c"] {
                    Value::Bool(x) => Val::b(*x),
                    Value::Number(n) => Val::N(n.as_f64().unwrap_or(0.0)),
                    // onLockMove: a move id ('recharge' is no move).
                    Value::String(s) => self.mv.get(s.as_str()).map_or(Val::E(Eff::mv(mv::NONE)), |i| Val::E(Eff::mv(*i))),
                    _ => Val::U,
                }),
            };
            let order = h[2].as_u64().filter(|&o| o != 0).map_or(u32::MAX, |o| o as u32);
            e.mask |= 1u128 << (key >> 3);
            if !matches!(call, Call::Order) {
                match (key & 7) as u8 {
                    pre::ON => e.on |= 1 << (key >> 3),
                    pre::ALLY | pre::FOE | pre::SOURCE | pre::ANY => e.other |= 1 << (key >> 3),
                    _ => {}
                }
            }
            e.h.push(Hd { key, call, order, prio: h[3].as_f64().unwrap_or(0.0) as f32, sub: h[4].as_u64().unwrap_or(0) as u8 });
        }
        e
    }
    fn call(&mut self, hash: &str, who: &str, cb: &str) -> Call {
        let h = u32::from_str_radix(hash, 16).expect("hash");
        handlers::find(h).map_or_else(
            || {
                self.missing.push((h, format!("not ported: {who}.{cb} ({hash})")));
                Call::Missing(self.missing.len() as u16 - 1)
            },
            Call::Fn,
        )
    }
    fn boosts(v: &Value) -> Boosts {
        let mut b = Boosts::EMPTY;
        for p in v.as_array().map_or(&[][..], |a| a).chunks(2) {
            let (k, x) = (&p[0], &p[1]);
            b.set(BOOST_NAMES.iter().position(|n| k == n).expect("boost"), x.as_i64().unwrap_or(0) as i8);
        }
        b
    }
    fn hit(&mut self, v: &Value, who: &str, et: Et) -> HitFx {
        let c = |l: &Loader, k: &str| v[k].as_str().map_or(0, |s| *l.cn.get(vgc_engine_core::ps_teams::to_id(s).as_str()).unwrap_or_else(|| panic!("condition {s}")));
        HitFx {
            boosts: Self::boosts(&v["boosts"]),
            status: c(self, "status"),
            force_status: c(self, "forceStatus"),
            volatile: c(self, "volatileStatus"),
            side_cond: c(self, "sideCondition"),
            slot_cond: c(self, "slotCondition"),
            weather: v["weather"].as_str().map_or(0, |s| self.cn[vgc_engine_core::ps_teams::to_id(s).as_str()]),
            terrain: c(self, "terrain"),
            pseudo: c(self, "pseudoWeather"),
            ability: v["ability"].as_str().map_or(0, |s| self.ab[s]),
            heal: pair(&v["heal"]),
            chance: v["chance"].as_u64().unwrap_or(0) as u8,
            dustproof: v["dustproof"].as_bool().unwrap_or(false),
            self_: v.get("self").map(|s| Box::new(self.hit(s, &format!("{who}.self"), Et::None))),
            eff: self.eff(v, who, et, &mf::NAMES),
        }
    }
    fn mv(&mut self, v: &Value, id: &str) -> MoveData {
        let who = format!("move:{id}");
        let mut hit = self.hit(v, &who, Et::Move);
        hit.eff.fullname = leak(&format!("move: {}", hit.eff.name));
        let mut m = MoveData {
            num: v["num"].as_i64().unwrap_or(0) as i16,
            secs: v["sec"].as_array().into_iter().flatten().enumerate().map(|(i, s)| self.hit(s, &format!("{who}.secondaries[{i}]"), Et::None)).collect(),
            self_boost: v.get("selfBoost").map(|s| Box::new(self.hit(s, &format!("{who}.selfBoost"), Et::None))),
            ty: ty::id(v["t"].as_str().unwrap_or("")),
            cat: match v["c"].as_str() {
                Some("P") => Cat::Physical,
                Some("S") => Cat::Special,
                _ => Cat::Status,
            },
            bp: v["bp"].as_u64().unwrap_or(0) as u16,
            acc: v["a"].as_u64().unwrap_or(0) as u8,
            pp: v["pp"].as_u64().unwrap_or(0) as u8,
            tg: TG_NAMES.iter().position(|n| Some(*n) == v["tg"].as_str()).map_or_else(|| panic!("target {}", v["tg"]), |i| TGS[i]),
            prio: v["p"].as_i64().unwrap_or(0) as i8,
            crit_ratio: v["cr"].as_u64().unwrap_or(1) as u8,
            will_crit: v["willCrit"].as_bool(),
            recoil: pair(&v["recoil"]),
            drain: pair(&v["drain"]),
            multihit: match &v["multihit"] {
                Value::Number(n) => Multihit::Fixed(n.as_u64().unwrap_or(1) as u8),
                x => pair(x).map_or(Multihit::None, |(a, b)| Multihit::Range(a, b)),
            },
            damage: match &v["damage"] {
                Value::Number(n) => FixedDamage::N(n.as_u64().unwrap_or(0) as u16),
                Value::String(_) => FixedDamage::Level,
                _ => FixedDamage::None,
            },
            selfdestruct: match v["selfdestruct"].as_str() {
                Some("always") => SelfDestruct::Always,
                Some("ifHit") => SelfDestruct::IfHit,
                _ => SelfDestruct::No,
            },
            self_switch: match &v["selfSwitch"] {
                Value::Bool(true) => SelfSwitch::Yes,
                Value::String(s) if s == "copyvolatile" => SelfSwitch::CopyVolatile,
                Value::String(_) => SelfSwitch::ShedTail,
                _ => SelfSwitch::No,
            },
            crit_mod: v["critModifier"].as_f64().unwrap_or(0.0),
            ..Default::default()
        };
        for (n, f) in mp::NAMES {
            if v[n].as_bool().unwrap_or(false) {
                m.props |= f;
            }
        }
        for (k, f) in [("isZ", mp::IS_Z), ("isMax", mp::IS_MAX), ("isNonstandard", mp::NONSTANDARD)] {
            if !v[k].is_null() {
                m.props |= f;
            }
        }
        if v["overrideOffensivePokemon"] == "target" {
            m.props |= mp::OFF_FROM_TARGET;
        }
        if v["overrideDefensivePokemon"] == "source" {
            m.props |= mp::DEF_FROM_SOURCE;
        }
        let z = &v["zMove"];
        m.z_bp = z["basePower"].as_u64().unwrap_or(0) as u16;
        for (k, x) in z["boost"].as_object().into_iter().flatten() {
            m.z_boost.set(BOOST_NAMES.iter().position(|n| k == n).expect("boost"), x.as_i64().unwrap_or(0) as i8);
        }
        m.z_effect = match z["effect"].as_str() {
            Some("clearnegativeboost") => ZEffect::ClearNegativeBoost,
            Some("crit2") => ZEffect::Crit2,
            Some("curse") => ZEffect::Curse,
            Some("heal") => ZEffect::Heal,
            Some("healreplacement") => ZEffect::HealReplacement,
            Some("redirect") => ZEffect::Redirect,
            _ => ZEffect::None,
        };
        m.max_bp = v["maxMove"]["basePower"].as_u64().unwrap_or(0) as u16;
        let stat = |k: &str| v[k].as_str().and_then(|s| BOOST_NAMES.iter().position(|n| *n == s)).map(|i| i as u8);
        m.off_stat = stat("overrideOffensiveStat");
        m.def_stat = stat("overrideDefensiveStat");
        match &v["ohko"] {
            Value::Bool(true) => m.props |= mp::OHKO,
            Value::String(t) => {
                m.props |= mp::OHKO;
                m.ohko_type = ty::id(t);
            }
            _ => {}
        }
        match &v["ignoreImmunity"] {
            Value::Bool(x) => m.ignore_immunity = Some(*x),
            Value::Object(o) => {
                m.ignore_immunity = Some(false);
                o.keys().for_each(|t| m.ignore_immunity_types |= 1 << ty::id(t));
            }
            _ => m.ignore_immunity = Some(m.cat == Cat::Status),
        }
        m.hit = hit;
        m
    }
}

fn table<T: Default>(v: &Value, names: &'static [&'static str], mut f: impl FnMut(&str, &Value) -> T) -> Vec<T> {
    names.iter().map(|n| v.get(*n).filter(|_| !n.is_empty()).map_or_else(T::default, |x| f(n, x))).collect()
}

fn build(v: &Value) -> Dex {
    let gen_ = v["gen"].as_u64().expect("gen") as u8;
    let mut l = Loader {
        missing: Vec::new(),
        cn: index(&cn::NAMES),
        mv: index(&mv::NAMES),
        ab: index(&ab::NAMES),
        ev: index(&ev::NAMES),
    };
    let mut chart = [[0u8; 21]; 21];
    let mut immune = vec![0u32; cn::NAMES.len()];
    for t in v["types"].as_array().expect("types") {
        let def = ty::id(t[0].as_str().unwrap_or("")) as usize;
        for (k, x) in t[1].as_object().into_iter().flatten() {
            let x = x.as_u64().unwrap_or(0) as u8;
            if k.starts_with(|c: char| c.is_ascii_uppercase()) {
                chart[def][ty::id(k) as usize] = x;
            } else if x == 3 {
                if let Some(&i) = l.cn.get(k.as_str()) {
                    immune[i as usize] |= 1 << def;
                }
            }
        }
    }
    const RESTORATIVE: [&str; 9] =
        ["leppaberry", "aguavberry", "enigmaberry", "figyberry", "iapapaberry", "magoberry", "sitrusberry", "wikiberry", "oranberry"];
    let spid = index(&sp::NAMES);
    let named = |ids: &HashMap<&'static str, u16>, n: &Value| n.as_str().and_then(|s| ids.get(vgc_engine_core::ps_teams::to_id(s).as_str()).copied()).unwrap_or(0);
    let mvid = index(&mv::NAMES);
    let abilities = table(&v["abilities"], &ab::NAMES, |id, x| l.eff(x, &format!("ability:{id}"), Et::Ability, &af::NAMES));
    let items = table(&v["items"], &it::NAMES, |id, x| ItemData {
        eff: l.eff(x, &format!("item:{id}"), Et::Item, &[]),
        num: x["num"].as_u64().unwrap_or(0) as u16,
        nonstandard: !x["isNonstandard"].is_null(),
        fling: x["fling"].as_array().map(|f| {
            let c = |v: &Value| v.as_str().map_or(0, |s| l.cn[s]);
            Fling {
                bp: f[0].as_u64().unwrap_or(0) as u8,
                status: c(&f[1]),
                volatile: c(&f[2]),
                effect: f[3].as_str().map(|h| Hd { call: l.call(h, &format!("item:{id}"), "fling.effect"), ..NO_HD }),
            }
        }),
        natural_gift: x["ng"].as_array().map(|n| (n[0].as_u64().unwrap_or(0) as u8, ty::id(n[1].as_str().unwrap_or("")))),
        plate: ty::id(x["onPlate"].as_str().unwrap_or("")),
        memory: ty::id(x["onMemory"].as_str().unwrap_or("")),
        drive: ty::id(x["onDrive"].as_str().unwrap_or("")),
        mega_stone: !x["megaStone"].is_null(),
        z_crystal: !x["zMove"].is_null(),
        mega: x["megaStone"].as_object().into_iter().flatten().map(|(k, v)| (named(&spid, &Value::from(k.as_str())), named(&spid, v))).collect(),
        z_move: named(&mvid, &x["zMove"]),
        z_type: ty::id(x["zMoveType"].as_str().unwrap_or("")),
        z_from: named(&mvid, &x["zMoveFrom"]),
        users: x["itemUser"].as_array().into_iter().flatten().map(|u| named(&spid, u)).collect(),
        primal: x["isPrimalOrb"].as_bool().unwrap_or(false),
        is_berry: x["isBerry"].as_bool().unwrap_or(false),
        is_gem: x["isGem"].as_bool().unwrap_or(false),
        is_choice: x["isChoice"].as_bool().unwrap_or(false),
        ignore_klutz: x["ignoreKlutz"].as_bool().unwrap_or(false),
        restorative: RESTORATIVE.contains(&id),
        boosts: Loader::boosts(&x["boosts"]),
    });
    let mut conds = table(&v["conditions"], &cn::NAMES, |id, x| l.eff(x, &format!("condition:{id}"), Et::Condition, &[]));
    // `{id: 'confused', effectType: 'Move'}` and `{id: 'strugglerecoil'}`, written inline in Showdown.
    conds[cn::CONFUSED as usize].et = Et::Move;
    conds[cn::STRUGGLERECOIL as usize].et = Et::None;
    let mut moves = table(&v["moves"], &mv::NAMES, |id, x| l.mv(x, id));
    // Recharge and bare damage have no target type. Nothing tells `undefined` from this one in the target functions.
    moves[mv::NONE as usize].tg = Tg::AllAdjacentFoes;
    moves[mv::NONE as usize].cat = Cat::None;
    let rules = table(&v["rules"], &ru::NAMES, |id, x| l.eff(x, &format!("rule:{id}"), Et::Rule, &[]));
    let abil = index(&ab::NAMES);
    let species = table(&v["species"], &sp::NAMES, |id, x| {
        // A cosmetic forme is its base species under another name.
        let own = x;
        let x = own["co"].as_str().map_or(own, |b| &v["species"][b]);
        // An effect only when the generation has a condition for the species or, for a forme, its base (Arceus): sim/dex-species.ts:528.
        let mut c = &v["conditions"][id];
        if let (true, Some(b)) = (c.is_null(), x["bs"].as_str()) {
            c = &v["conditions"][vgc_engine_core::ps_teams::to_id(b).as_str()];
        }
        let mut eff = if c.is_null() { EffData { exists: true, ..Default::default() } } else { l.eff(c, &format!("species:{id}"), Et::Species, &[]) };
        eff.name = leak(own["n"].as_str().unwrap_or(""));
        eff.fullname = leak(&format!("pokemon: {}", eff.name));
        let a = |k: &str| x["a"][k].as_str().map_or(0, |s| abil[vgc_engine_core::ps_teams::to_id(s).as_str()]);
        SpeciesData {
            base_name: x["bs"].as_str().map_or_else(|| leak(x["n"].as_str().unwrap_or("")), leak),
            eff,
            num: x["num"].as_u64().unwrap_or(0) as u16,
            base: std::array::from_fn(|i| x["b"][i].as_u64().unwrap_or(0) as u8),
            types: Types::of(&x["t"].as_array().into_iter().flatten().map(|t| ty::id(t.as_str().unwrap_or(""))).collect::<Vec<_>>()),
            weighthg: x["w"].as_u64().unwrap_or(1) as u32,
            gender: match x["g"].as_str() {
                Some("M") => Some(Gender::M),
                Some("F") => Some(Gender::F),
                Some("N") => Some(Gender::None),
                _ => None,
            },
            abilities: [a("0"), a("1"), a("H"), a("S")],
            may_trap: ["0", "1", "H", "S"].iter().any(|k| abilities[a(k) as usize].has(crate::ids::ev::MAYBE_TRAP_POKEMON, pre::FOE)),
            unreleased_hidden: x["uh"].as_bool().unwrap_or(false) || x["uh"].is_string(),
            max_hp: x["mhp"].as_u64().unwrap_or(0) as u16,
            nfe: x["nfe"].as_bool().unwrap_or(false),
            base_id: if x["bs"].is_string() { named(&spid, &x["bs"]) } else { named(&spid, &x["n"]) },
            alt: named(&spid, &x["otherFormes"][0]),
            battle_only: named(&spid, &x["battleOnly"][0]),
            required_item: x["requiredItem"].as_str().map_or("", leak),
            required_move: named(&mvid, &x["requiredMove"]),
            is_mega: x["isMega"].as_bool().unwrap_or(false),
            is_primal: x["isPrimal"].as_bool().unwrap_or(false),
            is_ultra: x["forme"] == "Ultra",
            cannot_dynamax: x["cannotDynamax"].as_bool().unwrap_or(false),
            gmax: named(&mvid, &x["canGigantamax"]),
        }
    });
    let rule = index(&ru::NAMES);
    let strs = |x: &Value| -> Vec<&'static str> { x.as_array().into_iter().flatten().filter_map(|s| s.as_str().map(leak)).collect() };
    let one = |x: &Value| x.as_u64() == Some(1);
    let formats = v["formats"].as_array().into_iter().flatten().filter(|f| !one(&f["own"]));
    let formats = formats.map(|f| FormatData {
        id: leak(f["id"].as_str().unwrap_or("")),
        name: leak(f["n"].as_str().unwrap_or("")),
        gen_,
        rule_lines: strs(&f["rule"]),
        raw: f["raw"].as_str().map_or("", leak),
        rules: strs(&f["rules"]).iter().map(|r| rule[r]).collect(),
        doubles: one(&f["dbl"]),
        team_preview: one(&f["tp"]),
        picked: f["pick"].as_u64().unwrap_or(0) as u8,
        debug: one(&f["debug"]),
        cancel: one(&f["cancel"]),
        percentages: one(&f["pct"]),
        endless: one(&f["ebc"]),
        hackmons: one(&f["hack"]),
        illusion_level: one(&f["illv"]),
        no_dynamax: one(&f["nodmax"]),
        no_mega_rayquaza: one(&f["nomray"]),
        level_clause: one(&f["lvl"]),
        banned_abilities: f["noab"].as_array().into_iter().flatten().filter_map(|a| abil.get(a.as_str()?).copied()).collect(),
    });
    let formats = formats.collect();
    let called = |i: &u16| moves[*i as usize].flag(mf::METRONOME) && !moves[*i as usize].is(mp::NONSTANDARD);
    let mut metronome: Vec<u16> = (1..moves.len() as u16).filter(called).collect();
    metronome.sort_by_key(|&i| moves[i as usize].num);
    Dex { scripts: crate::gens::scripts(gen_), gen_, champions: false, metronome, moves, abilities, items, conds, species, rules, chart, immune, formats, missing: l.missing, empty: EffData::default(), named: EffData { et: Et::Condition, ..Default::default() } }
}
