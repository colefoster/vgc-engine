//! pyo3 bindings.
//!
//! Phase 2 PR-1: exposes real Battle with team loading + switches.
//! Damage/abilities/items still stubs.
//!
//!   import vgc_engine
//!   b = vgc_engine.Battle.from_teams(p1_json, p2_json, format="doubles")
//!   choices = b.legal_choices(side=0, slot=0)
//!   b.step_pass()           # both sides pass — turn ticks
//!
//!   # Fast damage calc (mirrors the `vgc calc` CLI):
//!   r = vgc_engine.calc("chomp", "lando", "eq")
//!   r["min"], r["max"], r["multi_hit"]["label"]

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList};
use vgc_engine_core as core;

mod stream;

/// Stable lowercase slug for a weather state.
fn weather_slug(w: core::Weather) -> &'static str {
    match w {
        core::Weather::None => "none",
        core::Weather::Rain => "rain",
        core::Weather::Sun => "sun",
        core::Weather::Sand => "sand",
        core::Weather::Snow => "snow",
        core::Weather::DeltaStream => "deltastream",
    }
}

/// Stable lowercase slug for a terrain state.
fn terrain_slug(t: core::Terrain) -> &'static str {
    match t {
        core::Terrain::None => "none",
        core::Terrain::Electric => "electric",
        core::Terrain::Grassy => "grassy",
        core::Terrain::Psychic => "psychic",
        core::Terrain::Misty => "misty",
    }
}

/// Stable lowercase slug for a persistent status condition.
fn status_slug(s: core::Status) -> &'static str {
    match s {
        core::Status::None => "none",
        core::Status::Sleep => "sleep",
        core::Status::Freeze => "freeze",
        core::Status::Paralysis => "paralysis",
        core::Status::Burn => "burn",
        core::Status::Poison => "poison",
        core::Status::Toxic => "toxic",
    }
}

/// Lowercase type slug for a 0..=17 type code (`data::TYPE_NAMES`).
fn type_slug(code: u8) -> String {
    core::data::TYPE_NAMES
        .get(code as usize)
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Build the per-mon observation dict for an active Pokémon.
fn observe_active_mon<'py>(
    py: Python<'py>,
    m: &core::Pokemon,
    slot: usize,
    side_tera_used: bool,
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("slot", slot)?;
    d.set_item("species", m.species().slug)?;
    d.set_item("fainted", m.fainted)?;
    d.set_item("hp", m.current_hp)?;
    d.set_item("max_hp", m.stats.hp)?;
    d.set_item("status", status_slug(m.status))?;
    // Single counter for the active status: Toxic stage or sleep turns; 0 otherwise.
    let status_counter: u8 = match m.status {
        core::Status::Toxic => m.toxic_counter(),
        core::Status::Sleep => m.sleep_turns(),
        _ => 0,
    };
    d.set_item("status_counter", status_counter)?;

    // boosts[7] order in core: [atk, def, spa, spd, spe, acc, eva].
    let boosts = PyDict::new(py);
    boosts.set_item("atk", m.boosts[0])?;
    boosts.set_item("def", m.boosts[1])?;
    boosts.set_item("spa", m.boosts[2])?;
    boosts.set_item("spd", m.boosts[3])?;
    boosts.set_item("spe", m.boosts[4])?;
    boosts.set_item("acc", m.boosts[5])?;
    boosts.set_item("eva", m.boosts[6])?;
    d.set_item("boosts", boosts)?;

    // Live (post-Tera / type_override) types.
    let (types, n_types) = m.effective_types();
    let types_list = PyList::empty(py);
    for &code in types.iter().take(n_types as usize) {
        types_list.append(type_slug(code))?;
    }
    d.set_item("types", types_list)?;

    // Effective ability ("" if suppressed) and item (None if suppressed / itemless).
    d.set_item("ability", m.effective_ability_slug())?;
    let item_id = m.effective_item_id();
    let item: Option<&'static str> = if item_id == u16::MAX {
        None
    } else {
        core::data::ITEMS.get(item_id as usize).map(|i| i.slug)
    };
    d.set_item("item", item)?;
    d.set_item("tera_used", side_tera_used)?;
    d.set_item("is_terastallized", m.terastallized)?;

    // Move slots: skip empty (u16::MAX) slots. max_pp is the PP-maxed cap the
    // engine builds with (boosted_max_pp, or champions_max_pp in a Champions
    // battle), matching the starting PP.
    let moves_list = PyList::empty(py);
    for i in 0..4 {
        let mid = m.moves[i];
        if mid == u16::MAX {
            continue;
        }
        let md = PyDict::new(py);
        md.set_item("id", core::data::MOVES[mid as usize].slug)?;
        md.set_item("pp", m.pp[i])?;
        md.set_item("max_pp", m.max_pp(i))?;
        moves_list.append(md)?;
    }
    d.set_item("moves", moves_list)?;

    // Volatiles the engine actually models (turn-counters in turns, flags in bool).
    let vol = PyDict::new(py);
    vol.set_item("substitute_hp", m.substitute_hp())?;
    vol.set_item("taunt", m.taunt_turns())?;
    vol.set_item("encore", m.encore_turns())?;
    vol.set_item("disable", m.disable_turns())?;
    vol.set_item("confusion", m.confusion_turns())?;
    vol.set_item("throat_chop", m.throat_chop_turns())?;
    vol.set_item("heal_block", m.heal_block_turns())?;
    vol.set_item("perish", m.perish_turns())?;
    vol.set_item("leech_seed", m.has_leech_seed())?;
    vol.set_item("salt_cure", m.has_salt_cure())?;
    vol.set_item("protect", m.is_protected_this_turn())?;
    d.set_item("volatiles", vol)?;

    Ok(d)
}

/// Build the lightweight bench-mon dict (enough for switch decisions).
fn observe_bench_mon<'py>(
    py: Python<'py>,
    team_index: usize,
    m: &core::Pokemon,
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("team_index", team_index)?;
    d.set_item("species", m.species().slug)?;
    d.set_item("hp", m.current_hp)?;
    d.set_item("max_hp", m.stats.hp)?;
    d.set_item("status", status_slug(m.status))?;
    d.set_item("fainted", m.fainted)?;
    Ok(d)
}

/// Build the full per-side observation dict.
fn observe_side<'py>(
    py: Python<'py>,
    battle: &core::Battle,
    s: core::SideRef,
) -> PyResult<Bound<'py, PyDict>> {
    let side = battle.side(s);
    let c = &side.conditions;
    let n_active = battle.format().active_count();

    let d = PyDict::new(py);
    d.set_item("side", s as u8)?;

    let conditions = PyDict::new(py);
    conditions.set_item("reflect", c.reflect_turns)?;
    conditions.set_item("light_screen", c.light_screen_turns)?;
    conditions.set_item("aurora_veil", c.aurora_veil_turns)?;
    conditions.set_item("tailwind", c.tailwind_turns)?;
    conditions.set_item("safeguard", c.safeguard_turns)?;
    conditions.set_item("mist", c.mist_turns)?;
    // Stealth Rock / Sticky Web are binary; Spikes / Toxic Spikes are layer counts.
    conditions.set_item("stealth_rock", c.stealth_rock)?;
    conditions.set_item("spikes", c.spikes_layers)?;
    conditions.set_item("toxic_spikes", c.toxic_spikes_layers)?;
    conditions.set_item("sticky_web", c.sticky_web)?;
    conditions.set_item("wish_pending", battle.has_wish_pending(s))?;
    conditions.set_item("future_pending", battle.has_future_pending(s))?;
    d.set_item("conditions", conditions)?;

    // Active slots — present occupants only.
    let active = PyList::empty(py);
    let mut active_idxs: Vec<u8> = Vec::new();
    for slot in 0..n_active {
        if let Some(m) = side.active_mon(slot) {
            active.append(observe_active_mon(py, m, slot, c.tera_used)?)?;
        }
        let idx = side.active[slot];
        if idx != u8::MAX {
            active_idxs.push(idx);
        }
    }
    d.set_item("active", active)?;

    // Bench — every team member not currently in an active slot.
    let bench = PyList::empty(py);
    for (i, m) in side.team.iter().enumerate() {
        if active_idxs.contains(&(i as u8)) {
            continue;
        }
        bench.append(observe_bench_mon(py, i, m)?)?;
    }
    d.set_item("bench", bench)?;

    // Force-switch hint: an active slot is empty while the side is still alive.
    let must_act =
        (0..n_active).any(|slot| side.active[slot] == u8::MAX) && !side.is_defeated();
    d.set_item("must_act", must_act)?;

    Ok(d)
}

/// Build the full observation dict for a battle. Shared by
/// `PyBattle::observe` and the batched leaf bridge in `solve_endgame`, so
/// the Python value function sees exactly the same schema whether it's
/// inspecting a live battle or scoring a search-frontier leaf.
fn build_observation<'py>(
    py: Python<'py>,
    b: &core::Battle,
) -> PyResult<Bound<'py, PyDict>> {
    let root = PyDict::new(py);
    root.set_item("turn", b.turn())?;
    root.set_item(
        "format",
        match b.format() {
            core::Format::Singles => "singles",
            core::Format::Doubles => "doubles",
        },
    )?;

    let weather = PyDict::new(py);
    weather.set_item("kind", weather_slug(b.weather))?;
    weather.set_item("turns", b.weather_turns)?;
    root.set_item("weather", weather)?;

    let terrain = PyDict::new(py);
    terrain.set_item("kind", terrain_slug(b.terrain))?;
    terrain.set_item("turns", b.terrain_turns)?;
    root.set_item("terrain", terrain)?;

    let field = PyDict::new(py);
    field.set_item("trick_room", b.trick_room_turns)?;
    field.set_item("gravity", b.gravity_turns)?;
    field.set_item("magic_room", b.magic_room_turns)?;
    field.set_item("wonder_room", b.wonder_room_turns)?;
    root.set_item("field", field)?;

    let sides = PyList::empty(py);
    sides.append(observe_side(py, b, core::SideRef::P1)?)?;
    sides.append(observe_side(py, b, core::SideRef::P2)?)?;
    root.set_item("sides", sides)?;

    Ok(root)
}

fn map_team_err(e: core::TeamLoadError) -> PyErr {
    PyValueError::new_err(format!("{e}"))
}

/// (kind, actor_slot, move_slot_or_team_index, target_side, target_slot).
/// `-1` for unused fields.
type LegalChoice = (String, u8, u8, i8, i8);

/// Map a `StepResult` to the wire-level string the Python layer expects.
fn step_result_str(r: core::StepResult) -> &'static str {
    match r {
        core::StepResult::Continue => "continue",
        core::StepResult::Ended { winner: Some(core::SideRef::P1) } => "p1_win",
        core::StepResult::Ended { winner: Some(core::SideRef::P2) } => "p2_win",
        core::StepResult::Ended { winner: None } => "tie",
    }
}

/// Decode `(target_side, target_slot)` (as emitted by `legal_choices`)
/// back into an optional `Target`. A negative side or slot = no target.
fn target_from(target_side: i8, target_slot: i8) -> Option<core::Target> {
    if target_side < 0 || target_slot < 0 {
        return None;
    }
    let side = if target_side == 0 { core::SideRef::P1 } else { core::SideRef::P2 };
    Some(core::Target { side, slot: target_slot as u8 })
}

/// Convert one `legal_choices`-shaped tuple back into a core `Choice`,
/// so a caller can round-trip: read a legal choice → pass it to `step_move`.
fn choice_from_tuple(c: &LegalChoice) -> PyResult<core::Choice> {
    let (kind, actor_slot, arg, ts, tl) = (c.0.as_str(), c.1, c.2, c.3, c.4);
    Ok(match kind {
        "move" => core::Choice::Move { actor_slot, move_slot: arg, target: target_from(ts, tl) },
        "tera" => {
            core::Choice::Terastallize { actor_slot, move_slot: arg, target: target_from(ts, tl) }
        }
        "mega" => {
            core::Choice::MegaEvolve { actor_slot, move_slot: arg, target: target_from(ts, tl) }
        }
        "switch" => core::Choice::Switch { actor_slot, team_index: arg },
        "pass" => core::Choice::Pass { actor_slot },
        "recharge" => core::Choice::Move { actor_slot, move_slot: core::RECHARGE_MOVE_SLOT, target: None },
        other => return Err(PyValueError::new_err(format!("unknown choice kind: {other}"))),
    })
}

#[pyclass(name = "Battle")]
pub struct PyBattle {
    inner: core::Battle,
    /// A PS choice/request session (`ps_session=True`); `inner` mirrors its
    /// committed battle.
    session: Option<Box<core::ps_session::PsSession>>,
    /// `position_from_replay`'s provenance report (JSON).
    report: Option<String>,
}

/// `0` / `1` / `"p1"` / `"p2"` -> side.
fn parse_side(side: &Bound<'_, PyAny>) -> PyResult<core::SideRef> {
    if let Ok(i) = side.extract::<u8>() {
        return match i {
            0 => Ok(core::SideRef::P1),
            1 => Ok(core::SideRef::P2),
            _ => Err(PyValueError::new_err("side must be 0, 1, \"p1\" or \"p2\"")),
        };
    }
    match side.extract::<String>()?.as_str() {
        "p1" => Ok(core::SideRef::P1),
        "p2" => Ok(core::SideRef::P2),
        _ => Err(PyValueError::new_err("side must be 0, 1, \"p1\" or \"p2\"")),
    }
}

/// A stream name: a side, `"spectator"` or `"omniscient"`.
fn parse_view(v: &Bound<'_, PyAny>) -> PyResult<core::ProtocolView> {
    if let Ok(s) = parse_side(v) {
        return Ok(if s == core::SideRef::P1 { core::ProtocolView::P1 } else { core::ProtocolView::P2 });
    }
    let name: String = v.extract()?;
    core::ProtocolView::parse(&name)
        .ok_or_else(|| PyValueError::new_err(format!("unknown stream: {name} (p1 | p2 | spectator | omniscient)")))
}

impl PyBattle {
    fn session_ref(&self) -> PyResult<&core::ps_session::PsSession> {
        self.session.as_deref().ok_or_else(|| PyValueError::new_err("needs Battle.from_teams(..., ps_session=True)"))
    }

    fn no_session(&self, what: &str) -> PyResult<()> {
        if self.session.is_some() {
            return Err(PyValueError::new_err(format!("{what} is unavailable on a ps_session battle; use choose()")));
        }
        Ok(())
    }
}

impl PyBattle {
    /// Attach a prefix to a position and open its PS session (the shared
    /// tail of `from_position` and `position_from_replay`).
    #[allow(clippy::too_many_arguments)]
    fn open_position(
        mut inner: core::Battle,
        json_format: Option<String>,
        ps_seed: Option<&str>,
        prefix: core::ps_position::Prefix,
        reveals: Option<&Bound<'_, PyAny>>,
        switch_in_effects: bool,
        protocol: &str,
        format: Option<&str>,
        player_names: Option<(String, String)>,
    ) -> PyResult<Self> {
        inner.rehydrate_caches();
        match ps_seed {
            None => {}
            #[cfg(feature = "ps-rng")]
            Some(s) => inner.set_rng(core::Rng::ps(s).map_err(|e| PyValueError::new_err(e.to_string()))?),
            #[cfg(not(feature = "ps-rng"))]
            Some(_) => return Err(PyValueError::new_err("ps_seed needs vgc-engine built with the ps-rng feature")),
        }
        let mode = core::ProtocolMode::parse(protocol)
            .ok_or_else(|| PyValueError::new_err(format!("unknown protocol mode: {protocol} (ps | compact)")))?;
        let raw = core::ps_position::prefix_raw_lines(&prefix).map_err(PyValueError::new_err)?;
        let mut opts = core::ProtocolOptions::new(mode);
        let from_prefix = core::ps_position::prefix_player_names(&raw);
        let names = match player_names {
            Some((a, b)) => [a, b],
            None => [
                from_prefix[0].clone().unwrap_or_else(|| "Player 1".into()),
                from_prefix[1].clone().unwrap_or_else(|| "Player 2".into()),
            ],
        };
        opts.player_names = names;
        let fid = match format.map(str::to_string).or(json_format) {
            Some(f) => f.to_ascii_lowercase(),
            None => core::ps_position::default_format_id(&inner).to_string(),
        };
        let support_cancel = core::ps_formats::lookup(&fid).map(|f| f.support_cancel).unwrap_or(true);
        inner.attach_position_log(&opts, &fid, raw, switch_in_effects).map_err(PyValueError::new_err)?;
        let mut session = core::ps_session::PsSession::from_battle(inner);
        session.set_support_cancel(support_cancel);
        if let Some(r) = reveals.filter(|r| !r.is_none()) {
            let d = r.downcast::<PyDict>().map_err(|_| PyValueError::new_err("reveals is a dict {\"p1\": {...}, \"p2\": {...}}"))?;
            for (k, v) in d.iter() {
                let side = parse_side(&k)?;
                let per = v.downcast::<PyDict>().map_err(|_| PyValueError::new_err("reveals[side] is a dict {opponent team index: {...}}"))?;
                let n_opp = session.battle().side(side.opposing()).team.len();
                let mut list = Vec::new();
                for (idx, info) in per.iter() {
                    let i: usize = match idx.extract::<usize>() {
                        Ok(i) => i,
                        Err(_) => idx.extract::<String>()?.trim().parse().map_err(|_| PyValueError::new_err("reveals keys are opponent team indices"))?,
                    };
                    if i >= n_opp {
                        return Err(PyValueError::new_err(format!("reveals: opponent team index {i} out of range (team of {n_opp})")));
                    }
                    let info = info.downcast::<PyDict>().map_err(|_| PyValueError::new_err("a reveal is a dict {species, moves, item, ability, tera}"))?;
                    let get_s = |k: &str| -> PyResult<Option<String>> {
                        match info.get_item(k)? {
                            Some(v) if !v.is_none() => Ok(Some(v.extract()?)),
                            _ => Ok(None),
                        }
                    };
                    for key in info.keys() {
                        let key: String = key.extract()?;
                        if !matches!(key.as_str(), "species" | "moves" | "item" | "ability" | "tera") {
                            return Err(PyValueError::new_err(format!("reveal key {key:?} (species, moves, item, ability, tera)")));
                        }
                    }
                    let moves: Vec<String> = match info.get_item("moves")? {
                        Some(v) if !v.is_none() => v.extract()?,
                        _ => Vec::new(),
                    };
                    list.push((i, core::ps_observe::Reveal {
                        species: get_s("species")?,
                        moves,
                        item: get_s("item")?,
                        ability: get_s("ability")?,
                        tera: get_s("tera")?,
                    }));
                }
                list.sort_by_key(|(i, _)| *i);
                session.set_reveals(side, list);
            }
        }
        Ok(Self { inner: session.battle().clone_with_log(), session: Some(Box::new(session)), report: None })
    }
}

