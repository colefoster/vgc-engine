//! PS-conformance differential harness.
//!
//! Drives a battle in Pokémon Showdown first (the `tools/ps-golden-driver`
//! conformance mode), capturing every randomized outcome under a *semantic*
//! key plus the resolved choice sequence and per-turn state. We then replay
//! the same choices into vgc-engine with an [`Rng::OracleKeyed`] table built
//! from those outcomes, so RNG is neutralized WITHOUT mirroring PS's PRNG
//! stream — any remaining per-turn state divergence is a real mechanic bug.
//!
//! The cross-language key/representation contract lives in
//! `docs/conformance-key-contract.md`; this crate is its Rust half. The two
//! representation flips the runner is responsible for (and PS/the driver are
//! NOT) are applied in [`event_for_draw`]:
//!   * damage bucket: `engine = 15 - ps_random16`
//!   * accuracy/secondary percent: `engine = ps_random100 + 1`

use std::collections::{HashMap, VecDeque};

pub mod accuracy;
#[cfg(feature = "ps-rng")]
pub mod save_load;

use serde::Deserialize;
use vgc_engine_core::data;
use vgc_engine_core::rng::{Rng, RngDecision, RngEvent, RngKey, SlotRef, NO_SLOT};
use vgc_engine_core::{
    build_member_in, parse_showdown_export, Battle, BattleConfig, Choice, Format, Pokemon, SideRef,
    Status, StepResult, Target, Terrain, Weather,
};

/// A text file, unpacked if its name ends in `.br` (brotli).
pub fn read_text(path: &std::path::Path) -> std::io::Result<String> {
    if path.extension().is_none_or(|e| e != "br") {
        return std::fs::read_to_string(path);
    }
    let mut text = Vec::new();
    brotli_decompressor::BrotliDecompress(&mut std::fs::File::open(path)?, &mut text)?;
    String::from_utf8(text).map_err(std::io::Error::other)
}

// ---------------------------------------------------------------------------
// Input schema (mirrors the conformance driver's JSON; see contract doc).
// ---------------------------------------------------------------------------

/// One PS-driven battle: legal teams, the seed PS ran under (informational;
/// the engine replays outcomes, not the LCG), and the per-turn record.
#[derive(Debug, Deserialize)]
pub struct PsBattle {
    pub format: String,
    #[serde(default)]
    pub seed: Vec<u16>,
    /// PS export ("Pokepaste") text for each side.
    pub p1team: String,
    pub p2team: String,
    pub turns: Vec<TurnRecord>,
}

#[derive(Debug, Deserialize)]
pub struct TurnRecord {
    pub turn: u32,
    pub choices: SideChoices,
    #[serde(default)]
    pub draws: Vec<DrawRecord>,
    /// Post-turn state keyed by slot ref ("p1a", "p2b", …).
    #[serde(default)]
    pub state: HashMap<String, MonState>,
    /// Field state (weather/terrain/room). Absent → field diff skipped.
    #[serde(default)]
    pub field: Option<FieldState>,
    /// Per-side conditions (screens/hazards/tailwind). Absent → skipped.
    #[serde(default)]
    pub sides: Option<SideStates>,
}

#[derive(Debug, Deserialize)]
pub struct SideChoices {
    #[serde(default)]
    pub p1: Vec<String>,
    #[serde(default)]
    pub p2: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct MonState {
    pub hp: u16,
    #[serde(default)]
    pub maxhp: u16,
    #[serde(default)]
    pub fainted: bool,
    /// PS status string ("par"/"brn"/"slp"/"frz"/"psn"/"tox") or null.
    #[serde(default)]
    pub status: Option<String>,
    /// Stat-stage boosts; absent → not compared.
    #[serde(default)]
    pub boosts: Option<Boosts>,
    /// Held item slug (null = no item). Compared whenever `state` is present.
    #[serde(default)]
    pub item: Option<String>,
    /// Ability slug; absent → not compared (always present in real captures).
    #[serde(default)]
    pub ability: Option<String>,
    /// PS species id (forme-specific). Only the accuracy harness captures it.
    #[serde(default)]
    pub species: Option<String>,
}

/// Stat-stage boosts in PS key order; `accuracy`/`evasion` included for
/// completeness (the engine tracks all seven at `boosts[5]`/`boosts[6]`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Boosts {
    #[serde(default)]
    pub atk: i8,
    #[serde(default)]
    pub def: i8,
    #[serde(default)]
    pub spa: i8,
    #[serde(default)]
    pub spd: i8,
    #[serde(default)]
    pub spe: i8,
    #[serde(default)]
    pub accuracy: i8,
    #[serde(default)]
    pub evasion: i8,
}

impl Boosts {
    /// The engine's `[i8; 7]` boost array is `[atk, def, spa, spd, spe, acc, eva]`.
    fn from_engine(b: [i8; 7]) -> Self {
        Boosts {
            atk: b[0],
            def: b[1],
            spa: b[2],
            spd: b[3],
            spe: b[4],
            accuracy: b[5],
            evasion: b[6],
        }
    }
}

/// Normalized field state (tokens, not raw PS ids — see the contract doc).
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldState {
    /// "rain"/"sun"/"sand"/"snow" or null.
    #[serde(default)]
    pub weather: Option<String>,
    /// "electric"/"grassy"/"psychic"/"misty" or null.
    #[serde(default)]
    pub terrain: Option<String>,
    #[serde(default)]
    pub trick_room: bool,
    #[serde(default)]
    pub gravity: bool,
    #[serde(default)]
    pub magic_room: bool,
    #[serde(default)]
    pub wonder_room: bool,
}