/// A `prefix` argument: `None`, `{"p1": [...], "p2": [...]}` or a raw line list.
fn prefix_value(prefix: Option<&Bound<'_, PyAny>>) -> PyResult<core::ps_position::Prefix> {
    Ok(match prefix {
        None => core::ps_position::Prefix::None,
        Some(p) if p.is_none() => core::ps_position::Prefix::None,
        Some(p) => {
            if let Ok(d) = p.downcast::<PyDict>() {
                let get = |k: &str| -> PyResult<Vec<String>> {
                    match d.get_item(k)? {
                        Some(v) if !v.is_none() => v.extract(),
                        _ => Ok(Vec::new()),
                    }
                };
                for k in d.keys() {
                    let k: String = k.extract()?;
                    if k != "p1" && k != "p2" {
                        return Err(PyValueError::new_err(format!("prefix keys are \"p1\" and \"p2\", got {k:?}")));
                    }
                }
                core::ps_position::Prefix::PerSide([get("p1")?, get("p2")?])
            } else {
                core::ps_position::Prefix::Raw(p.extract()?)
            }
        }
    })
}

#[pymethods]
impl PyBattle {
    /// Build a battle from two JSON team specs.
    #[staticmethod]
    ///
    /// `ps_seed` (e.g. `"sodium,<hex>"` or `"1,2,3,4"`) runs the battle on
    /// Pokémon Showdown's own PRNG with PS draw order (`ps-rng` feature; see
    /// docs/accuracy/ps-rng.md). It overrides `seed`; without the feature it
    /// raises ValueError.
    ///
    /// `format` is `"doubles"`, `"singles"` or a PS format id. Champions
    /// rules and move data (PS `data/mods/champions`: paralysis 1/8, Iron
    /// Head 20% flinch, the base-power rebalances, ...) follow the format:
    /// any `gen9champions*` id (or `regmb` / `regmc`) is Champions, any other
    /// PS id (`gen9vgc2025regh`, `gen9doublescustomgame`) is standard gen 9.
    /// The bare `"doubles"` / `"singles"` keep the engine's target format,
    /// Champions. `champions=True/False` overrides the format either way.
    ///
    /// `protocol` (`"ps"` or `"compact"`) keeps a Pokémon Showdown battle
    /// log, read with `protocol_log()` (docs/protocol.md); `None` (the
    /// default) keeps none and costs nothing. `player_names` sets the
    /// `|player|` / `|win|` names (default "Player 1" / "Player 2").
    ///
    /// `ps_session=True` plays the battle the way Pokémon Showdown's
    /// BattleStream serves its players (implies `protocol="ps"`): read a
    /// side's `request(side)` / `player_stream(side)`, answer with
    /// `choose(side, "move 1 2, switch 3")`. The battle starts at team
    /// preview when the format has one. `step_*` are unavailable then.
    ///
    /// `ally_targets=True` makes `legal_choices` also offer the doubles
    /// partner as the target of `normal` / `any` moves (PS `move N -1/-2`).
    /// Default off: turning it on changes the action space. Also a settable
    /// property; `clone()` keeps it, `to_json` / `to_bytes` snapshots don't.
    #[pyo3(signature = (p1_team_json, p2_team_json, format = "doubles", seed = 0, move_pp_json = None, tera_allowed = true, decision_phases = false, ps_seed = None, champions = None, protocol = None, player_names = None, ps_session = false, ally_targets = false))]
    #[allow(clippy::too_many_arguments)]
    fn from_teams(
        p1_team_json: &str,
        p2_team_json: &str,
        format: &str,
        seed: u64,
        move_pp_json: Option<&str>,
        tera_allowed: bool,
        decision_phases: bool,
        ps_seed: Option<&str>,
        champions: Option<bool>,
        protocol: Option<&str>,
        player_names: Option<(String, String)>,
        ps_session: bool,
        ally_targets: bool,
    ) -> PyResult<Self> {
        let protocol = match (protocol, ps_session) {
            (None, true) => Some("ps"),
            (p, _) => p,
        };
        let id = format.to_ascii_lowercase();
        let (fmt, format_champions) = match id.as_str() {
            "singles" => (core::Format::Singles, true),
            "doubles" => (core::Format::Doubles, true),
            other if other.starts_with("gen") || core::format_rules::rules_for(other).is_some() => {
                let doubles = other.contains("doubles") || other.contains("vgc") || core::format_rules::rules_for(other).is_some();
                let fmt = if doubles { core::Format::Doubles } else { core::Format::Singles };
                (fmt, core::format_rules::is_champions_format(other))
            }
            other => return Err(PyValueError::new_err(format!("unknown format: {other}"))),
        };
        let champions = champions.unwrap_or(format_champions);
        let mut p1 = core::TeamBuilder::from_json_in(p1_team_json, champions).map_err(map_team_err)?;
        let mut p2 = core::TeamBuilder::from_json_in(p2_team_json, champions).map_err(map_team_err)?;
        if let Some(json) = move_pp_json {
            let pp: std::collections::HashMap<String, u8> = serde_json::from_str(json)
                .map_err(|e| PyValueError::new_err(e.to_string()))?;
            core::TeamBuilder::apply_pp_overlay(&mut p1, &pp).map_err(map_team_err)?;
            core::TeamBuilder::apply_pp_overlay(&mut p2, &pp).map_err(map_team_err)?;
        }
        let cfg = core::BattleConfig { format: fmt, seed };
        let proto = match protocol {
            None => None,
            Some(m) => {
                let mode = core::ProtocolMode::parse(m)
                    .ok_or_else(|| PyValueError::new_err(format!("unknown protocol mode: {m} (ps | compact)")))?;
                let mut opts = core::ProtocolOptions::new(mode);
                if let Some((a, b)) = player_names {
                    opts.player_names = [a, b];
                }
                Some(opts)
            }
        };
        let keep = ps_session.then(|| (cfg.clone(), p1.clone(), p2.clone()));
        let mut inner = match ps_seed {
            None => match &proto {
                None => core::Battle::new(cfg, p1, p2),
                Some(opts) => core::Battle::with_protocol(cfg, core::Rng::new(seed), p1, p2, opts, &id, None),
            },
            #[cfg(feature = "ps-rng")]
            Some(s) => {
                let rng = core::Rng::ps(s).map_err(|e| PyValueError::new_err(e.to_string()))?;
                match &proto {
                    None => core::Battle::with_rng(cfg, rng, p1, p2),
                    Some(opts) => core::Battle::with_protocol(cfg, rng, p1, p2, opts, &id, None),
                }
            }
            #[cfg(not(feature = "ps-rng"))]
            Some(_) => {
                return Err(PyValueError::new_err(
                    "ps_seed needs vgc-engine built with the ps-rng feature",
                ))
            }
        };
        inner.decision_phases = decision_phases;
        inner.champions = champions;
        inner.champions_mb = champions && core::format_rules::is_champions_mb_format(&id);
        inner.apply_champions_mb_pp();
        inner.ally_targets = ally_targets;
        if !tera_allowed {
            inner.p1.conditions.tera_used = true;
            inner.p2.conditions.tera_used = true;
        }
        if !ps_session {
            return Ok(Self { inner, session: None, report: None });
        }
        // The session rebuilds the battle from the team-preview picks: same
        // seed, same construction, so the preamble it already showed holds.
        let opts = proto.expect("ps_session implies a protocol");
        let (cfg, p1, p2) = keep.expect("kept for the session");
        let ps_seed_owned = ps_seed.map(str::to_string);
        let make_rng = move || -> core::Rng {
            match ps_seed_owned.as_deref() {
                #[cfg(feature = "ps-rng")]
                Some(s) => core::Rng::ps(s).expect("ps_seed validated above"),
                _ => core::Rng::new(seed),
            }
        };
        let builder = move |picks: Option<&[Vec<u8>; 2]>| {
            let mut b = core::Battle::with_protocol(cfg.clone(), make_rng(), p1.clone(), p2.clone(), &opts, &id, picks);
            b.decision_phases = true;
            b.champions = champions;
            b.ally_targets = ally_targets;
            if !tera_allowed {
                b.p1.conditions.tera_used = true;
                b.p2.conditions.tera_used = true;
            }
            b
        };
        let session = core::ps_session::PsSession::new(Box::new(builder));
        Ok(Self { inner: session.battle().clone_with_log(), session: Some(Box::new(session)), report: None })
    }

    /// Start a PS session from a mid-game position (docs/protocol.md, "Start
    /// from a mid-game position").
    ///
    /// `battle_json` is a `to_json()` snapshot or `position_from_board(...)`
    /// output (a str or a dict). `request(side)`, `choose(side, ...)`,
    /// `player_stream(side)` and `observe(side)` then work from the position:
    /// the next `|turn|` is the JSON's `turn + 1` (a move request), or the
    /// faint-replacement request when an active has fainted.
    ///
    /// `ps_seed` replaces the battle's PRNG with PS's, seeded as
    /// `from_teams(ps_seed=...)` would be (`ps-rng` builds); without it the
    /// battle keeps the snapshot's PRNG state.
    ///
    /// `prefix` is the history each player has seen: `{"p1": [lines], "p2":
    /// [lines]}` (player streams; `|request|` / `|error|` lines are dropped)
    /// or one list of raw log lines with `|split|pN` blocks. It is the head of
    /// every stream, verbatim, as one `update`; the stop's `|request|` follows.
    /// Without a prefix the engine writes a short header (preamble, preview,
    /// the actives' `|switch|`es, boosts, field, `|turn|N`).
    ///
    /// `reveals` adds what a player knows about opponent mons beyond its
    /// stream: `{"p1": {"<opponent team index>": {"species", "moves", "item",
    /// "ability", "tera"}}, "p2": {...}}`. It changes `observe(side)` only,
    /// never a request.
    ///
    /// `switch_in_effects=True` runs the actives' switch-in abilities and
    /// items (Intimidate, weather / terrain setters, Booster Energy) as at
    /// battle start; by default the position is already on the field.
    ///
    /// `format` (a PS format id) picks the preamble and the HP display;
    /// default: the JSON's `format_id` (set by `position_from_board`), else
    /// Champions Reg M-C / gen 9 VGC. `player_names` default to the
    /// prefix's `|player|` names, else "Player 1" / "Player 2".
    ///
    /// `ally_targets` sets the opt-in flag (see `from_teams`; JSON
    /// snapshots don't carry it). Default off.
    #[staticmethod]
    #[pyo3(signature = (battle_json, ps_seed = None, prefix = None, reveals = None, switch_in_effects = false, protocol = "ps", format = None, player_names = None, ally_targets = false))]
    #[allow(clippy::too_many_arguments)]
    fn from_position(
        py: Python<'_>,
        battle_json: &Bound<'_, PyAny>,
        ps_seed: Option<&str>,
        prefix: Option<&Bound<'_, PyAny>>,
        reveals: Option<&Bound<'_, PyAny>>,
        switch_in_effects: bool,
        protocol: &str,
        format: Option<&str>,
        player_names: Option<(String, String)>,
        ally_targets: bool,
    ) -> PyResult<Self> {
        let text: String = match battle_json.extract::<String>() {
            Ok(s) => s,
            Err(_) => py.import("json")?.call_method1("dumps", (battle_json,))?.extract()?,
        };
        let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| PyValueError::new_err(format!("battle_json: {e}")))?;
        let json_format = value.get("format_id").and_then(|v| v.as_str()).map(str::to_string);
        let mut inner: core::Battle = serde_json::from_value(value).map_err(|e| PyValueError::new_err(format!("battle_json: {e}")))?;
        inner.ally_targets = ally_targets;
        Self::open_position(inner, json_format, ps_seed, prefix_value(prefix)?, reveals, switch_in_effects, protocol, format, player_names)
    }

    /// `position_from_replay`'s report: per side and mon, every field's
    /// value and provenance (`exact` / `inferred` / `prior` / `default`, with
    /// the prior's probability `p`), `active_prior_fields` per active slot
    /// (`"p1a"`, ...), and the counts `n_prior_fields` / `n_fields`. `None`
    /// for a battle built otherwise.
    fn reconstruction_report(&self, py: Python<'_>) -> PyResult<Option<PyObject>> {
        match &self.report {
            None => Ok(None),
            Some(r) => Ok(Some(py.import("json")?.call_method1("loads", (r,))?.unbind())),
        }
    }

    /// Side `side`'s current Pokémon Showdown `|request|` JSON (byte-identical
    /// to PS's), or `None` when it has nothing to choose (a `wait` request,
    /// a choice already accepted, or the battle is over). Needs
    /// `ps_session=True`.
    fn request(&self, side: &Bound<'_, PyAny>) -> PyResult<Option<String>> {
        let s = parse_side(side)?;
        Ok(self.session_ref()?.request(s))
    }

    /// Answer `side`'s request in PS choice syntax (`"move 1 2, move 3"`,
    /// `"switch 3"`, `"team 1234"`, `"pass"`, `"move 2 terastallize"`,
    /// `"move 1 mega"`, `"default"`). Returns `None` when accepted, else
    /// PS's exact `|error|[Invalid choice] ...` line(s) (also written to the
    /// side's stream). When both sides have answered, the battle advances
    /// to the next request.
    fn choose(&mut self, side: &Bound<'_, PyAny>, choice: &str) -> PyResult<Option<String>> {
        let s = parse_side(side)?;
        let sess = self.session.as_mut().ok_or_else(|| PyValueError::new_err("choose needs Battle.from_teams(..., ps_session=True)"))?;
        let r = sess.choose(s, choice);
        self.inner = sess.battle().clone_with_log();
        Ok(r.err().map(|e| e.join("\n")))
    }

    /// Lines of a stream as PS's `getPlayerStreams` delivers them, from
    /// line `since` on: `"p1"` / `"p2"` (that player's view, its
    /// `|request|`s and `|error|`s included), `"spectator"` or
    /// `"omniscient"`. Needs `ps_session=True`.
    #[pyo3(signature = (side, since = 0))]
    fn player_stream(&self, side: &Bound<'_, PyAny>, since: usize) -> PyResult<Vec<String>> {
        let v = parse_view(side)?;
        let lines: Vec<String> = self.session_ref()?.stream(v).iter().flat_map(|c| c.split('\n').map(str::to_string)).collect();
        Ok(lines.into_iter().skip(since).collect())
    }

    /// The same stream as whole chunks (one per PS `update` / `sideupdate`).
    #[pyo3(signature = (side, since = 0))]
    fn player_chunks(&self, side: &Bound<'_, PyAny>, since: usize) -> PyResult<Vec<String>> {
        let v = parse_view(side)?;
        Ok(self.session_ref()?.stream(v).iter().skip(since).cloned().collect())
    }

    /// PS `>forcetie`: end the battle in a tie (a turn-limit cutoff).
    fn force_tie(&mut self) -> PyResult<()> {
        let sess = self.session.as_mut().ok_or_else(|| PyValueError::new_err("force_tie needs ps_session=True"))?;
        sess.force_tie();
        self.inner = sess.battle().clone_with_log();
        Ok(())
    }

    /// True once the battle has ended.
    #[getter]
    fn ended(&self) -> bool {
        match &self.session {
            Some(s) => s.is_ended(),
            None => self.inner.winner().is_some(),
        }
    }

    fn needs_replacements(&self) -> bool { self.inner.needs_replacements() }

    /// The Showdown protocol log as seen by `view`: `"omniscient"` (every
    /// `|split|` pair whole, as PS's own log), `"spectator"` (public
    /// halves), `"p1"` or `"p2"` (that side's secret halves). `None` when
    /// the battle was built without `protocol=`.
    #[pyo3(signature = (view = "omniscient"))]
    fn protocol_log(&self, view: &str) -> PyResult<Option<Vec<String>>> {
        let v = core::ProtocolView::parse(view)
            .ok_or_else(|| PyValueError::new_err(format!("unknown view: {view} (omniscient | spectator | p1 | p2)")))?;
        Ok(self.inner.protocol_view(v))
    }

    #[getter]
    fn turn(&self) -> u32 {
        self.inner.turn()
    }

    /// True when the battle runs Pokémon Champions rules and move data.
    #[getter]
    fn champions(&self) -> bool {
        self.inner.champions
    }

    /// Opt-in: `legal_choices` also offers the doubles partner as the
    /// target of `normal` / `any` moves (PS `move N -1/-2`). Default off;
    /// turning it on changes the action space. `clone()` keeps it;
    /// `to_json` / `to_bytes` snapshots don't.
    #[getter]
    fn ally_targets(&self) -> bool {
        self.inner.ally_targets
    }

    #[setter]
    fn set_ally_targets(&mut self, on: bool) {
        self.inner.ally_targets = on;
        if let Some(sess) = self.session.as_mut() {
            sess.set_ally_targets(on);
        }
    }

    #[getter]
    fn seed(&self) -> u64 {
        self.inner.seed()
    }

    /// Current Showdown PRNG state as a PS seed string (`None` unless the
    /// battle was built with `ps_seed`). Feeding it back as `ps_seed`
    /// resumes the same stream.
    #[getter]
    fn ps_seed(&mut self) -> Option<String> {
        #[cfg(feature = "ps-rng")]
        {
            self.inner.rng_mut().ps_mut().map(|p| p.seed_string())
        }
        #[cfg(not(feature = "ps-rng"))]
        {
            None
        }
    }

    #[getter]
    fn format(&self) -> &'static str {
        match self.inner.format() {
            core::Format::Singles => "singles",
            core::Format::Doubles => "doubles",
        }
    }

    /// One pass-only step for both sides (debug helper while moves are unwired).
    fn step_pass(&mut self) -> PyResult<&'static str> {
        self.no_session("step_pass")?;
        let n = self.inner.format().active_count() as u8;
        let p1: Vec<core::Choice> =
            (0..n).map(|i| core::Choice::Pass { actor_slot: i }).collect();
        let p2: Vec<core::Choice> =
            (0..n).map(|i| core::Choice::Pass { actor_slot: i }).collect();
        Ok(match self.inner.step(&p1, &p2) {
            core::StepResult::Continue => "continue",
            core::StepResult::Ended { winner } => match winner {
                Some(core::SideRef::P1) => "p1_win",
                Some(core::SideRef::P2) => "p2_win",
                None => "tie",
            },
        })
    }

    /// Switch one active mon on a side; returns step result string.
    fn step_switch(&mut self, side: u8, actor_slot: u8, team_index: u8) -> PyResult<&'static str> {
        self.no_session("step_switch")?;
        let s = match side {
            0 => core::SideRef::P1,
            1 => core::SideRef::P2,
            _ => return Err(PyValueError::new_err("side must be 0 or 1")),
        };
        let switch = core::Choice::Switch { actor_slot, team_index };
        let n = self.inner.format().active_count() as u8;
        let mut p1: Vec<core::Choice> =
            (0..n).map(|i| core::Choice::Pass { actor_slot: i }).collect();
        let mut p2: Vec<core::Choice> =
            (0..n).map(|i| core::Choice::Pass { actor_slot: i }).collect();
        match s {
            core::SideRef::P1 => p1[actor_slot as usize] = switch,
            core::SideRef::P2 => p2[actor_slot as usize] = switch,
        }
        Ok(match self.inner.step(&p1, &p2) {
            core::StepResult::Continue => "continue",
            core::StepResult::Ended { winner: Some(core::SideRef::P1) } => "p1_win",
            core::StepResult::Ended { winner: Some(core::SideRef::P2) } => "p2_win",
            core::StepResult::Ended { winner: None } => "tie",
        })
    }

    /// Execute one full turn from explicit per-side choice lists.
    ///
    /// `p1_choices` / `p2_choices` are lists of the same 5-tuple shape
    /// `legal_choices` returns — `(kind, actor_slot, arg, target_side,
    /// target_slot)` — so a caller round-trips: read legal choices, pick
    /// one per active slot, pass them straight back here. `kind` is one of
    /// `"move"`, `"tera"`, `"mega"`, `"switch"`, `"pass"`, `"recharge"`. Doubles take up
    /// to two choices per side (one per active slot); singles take one.
    /// Returns the step result string (`"continue"` / `"p1_win"` /
    /// `"p2_win"` / `"tie"`). This is the general stepping primitive;
    /// `step_pass` / `step_switch` remain as convenience helpers.
    #[pyo3(signature = (p1_choices, p2_choices))]
    fn step_move(
        &mut self,
        p1_choices: Vec<LegalChoice>,
        p2_choices: Vec<LegalChoice>,
    ) -> PyResult<&'static str> {
        self.no_session("step_move")?;
        let p1: Vec<core::Choice> =
            p1_choices.iter().map(choice_from_tuple).collect::<PyResult<_>>()?;
        let p2: Vec<core::Choice> =
            p2_choices.iter().map(choice_from_tuple).collect::<PyResult<_>>()?;
        Ok(step_result_str(self.inner.step(&p1, &p2)))
    }

    /// Deep-copy the battle into an independent `Battle`. Mutating the
    /// clone (or the original) never affects the other — for MCTS-style
    /// state branching in mimikyu.
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone(), session: None, report: self.report.clone() }
    }

    /// `copy.deepcopy(battle)` support — same as `clone()`. The `_memo`
    /// arg is accepted and ignored (the state has no shared sub-objects
    /// to track).
    #[pyo3(signature = (_memo = None))]
    fn __deepcopy__(&self, _memo: Option<PyObject>) -> Self {
        Self { inner: self.inner.clone(), session: None, report: self.report.clone() }
    }

    /// `copy.copy(battle)` support — `Battle` has no interior sharing, so
    /// a shallow copy is a full independent clone too.
    fn __copy__(&self) -> Self {
        Self { inner: self.inner.clone(), session: None, report: self.report.clone() }
    }

    /// Serialize the full battle state to bincode bytes (compact, fast).
    /// Round-trips via `Battle.from_bytes`.
    fn to_bytes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let bytes = bincode::serialize(&self.inner)
            .map_err(|e| PyValueError::new_err(format!("serialize failed: {e}")))?;
        Ok(PyBytes::new(py, &bytes))
    }

    /// Reconstruct a battle from bincode bytes produced by `to_bytes`.
    /// `ally_targets` sets the opt-in flag (see `from_teams`); snapshots
    /// don't carry it.
    #[staticmethod]
    #[pyo3(signature = (data, ally_targets = false))]
    fn from_bytes(data: &[u8], ally_targets: bool) -> PyResult<Self> {
        let mut inner: core::Battle = bincode::deserialize(data)
            .map_err(|e| PyValueError::new_err(format!("deserialize failed: {e}")))?;
        inner.ally_targets = ally_targets;
        // See `from_json`: recompute the `#[serde(skip)]` derived caches.
        inner.rehydrate_caches();
        Ok(Self { inner, session: None, report: None })
    }

    /// Serialize the full battle state to a JSON string. Slower / larger
    /// than `to_bytes` but human-inspectable; round-trips via `from_json`.
    fn to_json(&self) -> PyResult<String> {
        serde_json::to_string(&self.inner)
            .map_err(|e| PyValueError::new_err(format!("to_json failed: {e}")))
    }

    /// Reconstruct a battle from a JSON string produced by `to_json`.
    /// `ally_targets` sets the opt-in flag (see `from_teams`); snapshots
    /// don't carry it.
    #[staticmethod]
    #[pyo3(signature = (data, ally_targets = false))]
    fn from_json(data: &str, ally_targets: bool) -> PyResult<Self> {
        let mut inner: core::Battle = serde_json::from_str(data)
            .map_err(|e| PyValueError::new_err(format!("from_json failed: {e}")))?;
        inner.ally_targets = ally_targets;
        // `#[serde(skip)]` derived caches (move_locks / can_mega_evolve /
        // cached weather+terrain) come back at their Default after a
        // round-trip; recompute them from canonical state.
        inner.rehydrate_caches();
        Ok(Self { inner, session: None, report: None })
    }

    /// Current HP of the active mon in `(side, slot)`, or `None` if the
    /// slot is empty. Convenience accessor for asserting move effects.
    fn active_hp(&self, side: u8, slot: u8) -> PyResult<Option<u16>> {
        let s = match side {
            0 => core::SideRef::P1,
            1 => core::SideRef::P2,
            _ => return Err(PyValueError::new_err("side must be 0 or 1")),
        };
        Ok(self.inner.side(s).active_mon(slot as usize).map(|m| m.current_hp))
    }

    /// Return a list of (kind, actor_slot, move_slot_or_team_index, target_side, target_slot)
    /// tuples describing legal choices for one slot. Phase 2 wire-level Python API;
    /// will be replaced with a proper Choice object once mechanics land.
    /// A mon that must recharge has exactly `[("recharge", actor_slot, 0, -1, -1)]`
    /// (PS `move 1`); a locked two-turn or Outrage-style move is its one `"move"`.
    fn legal_choices(&self, side: u8, actor_slot: u8) -> PyResult<Vec<LegalChoice>> {
        let s = match side {
            0 => core::SideRef::P1,
            1 => core::SideRef::P2,
            _ => return Err(PyValueError::new_err("side must be 0 or 1")),
        };
        let recharging =
            self.inner.side(s).active_mon(actor_slot as usize).is_some_and(|m| m.must_recharge && m.is_alive());
        Ok(self
            .inner
            .legal_choices(s, actor_slot)
            .into_iter()
            .map(|c| match c {
                core::Choice::Move { actor_slot, move_slot, target: None } if recharging => {
                    ("recharge".to_string(), actor_slot, move_slot, -1, -1)
                }
                core::Choice::Move { actor_slot, move_slot, target } => {
                    let (ts, tl) = target.map_or((-1, -1), |t| {
                        (
                            if t.side == core::SideRef::P1 { 0 } else { 1 },
                            t.slot as i8,
                        )
                    });
                    ("move".to_string(), actor_slot, move_slot, ts, tl)
                }
                core::Choice::Switch { actor_slot, team_index } => {
                    ("switch".to_string(), actor_slot, team_index, -1, -1)
                }
                core::Choice::Pass { actor_slot } => {
                    ("pass".to_string(), actor_slot, 0, -1, -1)
                }
                core::Choice::Terastallize { actor_slot, move_slot, target } => {
                    let (ts, tl) = target.map_or((-1, -1), |t| {
                        (
                            if t.side == core::SideRef::P1 { 0 } else { 1 },
                            t.slot as i8,
                        )
                    });
                    ("tera".to_string(), actor_slot, move_slot, ts, tl)
                }
                core::Choice::MegaEvolve { actor_slot, move_slot, target } => {
                    let (ts, tl) = target.map_or((-1, -1), |t| {
                        (
                            if t.side == core::SideRef::P1 { 0 } else { 1 },
                            t.slot as i8,
                        )
                    });
                    ("mega".to_string(), actor_slot, move_slot, ts, tl)
                }
            })
            .collect())
    }

    /// The mid-turn picks PS would request after `choice` (a `legal_choices`
    /// tuple): `switch` tuples to append after it in `step_move` under
    /// `decision_phases`. Revival Blessing offers each fainted party member;
    /// U-turn, Volt Switch, Parting Shot, Baton Pass etc. the living bench;
    /// any other choice nothing.
    fn mid_turn_picks(&self, side: u8, choice: LegalChoice) -> PyResult<Vec<LegalChoice>> {
        let s = match side {
            0 => core::SideRef::P1,
            1 => core::SideRef::P2,
            _ => return Err(PyValueError::new_err("side must be 0 or 1")),
        };
        let c = choice_from_tuple(&choice)?;
        Ok(self.inner.mid_turn_picks(s, c).iter().map(choice_to_tuple).collect())
    }

    fn active_species(&self, side: u8, slot: u8) -> PyResult<Option<String>> {
        let s = match side {
            0 => core::SideRef::P1,
            1 => core::SideRef::P2,
            _ => return Err(PyValueError::new_err("side must be 0 or 1")),
        };
        Ok(self
            .inner
            .side(s)
            .active_mon(slot as usize)
            .map(|m| m.species().slug.to_string()))
    }

    /// Structured full-state observation as a nested Python dict.
    ///
    /// Full-info (both sides exposed — mimikyu masks itself if it needs
    /// hidden-info play). One `PyDict` is built per call; far cheaper than
    /// `to_json` + parse. Action enumeration stays in `legal_choices`.
    ///
    /// Schema (stable contract):
    /// ```text
    /// {
    ///   "turn": int,
    ///   "format": "singles" | "doubles",
    ///   "weather":  {"kind": str, "turns": int},
    ///   "terrain":  {"kind": str, "turns": int},
    ///   "field":    {"trick_room": int, "gravity": int,
    ///                "magic_room": int, "wonder_room": int},   # remaining turns, 0 = off
    ///   "sides": [
    ///     {
    ///       "side": int,
    ///       "must_act": bool,                                  # an active slot is empty (force switch)
    ///       "conditions": {
    ///         "reflect": int, "light_screen": int, "aurora_veil": int, "tailwind": int,
    ///         "safeguard": int, "mist": int,                   # remaining turns
    ///         "stealth_rock": bool, "spikes": int,             # spikes/toxic_spikes are layer counts
    ///         "toxic_spikes": int, "sticky_web": bool,
    ///         "wish_pending": bool, "future_pending": bool
    ///       },
    ///       "active": [
    ///         {
    ///           "slot": int, "species": str, "fainted": bool,
    ///           "hp": int, "max_hp": int,
    ///           "status": str, "status_counter": int,          # toxic stage / sleep turns; 0 otherwise
    ///           "boosts": {"atk":int,"def":int,"spa":int,"spd":int,"spe":int,"acc":int,"eva":int},
    ///           "types": [str, ...],                           # live (post-Tera) types
    ///           "ability": str,                                # "" if suppressed
    ///           "item": str | None,                            # effective item; None if itemless/suppressed
    ///           "tera_used": bool,                             # this side has spent its Tera
    ///           "is_terastallized": bool,                      # this mon is currently Terastallized
    ///           "moves": [{"id": str, "pp": int, "max_pp": int}, ...],   # empty slots omitted
    ///           "volatiles": {
    ///             "substitute_hp": int, "taunt": int, "encore": int, "disable": int,
    ///             "confusion": int, "throat_chop": int, "heal_block": int, "perish": int,
    ///             "leech_seed": bool, "salt_cure": bool, "protect": bool
    ///           }
    ///         }, ...
    ///       ],
    ///       "bench": [
    ///         {"team_index": int, "species": str, "hp": int, "max_hp": int,
    ///          "status": str, "fainted": bool}, ...
    ///       ]
    ///     },
    ///     { ... side 1 ... }
    ///   ]
    /// }
    /// ```
    ///
    /// `observe(side)` (needs `ps_session=True`) is instead the partial
    /// observation of one player, built only from that player's stream
    /// and requests: its own team exact; the opponent as PS shows it
    /// (revealed species / moves / items / abilities / Tera, HP as a
    /// percentage, boosts, statuses, field). This is the one safe for
    /// model input; see docs/protocol.md.
    #[pyo3(signature = (side = None))]
    fn observe<'py>(&self, py: Python<'py>, side: Option<&Bound<'py, PyAny>>) -> PyResult<Bound<'py, PyAny>> {
        let Some(side) = side else {
            return Ok(build_observation(py, &self.inner)?.into_any());
        };
        let s = parse_side(side)?;
        let obs = self.session_ref()?.observe(s);
        let text = serde_json::to_string(&obs).map_err(|e| PyValueError::new_err(e.to_string()))?;
        py.import("json")?.call_method1("loads", (text,))
    }

    fn __repr__(&self) -> String {
        format!(
            "Battle(turn={}, format={:?}, p1_team={}, p2_team={})",
            self.inner.turn(),
            self.inner.format(),
            self.inner.p1.team.len(),
            self.inner.p2.team.len(),
        )
    }
}