#[derive(Debug, Default, Deserialize)]
pub struct SideStates {
    #[serde(default)]
    pub p1: SideState,
    #[serde(default)]
    pub p2: SideState,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SideState {
    #[serde(default)]
    pub reflect: bool,
    #[serde(default)]
    pub light_screen: bool,
    #[serde(default)]
    pub aurora_veil: bool,
    #[serde(default)]
    pub tailwind: bool,
    #[serde(default)]
    pub safeguard: bool,
    #[serde(default)]
    pub mist: bool,
    #[serde(default)]
    pub stealth_rock: bool,
    #[serde(default)]
    pub spikes: u8,
    #[serde(default)]
    pub toxic_spikes: u8,
    #[serde(default)]
    pub sticky_web: bool,
}

/// One recorded randomized outcome. `value` is the RAW PS value (bool for
/// crit; 0..15 for damage; 0..99 roll or bool for accuracy/secondary; etc.);
/// the runner applies the contract's representation flips.
#[derive(Debug, Clone, Deserialize)]
pub struct DrawRecord {
    pub turn: u32,
    #[serde(default)]
    pub actor: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(rename = "move", default)]
    pub move_slug: Option<String>,
    /// For `decision: "ability"`: the ability whose handler rolled
    /// (`actor` is then its holder). See docs/conformance-key-contract.md.
    #[serde(default)]
    pub ability: Option<String>,
    /// For `decision: "item"`: the holder's item that made the draw.
    #[serde(default)]
    pub item: Option<String>,
    pub decision: String,
    pub value: serde_json::Value,
    /// True when accuracy/secondary `value` is a pass/fail bool rather than
    /// the underlying 0..99 roll (PS sometimes only exposes the bool).
    #[serde(default)]
    pub raw_is_bool: bool,
}

// ---------------------------------------------------------------------------
// Report
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Divergence {
    pub turn: u32,
    /// The locus: a slot ref ("p1a"), "field", or "p1"/"p2" for side state.
    pub slot: String,
    pub field: &'static str,
    pub engine: String,
    pub ps: String,
}

#[derive(Debug, Clone)]
pub struct BattleReport {
    /// Turns that matched PS exactly before the first divergence (or the end).
    pub matched_turns: u32,
    /// The earliest divergence, if any (downstream cascades are not reported).
    pub divergence: Option<Divergence>,
    /// Keyed draws that missed the table and fell back (health metric).
    pub unmatched_draws: u32,
    /// Slugs that didn't resolve to an engine move id (dropped from the table).
    pub unresolved_moves: Vec<String>,
    /// True if comparison stopped at a mid-turn faint replacement rather than
    /// at a divergence or the battle's natural end (see [`replay`]). The turns
    /// before it are validated; the rest are not.
    pub faint_truncated: bool,
    /// Provenance of every keyed draw that missed the oracle table — the
    /// `(turn, actor, target, move_id, decision)` of each engine draw PS did
    /// not record under that key. Drives the `--draw-report` attribution mode
    /// so "K unmatched draws" becomes a ranked `move x decision` breakdown
    /// instead of an opaque count. Empty unless miss-logging fired.
    pub miss_keys: Vec<RngKey>,
}

impl BattleReport {
    pub fn is_clean(&self) -> bool {
        self.divergence.is_none() && self.unmatched_draws == 0
    }
}

// ---------------------------------------------------------------------------
// Parsing helpers (the error-prone, unit-tested core)
// ---------------------------------------------------------------------------

/// `"p1a" -> 0, "p1b" -> 1, "p2a" -> 2, "p2b" -> 3` (`side*2 + slot`).
pub fn parse_slot_ref(s: &str) -> Option<SlotRef> {
    let b = s.as_bytes();
    if b.len() != 3 || b[0] != b'p' {
        return None;
    }
    let side = match b[1] {
        b'1' => 0u8,
        b'2' => 2,
        _ => return None,
    };
    let slot = match b[2] {
        b'a' => 0u8,
        b'b' => 1,
        _ => return None,
    };
    Some(side + slot)
}

pub(crate) fn decode_slot_ref(s: &str) -> Option<(SideRef, usize)> {
    let r = parse_slot_ref(s)?;
    let side = if r < 2 { SideRef::P1 } else { SideRef::P2 };
    Some((side, (r % 2) as usize))
}

fn decision_of(s: &str) -> Option<RngDecision> {
    Some(match s {
        "accuracy" => RngDecision::Accuracy,
        "crit" => RngDecision::Crit,
        "damage" => RngDecision::Damage,
        "secondary" => RngDecision::Secondary,
        "range" => RngDecision::Range,
        "tiebreak" => RngDecision::Tiebreak,
        "ability" => RngDecision::Ability,
        "item" => RngDecision::Item,
        _ => return None,
    })
}

/// Convert one recorded draw to the engine-convention [`RngEvent`], applying
/// the contract's representation flips. Returns `None` if the value shape
/// doesn't match the decision (logged as a skipped draw by the caller).
pub fn event_for_draw(d: &DrawRecord) -> Option<RngEvent> {
    match d.decision.as_str() {
        "crit" => Some(RngEvent::Crit(d.value.as_bool()?)),
        // PS `random(16)`: 0 = max-roll (100%), 15 = min (85%). Engine bucket
        // is the opposite convention, so flip.
        "damage" => {
            let r = u8::try_from(d.value.as_u64()?).ok()?;
            Some(RngEvent::DamageRoll(15u8.saturating_sub(r)))
        }
        // Engine checks `roll <= threshold` (roll 1..=100); PS checks
        // `random(100) < threshold` (roll 0..=99). `+1` aligns the two. With
        // only a bool, synthesize a value that reproduces the same pass/fail:
        // pass -> 1 (<= any threshold >= 1), fail -> 100 (> any threshold < 100).
        "accuracy" | "secondary" => {
            if d.raw_is_bool {
                Some(RngEvent::PercentRoll(if d.value.as_bool()? { 1 } else { 100 }))
            } else {
                let r = u8::try_from(d.value.as_u64()?.min(99)).ok()?;
                Some(RngEvent::PercentRoll(r.saturating_add(1)))
            }
        }
        // A `range` draw is normally the integer `random(n)` value (multi-hit
        // count, duration, …). PS also records some `randomChance(num, den)`
        // bool gates under `range` (e.g. Fickle Beam's onBasePower 3/10
        // double) — logged as the boolean RESULT. Encode bool as Range(1)=
        // passed / Range(0)=failed, which `Rng::chance_keyed` decodes.
        "range" => {
            // PS logs some randomChance(num, den) bool gates under `range`
            // (Fickle Beam's onBasePower 3/10 double) with a boolean VALUE and
            // no `raw_is_bool` flag — so detect the bool by type. Encode as
            // Range(1)=passed / Range(0)=failed, which `Rng::chance_keyed`
            // decodes; integer `range` draws (multi-hit count, duration) keep
            // their numeric value.
            if let Some(b) = d.value.as_bool() {
                Some(RngEvent::Range(if b { 1 } else { 0 }))
            } else {
                Some(RngEvent::Range(u32::try_from(d.value.as_u64()?).ok()?))
            }
        }
        "tiebreak" => Some(RngEvent::Tiebreak(d.value.as_u64()?)),
        // Ability/item roll: a `randomChance` bool is stored as Range(0)
        // pass / Range(u32::MAX) fail, which the holder-scoped keyed draw's
        // `v < num` reads correctly; a `random(n)` keeps its value.
        "ability" | "item" => match d.value.as_bool() {
            Some(pass) => Some(RngEvent::Range(if pass { 0 } else { u32::MAX })),
            None => Some(RngEvent::Range(u32::try_from(d.value.as_u64()?).ok()?)),
        },
        _ => None,
    }
}