/// Parse a Pokémon Showdown / Pokepaste team export and verify it against a
/// format ruleset.
///
/// Returns the list of human-readable violation strings — **empty** iff the
/// team is fully legal for `format`. Raises `ValueError` on an unknown format
/// or an unparseable paste.
///
///   import vgc_engine
///   problems = vgc_engine.parse_and_verify(paste_text, format="regmb")
///   assert problems == []   # legal team
#[pyfunction]
#[pyo3(signature = (team_text, format = "regmb"))]
fn parse_and_verify(team_text: &str, format: &str) -> PyResult<Vec<String>> {
    let rules = core::rules_for(format)
        .ok_or_else(|| PyValueError::new_err(format!("unknown format: {format}")))?;
    let team = core::parse_showdown_export(team_text).map_err(map_team_err)?;
    Ok(match core::verify_team(&team, rules) {
        Ok(()) => Vec::new(),
        Err(violations) => violations.iter().map(|v| v.to_string()).collect(),
    })
}

/// Shape a `KoChance` into a small dict: `{"kind": "guaranteed"|"chance"|
/// "none", "pct": int|None}`.
fn ko_chance_dict<'py>(py: Python<'py>, ko: &core::calc::KoChance) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    match ko {
        core::calc::KoChance::Guaranteed => {
            d.set_item("kind", "guaranteed")?;
            d.set_item("pct", 100u8)?;
        }
        core::calc::KoChance::Chance { pct } => {
            d.set_item("kind", "chance")?;
            d.set_item("pct", *pct)?;
        }
        core::calc::KoChance::None => {
            d.set_item("kind", "none")?;
            d.set_item("pct", py.None())?;
        }
    }
    Ok(d)
}

/// Shape one `DamageResult` row into a Python dict (no nested crit — the
/// caller decides whether to attach the crit companion).
fn damage_result_dict<'py>(
    py: Python<'py>,
    r: &core::calc::DamageResult,
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    let rolls = PyList::empty(py);
    for &v in r.rolls.iter() {
        rolls.append(v)?;
    }
    d.set_item("rolls", rolls)?;
    d.set_item("min", r.min)?;
    d.set_item("max", r.max)?;
    d.set_item("defender_max_hp", r.defender_max_hp)?;
    d.set_item("min_pct", r.min_pct)?;
    d.set_item("max_pct", r.max_pct)?;
    d.set_item("ko", ko_chance_dict(py, &r.ko_chance)?)?;
    // "focus_sash" / "sturdy" when that effect leaves the defender at 1 HP
    // on some roll (`rolls` stay uncapped; `ko` counts the capped outcome).
    d.set_item("survived_by", r.survived_by.map(|s| s.slug()))?;

    // Multi-hit NHKO (2HKO/3HKO/…) plus its exact probability, and a
    // human label ("guaranteed 2HKO" / "56.3% to 3HKO" / "no KO").
    let mh = PyDict::new(py);
    mh.set_item("hits", r.multi_hit.hits)?;
    mh.set_item("chance", r.multi_hit.chance)?;
    mh.set_item("label", r.multi_hit.label())?;
    d.set_item("multi_hit", mh)?;

    Ok(d)
}

/// Fast damage calc, mirroring the `vgc calc` CLI.
///
/// `attacker` / `defender` accept the terse ` / `-delimited grammar (e.g.
/// `"Garchomp @ Life Orb / Jolly / 252 Atk"`) or a bare species/alias
/// (`"chomp"`). `move_` is a move name or alias (`"eq"`). Optional field:
/// `weather` (`sun`|`rain`|`sand`|`snow`), `terrain`
/// (`electric`|`grassy`|`psychic`|`misty`), `spread` (Doubles ×0.75),
/// `format` (as in `Battle.from_teams`: omitted, `"doubles"` / `"singles"`
/// or a `gen9champions*` id use Champions move data; another PS id such as
/// `"gen9vgc2025regh"` uses standard gen 9 data), `switch_in_effects`
/// (replay battle-start effects such as the defender's Intimidate; off by
/// default). Doubles modifiers, all off by default: `doubles` (screens are
/// x2732/4096 instead of x0.5; needed for the ally flags), `reflect`,
/// `light_screen`, `aurora_veil` (defender's side), `helping_hand`,
/// `friend_guard` (defender's ally), `power_spot` / `battery` /
/// `steely_spirit` (attacker's ally). A mon spec may end in `/ NN%` for its
/// current HP (pinch abilities).
///
/// Returns a dict:
/// ```text
/// {
///   "rolls": [int; 16], "min": int, "max": int,
///   "defender_max_hp": int, "min_pct": float, "max_pct": float,
///   "ko":   {"kind": "guaranteed"|"chance"|"none", "pct": int|None},
///   "survived_by": "focus_sash"|"sturdy"|None,
///   "multi_hit": {"hits": int, "chance": float, "label": str},
///   "crit": { ...same shape, no nested crit... } | None
/// }
/// ```
///
///   import vgc_engine
///   r = vgc_engine.calc("chomp", "lando", "eq")
///   r["min"], r["max"], r["multi_hit"]["label"]
#[pyfunction]
#[pyo3(signature = (attacker, defender, move_, weather = None, terrain = None, spread = false, format = None, switch_in_effects = false, doubles = false, reflect = false, light_screen = false, aurora_veil = false, helping_hand = false, friend_guard = false, power_spot = false, battery = false, steely_spirit = false))]
#[allow(clippy::too_many_arguments)]
fn calc<'py>(
    py: Python<'py>,
    attacker: &str,
    defender: &str,
    move_: &str,
    weather: Option<&str>,
    terrain: Option<&str>,
    spread: bool,
    format: Option<&str>,
    switch_in_effects: bool,
    doubles: bool,
    reflect: bool,
    light_screen: bool,
    aurora_veil: bool,
    helping_hand: bool,
    friend_guard: bool,
    power_spot: bool,
    battery: bool,
    steely_spirit: bool,
) -> PyResult<Bound<'py, PyDict>> {
    let atk = core::calc::QuickMon::parse(attacker)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    let def = core::calc::QuickMon::parse(defender)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;

    let mut field = core::calc::Field::none();
    if let Some(w) = weather {
        field.weather = parse_weather(w)?;
    }
    if let Some(t) = terrain {
        field.terrain = parse_terrain(t)?;
    }
    field.spread = spread;
    if let Some(id) = format {
        field = field.format(id).map_err(|e| PyValueError::new_err(e.to_string()))?;
    }
    field.switch_in_effects = switch_in_effects;
    field.doubles = doubles;
    field.reflect = reflect;
    field.light_screen = light_screen;
    field.aurora_veil = aurora_veil;
    field.helping_hand = helping_hand;
    field.friend_guard = friend_guard;
    field.power_spot = power_spot;
    field.battery = battery;
    field.steely_spirit = steely_spirit;

    let r = core::calc::calc(&atk, &def, move_, field)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;

    let d = damage_result_dict(py, &r)?;
    // Attach the crit companion (present on a non-crit, non-zero calc).
    match &r.crit {
        Some(c) => d.set_item("crit", damage_result_dict(py, c)?)?,
        None => d.set_item("crit", py.None())?,
    }
    Ok(d)
}

/// Parse a weather slug into the core enum (Python-facing errors).
fn parse_weather(s: &str) -> PyResult<core::Weather> {
    match s.to_ascii_lowercase().as_str() {
        "sun" | "harshsunshine" => Ok(core::Weather::Sun),
        "rain" => Ok(core::Weather::Rain),
        "sand" | "sandstorm" => Ok(core::Weather::Sand),
        "snow" | "hail" => Ok(core::Weather::Snow),
        other => Err(PyValueError::new_err(format!(
            "unknown weather '{other}' (want sun|rain|sand|snow)"
        ))),
    }
}

/// Parse a terrain slug into the core enum (Python-facing errors).
fn parse_terrain(s: &str) -> PyResult<core::Terrain> {
    match s.to_ascii_lowercase().as_str() {
        "electric" => Ok(core::Terrain::Electric),
        "grassy" => Ok(core::Terrain::Grassy),
        "psychic" => Ok(core::Terrain::Psychic),
        "misty" => Ok(core::Terrain::Misty),
        other => Err(PyValueError::new_err(format!(
            "unknown terrain '{other}' (want electric|grassy|psychic|misty)"
        ))),
    }
}

/// Serialize a core `Choice` into the same 5-tuple wire shape
/// `legal_choices` emits: `(kind, actor_slot, arg, target_side,
/// target_slot)`. Inverse of `choice_from_tuple`, so `solve_endgame`'s
/// returned policies round-trip straight back into `step_move`.
fn choice_to_tuple(c: &core::Choice) -> LegalChoice {
    let target_tuple = |target: Option<core::Target>| -> (i8, i8) {
        target.map_or((-1, -1), |t| {
            (if t.side == core::SideRef::P1 { 0 } else { 1 }, t.slot as i8)
        })
    };
    match *c {
        core::Choice::Move { actor_slot, move_slot, target } => {
            let (ts, tl) = target_tuple(target);
            ("move".to_string(), actor_slot, move_slot, ts, tl)
        }
        core::Choice::Terastallize { actor_slot, move_slot, target } => {
            let (ts, tl) = target_tuple(target);
            ("tera".to_string(), actor_slot, move_slot, ts, tl)
        }
        core::Choice::MegaEvolve { actor_slot, move_slot, target } => {
            let (ts, tl) = target_tuple(target);
            ("mega".to_string(), actor_slot, move_slot, ts, tl)
        }
        core::Choice::Switch { actor_slot, team_index } => {
            ("switch".to_string(), actor_slot, team_index, -1, -1)
        }
        core::Choice::Pass { actor_slot } => ("pass".to_string(), actor_slot, 0, -1, -1),
    }
}

/// Build the `[(choice_tuple, prob), ...]` Python list for one side's
/// mixed strategy.
fn policy_to_py<'py>(
    py: Python<'py>,
    policy: &[(core::Choice, f64)],
) -> PyResult<Bound<'py, PyList>> {
    let out = PyList::empty(py);
    for (choice, prob) in policy {
        let entry = PyList::empty(py);
        // (kind, actor_slot, arg, target_side, target_slot) tuple + prob.
        let ct = choice_to_tuple(choice);
        entry.append(ct)?;
        entry.append(*prob)?;
        out.append(entry)?;
    }
    Ok(out)
}

fn joint_policy_to_py<'py>(py: Python<'py>, policy: &[(Vec<core::Choice>, f64)]) -> PyResult<Bound<'py, PyList>> {
    let out = PyList::empty(py);
    for (joint, probability) in policy {
        let choices: Vec<LegalChoice> = joint.iter().map(choice_to_tuple).collect();
        out.append((choices, *probability))?;
    }
    Ok(out)
}

/// Solve one turn's Nash equilibrium with a **batched** Python leaf
/// evaluator.
///
/// Runs the double-oracle single-ply solver (`vgc_solver::solve_turn`)
/// over the current battle state. The value function is supplied as a
/// Python callable — the engine stays fully opaque to whatever scores the
/// leaves. Each time the solver expands an outcome frontier it calls
/// `leaf` ONCE with a `list[dict]` of observations (the same schema as
/// `Battle.observe()`), one per frontier state, and expects back a
/// `list[float]` of the same length (row-player payoff per state, by the
/// `+1 = P1 win` / `-1 = P2 win` convention).
///
/// The GIL is held for the duration of the solve (this function runs on
/// the calling Python thread and the callback re-acquires it), and the
/// callback fires once per frontier — batched — never once per leaf.
///
/// Returns a dict:
/// ```text
/// {
///   "value": float,                        # Nash value, P1's perspective
///   "row_policy": [ [choice_tuple, prob], ... ],   # P1 mixed strategy
///   "col_policy": [ [choice_tuple, prob], ... ],   # P2 mixed strategy
///   "iterations": int,
///   "row_support_size": int,
///   "col_support_size": int
/// }
/// ```
/// where `choice_tuple` is the same `(kind, actor_slot, arg,
/// target_side, target_slot)` shape `legal_choices` returns. Returns
/// `None` if either side has no legal choices (terminal state).
///
///   import vgc_engine
///   b = vgc_engine.Battle.from_teams(p1, p2, format="doubles")
///   sol = vgc_engine.solve_endgame(b, lambda obs: [0.0] * len(obs))
///   sol["value"], sol["row_policy"]
#[pyfunction]
#[pyo3(signature = (battle, leaf, record_seed = 0, time_budget_ms = None, replay_budget = None))]
fn solve_endgame<'py>(
    py: Python<'py>,
    battle: &PyBattle,
    leaf: PyObject,
    record_seed: u64,
    time_budget_ms: Option<u64>,
    replay_budget: Option<u64>,
) -> PyResult<Option<Bound<'py, PyDict>>> {
    let deadline = time_budget_ms.map(|ms| std::time::Instant::now() + std::time::Duration::from_millis(ms));
    // Any error raised by the Python callback (or observation build) is
    // stashed here and re-raised after the solve returns, since the
    // `BatchLeafEval` signature is infallible (`-> Vec<f64>`). `Rc<RefCell>`
    // because `BatchLeafEval` is `Box<dyn FnMut + 'static>` and can't hold
    // a stack borrow. The closure never outlives this function (solve_turn
    // is synchronous), so single-threaded `Rc` is sound.
    let callback_err: std::rc::Rc<std::cell::RefCell<Option<PyErr>>> =
        std::rc::Rc::new(std::cell::RefCell::new(None));

    let value = {
        let err_slot = std::rc::Rc::clone(&callback_err);
        let leaf = leaf.clone_ref(py);

        let batch_leaf: vgc_solver::BatchLeafEval =
            Box::new(move |states: &[&core::Battle]| {
                // If a prior batch already failed, short-circuit to zeros;
                // the stored error is re-raised after the solve unwinds.
                if err_slot.borrow().is_some() {
                    return vec![0.0; states.len()];
                }
                Python::with_gil(|py| match eval_batch_py(py, &leaf, states) {
                    Ok(scores) => scores,
                    Err(e) => {
                        *err_slot.borrow_mut() = Some(e);
                        vec![0.0; states.len()]
                    }
                })
            });

        vgc_solver::solve_turn_budgeted(&battle.inner, batch_leaf, record_seed, deadline, replay_budget)
    };

    if let Some(e) = callback_err.borrow_mut().take() {
        return Err(e);
    }

    let sol = match value {
        Ok(Some(s)) => s,
        Ok(None) => return Ok(None),
        Err(reason) => {
            // Budget cut the single-ply solve: nothing usable was solved.
            let d = PyDict::new(py);
            d.set_item("value", py.None())?;
            d.set_item("row_policy", PyList::empty(py))?;
            d.set_item("col_policy", PyList::empty(py))?;
            d.set_item("truncated", true)?;
            d.set_item("truncation_reason", reason.as_str())?;
            return Ok(Some(d));
        }
    };

    let d = PyDict::new(py);
    d.set_item("value", sol.value)?;
    d.set_item("truncated", false)?;
    d.set_item("row_policy", policy_to_py(py, &sol.row_policy)?)?;
    d.set_item("col_policy", policy_to_py(py, &sol.col_policy)?)?;
    d.set_item("iterations", sol.iterations)?;
    d.set_item("row_support_size", sol.row_support_size)?;
    d.set_item("col_support_size", sol.col_support_size)?;
    Ok(Some(d))
}

/// Stable lowercase slug for a solved node's provenance. Mirrors
/// `vgc_solver::Provenance` (the recursive solver's exactness tag) so the
/// Python caller can decide whether to trust the value as an EXACT
/// endgame result (`"terminal"` / `"exact"`) or a budget-capped estimate
/// (`"depth_limit"` / `"node_limit"`).
fn provenance_slug(p: vgc_solver::Provenance) -> &'static str {
    match p {
        vgc_solver::Provenance::Terminal => "terminal",
        vgc_solver::Provenance::Exact => "exact",
        vgc_solver::Provenance::Estimated(vgc_solver::EstReason::DepthLimit) => "depth_limit",
        vgc_solver::Provenance::Estimated(vgc_solver::EstReason::NodeLimit) => "node_limit",
        vgc_solver::Provenance::Estimated(vgc_solver::EstReason::Aborted) => "timeout",
    }
}