/// Build the keyed-oracle table from every draw in the battle. Move slugs are
/// resolved to numeric engine move ids here (the engine keys on the id it
/// already holds). Unresolved slugs are dropped and reported.
pub fn build_table(
    battle: &PsBattle,
) -> (HashMap<RngKey, VecDeque<RngEvent>>, Vec<String>) {
    build_table_from(battle.turns.iter().flat_map(|t| t.draws.iter()))
}

/// [`build_table`] over any draw sequence (the accuracy harness's turns carry
/// the same draw records in a different envelope).
pub(crate) fn build_table_from<'a>(
    draws: impl Iterator<Item = &'a DrawRecord>,
) -> (HashMap<RngKey, VecDeque<RngEvent>>, Vec<String>) {
    let mut table: HashMap<RngKey, VecDeque<RngEvent>> = HashMap::new();
    let mut unresolved: Vec<String> = Vec::new();
    {
        for d in draws {
            let Some(decision) = decision_of(&d.decision) else {
                continue;
            };
            let Some(event) = event_for_draw(d) else {
                continue;
            };
            let actor = d
                .actor
                .as_deref()
                .and_then(parse_slot_ref)
                .unwrap_or(NO_SLOT);
            let target = d
                .target
                .as_deref()
                .and_then(parse_slot_ref)
                .unwrap_or(NO_SLOT);
            let move_id = if decision == RngDecision::Ability {
                // Ability rolls key on the ability id (holder in `actor`).
                match d.ability.as_deref().and_then(ability_id_of) {
                    Some(id) => id,
                    None => {
                        let slug = d.ability.clone().unwrap_or_default();
                        if !unresolved.iter().any(|u| *u == slug) {
                            unresolved.push(slug);
                        }
                        continue;
                    }
                }
            } else if decision == RngDecision::Item {
                match d.item.as_deref().and_then(item_id_of) {
                    Some(id) => id,
                    None => {
                        let slug = d.item.clone().unwrap_or_default();
                        if !unresolved.iter().any(|u| *u == slug) {
                            unresolved.push(slug);
                        }
                        continue;
                    }
                }
            } else { match d.move_slug.as_deref() {
                Some(slug) => match move_id_of(slug) {
                    Some(id) => id,
                    None => {
                        if !unresolved.iter().any(|u| u == slug) {
                            unresolved.push(slug.to_string());
                        }
                        continue;
                    }
                },
                None => 0,
            } };
            // Holder-scoped ability/item rolls carry no target by contract.
            let target = if matches!(decision, RngDecision::Ability | RngDecision::Item) { NO_SLOT } else { target };
            let key = RngKey {
                turn: d.turn,
                actor,
                target,
                move_id,
                decision,
            };
            table.entry(key).or_default().push_back(event);
        }
    }
    (table, unresolved)
}

/// Map a PS ability slug to the engine's numeric ability id.
fn ability_id_of(slug: &str) -> Option<u16> {
    data::ABILITIES
        .iter()
        .position(|a| a.slug == slug)
        .and_then(|i| u16::try_from(i).ok())
}

fn item_id_of(slug: &str) -> Option<u16> {
    data::ITEMS
        .iter()
        .position(|item| item.slug == slug)
        .and_then(|i| u16::try_from(i).ok())
}

/// Map a PS move slug to the engine's numeric move id (its index into
/// `data::MOVES`, which is exactly what `battle.rs` keys on).
fn move_id_of(slug: &str) -> Option<u16> {
    data::MOVES
        .iter()
        .position(|m| m.slug == slug)
        .and_then(|i| u16::try_from(i).ok())
}

/// Parse one PS choice string for the given actor slot/side into a [`Choice`].
/// Handles `move N`, `move N T` (T = PS positional target), `switch K`,
/// `pass`. `N`/`K` are 1-based in PS; we convert to 0-based.
pub fn parse_choice(s: &str, actor_slot: u8, actor_side: SideRef) -> Result<Choice, String> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    match parts.as_slice() {
        ["move", n] => Ok(Choice::Move {
            actor_slot,
            move_slot: parse_1based(n)?,
            target: None,
        }),
        ["move", n, t] => Ok(Choice::Move {
            actor_slot,
            move_slot: parse_1based(n)?,
            target: Some(parse_ps_target(t, actor_side)?),
        }),
        ["switch", k] => Ok(Choice::Switch {
            actor_slot,
            team_index: parse_1based(k)?,
        }),
        ["pass"] => Ok(Choice::Pass { actor_slot }),
        _ => Err(format!("unrecognized PS choice: {s:?}")),
    }
}

fn parse_1based(s: &str) -> Result<u8, String> {
    let n: u8 = s.parse().map_err(|_| format!("bad index {s:?}"))?;
    n.checked_sub(1).ok_or_else(|| format!("index {s:?} not 1-based"))
}

/// PS positional target: `1`/`2` = foe slots a/b, `-1`/`-2` = ally slots a/b.
fn parse_ps_target(t: &str, actor_side: SideRef) -> Result<Target, String> {
    let n: i8 = t.parse().map_err(|_| format!("bad target {t:?}"))?;
    let foe = match actor_side {
        SideRef::P1 => SideRef::P2,
        SideRef::P2 => SideRef::P1,
    };
    match n {
        1 | 2 => Ok(Target { side: foe, slot: (n as u8) - 1 }),
        -1 | -2 => Ok(Target { side: actor_side, slot: (-n as u8) - 1 }),
        _ => Err(format!("unsupported PS target {t:?}")),
    }
}

fn parse_side_choices(
    raw: &[String],
    side: SideRef,
) -> Result<Vec<Choice>, String> {
    // PS emits a side's choice as one comma-joined line per turn
    // ("move 3, move 2" in doubles); some captures use one array element per
    // slot. Flatten both: split each element on commas, slot = position.
    raw.iter()
        .flat_map(|line| line.split(','))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .enumerate()
        .map(|(slot, s)| parse_choice(s, slot as u8, side))
        .collect()
}