/// **Exact recursive endgame solve** — the T2 value oracle.
///
/// Runs `vgc_solver::endgame_solve`, the multi-turn recursive
/// matrix-game solver, from the current `battle` state down to terminal
/// nodes using the crate's Rust-native winner-aware leaf
/// (`hp_ratio_leaf`: `±1` on a decided game, HP-fraction difference at a
/// budget-capped frontier). No Python callback is involved, so this runs
/// entirely in Rust and is safe to call in a hot loop.
///
/// The returned `value` is the Nash value **from P1's perspective, in
/// `[-1, 1]`** (`+1` = certain P1 win, `-1` = certain P2 win, `0` = even
/// / draw). The caller converts to an own-side `[0, 1]` win probability.
///
/// `provenance` reports whether the solve reached terminal exactly:
///   - `"terminal"` — the input state was already decided.
///   - `"exact"`    — every reachable leaf was a real terminal node; the
///                    value is a true minimax win probability. **Trust as T2.**
///   - `"depth_limit"` / `"node_limit"` — at least one branch bottomed
///     out on the `max_depth` / `node_budget` budget and was leaf-estimated
///     via `hp_ratio_leaf`. **NOT an exact value** — the position was too
///     large to solve within budget.
///
/// Returns a dict:
/// ```text
/// {
///   "value": float,          # Nash value, P1 perspective, [-1, 1]
///   "provenance": str,       # terminal | exact | depth_limit | node_limit
///   "depth_remaining": int,  # plies of budget left at the root solve
///   "row_policy": [ [choice_tuple, prob], ... ],   # P1 slot-0 mixed strategy
///   "col_policy": [ [choice_tuple, prob], ... ],   # P2 slot-0 mixed strategy
/// }
/// ```
/// `choice_tuple` is the same `(kind, actor_slot, arg, target_side,
/// target_slot)` shape `legal_choices` returns. For doubles the
/// `row_policy` / `col_policy` are the (lossy) slot-0 projection of the
/// full joint policy.
///
///   import vgc_engine
///   b = vgc_engine.Battle.from_teams(p1, p2, format="doubles")
///   sol = vgc_engine.solve_endgame_exact(b, max_depth=32)
///   sol["value"], sol["provenance"]
#[pyfunction]
#[pyo3(signature = (battle, max_depth = 16, node_budget = 1_000_000, exact_hp = false, max_actions = None, max_chance_combinations = None, time_budget_ms = Some(60_000), replay_budget = None))]
#[allow(clippy::too_many_arguments)]
fn solve_endgame_exact<'py>(
    py: Python<'py>,
    battle: &PyBattle,
    max_depth: u32,
    node_budget: u64,
    exact_hp: bool,
    max_actions: Option<usize>,
    max_chance_combinations: Option<u64>,
    time_budget_ms: Option<u64>,
    replay_budget: Option<u64>,
) -> PyResult<Bound<'py, PyDict>> {
    if max_actions.is_some_and(|n| n < 2) { return Err(PyValueError::new_err("max_actions must be at least two")); }
    let t0 = std::time::Instant::now();
    let cfg = vgc_solver::SolverConfig {
        max_depth,
        node_budget,
        exact_hp,
        max_actions,
        max_chance_combinations,
        deadline: time_budget_ms.map(|ms| t0 + std::time::Duration::from_millis(ms)),
        replay_budget,
        ..vgc_solver::SolverConfig::default()
    };
    let (r, stats) = match bounded_solve(py, &battle.inner, &cfg, false, None) {
        Ok(x) => x,
        Err(msg) => return solver_error_dict(py, &msg, t0),
    };
    let d = PyDict::new(py);
    let node = &r.node;
    d.set_item("value", node.value)?;
    let prov = if r.depth_completed == 0 && r.truncated.is_some() { "timeout" }
        else if stats.chance_cutoffs > 0 { "chance_limit" }
        else if max_actions.is_some() { "action_limit" }
        else { provenance_slug(node.provenance) };
    d.set_item("provenance", prov)?;
    d.set_item("depth_remaining", node.depth_remaining)?;
    d.set_item("depth_completed", r.depth_completed)?;
    d.set_item("nodes_visited", stats.nodes_visited)?;
    d.set_item("action_limit", max_actions)?;
    d.set_item("chance_cutoffs", stats.chance_cutoffs)?;
    d.set_item("exact_hp", exact_hp)?;
    set_truncation(&d, &r, t0)?;
    d.set_item("row_joint_policy", joint_policy_to_py(py, &node.row_joint_policy)?)?;
    d.set_item("col_joint_policy", joint_policy_to_py(py, &node.col_joint_policy)?)?;
    d.set_item("row_policy", policy_to_py(py, &node.row_policy)?)?;
    d.set_item("col_policy", policy_to_py(py, &node.col_policy)?)?;
    Ok(d)
}

/// Run [`vgc_solver::endgame_solve_bounded`] with the GIL released, turning an
/// engine panic into `Err(message)` so nothing throws past the binding.
fn bounded_solve(
    py: Python<'_>,
    battle: &core::Battle,
    cfg: &vgc_solver::SolverConfig,
    anytime: bool,
    net: Option<&vgc_solver::ValueNet>,
) -> Result<(vgc_solver::BoundedSolve, vgc_solver::SolverStats), String> {
    let b = battle.clone();
    py.allow_threads(|| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut stats = vgc_solver::SolverStats::default();
            let mut leaf = leaf_for(net);
            let r = vgc_solver::endgame_solve_bounded(&b, cfg, &mut leaf,
                &mut std::collections::HashMap::new(), &mut stats, anytime);
            (r, stats)
        }))
        .map_err(|e| {
            e.downcast_ref::<&str>().map(|s| s.to_string())
                .or_else(|| e.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "solver panicked".into())
        })
    })
}

/// The solver leaf: the value net when given, else `hp_ratio_leaf`.
fn leaf_for(net: Option<&vgc_solver::ValueNet>) -> Box<dyn FnMut(&core::Battle) -> f64 + '_> {
    match net {
        Some(n) => Box::new(n.leaf()),
        None => Box::new(vgc_solver::hp_ratio_leaf),
    }
}

/// Counters of a [`vgc_solver::BatchedLeaf`] after a solve.
struct LeafCounts {
    batches: u64,
    evaluated: u64,
    memo_hits: u64,
    singles: u64,
    menu_calls: u64,
    menu_fallbacks: u64,
}

/// One leaf as the Python evaluator sees it: `side`'s update lines since the
/// solve's root (`|split|` resolved for it, no `|request|`), and its request
/// JSON at the leaf's stop (`wait` requests included).
fn leaf_item(b: &core::Battle, view: core::ProtocolView, side: core::SideRef, base_chunks: usize) -> Result<(Vec<String>, String), String> {
    let log = b.protocol_log().ok_or("a leaf battle lost its protocol log")?;
    let mut lines = Vec::new();
    for c in log.stream(view, None).iter().skip(base_chunks) {
        if let core::StreamChunk::Update(text) = c {
            lines.extend(text.split('\n').map(str::to_string));
        }
    }
    let req = log.sync_points().last().ok_or("a leaf battle has no request")?.requests[side as usize].clone();
    Ok((lines, req))
}

/// [`bounded_solve`] (anytime) on a [`vgc_solver::BatchedLeaf`] driven from
/// Python: `leaf(items)` scores one `(lines, request_json)` per leaf of a
/// matrix cell (see [`leaf_item`]; one value per item, P1's perspective in
/// `[-1, 1]`; `None` = `hp_ratio_leaf`), and `node_menu(p1_lines, p1_request,
/// p2_lines, p2_request, row_joints, col_joints)` picks each expanded node's
/// joint actions as `(row_indices | None, col_indices | None)`.
///
/// The root must carry a protocol log (a `ps_session` battle): nodes are
/// reached with the log kept through the solver's clones, which is what lets
/// the callables see each node the way a player would. The GIL is released
/// while solving and re-taken for each call.
fn bounded_solve_leaf(
    py: Python<'_>,
    battle: &core::Battle,
    cfg: &vgc_solver::SolverConfig,
    leaf: Option<PyObject>,
    node_menu: Option<PyObject>,
    side: core::SideRef,
) -> PyResult<Result<(vgc_solver::BoundedSolve, vgc_solver::SolverStats, LeafCounts), String>> {
    let Some(log) = battle.protocol_log() else {
        return Err(PyValueError::new_err("leaf= / node_menu= need a ps_session battle (nodes are read from the player streams)"));
    };
    let view_of = |s: core::SideRef| if s == core::SideRef::P1 { core::ProtocolView::P1 } else { core::ProtocolView::P2 };
    let base = [log.stream(core::ProtocolView::P1, None).len(), log.stream(core::ProtocolView::P2, None).len()];
    let root = battle.clone_with_log();
    let err_slot: std::sync::Arc<std::sync::Mutex<Option<PyErr>>> = Default::default();
    let (slot, slot2) = (std::sync::Arc::clone(&err_slot), std::sync::Arc::clone(&err_slot));
    let out = py.allow_threads(move || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            struct KeepLog(bool);
            impl Drop for KeepLog {
                fn drop(&mut self) {
                    core::set_clone_keeps_log(self.0);
                }
            }
            let _keep = KeepLog(core::set_clone_keeps_log(true));
            let eval: vgc_solver::BatchLeafEval = match leaf {
                None => Box::new(|states: &[&core::Battle]| states.iter().map(|b| vgc_solver::hp_ratio_leaf(b)).collect()),
                Some(leaf) => Box::new(move |states: &[&core::Battle]| {
                    let zeros = vec![0.0; states.len()];
                    // After a failed call the solve only unwinds; the stored
                    // error is raised once it returns.
                    if slot.lock().unwrap().is_some() {
                        return zeros;
                    }
                    let scored = Python::with_gil(|py| -> PyResult<Vec<f64>> {
                        let items = PyList::empty(py);
                        for b in states {
                            let (lines, req) = leaf_item(b, view_of(side), side, base[side as usize]).map_err(PyValueError::new_err)?;
                            items.append((lines, req))?;
                        }
                        let scores: Vec<f64> = leaf.call1(py, (items,))?.extract(py)?;
                        if scores.len() != states.len() {
                            return Err(PyValueError::new_err(format!("leaf returned {} values for {} states", scores.len(), states.len())));
                        }
                        Ok(scores)
                    });
                    match scored {
                        Ok(v) => v,
                        Err(e) => {
                            *slot.lock().unwrap() = Some(e);
                            zeros
                        }
                    }
                }),
            };
            let mut bl = vgc_solver::BatchedLeaf::new(eval);
            if let Some(menu) = node_menu {
                bl = bl.with_node_menu(Box::new(move |b: &core::Battle, rows: &[Vec<core::Choice>], cols: &[Vec<core::Choice>]| {
                    if slot2.lock().unwrap().is_some() {
                        return (None, None);
                    }
                    let picked = Python::with_gil(|py| -> PyResult<vgc_solver::NodeMenu> {
                        let (l1, r1) = leaf_item(b, core::ProtocolView::P1, core::SideRef::P1, base[0]).map_err(PyValueError::new_err)?;
                        let (l2, r2) = leaf_item(b, core::ProtocolView::P2, core::SideRef::P2, base[1]).map_err(PyValueError::new_err)?;
                        let tuples = |js: &[Vec<core::Choice>]| -> Vec<Vec<LegalChoice>> {
                            js.iter().map(|j| j.iter().map(choice_to_tuple).collect()).collect()
                        };
                        menu.call1(py, (l1, r1, l2, r2, tuples(rows), tuples(cols)))?.extract(py)
                    });
                    match picked {
                        Ok(m) => m,
                        Err(e) => {
                            *slot2.lock().unwrap() = Some(e);
                            (None, None)
                        }
                    }
                }));
            }
            let mut stats = vgc_solver::SolverStats::default();
            let r = vgc_solver::endgame_solve_bounded_batched(&root, cfg, &mut bl, &mut std::collections::HashMap::new(), &mut stats, true);
            let counts = LeafCounts {
                batches: bl.batches,
                evaluated: bl.evaluated,
                memo_hits: bl.memo_hits,
                singles: bl.singles,
                menu_calls: bl.menu_calls,
                menu_fallbacks: bl.menu_fallbacks,
            };
            (r, stats, counts)
        }))
        .map_err(|e| {
            e.downcast_ref::<&str>().map(|s| s.to_string())
                .or_else(|| e.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "solver panicked".into())
        })
    });
    if let Some(e) = err_slot.lock().unwrap().take() {
        return Err(e);
    }
    Ok(out)
}

/// `truncated` / `truncation_reason` / `elapsed_ms` (shared by both solvers).
fn set_truncation(d: &Bound<'_, PyDict>, r: &vgc_solver::BoundedSolve, t0: std::time::Instant) -> PyResult<()> {
    d.set_item("truncated", r.truncated.is_some())?;
    d.set_item("truncation_reason", r.truncated.map(|t| t.as_str()))?;
    d.set_item("elapsed_ms", t0.elapsed().as_secs_f64() * 1000.0)
}

/// Well-formed result for a solve that panicked inside the engine.
fn solver_error_dict<'py>(py: Python<'py>, msg: &str, t0: std::time::Instant) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("value", py.None())?;
    d.set_item("provenance", "error")?;
    d.set_item("error", msg)?;
    d.set_item("depth_completed", 0)?;
    d.set_item("truncated", true)?;
    d.set_item("truncation_reason", "error")?;
    d.set_item("timed_out", false)?;
    d.set_item("elapsed_ms", t0.elapsed().as_secs_f64() * 1000.0)?;
    for k in ["row_joint_policy", "col_joint_policy", "row_policy", "col_policy"] {
        d.set_item(k, PyList::empty(py))?;
    }
    Ok(d)
}

/// **Anytime endgame solve under a wall-clock budget** — the serving-time
/// variant of [`solve_endgame_exact`].
///
/// Iterative deepening (depth 1, 2, … `max_depth`) with one shared TT,
/// stopping at the first depth whose root is `exact` / `terminal`. The
/// deadline (`time_budget_ms` from the call) is checked inside the
/// recursion; on expiry the deepest COMPLETED iteration is returned with
/// `timed_out=True` (never a partial iteration). The GIL is released while
/// solving.
///
/// `compress=True` (default) turns on compressed chance enumeration
/// (`vgc_solver::compress`): damage segmented by KO / canonical HP bucket
/// stays exact, unsegmented rolls collapse to 3, and each cell replays
/// best-first until `1 - mass_eps` of the prior or `max_combos` replays.
/// `chance_mass_dropped_max` reports the largest dropped mass of any cell
/// (that cell's payoff is off by at most twice it). With `compress=True` an
/// `exact` provenance means "solved to terminal on the compressed chance
/// tree", not bit-exact.
///
/// When not even depth 1 finished, provenance is `"timeout"`,
/// `depth_completed` is 0, `value` is the static leaf value and the policies
/// are uniform over the legal joint actions (a well-formed placeholder; gate
/// on `depth_completed`). The dict carries the same keys as
/// `solve_endgame_exact` plus `timed_out`, `chance_mass_dropped_max`,
/// `cells`, `outcomes`, `raw_combos`.
///
/// Opt-in lossy modes (all off by default; see
/// `docs/perf/lossy-moves-2026-11-12.md`):
/// - `outcome_classes=True`: unsegmented damage rolls split by the
///   defender's post-hit HP bucket (exact KO mass) instead of 3 rolls.
///   Reports `class_cells`, `class_sites`, `class_count`, `class_fallbacks`
///   and `class_fallback_reasons`.
/// - `chance_samples=N`: each cell is N seeded samples (common seeds within
///   a node). Reports `sampled_cells`, `samples`.
/// - `row_menu` / `col_menu`: lists of joint actions (each a list of
///   `legal_choices`-style tuples, the shape of `row_joint_policy` entries)
///   the root may use; `row_support` / `col_support` seed the root double
///   oracle. Reports `menu_rows`, `menu_cols`, `menu_fallbacks` (a menu with
///   no legal entry is ignored).
///
/// Learned leaf (off by default; the leaf is `hp_ratio_leaf` without it):
/// - `leaf=callable`: called once per matrix cell at the depth limit with a
///   list of `(lines, request_json)`, one per non-terminal leaf: `leaf_side`'s
///   update lines since the root position (append them to that side's stream
///   at the root) and its request at the leaf. It returns one value per item,
///   P1's perspective in `[-1, 1]`. Needs a `ps_session` battle. Terminal
///   states stay ±1 / 0 in Rust; values are memoized per canonical hash.
///   Reports `leaf_batches`, `leaf_states`, `leaf_memo_hits`, `leaf_singles`.
///   An exception in the callable is re-raised after the solve.
/// - `node_menu=callable`: called once per expanded move-decision node (the
///   root too, unless `row_menu` / `col_menu` are given) as `node_menu(
///   p1_lines, p1_request, p2_lines, p2_request, row_joints, col_joints)`:
///   each side's update lines since the root and its request at the node,
///   and the node's legal joint actions. It returns `(row_indices | None,
///   col_indices | None)`: the joint actions each side may use, in the order
///   to hold them (the first seeds double oracle); `None` keeps them all.
///   Picks are memoized per canonical hash. Needs a `ps_session` battle;
///   works with or without `leaf`. Reports `node_menu_calls`,
///   `node_menu_fallbacks` (an empty or out-of-range pick list is ignored).
/// - With `leaf` or `node_menu`, the dict also carries `row_values` /
///   `col_values`: `[[joint, value], ...]` for every root joint action
///   against the other side's equilibrium strategy (P1's perspective).
/// - `leaf_after_replacements=True`: a depth-limit node with faint
///   replacements pending is searched through the replacement picks, so the
///   leaf only ever scores a turn start.
#[pyfunction]
#[pyo3(signature = (battle, time_budget_ms = 2000, max_depth = 16, compress = true, mass_eps = 0.02, max_combos = 64, replay_budget = None, outcome_classes = false, chance_samples = None, row_menu = None, col_menu = None, row_support = None, col_support = None, leaf = None, leaf_side = "p1", leaf_after_replacements = false, node_menu = None, value_net = None))]
#[allow(clippy::too_many_arguments)]
fn solve_endgame_anytime<'py>(
    py: Python<'py>,
    battle: &PyBattle,
    time_budget_ms: u64,
    max_depth: u32,
    compress: bool,
    mass_eps: f64,
    max_combos: usize,
    replay_budget: Option<u64>,
    outcome_classes: bool,
    chance_samples: Option<u32>,
    row_menu: Option<Vec<Vec<LegalChoice>>>,
    col_menu: Option<Vec<Vec<LegalChoice>>>,
    row_support: Option<Vec<Vec<LegalChoice>>>,
    col_support: Option<Vec<Vec<LegalChoice>>>,
    leaf: Option<PyObject>,
    leaf_side: &str,
    leaf_after_replacements: bool,
    node_menu: Option<PyObject>,
    value_net: Option<PyRef<'py, PyValueNet>>,
) -> PyResult<Bound<'py, PyDict>> {
    let t0 = std::time::Instant::now();
    let leaf_side = match leaf_side {
        "p1" => core::SideRef::P1,
        "p2" => core::SideRef::P2,
        other => return Err(PyValueError::new_err(format!("leaf_side must be \"p1\" or \"p2\", got {other:?}"))),
    };
    let joints = |v: Option<Vec<Vec<LegalChoice>>>| -> PyResult<Option<Vec<Vec<core::Choice>>>> {
        v.map(|js| js.iter().map(|j| j.iter().map(choice_from_tuple).collect()).collect()).transpose()
    };
    if chance_samples == Some(0) {
        return Err(PyValueError::new_err("chance_samples must be >= 1"));
    }
    let root_menu = if row_menu.is_some() || col_menu.is_some() || row_support.is_some() || col_support.is_some() {
        Some(vgc_solver::RootMenu {
            rows: joints(row_menu)?,
            cols: joints(col_menu)?,
            row_support: joints(row_support)?.unwrap_or_default(),
            col_support: joints(col_support)?.unwrap_or_default(),
        })
    } else {
        None
    };
    let cfg = vgc_solver::SolverConfig {
        max_depth,
        node_budget: u64::MAX,
        deadline: Some(t0 + std::time::Duration::from_millis(time_budget_ms)),
        replay_budget,
        chance_compression: compress.then_some(vgc_solver::ChanceCompression { mass_eps, max_combos }),
        outcome_classes,
        chance_samples,
        root_menu,
        leaf_after_replacements,
        ..vgc_solver::SolverConfig::default()
    };
    let mut leaf_counts = None;
    let (r, stats) = match (leaf, node_menu) {
        (None, None) => match bounded_solve(py, &battle.inner, &cfg, true, value_net.as_deref().map(|n| &*n.inner)) {
            Ok(x) => x,
            Err(msg) => return solver_error_dict(py, &msg, t0),
        },
        (leaf, node_menu) => match bounded_solve_leaf(py, &battle.inner, &cfg, leaf, node_menu, leaf_side)? {
            Ok((r, stats, counts)) => {
                leaf_counts = Some(counts);
                (r, stats)
            }
            Err(msg) => return solver_error_dict(py, &msg, t0),
        },
    };
    let d = PyDict::new(py);
    let node = &r.node;
    d.set_item("value", node.value)?;
    d.set_item("provenance", if r.depth_completed == 0 && r.truncated.is_some() { "timeout" } else { provenance_slug(node.provenance) })?;
    d.set_item("row_joint_policy", joint_policy_to_py(py, &node.row_joint_policy)?)?;
    d.set_item("col_joint_policy", joint_policy_to_py(py, &node.col_joint_policy)?)?;
    d.set_item("depth_completed", r.depth_completed)?;
    d.set_item("timed_out", stats.stop_reason.is_some())?;
    set_truncation(&d, &r, t0)?;
    d.set_item("compress", compress)?;
    d.set_item("chance_mass_dropped_max", stats.chance_mass_dropped_max)?;
    d.set_item("chance_mass_dropped_mean", stats.chance_mass_dropped_sum / (stats.cells.max(1) as f64))?;
    d.set_item("cells_dropped_over_5pct", stats.cells_dropped_over_5pct)?;
    d.set_item("nodes_visited", stats.nodes_visited)?;
    d.set_item("cells", stats.cells)?;
    d.set_item("outcomes", stats.outcomes)?;
    d.set_item("raw_combos", stats.raw_combos)?;
    if outcome_classes {
        d.set_item("class_cells", stats.class_cells)?;
        d.set_item("class_sites", stats.class_sites)?;
        d.set_item("class_count", stats.class_count)?;
        d.set_item("class_fallbacks", stats.class_fallbacks)?;
        let why = PyDict::new(py);
        why.set_item("unclassified", stats.class_fallback_unclassified)?;
        why.set_item("focus", stats.class_fallback_focus)?;
        why.set_item("roll_coupled_hp", stats.class_fallback_roll_hp)?;
        why.set_item("damage_reading", stats.class_fallback_damage_reading)?;
        why.set_item("lazy_unclassified", stats.class_lazy_unclassified)?;
        d.set_item("class_fallback_reasons", why)?;
    }
    if chance_samples.is_some() {
        d.set_item("sampled_cells", stats.sampled_cells)?;
        d.set_item("samples", stats.samples)?;
    }
    if cfg.root_menu.is_some() {
        d.set_item("menu_rows", stats.menu_rows)?;
        d.set_item("menu_cols", stats.menu_cols)?;
        d.set_item("menu_fallbacks", stats.menu_fallbacks)?;
    }
    if let Some(c) = leaf_counts {
        d.set_item("leaf_batches", c.batches)?;
        d.set_item("leaf_states", c.evaluated)?;
        d.set_item("leaf_memo_hits", c.memo_hits)?;
        d.set_item("leaf_singles", c.singles)?;
        d.set_item("node_menu_calls", c.menu_calls)?;
        d.set_item("node_menu_fallbacks", c.menu_fallbacks)?;
        if let Some(rv) = &r.root_values {
            d.set_item("row_values", joint_policy_to_py(py, &rv.row)?)?;
            d.set_item("col_values", joint_policy_to_py(py, &rv.col)?)?;
        }
    }
    Ok(d)
}

/// **Anytime endgame solve over sampled worlds** (determinized hidden info).
///
/// `battles` are belief battles of one position that differ only in the
/// opponent's hidden sets (e.g. `position_from_replay(..., prior_sample_seed=s)`
/// per world), `weights` their probabilities (default uniform). Each world
/// runs `solve_endgame_anytime` with its share of the ONE total
/// `time_budget_ms` (world i of K gets 1/(K-i) of the time left) and
/// `replay_budget / K` replays. `side` ("p1" / "p2") is whose action is
/// chosen.
///
/// Every own-side joint action gets its weighted mean value over the worlds
/// that finished depth >= 1, where a world's value for an action is its
/// payoff against that world's equilibrium opponent strategy. `chosen` is
/// the expected-value argmax (ties: higher mixed policy mass, then the first
/// world's policy order), so one world returns exactly
/// `solve_endgame_anytime`'s node and the argmax of its own policy.
///
/// Returns a dict. Values named `*_own` / `ev` / `robust_value` are from
/// `side`'s perspective; per-world `value` is P1's, as elsewhere:
/// ```text
/// {"chosen": [choice_tuple, ...] | None, "chosen_ev_own": float | None,
///  "robust": [choice_tuple, ...] | None, "robust_value_own": float | None,
///  "ev": [[joint, ev_own], ...], "policy_mix": [[joint, p], ...],
///  "worlds_used": int, "k": int, "depth_completed_min": int,
///  "truncated": bool, "truncation_reason": str | None, "elapsed_ms": float,
///  "worlds": [{"weight", "value", "provenance", "depth_completed", "truncated",
///              "truncation_reason", "elapsed_ms", "budget_ms", "row_joint_policy",
///              "col_joint_policy", "own_values": [[joint, value_own], ...] | None,
///              "chance_mass_dropped_max"}, ...]}
/// ```
#[pyfunction]
#[pyo3(signature = (battles, weights = None, side = "p1", time_budget_ms = 2000, max_depth = 16, compress = true, mass_eps = 0.02, max_combos = 64, replay_budget = None, value_net = None))]
#[allow(clippy::too_many_arguments)]
fn solve_endgame_worlds<'py>(
    py: Python<'py>,
    battles: Vec<PyRef<'py, PyBattle>>,
    weights: Option<Vec<f64>>,
    side: &str,
    time_budget_ms: u64,
    max_depth: u32,
    compress: bool,
    mass_eps: f64,
    max_combos: usize,
    replay_budget: Option<u64>,
    value_net: Option<PyRef<'py, PyValueNet>>,
) -> PyResult<Bound<'py, PyDict>> {
    let t0 = std::time::Instant::now();
    if battles.is_empty() {
        return Err(PyValueError::new_err("battles is empty"));
    }
    let w = weights.unwrap_or_else(|| vec![1.0; battles.len()]);
    if w.len() != battles.len() || w.iter().any(|x| !x.is_finite() || *x < 0.0) {
        return Err(PyValueError::new_err("weights: one finite non-negative weight per battle"));
    }
    let side_ref = match side {
        "p1" => core::SideRef::P1,
        "p2" => core::SideRef::P2,
        s => return Err(PyValueError::new_err(format!("side={s:?} (\"p1\" | \"p2\")"))),
    };
    let cfg = vgc_solver::SolverConfig {
        max_depth,
        node_budget: u64::MAX,
        deadline: Some(t0 + std::time::Duration::from_millis(time_budget_ms)),
        replay_budget,
        chance_compression: compress.then_some(vgc_solver::ChanceCompression { mass_eps, max_combos }),
        ..vgc_solver::SolverConfig::default()
    };
    let owned: Vec<core::Battle> = battles.iter().map(|b| b.inner.clone()).collect();
    let net = value_net.as_deref().map(|n| &*n.inner);
    let r = py.allow_threads(|| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let worlds: Vec<(&core::Battle, f64)> = owned.iter().zip(w.iter().copied()).collect();
            vgc_solver::endgame_solve_worlds(&worlds, side_ref, &cfg, leaf_for(net))
        }))
        .map_err(|e| {
            e.downcast_ref::<&str>().map(|s| s.to_string())
                .or_else(|| e.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "solver panicked".into())
        })
    });
    let r = match r {
        Ok(r) => r,
        Err(msg) => {
            let d = solver_error_dict(py, &msg, t0)?;
            d.set_item("chosen", py.None())?;
            d.set_item("worlds", PyList::empty(py))?;
            return Ok(d);
        }
    };
    let joint_py = |j: &Vec<core::Choice>| -> Vec<LegalChoice> { j.iter().map(choice_to_tuple).collect() };
    let pairs = |v: &[(Vec<core::Choice>, f64)]| -> PyResult<Bound<'py, PyList>> {
        let out = PyList::empty(py);
        for (j, x) in v {
            out.append((joint_py(j), *x))?;
        }
        Ok(out)
    };
    let sign = if side_ref == core::SideRef::P1 { 1.0 } else { -1.0 };
    let worlds = PyList::empty(py);
    for wr in &r.worlds {
        let d = PyDict::new(py);
        let node = &wr.solve.node;
        d.set_item("weight", wr.weight)?;
        d.set_item("value", node.value)?;
        d.set_item("provenance", if wr.solve.depth_completed == 0 && wr.solve.truncated.is_some() { "timeout" } else { provenance_slug(node.provenance) })?;
        d.set_item("depth_completed", wr.solve.depth_completed)?;
        d.set_item("truncated", wr.solve.truncated.is_some())?;
        d.set_item("truncation_reason", wr.solve.truncated.map(|t| t.as_str()))?;
        d.set_item("elapsed_ms", wr.elapsed.as_secs_f64() * 1000.0)?;
        d.set_item("budget_ms", wr.budget.map(|b| b.as_secs_f64() * 1000.0))?;
        d.set_item("row_joint_policy", joint_policy_to_py(py, &node.row_joint_policy)?)?;
        d.set_item("col_joint_policy", joint_policy_to_py(py, &node.col_joint_policy)?)?;
        match &wr.solve.root_values {
            Some(rv) => {
                let own = if side_ref == core::SideRef::P1 { &rv.row } else { &rv.col };
                let v: Vec<(Vec<core::Choice>, f64)> = own.iter().map(|(j, x)| (j.clone(), sign * x)).collect();
                d.set_item("own_values", pairs(&v)?)?
            }
            None => d.set_item("own_values", py.None())?,
        }
        d.set_item("chance_mass_dropped_max", wr.stats.chance_mass_dropped_max)?;
        worlds.append(d)?;
    }
    let d = PyDict::new(py);
    d.set_item("chosen", r.chosen.as_ref().map(joint_py))?;
    d.set_item("chosen_ev_own", r.chosen_ev)?;
    d.set_item("robust", r.robust.as_ref().map(|x| joint_py(&x.0)))?;
    d.set_item("robust_value_own", r.robust.as_ref().map(|x| x.1))?;
    d.set_item("ev", pairs(&r.ev)?)?;
    d.set_item("policy_mix", pairs(&r.policy_mix)?)?;
    d.set_item("worlds_used", r.worlds_used)?;
    d.set_item("k", r.worlds.len())?;
    d.set_item("depth_completed_min", r.worlds.iter().map(|w| w.solve.depth_completed).min().unwrap_or(0))?;
    d.set_item("truncated", r.truncated.is_some())?;
    d.set_item("truncation_reason", r.truncated.map(|t| t.as_str()))?;
    d.set_item("elapsed_ms", t0.elapsed().as_secs_f64() * 1000.0)?;
    d.set_item("worlds", worlds)?;
    Ok(d)
}

/// The solver's joint actions for `side` ("p1" / "p2") at `battle`: the
/// per-slot `legal_choices` product (mid-turn pivot picks included when the
/// battle has decision phases), as lists of choice tuples. These are the
/// joints `solve_belief`'s menus and policies use.
#[pyfunction]
#[pyo3(signature = (battle, side = "p1"))]
fn joint_actions(battle: &PyBattle, side: &str) -> PyResult<Vec<Vec<LegalChoice>>> {
    let s = match side {
        "p1" => core::SideRef::P1,
        "p2" => core::SideRef::P2,
        s => return Err(PyValueError::new_err(format!("side={s:?} (\"p1\" | \"p2\")"))),
    };
    Ok(vgc_solver::joint_actions(&battle.inner, s).iter().map(|j| j.iter().map(choice_to_tuple).collect()).collect())
}