// ---------------------------------------------------------------------------
// Engine-state -> normalized token mappers (must mirror the driver's tokens)
// ---------------------------------------------------------------------------

pub(crate) fn status_token_pub(s: Status) -> Option<&'static str> {
    status_token(s)
}
pub(crate) fn weather_token_pub(w: Weather) -> Option<&'static str> {
    weather_token(w)
}
pub(crate) fn terrain_token_pub(t: Terrain) -> Option<&'static str> {
    terrain_token(t)
}

fn status_token(s: Status) -> Option<&'static str> {
    match s {
        Status::None => None,
        Status::Sleep => Some("slp"),
        Status::Freeze => Some("frz"),
        Status::Paralysis => Some("par"),
        Status::Burn => Some("brn"),
        Status::Poison => Some("psn"),
        Status::Toxic => Some("tox"),
    }
}

fn weather_token(w: Weather) -> Option<&'static str> {
    match w {
        Weather::None => None,
        Weather::Rain => Some("rain"),
        Weather::Sun => Some("sun"),
        Weather::Sand => Some("sand"),
        Weather::Snow => Some("snow"),
        Weather::DeltaStream => Some("deltastream"),
    }
}

fn terrain_token(t: Terrain) -> Option<&'static str> {
    match t {
        Terrain::None => None,
        Terrain::Electric => Some("electric"),
        Terrain::Grassy => Some("grassy"),
        Terrain::Psychic => Some("psychic"),
        Terrain::Misty => Some("misty"),
    }
}

/// Held-item slug, or `None` for an empty/consumed item slot. The engine's
/// no-item sentinel is `u16::MAX` (like empty move slots); a blank slug is
/// also treated as no item.
fn item_slug(mon: &Pokemon) -> Option<&'static str> {
    let id = mon.effective_item_id();
    if id == u16::MAX {
        return None;
    }
    let slug = data::ITEMS[id as usize].slug;
    (!slug.is_empty()).then_some(slug)
}

fn ability_slug(mon: &Pokemon) -> Option<&'static str> {
    let id = mon.effective_ability_id();
    if id == u16::MAX {
        return None;
    }
    let slug = data::ABILITIES[id as usize].slug;
    (!slug.is_empty()).then_some(slug)
}

/// `None`/`Some("x")` rendered as a stable string for divergence display and
/// comparison (engine and PS both fold "absent" to "none").
fn opt_token(t: Option<&str>) -> String {
    t.unwrap_or("none").to_string()
}

// ---------------------------------------------------------------------------
// Replay + diff
// ---------------------------------------------------------------------------