/// **Belief search over hidden opponent sets** (`vgc_solver::belief_solve`).
///
/// `battles` are belief worlds of one position that differ only in the
/// opponent's hidden fields (e.g. `position_from_replay(...,
/// prior_sample_seed=s)`), `weights` their unnormalized posterior (default
/// uniform). `side` is whose decision this is. Solves the Bayesian game at
/// the root: one mixed strategy for `side` (it cannot see the world) against
/// an opponent that knows its world and best-responds in each, by double
/// oracle over full-width opponent actions (unless `opp_menus` restricts
/// them). Cells: chance enumerated (`compress` / `outcome_classes` /
/// `chance_samples` as in `solve_endgame_anytime`), children solved
/// `max_depth - 1` more plies per world, then the leaf.
///
/// `leaf`: `None` = the Rust `hp_ratio_leaf` (GIL released). Otherwise a
/// callable taking a `list[dict]` of observations (the `Battle.observe()`
/// schema) and returning one P1-perspective score per state, called once
/// per root cell at the depth limit (and with single states inside deeper
/// solves); terminals are scored +-1 / 0 in Rust and never sent. Values are
/// memoized per world by canonical hash when `leaf` is given. `value_net`: a
/// `vgc_engine.ValueNet`, scored in Rust with the GIL released (instead of
/// `leaf`).
///
/// `own_menu`: our joint actions to consider, in preference order (ties in
/// our strategy go to the earlier entry); `opp_menus`: one optional menu per
/// world. Menus use `row_joint_policy`-style joints; entries illegal in a
/// world are dropped, and a menu with no legal entry means full width.
///
/// `node_k > 0` restricts every interior move node of a depth-2+ search
/// (never the root, never a faint-replacement node) to each side's top
/// `node_k` joints: by `policy_net` (a `vgc_engine.PolicyNet`), or picked
/// uniformly at random with `node_random_seed` (the control). Picks are
/// memoized per world and node. A depth-1 search ignores it. The dict then
/// also counts `interior_menu_calls` / `interior_menu_fallbacks`.
///
/// Returns (values from `side`'s perspective):
/// ```text
/// {"chosen": joint | None, "value_own": float | None,
///  "policy": [[joint, p], ...], "action_values": [[joint, v_own], ...],
///  "opp_policies": [[[joint, p], ...] per world], "world_values": [...],
///  "weights": [...], "exploitability": float | None, "converged": bool,
///  "depth_completed": int, "exact": bool, "iterations": int,
///  "own_actions": int, "opp_actions": [int per world],
///  "truncated": bool, "truncation_reason": str | None, "elapsed_ms": float,
///  "root_cells": int, "cells": int, "leaf_states": int, "leaf_batches": int,
///  "leaf_memo_hits": int, "nodes": int, "raw_combos": int,
///  "chance_mass_dropped_max": float}
/// ```
#[pyfunction]
#[pyo3(signature = (battles, weights = None, side = "p1", time_budget_ms = 2000, max_depth = 1, compress = true, mass_eps = 0.02, max_combos = 64, outcome_classes = false, chance_samples = None, replay_budget = None, own_menu = None, opp_menus = None, leaf = None, anytime = true, value_net = None, policy_net = None, node_k = 0, node_random_seed = None))]
#[allow(clippy::too_many_arguments)]
fn solve_belief<'py>(
    py: Python<'py>,
    battles: Vec<PyRef<'py, PyBattle>>,
    weights: Option<Vec<f64>>,
    side: &str,
    time_budget_ms: u64,
    max_depth: u32,
    compress: bool,
    mass_eps: f64,
    max_combos: usize,
    outcome_classes: bool,
    chance_samples: Option<u32>,
    replay_budget: Option<u64>,
    own_menu: Option<Vec<Vec<LegalChoice>>>,
    opp_menus: Option<Vec<Option<Vec<Vec<LegalChoice>>>>>,
    leaf: Option<PyObject>,
    anytime: bool,
    value_net: Option<PyRef<'py, PyValueNet>>,
    policy_net: Option<PyRef<'py, PyPolicyNet>>,
    node_k: usize,
    node_random_seed: Option<u64>,
) -> PyResult<Bound<'py, PyDict>> {
    let t0 = std::time::Instant::now();
    if battles.is_empty() {
        return Err(PyValueError::new_err("battles is empty"));
    }
    if leaf.is_some() && value_net.is_some() {
        return Err(PyValueError::new_err("pass leaf or value_net, not both"));
    }
    let node_policy = match (node_k, policy_net.as_deref(), node_random_seed) {
        (0, _, _) => None,
        (_, Some(_), Some(_)) => return Err(PyValueError::new_err("pass policy_net or node_random_seed, not both")),
        (k, Some(p), None) => Some(vgc_solver::NodePolicy::Net { net: std::sync::Arc::clone(&p.inner), k }),
        (k, None, Some(seed)) => Some(vgc_solver::NodePolicy::Random { seed, k }),
        (_, None, None) => return Err(PyValueError::new_err("node_k > 0 needs policy_net or node_random_seed")),
    };
    let net = value_net.as_deref().map(|n| std::sync::Arc::clone(&n.inner));
    let w = weights.unwrap_or_else(|| vec![1.0; battles.len()]);
    if w.len() != battles.len() || w.iter().any(|x| !x.is_finite() || *x < 0.0) {
        return Err(PyValueError::new_err("weights: one finite non-negative weight per battle"));
    }
    if chance_samples == Some(0) {
        return Err(PyValueError::new_err("chance_samples must be >= 1"));
    }
    let side_ref = match side {
        "p1" => core::SideRef::P1,
        "p2" => core::SideRef::P2,
        s => return Err(PyValueError::new_err(format!("side={s:?} (\"p1\" | \"p2\")"))),
    };
    let joints = |js: Vec<Vec<LegalChoice>>| -> PyResult<Vec<Vec<core::Choice>>> {
        js.iter().map(|j| j.iter().map(choice_from_tuple).collect()).collect()
    };
    let own_menu = own_menu.map(joints).transpose()?;
    let opp_menus: Vec<Option<Vec<Vec<core::Choice>>>> = match opp_menus {
        Some(v) => {
            if v.len() != battles.len() {
                return Err(PyValueError::new_err("opp_menus: one entry (or None) per battle"));
            }
            v.into_iter().map(|m| m.map(joints).transpose()).collect::<PyResult<_>>()?
        }
        None => Vec::new(),
    };
    let cfg = vgc_solver::BeliefConfig {
        solver: vgc_solver::SolverConfig {
            max_depth: max_depth.max(1),
            node_budget: u64::MAX,
            deadline: Some(t0 + std::time::Duration::from_millis(time_budget_ms)),
            replay_budget,
            chance_compression: compress.then_some(vgc_solver::ChanceCompression { mass_eps, max_combos }),
            outcome_classes,
            chance_samples,
            ..vgc_solver::SolverConfig::default()
        },
        own_menu,
        opp_menus,
        anytime,
        memo_leaf: leaf.is_some(),
        node_policy,
    };
    let owned: Vec<core::Battle> = battles.iter().map(|b| b.inner.clone()).collect();
    let callback_err: std::cell::RefCell<Option<PyErr>> = std::cell::RefCell::new(None);
    let run = |leaf_fn: &mut dyn FnMut(&[&core::Battle]) -> Vec<f64>| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let worlds: Vec<(&core::Battle, f64)> = owned.iter().zip(w.iter().copied()).collect();
            vgc_solver::belief_solve(&worlds, side_ref, &cfg, leaf_fn)
        }))
        .map_err(|e| {
            e.downcast_ref::<&str>().map(|s| s.to_string())
                .or_else(|| e.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "solver panicked".into())
        })
    };
    let r = match &leaf {
        None if net.is_some() => py.allow_threads(|| {
            let net = net.as_deref().unwrap();
            let mut scratch = net.new_scratch();
            run(&mut |states: &[&core::Battle]| states.iter().map(|b| net.value(b, &mut scratch)).collect())
        }),
        None => py.allow_threads(|| run(&mut vgc_solver::belief::batch_leaf(vgc_solver::hp_ratio_leaf))),
        Some(cb) => {
            let mut f = |states: &[&core::Battle]| -> Vec<f64> {
                if callback_err.borrow().is_some() {
                    return vec![0.0; states.len()];
                }
                match eval_batch_py(py, cb, states) {
                    Ok(v) => v,
                    Err(e) => {
                        *callback_err.borrow_mut() = Some(e);
                        vec![0.0; states.len()]
                    }
                }
            };
            run(&mut f)
        }
    };
    if let Some(e) = callback_err.borrow_mut().take() {
        return Err(e);
    }
    let r = match r {
        Ok(r) => r,
        Err(msg) => {
            let d = solver_error_dict(py, &msg, t0)?;
            d.set_item("chosen", py.None())?;
            return Ok(d);
        }
    };
    let joint_py = |j: &Vec<core::Choice>| -> Vec<LegalChoice> { j.iter().map(choice_to_tuple).collect() };
    let pairs = |v: &[(Vec<core::Choice>, f64)]| -> PyResult<Bound<'py, PyList>> {
        let out = PyList::empty(py);
        for (j, x) in v {
            out.append((joint_py(j), *x))?;
        }
        Ok(out)
    };
    let d = PyDict::new(py);
    d.set_item("chosen", r.chosen.as_ref().map(joint_py))?;
    d.set_item("value_own", r.value)?;
    d.set_item("policy", pairs(&r.policy)?)?;
    d.set_item("action_values", pairs(&r.action_values)?)?;
    let opp = PyList::empty(py);
    for pol in &r.opp_policies {
        opp.append(pairs(pol)?)?;
    }
    d.set_item("opp_policies", opp)?;
    d.set_item("world_values", r.world_values.iter().map(|v| if v.is_finite() { Some(*v) } else { None }).collect::<Vec<_>>())?;
    d.set_item("weights", r.weights.clone())?;
    d.set_item("exploitability", r.exploitability)?;
    d.set_item("converged", r.converged)?;
    d.set_item("depth_completed", r.depth_completed)?;
    d.set_item("exact", r.exact)?;
    d.set_item("iterations", r.iterations)?;
    d.set_item("own_actions", r.own_actions.len())?;
    d.set_item("opp_actions", r.opp_action_counts.clone())?;
    d.set_item("truncated", r.truncated.is_some())?;
    d.set_item("truncation_reason", r.truncated.map(|t| t.as_str()))?;
    d.set_item("elapsed_ms", t0.elapsed().as_secs_f64() * 1000.0)?;
    d.set_item("root_cells", r.stats.root_cells)?;
    d.set_item("cells", r.stats.solver.cells)?;
    d.set_item("leaf_states", r.stats.leaf_states)?;
    d.set_item("leaf_batches", r.stats.leaf_batches)?;
    d.set_item("leaf_memo_hits", r.stats.leaf_memo_hits)?;
    d.set_item("nodes", r.stats.solver.nodes_visited)?;
    d.set_item("raw_combos", r.stats.solver.raw_combos)?;
    d.set_item("chance_mass_dropped_max", r.stats.solver.chance_mass_dropped_max)?;
    d.set_item("interior_menu_calls", r.stats.interior_menu_calls)?;
    d.set_item("interior_menu_fallbacks", r.stats.interior_menu_fallbacks)?;
    Ok(d)
}

/// Shallow "safe KO" search (vgc_solver::solve_safe_ko): our joint action
/// that, against EVERY opponent joint reply (pure, worst case) with chance
/// weighted, knocks out at least one opposing mon within `horizon` turns
/// while none of `side`'s mons faints. An action passes at
/// P >= `threshold`. Horizons deepen 1..=horizon inside `time_budget_ms` /
/// `replay_budget`; a cut-short horizon is discarded. Compressed chance
/// mass that was dropped counts as failure (a lower bound).
///
/// ```text
/// {"chosen": [choice_tuple, ...] | None, "chosen_p": float | None,
///  "horizon_completed": int (0 = no result), "truncated": bool,
///  "truncation_reason": str | None, "elapsed_ms": float, "cells": int,
///  "chance_mass_dropped_max": float,
///  "actions": [[joint, p, passed], ...]}   # p exact if passed, else an upper bound < threshold
/// ```
#[pyfunction]
#[pyo3(signature = (battle, side = "p1", time_budget_ms = 1500, horizon = 2, threshold = 0.9, compress = true, mass_eps = 0.01, max_combos = 64, replay_budget = None))]
#[allow(clippy::too_many_arguments)]
fn solve_safe_ko<'py>(
    py: Python<'py>,
    battle: PyRef<'py, PyBattle>,
    side: &str,
    time_budget_ms: u64,
    horizon: u32,
    threshold: f64,
    compress: bool,
    mass_eps: f64,
    max_combos: usize,
    replay_budget: Option<u64>,
) -> PyResult<Bound<'py, PyDict>> {
    let t0 = std::time::Instant::now();
    let side_ref = match side {
        "p1" => core::SideRef::P1,
        "p2" => core::SideRef::P2,
        s => return Err(PyValueError::new_err(format!("side={s:?} (\"p1\" | \"p2\")"))),
    };
    let cfg = vgc_solver::SafeKoConfig {
        horizon,
        threshold,
        deadline: Some(t0 + std::time::Duration::from_millis(time_budget_ms)),
        replay_budget,
        chance_compression: compress.then_some(vgc_solver::ChanceCompression { mass_eps, max_combos }),
        ..vgc_solver::SafeKoConfig::default()
    };
    let owned = battle.inner.clone();
    let r = py.allow_threads(|| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| vgc_solver::solve_safe_ko(&owned, side_ref, &cfg)))
            .map_err(|e| {
                e.downcast_ref::<&str>().map(|s| s.to_string())
                    .or_else(|| e.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "solver panicked".into())
            })
    });
    let r = match r {
        Ok(r) => r,
        Err(msg) => {
            let d = solver_error_dict(py, &msg, t0)?;
            d.set_item("chosen", py.None())?;
            d.set_item("chosen_p", py.None())?;
            d.set_item("horizon_completed", 0)?;
            d.set_item("actions", PyList::empty(py))?;
            return Ok(d);
        }
    };
    let joint_py = |j: &Vec<core::Choice>| -> Vec<LegalChoice> { j.iter().map(choice_to_tuple).collect() };
    let acts = PyList::empty(py);
    for a in &r.actions {
        acts.append((joint_py(&a.joint), a.p, a.passed))?;
    }
    let d = PyDict::new(py);
    d.set_item("chosen", r.chosen.as_ref().map(joint_py))?;
    d.set_item("chosen_p", r.chosen_p)?;
    d.set_item("horizon_completed", r.horizon_completed)?;
    d.set_item("truncated", r.truncated.is_some())?;
    d.set_item("truncation_reason", r.truncated.map(|t| t.as_str()))?;
    d.set_item("elapsed_ms", t0.elapsed().as_secs_f64() * 1000.0)?;
    d.set_item("cells", r.cells)?;
    d.set_item("chance_mass_dropped_max", r.chance_mass_dropped_max)?;
    d.set_item("actions", acts)?;
    Ok(d)
}

/// Bridge one batched leaf call into Python: build a `list[dict]` of
/// observations, invoke the callable, coerce the returned `list[float]`
/// back to a `Vec<f64>`. Errors (wrong length, non-float, exception in
/// the callback) surface as `PyErr` for the caller to re-raise.
fn eval_batch_py(
    py: Python<'_>,
    leaf: &PyObject,
    states: &[&core::Battle],
) -> PyResult<Vec<f64>> {
    let obs = PyList::empty(py);
    for b in states {
        obs.append(build_observation(py, b)?)?;
    }
    let result = leaf.call1(py, (obs,))?;
    let scores: Vec<f64> = result.extract(py)?;
    if scores.len() != states.len() {
        return Err(PyValueError::new_err(format!(
            "leaf returned {} scores for {} states",
            scores.len(),
            states.len()
        )));
    }
    Ok(scores)
}

/// Build the Battle JSON a kcheck board describes, for
/// `Battle.from_position` (docs/protocol.md, builder table).
///
/// `board` is a kcheck board (`own_active` / `opp_active` / `own_bench` /
/// `opp_bench` / `field`, mimikyu audit/litmus/kcheck/schema.py); `sets`
/// gives each mon's full set (`species`, `nature`, `evs` or Champions `sps`,
/// `ivs`, `item`, `ability`, `moves`, `tera`), as `{"own_active": [set, set],
/// "own_bench": [...], "opp_active": [...], "opp_bench": [...]}` or
/// `{"own": {species: set}, "opp": {species: set}}`; a missing set falls back
/// to the board mon's kit with a neutral nature and no EVs. Team indices are
/// the actives in board order, then the bench. `side_of_own="p2"` plays the
/// board's own side as p2. Raises ValueError on a board it cannot build.
/// Returns the JSON (with the format id, which `from_position` reads).
#[pyfunction]
#[pyo3(signature = (board, sets = None, format = "gen9championsvgc2026regmc", side_of_own = "p1"))]
fn position_from_board(py: Python<'_>, board: &Bound<'_, PyAny>, sets: Option<&Bound<'_, PyAny>>, format: &str, side_of_own: &str) -> PyResult<String> {
    let to_value = |v: &Bound<'_, PyAny>| -> PyResult<serde_json::Value> {
        let text: String = match v.extract::<String>() {
            Ok(s) => s,
            Err(_) => py.import("json")?.call_method1("dumps", (v,))?.extract()?,
        };
        serde_json::from_str(&text).map_err(|e| PyValueError::new_err(e.to_string()))
    };
    let board = to_value(board)?;
    let sets = match sets {
        Some(s) if !s.is_none() => to_value(s)?,
        _ => serde_json::Value::Null,
    };
    let own = match side_of_own {
        "p1" => core::SideRef::P1,
        "p2" => core::SideRef::P2,
        other => return Err(PyValueError::new_err(format!("side_of_own must be \"p1\" or \"p2\", got {other:?}"))),
    };
    let b = core::ps_board::position_from_board(&board, &sets, format, own).map_err(PyValueError::new_err)?;
    let mut v = serde_json::to_value(&b).map_err(|e| PyValueError::new_err(e.to_string()))?;
    v["format_id"] = serde_json::Value::String(format.to_ascii_lowercase());
    serde_json::to_string(&v).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Priors loaded so far, by spec ("default" resolves per format at use).