/// Compare one turn's engine state against the PS record. Returns the first
/// divergence (slots in fixed p1a,p1b,p2a,p2b order, then field, then sides)
/// or `None` if everything captured matches. Fields the record omits
/// (`boosts`/`ability` absent, or `field`/`sides` absent) are skipped — a
/// NOT_MODELLED-style allowance so partial captures don't false-positive.
pub(crate) fn diff_turn(b: &Battle, turn: &TurnRecord) -> Result<Option<Divergence>, String> {
    let div = |slot: &str, field: &'static str, engine: String, ps: String| Divergence {
        turn: turn.turn,
        slot: slot.to_string(),
        field,
        engine,
        ps,
    };

    // Per-mon state, in deterministic slot order.
    let mut slots: Vec<&String> = turn.state.keys().collect();
    slots.sort();
    for slot_ref in slots {
        let expected = &turn.state[slot_ref];
        let Some((side, slot)) = decode_slot_ref(slot_ref) else {
            return Err(format!("bad state slot ref {slot_ref:?}"));
        };
        let mon = match side {
            SideRef::P1 => b.p1.active_mon(slot),
            SideRef::P2 => b.p2.active_mon(slot),
        };
        let (eng_hp, eng_fainted) = match mon {
            Some(m) => (m.current_hp, m.fainted || m.current_hp == 0),
            None => (0, true),
        };
        if eng_hp != expected.hp {
            return Ok(Some(div(slot_ref, "hp", eng_hp.to_string(), expected.hp.to_string())));
        }
        if eng_fainted != expected.fainted {
            return Ok(Some(div(slot_ref, "fainted", eng_fainted.to_string(), expected.fainted.to_string())));
        }
        // A fainted/empty slot has no further comparable mon state.
        let Some(mon) = mon.filter(|_| !eng_fainted) else {
            continue;
        };
        // status (engine None and PS null both fold to "none").
        let eng_status = opt_token(status_token(mon.status));
        let ps_status = opt_token(expected.status.as_deref());
        if eng_status != ps_status {
            return Ok(Some(div(slot_ref, "status", eng_status, ps_status)));
        }
        // item (None = no item on both sides).
        let eng_item = opt_token(item_slug(mon));
        let ps_item = opt_token(expected.item.as_deref());
        if eng_item != ps_item {
            return Ok(Some(div(slot_ref, "item", eng_item, ps_item)));
        }
        // ability — compared only when the record carries it.
        if let Some(ps_ability) = &expected.ability {
            let eng_ability = opt_token(ability_slug(mon));
            if &eng_ability != ps_ability {
                return Ok(Some(div(slot_ref, "ability", eng_ability, ps_ability.clone())));
            }
        }
        // boosts — compared only when the record carries them.
        if let Some(ps_boosts) = expected.boosts {
            let eng_boosts = Boosts::from_engine(mon.boosts);
            if eng_boosts != ps_boosts {
                return Ok(Some(div(
                    slot_ref,
                    "boosts",
                    format!("{eng_boosts:?}"),
                    format!("{ps_boosts:?}"),
                )));
            }
        }
    }

    // Field state.
    if let Some(f) = &turn.field {
        let checks: [(&'static str, String, String); 6] = [
            ("weather", opt_token(weather_token(b.weather)), opt_token(f.weather.as_deref())),
            ("terrain", opt_token(terrain_token(b.terrain)), opt_token(f.terrain.as_deref())),
            ("trick_room", (b.trick_room_turns > 0).to_string(), f.trick_room.to_string()),
            ("gravity", (b.gravity_turns > 0).to_string(), f.gravity.to_string()),
            ("magic_room", (b.magic_room_turns > 0).to_string(), f.magic_room.to_string()),
            ("wonder_room", (b.wonder_room_turns > 0).to_string(), f.wonder_room.to_string()),
        ];
        for (name, eng, ps) in checks {
            if eng != ps {
                return Ok(Some(div("field", name, eng, ps)));
            }
        }
    }

    // Per-side conditions.
    if let Some(sides) = &turn.sides {
        for (label, side_ref, ps) in [("p1", SideRef::P1, &sides.p1), ("p2", SideRef::P2, &sides.p2)] {
            let c = &b.side(side_ref).conditions;
            let checks: [(&'static str, String, String); 10] = [
                ("reflect", (c.reflect_turns > 0).to_string(), ps.reflect.to_string()),
                ("light_screen", (c.light_screen_turns > 0).to_string(), ps.light_screen.to_string()),
                ("aurora_veil", (c.aurora_veil_turns > 0).to_string(), ps.aurora_veil.to_string()),
                ("tailwind", (c.tailwind_turns > 0).to_string(), ps.tailwind.to_string()),
                ("safeguard", (c.safeguard_turns > 0).to_string(), ps.safeguard.to_string()),
                ("mist", (c.mist_turns > 0).to_string(), ps.mist.to_string()),
                ("stealth_rock", c.stealth_rock.to_string(), ps.stealth_rock.to_string()),
                ("spikes", c.spikes_layers.to_string(), ps.spikes.to_string()),
                ("toxic_spikes", c.toxic_spikes_layers.to_string(), ps.toxic_spikes.to_string()),
                ("sticky_web", c.sticky_web.to_string(), ps.sticky_web.to_string()),
            ];
            for (name, eng, psv) in checks {
                if eng != psv {
                    return Ok(Some(div(label, name, eng, psv)));
                }
            }
        }
    }

    Ok(None)
}

/// Pokémon Champions Stat-Point → classic-EV conversion. PS's Champions mod
/// reads a set's `evs` field as **Stat Points** and computes stats with
/// `max(2·sp − 1, 0)`; the engine is EV-based and uses `floor(ev/4)` (its
/// design treats `32 SP ↔ 252 EV`, see `format_rules::ev_to_sp`). The two
/// agree exactly when each SP value is mapped to `8·sp − 4` EVs (the inverse
/// of `ev_to_sp`), since `floor((8·sp−4)/4) = max(2·sp−1, 0)`. So a Champions
/// team (SP notation, what PS gets) must have its stat values converted before
/// the engine builds it. Non-Champions formats pass values through unchanged.
///
/// More than 32 points in a stat is an error (PS a5df8274
/// sim/team-validator.ts:1313-1318), not a wrap: `8·33 − 4 = 260` would
/// otherwise truncate to 4 EVs.
fn sp_to_ev(species: &str, sp: u8) -> Result<u8, String> {
    match sp {
        0 => Ok(0),
        1..=32 => Ok((8 * sp as u16 - 4) as u8),
        _ => Err(format!("{species}: Champions stat point value {sp} is out of range (0-32)")),
    }
}

/// Build an engine team from PS-export text. For Champions formats the parsed
/// `evs` are Stat Points and are converted to EVs (see [`sp_to_ev`]) before the
/// stats are computed, and supplied IVs are replaced by 31: PS's Champions
/// `statModify` (data/mods/champions/scripts.ts:24-28, a5df8274) never reads
/// them. The conversion is exact at level 50 only; other levels and Level
/// Clause Mod aren't modelled.
pub(crate) fn build_engine_team(text: &str, champions: bool) -> Result<Vec<Pokemon>, String> {
    let mut members = parse_showdown_export(text).map_err(|e| format!("{e:?}"))?;
    if champions {
        for m in &mut members {
            m.ivs = vgc_engine_core::StatSpread::MAX_IV;
            let s = &m.species;
            m.evs.hp = sp_to_ev(s, m.evs.hp)?;
            m.evs.atk = sp_to_ev(s, m.evs.atk)?;
            m.evs.def = sp_to_ev(s, m.evs.def)?;
            m.evs.spa = sp_to_ev(s, m.evs.spa)?;
            m.evs.spd = sp_to_ev(s, m.evs.spd)?;
            m.evs.spe = sp_to_ev(s, m.evs.spe)?;
        }
    }
    members
        .iter()
        .map(|m| build_member_in(m, champions).map_err(|e| format!("{e:?}")))
        .collect()
}

/// Replay a PS-driven battle into the engine under keyed-outcome injection and
/// diff per-turn state. Stops reporting at the first divergence (downstream
/// cascades are noise — see the design doc's first-divergence isolation).
/// Plays the full exported teams: `PsBattle` records no brought-team size,
/// so bring-N team preview is not modelled here (see
/// `accuracy::apply_team_preview`).
pub fn replay(battle: &PsBattle) -> Result<BattleReport, String> {
    let champions = vgc_engine_core::format_rules::is_champions_format(&battle.format);
    let p1 = build_engine_team(&battle.p1team, champions).map_err(|e| format!("p1 team: {e}"))?;
    let p2 = build_engine_team(&battle.p2team, champions).map_err(|e| format!("p2 team: {e}"))?;
    let (table, unresolved) = build_table(battle);
    let format = if battle.format.contains("doubles") {
        Format::Doubles
    } else {
        Format::Singles
    };
    let rng = Rng::oracle_keyed(table, 0xC0FFEE);
    let mut b = Battle::with_rng(BattleConfig { format, seed: 0 }, rng, p1, p2);
    b.set_format_id(&battle.format);

    let mut matched_turns = 0u32;
    let mut divergence = None;
    let mut faint_truncated = false;
    for turn in &battle.turns {
        // A multi-phase turn — its recorded choices carry more entries than a
        // side has active slots — means a faint forced a replacement. The
        // engine replaces at the START of the next turn (turn-granular model),
        // while PS shows the replacement in THIS turn's end-state, so the two
        // cannot be compared from here on. Validate everything before it and
        // stop cleanly. (Each side's choice line is comma-joined per slot, so
        // a normal turn is one entry; a replacement phase adds a second.)
        if turn.choices.p1.len() > 1 || turn.choices.p2.len() > 1 {
            faint_truncated = true;
            break;
        }
        let p1c = parse_side_choices(&turn.choices.p1, SideRef::P1)?;
        let p2c = parse_side_choices(&turn.choices.p2, SideRef::P2)?;
        let result = b.step(&p1c, &p2c);

        if let Some(d) = diff_turn(&b, turn)? {
            divergence = Some(d);
            break;
        }
        matched_turns += 1;
        if matches!(result, StepResult::Ended { .. }) {
            break;
        }
    }

    let unmatched_draws = b.rng().unmatched_draws().unwrap_or(0);
    // Drain the per-draw miss log (keys of engine draws PS never recorded under
    // that key) for attribution. `take_miss_log` is a no-op for non-OracleKeyed.
    let miss_keys = b
        .rng_mut()
        .take_miss_log()
        .map(|log| log.into_iter().map(|r| r.key).collect())
        .unwrap_or_default();
    Ok(BattleReport {
        matched_turns,
        divergence,
        unmatched_draws,
        unresolved_moves: unresolved,
        faint_truncated,
        miss_keys,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vgc_engine_core::TeamBuilder;

    #[test]
    fn slot_ref_roundtrip() {
        assert_eq!(parse_slot_ref("p1a"), Some(0));
        assert_eq!(parse_slot_ref("p1b"), Some(1));
        assert_eq!(parse_slot_ref("p2a"), Some(2));
        assert_eq!(parse_slot_ref("p2b"), Some(3));
        assert_eq!(parse_slot_ref("p3a"), None);
        assert_eq!(parse_slot_ref("x1a"), None);
        assert_eq!(parse_slot_ref("p1"), None);
        assert_eq!(decode_slot_ref("p2b"), Some((SideRef::P2, 1)));
    }

    fn draw(decision: &str, value: serde_json::Value, raw_is_bool: bool) -> DrawRecord {
        DrawRecord {
            turn: 1,
            actor: Some("p1a".into()),
            target: Some("p2a".into()),
            move_slug: Some("crunch".into()),
            ability: None,
            item: None,
            decision: decision.into(),
            value,
            raw_is_bool,
        }
    }

    #[test]
    fn ability_rolls_are_keyed_by_holder_and_ability() {
        // Contract: decision "ability" keys (turn, holder, NO_SLOT, ability id).
        let mut d = draw("ability", serde_json::json!(true), true);
        d.actor = Some("p2a".into());
        d.ability = Some("flamebody".into());
        let (table, unresolved) = build_table_from([&d].into_iter());
        assert!(unresolved.is_empty());
        let key = RngKey {
            turn: 1,
            actor: 2,
            target: NO_SLOT,
            move_id: data::ABILITIES.iter().position(|a| a.slug == "flamebody").unwrap() as u16,
            decision: RngDecision::Ability,
        };
        assert_eq!(table.get(&key).map(|q| q[0]), Some(RngEvent::Range(0)));
        d.value = serde_json::json!(false);
        let (table, _) = build_table_from([&d].into_iter());
        assert_eq!(table.get(&key).map(|q| q[0]), Some(RngEvent::Range(u32::MAX)));
    }

    #[test]
    fn quick_claw_roll_is_keyed_by_holder_and_item() {
        let mut d = draw("item", serde_json::json!(true), true);
        d.actor = Some("p2a".into());
        d.item = Some("quickclaw".into());
        let key = RngKey {
            turn: 1,
            actor: 2,
            target: NO_SLOT,
            move_id: data::item_id::QUICKCLAW,
            decision: RngDecision::Item,
        };
        let (table, unresolved) = build_table_from([&d].into_iter());
        assert!(unresolved.is_empty());
        assert_eq!(table.get(&key).map(|q| q[0]), Some(RngEvent::Range(0)));
        d.value = serde_json::json!(false);
        let (table, _) = build_table_from([&d].into_iter());
        assert_eq!(table.get(&key).map(|q| q[0]), Some(RngEvent::Range(u32::MAX)));
    }

    #[test]
    fn damage_bucket_is_flipped() {
        // PS random(16)=0 is the MAX roll → engine bucket 15; PS 15 → 0.
        assert_eq!(event_for_draw(&draw("damage", 0.into(), false)), Some(RngEvent::DamageRoll(15)));
        assert_eq!(event_for_draw(&draw("damage", 15.into(), false)), Some(RngEvent::DamageRoll(0)));
        assert_eq!(event_for_draw(&draw("damage", 7.into(), false)), Some(RngEvent::DamageRoll(8)));
    }

    #[test]
    fn percent_roll_is_plus_one() {
        // PS random(100)=49 → engine percent 50 (engine checks <=, PS <).
        assert_eq!(event_for_draw(&draw("accuracy", 49.into(), false)), Some(RngEvent::PercentRoll(50)));
        assert_eq!(event_for_draw(&draw("secondary", 0.into(), false)), Some(RngEvent::PercentRoll(1)));
        assert_eq!(event_for_draw(&draw("accuracy", 99.into(), false)), Some(RngEvent::PercentRoll(100)));
    }

    #[test]
    fn percent_bool_synthesizes_passfail() {
        // pass -> 1 (always <= threshold); fail -> 100 (> any sub-100 threshold).
        assert_eq!(event_for_draw(&draw("secondary", true.into(), true)), Some(RngEvent::PercentRoll(1)));
        assert_eq!(event_for_draw(&draw("accuracy", false.into(), true)), Some(RngEvent::PercentRoll(100)));
    }

    #[test]
    fn crit_passthrough() {
        assert_eq!(event_for_draw(&draw("crit", true.into(), false)), Some(RngEvent::Crit(true)));
        assert_eq!(event_for_draw(&draw("crit", false.into(), false)), Some(RngEvent::Crit(false)));
    }

    #[test]
    fn move_slug_resolves_to_index() {
        // Crunch must resolve to a real engine move id; an invented slug must not.
        assert!(move_id_of("crunch").is_some());
        assert_eq!(move_id_of("notarealmove"), None);
        // The resolved id round-trips through the MOVES table by slug.
        let id = move_id_of("crunch").unwrap();
        assert_eq!(data::MOVES[id as usize].slug, "crunch");
    }

    #[test]
    fn build_table_groups_by_key_and_flips() {
        let b = PsBattle {
            format: "gen9customgame".into(),
            seed: vec![1, 2, 3, 4],
            p1team: String::new(),
            p2team: String::new(),
            turns: vec![TurnRecord {
                turn: 1,
                choices: SideChoices { p1: vec![], p2: vec![] },
                draws: vec![
                    draw("crit", true.into(), false),
                    draw("damage", 0.into(), false),
                ],
                state: HashMap::new(),
                field: None,
                sides: None,
            }],
        };
        let (table, unresolved) = build_table(&b);
        assert!(unresolved.is_empty());
        let mv = move_id_of("crunch").unwrap();
        let crit_key = RngKey { turn: 1, actor: 0, target: 2, move_id: mv, decision: RngDecision::Crit };
        let dmg_key = RngKey { turn: 1, actor: 0, target: 2, move_id: mv, decision: RngDecision::Damage };
        assert_eq!(table.get(&crit_key).unwrap()[0], RngEvent::Crit(true));
        assert_eq!(table.get(&dmg_key).unwrap()[0], RngEvent::DamageRoll(15));
    }

    #[test]
    fn unresolved_move_is_reported_not_panicked() {
        let mut d = draw("crit", true.into(), false);
        d.move_slug = Some("definitelynotamove".into());
        let b = PsBattle {
            format: "gen9customgame".into(),
            seed: vec![],
            p1team: String::new(),
            p2team: String::new(),
            turns: vec![TurnRecord {
                turn: 1,
                choices: SideChoices { p1: vec![], p2: vec![] },
                draws: vec![d],
                state: HashMap::new(),
                field: None,
                sides: None,
            }],
        };
        let (table, unresolved) = build_table(&b);
        assert!(table.is_empty());
        assert_eq!(unresolved, vec!["definitelynotamove".to_string()]);
    }

    #[test]
    fn parse_choice_forms() {
        assert_eq!(
            parse_choice("move 1", 0, SideRef::P1).unwrap(),
            Choice::Move { actor_slot: 0, move_slot: 0, target: None }
        );
        assert_eq!(
            parse_choice("switch 3", 0, SideRef::P1).unwrap(),
            Choice::Switch { actor_slot: 0, team_index: 2 }
        );
        // "move 2 1" — second move at the first FOE slot.
        assert_eq!(
            parse_choice("move 2 1", 1, SideRef::P1).unwrap(),
            Choice::Move { actor_slot: 1, move_slot: 1, target: Some(Target { side: SideRef::P2, slot: 0 }) }
        );
        // ally target (-2) for a P2 actor → own side, slot b.
        assert_eq!(
            parse_choice("move 1 -2", 0, SideRef::P2).unwrap(),
            Choice::Move { actor_slot: 0, move_slot: 0, target: Some(Target { side: SideRef::P2, slot: 1 }) }
        );
        assert!(parse_choice("move 0", 0, SideRef::P1).is_err()); // not 1-based
        assert!(parse_choice("nonsense", 0, SideRef::P1).is_err());
    }

    // PS-export teams for the replay tests (Houndoom uses Crunch on Blissey).
    const P1_TEAM: &str = "Houndoom\nAbility: Flash Fire\nLevel: 50\nHasty Nature\n- Crunch\n- Splash\n";
    const P2_TEAM: &str = "Blissey\nAbility: Natural Cure\nLevel: 50\nBold Nature\n- Splash\n";

    fn crunch_draws(crit: bool, dmg_ps: u8, secondary_ps: u8) -> Vec<DrawRecord> {
        let mk = |decision: &str, value: serde_json::Value| DrawRecord {
            turn: 1,
            actor: Some("p1a".into()),
            target: Some("p2a".into()),
            move_slug: Some("crunch".into()),
            ability: None,
            item: None,
            decision: decision.into(),
            value,
            raw_is_bool: false,
        };
        vec![
            mk("accuracy", 0.into()),  // PS roll 0 → engine 1 → hit
            mk("crit", crit.into()),
            mk("damage", dmg_ps.into()),
            mk("secondary", secondary_ps.into()),
        ]
    }

    /// End-to-end: build a battle from PS-export teams, inject the four crunch
    /// draws, replay, and confirm every draw resolved from the table
    /// (unmatched == 0) and the run completed. Uses the engine as its own
    /// oracle — the REAL PS oracle arrives via the driver's sample fixture.
    #[test]
    fn replay_consumes_injected_draws_with_no_unmatched() {
        let battle = PsBattle {
            format: "gen9customgame".into(),
            seed: vec![1, 2, 3, 4],
            p1team: P1_TEAM.into(),
            p2team: P2_TEAM.into(),
            turns: vec![TurnRecord {
                turn: 1,
                choices: SideChoices {
                    p1: vec!["move 1".into()],
                    p2: vec!["move 1".into()],
                },
                // PS damage roll 0 = max; crit; secondary roll 0 = proc.
                draws: crunch_draws(true, 0, 0),
                state: HashMap::new(),
                field: None,
                sides: None,
            }],
        };
        let report = replay(&battle).expect("replay ok");
        assert!(report.unresolved_moves.is_empty(), "crunch resolves");
        assert_eq!(report.matched_turns, 1, "the one turn ran");
        assert_eq!(
            report.unmatched_draws, 0,
            "all four crunch draws keyed and consumed from the table"
        );
    }

    /// The differ flags a deliberately wrong expected HP as a divergence at the
    /// right turn/slot — proving the state comparison is wired, not vacuous.
    #[test]
    fn replay_detects_wrong_expected_hp() {
        let mut state = HashMap::new();
        state.insert(
            "p2a".to_string(),
            MonState { hp: 60000, ..Default::default() }, // impossible HP
        );
        let battle = PsBattle {
            format: "gen9customgame".into(),
            seed: vec![1, 2, 3, 4],
            p1team: P1_TEAM.into(),
            p2team: P2_TEAM.into(),
            turns: vec![TurnRecord {
                turn: 1,
                choices: SideChoices {
                    p1: vec!["move 1".into()],
                    p2: vec!["move 1".into()],
                },
                draws: crunch_draws(false, 15, 99),
                state,
                field: None,
                sides: None,
            }],
        };
        let report = replay(&battle).expect("replay ok");
        let d = report.divergence.expect("a divergence was reported");
        assert_eq!(d.turn, 1);
        assert_eq!(d.slot, "p2a");
        assert_eq!(d.field, "hp");
        assert_eq!(d.ps, "60000");
    }

    /// The widened differ catches field-state and boost divergences (not just
    /// HP), and passes when a fresh battle matches a default record.
    #[test]
    fn diff_turn_catches_field_and_boost_divergences() {
        let p1 = TeamBuilder::from_showdown_text(P1_TEAM).unwrap();
        let p2 = TeamBuilder::from_showdown_text(P2_TEAM).unwrap();
        let b = Battle::new(BattleConfig { format: Format::Singles, seed: 1 }, p1, p2);
        let hp1 = b.p1.active_mon(0).unwrap().current_hp;
        let hp2 = b.p2.active_mon(0).unwrap().current_hp;

        // Fresh battle (no weather, no boosts) matches an all-default record.
        let mut ok_state = HashMap::new();
        ok_state.insert("p1a".to_string(), MonState { hp: hp1, ..Default::default() });
        ok_state.insert("p2a".to_string(), MonState { hp: hp2, ..Default::default() });
        let ok = TurnRecord {
            turn: 1,
            choices: SideChoices { p1: vec![], p2: vec![] },
            draws: vec![],
            state: ok_state,
            field: Some(FieldState::default()),
            sides: Some(SideStates::default()),
        };
        assert!(diff_turn(&b, &ok).unwrap().is_none(), "fresh state matches");

        // A claimed weather of "rain" diverges from the engine's none.
        let weather = TurnRecord {
            turn: 1,
            choices: SideChoices { p1: vec![], p2: vec![] },
            draws: vec![],
            state: HashMap::new(),
            field: Some(FieldState { weather: Some("rain".into()), ..Default::default() }),
            sides: None,
        };
        let d = diff_turn(&b, &weather).unwrap().expect("weather diverges");
        assert_eq!((d.slot.as_str(), d.field), ("field", "weather"));
        assert_eq!((d.engine.as_str(), d.ps.as_str()), ("none", "rain"));

        // A claimed +2 Atk boost diverges from the engine's 0.
        let mut bstate = HashMap::new();
        bstate.insert(
            "p1a".to_string(),
            MonState { hp: hp1, boosts: Some(Boosts { atk: 2, ..Default::default() }), ..Default::default() },
        );
        let boost = TurnRecord {
            turn: 1,
            choices: SideChoices { p1: vec![], p2: vec![] },
            draws: vec![],
            state: bstate,
            field: None,
            sides: None,
        };
        let d = diff_turn(&b, &boost).unwrap().expect("boosts diverge");
        assert_eq!((d.slot.as_str(), d.field), ("p1a", "boosts"));
    }

    const CHAMPIONS: &str = "gen9championsvgc2026regmc";
    const RILLA_SP: &str = "Rillaboom\nAbility: Grassy Surge\nLevel: 50\nEVs: 1 HP / 32 Atk / 1 Def / 32 Spe\nAdamant Nature\n- Tackle";

    fn stats(m: &Pokemon) -> [u16; 6] {
        let s = &m.stats;
        [s.hp, s.atk, s.def, s.spa, s.spd, s.spe]
    }

    #[test]
    fn champions_stat_points_0_1_32_match_ps() {
        // PS a5df8274 data/mods/champions/scripts.ts:24-38 (no Level Clause):
        // HP = base + SP + 75, others floor((base + SP + 20) * nature).
        // Same PS-probed values as the golden loader's stat_point_tests.
        let team = build_engine_team(RILLA_SP, true).unwrap();
        assert_eq!(stats(&team[0]), [176, 194, 111, 72, 90, 137]);
    }

    #[test]
    fn champions_ignores_supplied_ivs_at_level_50() {
        // PS a5df8274 data/mods/champions/scripts.ts:24-28 never reads
        // set.ivs (and team-validator.ts:1166-1168 requires them all 31), so
        // an IV 0 export has the same stats as IV 31. Golden loader values.
        for ivs in ["0", "31"] {
            let line = format!("IVs: {ivs} HP / {ivs} Atk / {ivs} Def / {ivs} SpA / {ivs} SpD / {ivs} Spe\n- Tackle");
            let team = build_engine_team(&RILLA_SP.replace("- Tackle", &line), true).unwrap();
            assert_eq!(stats(&team[0]), [176, 194, 111, 72, 90, 137], "IVs {ivs}");
            assert_eq!(team[0].pp[0], 20, "IVs {ivs}: Champions Tackle PP");
            assert_eq!(team[0].level, 50);
        }
    }

    #[test]
    fn standard_format_keeps_supplied_ivs() {
        // The same export read as ordinary gen 9 EVs with IV 0 (golden
        // loader's standard control), with +3 PP Ups.
        let text = RILLA_SP.replace("- Tackle", "IVs: 0 HP / 0 Atk / 0 Def / 0 SpA / 0 SpD / 0 Spe\n- Tackle");
        let team = build_engine_team(&text, false).unwrap();
        assert_eq!(stats(&team[0]), [160, 147, 95, 58, 75, 94]);
        assert_eq!(team[0].pp[0], 56);
    }

    #[test]
    fn standard_format_evs_pass_through_unchanged() {
        let text = "Rillaboom\nAbility: Grassy Surge\nLevel: 50\nEVs: 4 HP / 252 Atk / 33 Spe\nAdamant Nature\n- Tackle";
        let team = build_engine_team(text, false).unwrap();
        let control = TeamBuilder::from_showdown_text_in(text, false).unwrap();
        assert_eq!(stats(&team[0]), stats(&control[0]));
    }

    #[test]
    fn champions_stat_points_above_32_are_rejected() {
        // PS a5df8274 sim/team-validator.ts:1313-1318: more than 32 Stat
        // Points in a stat is invalid. 33 used to wrap to 4 EVs (8*33-4 = 260).
        for sp in [33u16, 255] {
            let text = RILLA_SP.replace("32 Spe", &format!("{sp} Spe"));
            let err = build_engine_team(&text, true).unwrap_err();
            assert!(err.contains("Rillaboom") && err.contains(&format!("{sp}")) && err.contains("0-32"), "{err}");
        }
    }

    #[test]
    fn invalid_stat_points_reach_replay_callers() {
        let bad = RILLA_SP.replace("32 Spe", "33 Spe");
        let battle = PsBattle {
            format: CHAMPIONS.into(),
            seed: vec![],
            p1team: RILLA_SP.into(),
            p2team: bad.clone(),
            turns: vec![],
        };
        let err = replay(&battle).unwrap_err();
        assert!(err.starts_with("p2 team: ") && err.contains("33"), "{err}");

        let acc: accuracy::AccBattle = serde_json::from_value(serde_json::json!({
            "format": CHAMPIONS, "p1team": bad, "p2team": RILLA_SP, "turns": [],
        }))
        .unwrap();
        let rep = accuracy::replay_keyed(&acc);
        let err = rep.engine_error.expect("team error reported");
        assert!(err.contains("33") && err.contains("0-32"), "{err}");
        assert!(accuracy::turn1_state(&acc).unwrap_err().contains("33"));
        assert!(accuracy::dump_keyed(&acc).contains("33"));
    }
}