fn prior_for(spec: &str) -> PyResult<std::sync::Arc<vgc_engine_replay::prior::Prior>> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<vgc_engine_replay::prior::Prior>>>> = OnceLock::new();
    let key = if spec.is_empty() { "default".to_string() } else { spec.to_string() };
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(p) = cache.lock().unwrap().get(&key) {
        return Ok(p.clone());
    }
    let p = Arc::new(vgc_engine_replay::prior::Prior::load(&key).map_err(PyValueError::new_err)?);
    cache.lock().unwrap().insert(key, p.clone());
    Ok(p)
}

/// Any JSON-able Python value (or a JSON string) -> `serde_json::Value`.
fn py_json(py: Python<'_>, v: &Bound<'_, PyAny>) -> PyResult<serde_json::Value> {
    let text: String = match v.extract::<String>() {
        Ok(s) => s,
        Err(_) => py.import("json")?.call_method1("dumps", (v,))?.extract()?,
    };
    serde_json::from_str(&text).map_err(|e| PyValueError::new_err(format!("json: {e}")))
}

/// Full sets: a Showdown export, a JSON team list, or a list of dicts.
fn py_sets(py: Python<'_>, v: &Bound<'_, PyAny>) -> PyResult<Vec<core::TeamMember>> {
    if let Ok(text) = v.extract::<String>() {
        if !text.trim_start().starts_with('[') {
            return core::parse_showdown_export(&text).map_err(|e| PyValueError::new_err(format!("sets: {e}")));
        }
    }
    serde_json::from_value(py_json(py, v)?).map_err(|e| PyValueError::new_err(format!("sets: {e}")))
}

/// Rebuild the battle at the start of turn `turn` of a real replay (docs/protocol.md,
/// "Start from a real replay") and open its PS session there.
///
/// `log`: a replay's `log` text, a replay JSON dict, PS's raw `battle.log`
/// (`|split|` pairs), one player's stream (a list of lines or text), or a
/// mimikyu ps_bot decision dict (`decide_payload.live`). `prior`: `None` /
/// `"default"` (per format: Reg M-C -> Smogon 2026-09 M-C at 1500, Reg M-B ->
/// 2026-08 M-B), `"none"`, an embedded prior id such as
/// `"smogon:2026-09/gen9championsvgc2026regmc-1500"` (`a+b` chains a
/// fallback), or a stats file path. The report names the resolved id and
/// its SHA-256 (`prior`, `prior_sha256`). `viewer`: `"p1"` / `"p2"` fills the opponent's hidden info from that
/// player's view only. `stop="replace"` stops at the faint replacement
/// before turn `turn`. `sets`: `{"p1": export | [dicts], "p2": ...}`.
/// `request`: a `|request|` dict (its `side.id` says whose) or
/// `{"p1": ..., "p2": ...}`. `lookahead=True` also uses set facts revealed
/// after the stop. `prior_sample_seed`: sample the prior-filled fields
/// (spread and nature, unrevealed moves, item, ability) from the prior,
/// deterministically per seed, instead of taking the most likely.
/// `ally_targets`: see `Battle.from_teams` (default off).
/// The report is `battle.reconstruction_report()`.
#[pyfunction]
#[pyo3(signature = (log, turn = None, prior = None, ps_seed = None, viewer = None, stop = None, sets = None, request = None, lookahead = false, format = None, protocol = "ps", player_names = None, prior_sample_seed = None, ally_targets = false))]
#[allow(clippy::too_many_arguments)]
fn position_from_replay(
    py: Python<'_>,
    log: &Bound<'_, PyAny>,
    turn: Option<u32>,
    prior: Option<&str>,
    ps_seed: Option<&str>,
    viewer: Option<&str>,
    stop: Option<&str>,
    sets: Option<&Bound<'_, PyAny>>,
    request: Option<&Bound<'_, PyAny>>,
    lookahead: bool,
    format: Option<&str>,
    protocol: &str,
    player_names: Option<(String, String)>,
    prior_sample_seed: Option<u64>,
    ally_targets: bool,
) -> PyResult<PyBattle> {
    use vgc_engine_replay::position::{parse_input, reconstruct, ReconOptions, Stop};
    let text: String = if let Ok(s) = log.extract::<String>() {
        s
    } else if let Ok(lines) = log.extract::<Vec<String>>() {
        lines.join("\n")
    } else {
        py.import("json")?.call_method1("dumps", (log,))?.extract()?
    };
    let input = parse_input(&text).map_err(PyValueError::new_err)?;
    let turn = turn.or(input.turn).ok_or_else(|| PyValueError::new_err("turn is required"))?;
    let mut o = ReconOptions::new(turn);
    o.stop = match stop {
        None => input.stop.unwrap_or(Stop::Move),
        Some("move") => Stop::Move,
        Some("replace") => Stop::Replace,
        Some(s) => return Err(PyValueError::new_err(format!("stop={s:?} (\"move\" | \"replace\")"))),
    };
    o.viewer = match viewer {
        None => None,
        Some("p1") => Some(core::SideRef::P1),
        Some("p2") => Some(core::SideRef::P2),
        Some(v) => return Err(PyValueError::new_err(format!("viewer={v:?} (\"p1\" | \"p2\")"))),
    };
    o.lookahead = lookahead;
    o.prior_sample_seed = prior_sample_seed;
    o.format = format.map(str::to_string);
    if let Some((side, r)) = input.request.clone() {
        o.requests[side as usize] = Some(r);
    }
    if let Some(r) = request.filter(|r| !r.is_none()) {
        let v = py_json(py, r)?;
        if v.get("side").is_some() {
            let k = if v.pointer("/side/id").and_then(|x| x.as_str()) == Some("p2") { 1 } else { 0 };
            o.requests[k] = Some(v);
        } else {
            for (k, key) in ["p1", "p2"].iter().enumerate() {
                if let Some(x) = v.get(*key).filter(|x| !x.is_null()) {
                    o.requests[k] = Some(x.clone());
                }
            }
        }
    }
    if let Some(sd) = sets.filter(|x| !x.is_none()) {
        let d = sd.downcast::<PyDict>().map_err(|_| PyValueError::new_err("sets is a dict {\"p1\": ..., \"p2\": ...}"))?;
        for (k, key) in ["p1", "p2"].iter().enumerate() {
            if let Some(v) = d.get_item(*key)?.filter(|v| !v.is_none()) {
                o.sets[k] = Some(py_sets(py, &v)?);
            }
        }
    }
    let prior = prior_for(prior.unwrap_or("default"))?;
    let rec = py.allow_threads(|| reconstruct(&input.lines, &o, &prior)).map_err(|e| PyValueError::new_err(format!("position_from_replay: {e}")))?;
    let report = serde_json::to_string(&rec.report).map_err(|e| PyValueError::new_err(e.to_string()))?;
    let names = player_names.or_else(|| match (&rec.player_names[0], &rec.player_names[1]) {
        (Some(a), Some(b)) => Some((a.clone(), b.clone())),
        _ => None,
    });
    let mut battle = rec.battle;
    battle.ally_targets = ally_targets;
    let mut b = PyBattle::open_position(battle, Some(rec.format_id.clone()), ps_seed, rec.prefix, None, false, protocol, Some(&rec.format_id), names)?;
    b.report = Some(report);
    Ok(b)
}

/// Layout and vocabulary of the value-net features (`vgc_solver::value_net`):
/// sizes, the column -> embedding-table map and the dex slugs, as a dict.
#[pyfunction]
fn value_net_spec(py: Python<'_>) -> PyResult<PyObject> {
    let text = vgc_solver::value_net::spec_json().to_string();
    Ok(py.import("json")?.call_method1("loads", (text,))?.unbind())
}

/// A writable, C-contiguous buffer of `T` with exactly `n` items, as a slice.
fn buffer_mut<'a, T: pyo3::buffer::Element>(buf: &'a pyo3::buffer::PyBuffer<T>, n: usize, what: &str) -> PyResult<&'a mut [T]> {
    if buf.readonly() || !buf.is_c_contiguous() || buf.item_count() != n {
        return Err(PyValueError::new_err(format!(
            "{what}: need a writable C-contiguous buffer of {n} items, got {} (readonly={})",
            buf.item_count(),
            buf.readonly()
        )));
    }
    // SAFETY: the buffer is writable, C-contiguous, holds exactly `n` items of
    // `T` (PyBuffer::get checked the format), and the caller holds the GIL
    // for the slice's lifetime, so no other Python code touches it.
    Ok(unsafe { std::slice::from_raw_parts_mut(buf.buf_ptr() as *mut T, n) })
}

/// Encode battles into caller-owned arrays, without copies:
/// `cats` int32 `(len(battles), n_cat)`, `nums` float32
/// `(len(battles), n_num)` (`value_net_spec()` has the sizes). Any
/// writable C-contiguous buffer works (numpy arrays, torch CPU tensors'
/// `.numpy()`). Full state of both sides; no protocol history.
#[pyfunction]
fn value_net_encode(battles: Vec<PyRef<'_, PyBattle>>, cats: &Bound<'_, PyAny>, nums: &Bound<'_, PyAny>) -> PyResult<()> {
    use vgc_solver::value_net::{encode, N_CAT, N_NUM};
    let cb = pyo3::buffer::PyBuffer::<i32>::get(cats)?;
    let nb = pyo3::buffer::PyBuffer::<f32>::get(nums)?;
    let c = buffer_mut(&cb, battles.len() * N_CAT, "cats")?;
    let n = buffer_mut(&nb, battles.len() * N_NUM, "nums")?;
    for (i, b) in battles.iter().enumerate() {
        encode(&b.inner, &mut c[i * N_CAT..(i + 1) * N_CAT], &mut n[i * N_NUM..(i + 1) * N_NUM]);
    }
    Ok(())
}

/// Policy head on the frozen value-net trunk (`vgc_solver::PolicyNet`),
/// loaded from a `tools/value-net/pnet.py` export together with the
/// `ValueNet` it was trained on (the header's trunk hash must match that
/// file). Pass it to `solve_belief(..., policy_net=net, node_k=k)` to
/// restrict the interior of a depth-2+ search to each side's top-k joints.
#[pyclass(name = "PolicyNet", frozen)]
pub struct PyPolicyNet {
    inner: std::sync::Arc<vgc_solver::PolicyNet>,
}

fn side_arg(side: &str) -> PyResult<core::SideRef> {
    match side {
        "p1" => Ok(core::SideRef::P1),
        "p2" => Ok(core::SideRef::P2),
        s => Err(PyValueError::new_err(format!("side={s:?} (\"p1\" | \"p2\")"))),
    }
}

#[pymethods]
impl PyPolicyNet {
    #[new]
    fn new(path: &str, value_net: PyRef<'_, PyValueNet>) -> PyResult<Self> {
        let n = vgc_solver::PolicyNet::load(std::path::Path::new(path), std::sync::Arc::clone(&value_net.inner)).map_err(PyValueError::new_err)?;
        Ok(PyPolicyNet { inner: std::sync::Arc::new(n) })
    }

    /// Logit per joint (slot a score + slot b score) for `side` at `battle`.
    /// `joints` default to `joint_actions(battle, side)`; a joint not made
    /// of the slots' legal choices scores `-inf`.
    #[pyo3(signature = (battle, side = "p1", joints = None))]
    fn joint_logits(&self, py: Python<'_>, battle: &PyBattle, side: &str, joints: Option<Vec<Vec<LegalChoice>>>) -> PyResult<Vec<f32>> {
        let s = side_arg(side)?;
        let js: Vec<Vec<core::Choice>> = match joints {
            Some(js) => js.iter().map(|j| j.iter().map(choice_from_tuple).collect::<PyResult<Vec<_>>>()).collect::<PyResult<_>>()?,
            None => vgc_solver::joint_actions(&battle.inner, s),
        };
        let b = &battle.inner;
        Ok(py.allow_threads(|| self.inner.joint_logits(b, s, &js)))
    }

    /// Indices into `joints` (default `joint_actions`) of the `k` best, best first.
    #[pyo3(signature = (battle, k, side = "p1", joints = None))]
    fn top_k(&self, py: Python<'_>, battle: &PyBattle, k: usize, side: &str, joints: Option<Vec<Vec<LegalChoice>>>) -> PyResult<Vec<usize>> {
        let lg = self.joint_logits(py, battle, side, joints)?;
        Ok(vgc_solver::policy_net::top_k_of(&lg, k))
    }

    #[getter]
    fn meta(&self) -> String {
        self.inner.meta.clone()
    }
}

/// The state-only value net on the CPU (`vgc_solver::ValueNet`), loaded
/// from a `tools/value-net/export.py` weight file. Pass it to
/// `solve_endgame_anytime(..., value_net=net)` to use it as the leaf.
#[pyclass(name = "ValueNet", frozen)]
pub struct PyValueNet {
    inner: std::sync::Arc<vgc_solver::ValueNet>,
}

#[pymethods]
impl PyValueNet {
    #[new]
    fn new(path: &str) -> PyResult<Self> {
        let n = vgc_solver::ValueNet::load(std::path::Path::new(path)).map_err(PyValueError::new_err)?;
        Ok(PyValueNet { inner: std::sync::Arc::new(n) })
    }

    /// P1's leaf value per battle, in [-1, 1] (2 * P(P1 wins) - 1;
    /// terminal states exact).
    fn values(&self, battles: Vec<PyRef<'_, PyBattle>>) -> Vec<f64> {
        let mut s = self.inner.new_scratch();
        battles.iter().map(|b| self.inner.value(&b.inner, &mut s)).collect()
    }

    /// P(P1 wins) per battle (the raw net; terminal states not special-cased).
    fn win_prob(&self, battles: Vec<PyRef<'_, PyBattle>>) -> Vec<f64> {
        let mut s = self.inner.new_scratch();
        battles.iter().map(|b| 1.0 / (1.0 + (-(self.inner.logit(&b.inner, &mut s) as f64)).exp())).collect()
    }

    #[getter]
    fn param_count(&self) -> usize {
        self.inner.param_count()
    }

    #[getter]
    fn meta(&self) -> String {
        self.inner.meta.clone()
    }
}

#[pymodule]
fn vgc_engine(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyBattle>()?;
    m.add_class::<stream::PyBattleStream>()?;
    m.add_class::<stream::PyPlayerStreams>()?;
    m.add_class::<stream::PyPlayerStream>()?;
    m.add_function(wrap_pyfunction!(parse_and_verify, m)?)?;
    m.add_function(wrap_pyfunction!(position_from_board, m)?)?;
    m.add_function(wrap_pyfunction!(position_from_replay, m)?)?;
    m.add_function(wrap_pyfunction!(calc, m)?)?;
    m.add_function(wrap_pyfunction!(solve_endgame, m)?)?;
    m.add_function(wrap_pyfunction!(solve_endgame_exact, m)?)?;
    m.add_function(wrap_pyfunction!(solve_endgame_anytime, m)?)?;
    m.add_function(wrap_pyfunction!(solve_endgame_worlds, m)?)?;
    m.add_function(wrap_pyfunction!(solve_belief, m)?)?;
    m.add_function(wrap_pyfunction!(joint_actions, m)?)?;
    m.add_function(wrap_pyfunction!(solve_safe_ko, m)?)?;
    m.add_class::<PyValueNet>()?;
    m.add_class::<PyPolicyNet>()?;
    m.add_function(wrap_pyfunction!(value_net_spec, m)?)?;
    m.add_function(wrap_pyfunction!(value_net_encode, m)?)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
