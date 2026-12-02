//! Accuracy-proof harness (docs/accuracy/2026-09-accuracy-proof.md).
//!
//! Consumes full PS battles captured by `tools/accuracy/ps-battle.js` and
//! replays them into the engine two ways:
//!
//! * **keyed** — every random outcome PS drew is injected by semantic key
//!   (`Rng::OracleKeyed`), so RNG is neutralized and any state divergence is
//!   either a keying gap (an engine draw PS never recorded under that key, or
//!   vice versa) or a mechanics / harness difference. Unlike the original
//!   conformance runner this plays through faint replacements and mid-turn
//!   pivots (`Battle::decision_phases`), so whole battles are compared.
//! * **ps-rng** (feature `ps-rng`) — the engine runs on PS's own PRNG with the
//!   same seed (`Rng::Ps`), no injection at all. Both sides trace every draw;
//!   the first draw whose call differs (args or site kind) separates
//!   draw-order divergences from mechanics divergences.
//!
//! Both modes compare end-of-turn state (after replacements) per active slot:
//! species, HP, fainted, status, item, ability, boosts; plus field and side
//! conditions (see `diff_turn` in the crate root).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use vgc_engine_core::data;
use std::collections::VecDeque;
use vgc_engine_core::rng::{DrawSpace, RecordedDraw, Rng, RngDecision, RngEvent, RngKey, NO_SLOT};
use vgc_engine_core::{Battle, BattleConfig, Choice, Format, SideRef, StepResult, Target};

use crate::{build_engine_team, build_table_from, decode_slot_ref, diff_turn, Divergence, DrawRecord, TurnRecord};

// ---------------------------------------------------------------------------
// Input schema
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct AccBattle {
    #[serde(default)]
    pub id: String,
    pub format: String,
    #[serde(default)]
    pub seed: serde_json::Value,
    pub p1team: String,
    pub p2team: String,
    #[serde(default)]
    pub start_raw: Vec<RawDraw>,
    pub turns: Vec<AccTurn>,
    #[serde(rename = "_meta", default)]
    pub meta: Meta,
}

#[derive(Debug, Default, Deserialize)]
pub struct Meta {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub ended: bool,
    /// The last `|turn|N` marker PS printed. A `--max-turns` cutoff ends
    /// (forced `|tie`) at the marker after the last played turn; absent in
    /// older captures.
    #[serde(rename = "lastTurn", default)]
    pub last_turn: Option<u32>,
    #[serde(default)]
    pub errors: Vec<String>,
    #[serde(default)]
    pub choice_log: u32,
    #[serde(default)]
    pub choice_fallback: u32,
    #[serde(default)]
    pub replay: Option<String>,
    #[serde(default)]
    pub log: String,
    /// PS's raw `battle.log` with its `|split|` markers (ps-battle.js
    /// `rawlog`), the protocol-log diff target. Absent in older captures.
    #[serde(default)]
    pub rawlog: Option<String>,
    /// Every chunk PS's `getPlayerStreams` delivered (ps-battle.js
    /// `streams`): the request / player-stream diff target.
    #[serde(default)]
    pub streams: Option<PsStreams>,
    /// Every choice string each side sent, rejected ones included
    /// (ps-battle.js `cmds`): the session replay's input.
    #[serde(default)]
    pub cmds: Option<SideCmds>,
}

#[derive(Debug, Default, Deserialize)]
pub struct PsStreams {
    #[serde(default)]
    pub p1: Vec<String>,
    #[serde(default)]
    pub p2: Vec<String>,
    #[serde(default)]
    pub spectator: Vec<String>,
    #[serde(default)]
    pub omniscient: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct SideCmds {
    #[serde(default)]
    pub p1: Vec<String>,
    #[serde(default)]
    pub p2: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct AccTurn {
    #[serde(flatten)]
    pub base: TurnRecord,
    #[serde(default)]
    pub midturn: SideCmds,
    #[serde(default)]
    pub replace: SideCmds,
    #[serde(default)]
    pub raw: Vec<RawDraw>,
    #[serde(default)]
    pub has_state: bool,
}

/// One PS PRNG call from the raw trace.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RawDraw {
    pub seq: u32,
    pub turn: u32,
    pub op: String,
    #[serde(default)]
    pub a: f64,
    #[serde(default)]
    pub b: f64,
    #[serde(default)]
    pub raw: u64,
    #[serde(default)]
    pub result: f64,
    #[serde(default)]
    pub site: Vec<String>,
}

// ---------------------------------------------------------------------------
// Shared replay plumbing
// ---------------------------------------------------------------------------

fn is_doubles(format: &str) -> bool {
    format.contains("doubles") || format.contains("vgc")
}

/// Parse one PS choice (already rewritten to original team indices by the
/// driver). Supports `move N [T] [mega|terastallize]`, `switch K`, `pass`.
pub fn parse_choice_ext(s: &str, actor_slot: u8, side: SideRef) -> Result<Choice, String> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    let foe = match side {
        SideRef::P1 => SideRef::P2,
        SideRef::P2 => SideRef::P1,
    };
    let idx = |t: &str| -> Result<u8, String> {
        let n: u8 = t.parse().map_err(|_| format!("bad index {t:?}"))?;
        n.checked_sub(1).ok_or_else(|| format!("index {t:?} not 1-based"))
    };
    match parts.as_slice() {
        ["pass"] => Ok(Choice::Pass { actor_slot }),
        ["switch", k] => Ok(Choice::Switch { actor_slot, team_index: idx(k)? }),
        ["move", n, rest @ ..] => {
            let move_slot = idx(n)?;
            let mut target = None;
            let mut gimmick = "";
            for r in rest {
                match *r {
                    "mega" => gimmick = "mega",
                    "terastallize" => gimmick = "tera",
                    t => {
                        let v: i8 = t.parse().map_err(|_| format!("bad target {t:?}"))?;
                        target = Some(match v {
                            1 | 2 => Target { side: foe, slot: (v as u8) - 1 },
                            -1 | -2 => Target { side, slot: (-v as u8) - 1 },
                            _ => return Err(format!("bad target {t:?}")),
                        });
                    }
                }
            }
            Ok(match gimmick {
                "mega" => Choice::MegaEvolve { actor_slot, move_slot, target },
                "tera" => Choice::Terastallize { actor_slot, move_slot, target },
                _ => Choice::Move { actor_slot, move_slot, target },
            })
        }
        _ => Err(format!("unrecognized PS choice {s:?}")),
    }
}

fn parse_line(line: &str, side: SideRef) -> Result<Vec<Choice>, String> {
    line.split(',')
        .map(|s| s.trim())
        .enumerate()
        .filter(|(_, s)| !s.is_empty())
        .map(|(slot, s)| parse_choice_ext(s, slot as u8, side))
        .collect()
}

/// Main-phase choices plus any mid-turn forced switches (appended; the engine
/// consumes a Switch that follows a Move for the same slot as that slot's
/// pivot replacement — `Battle::apply_self_switches`).
fn turn_choices(main: &[String], mid: &[String], side: SideRef) -> Result<Vec<Choice>, String> {
    let mut out = Vec::new();
    for l in main {
        out.extend(parse_line(l, side)?);
    }
    // A mid-turn switch follows its slot's move (pivot) or turn-start switch
    // (Eject Button on the mon that just came in); the engine reads either
    // as that slot's mid-turn pick. A slot that passed has no mon to leave.
    let moved: Vec<u8> = out
        .iter()
        .filter(|c| !matches!(c, Choice::Pass { .. }))
        .map(|c| c.actor_slot())
        .collect();
    for l in mid {
        out.extend(
            parse_line(l, side)?
                .into_iter()
                .filter(|c| matches!(c, Choice::Switch { .. }) && moved.contains(&c.actor_slot())),
        );
    }
    Ok(out)
}

/// PS sends a Struggle-only request as `move 1` (sim/pokemon.ts:1109
/// getMoveRequestData). When the engine also offers that slot nothing but
/// Struggle, the move choice means Struggle. Struggle is randomNormal: PS
/// picks its foe in resolveAction's getRandomTarget, a draw the keyed oracle
/// can't attribute, so under the keyed oracle the target is read from PS's
/// `|move|` line (`log_turn`); otherwise the engine picks it.
fn struggle_choices(b: &Battle, side: SideRef, choices: &mut [Choice], log_turn: Option<(&str, u32)>) {
    const STRUGGLE: u8 = 4; // vgc-engine-core `choice::STRUGGLE_MOVE_SLOT` (private module)
    for c in choices.iter_mut() {
        let Choice::Move { actor_slot, move_slot, .. } = *c else { continue };
        if move_slot == STRUGGLE {
            continue;
        }
        let legal = b.legal_choices(side, actor_slot);
        let mut moves = legal.iter().filter_map(|l| match l {
            Choice::Move { move_slot, .. } | Choice::Terastallize { move_slot, .. } | Choice::MegaEvolve { move_slot, .. } => Some(*move_slot),
            _ => None,
        });
        let first = moves.next();
        if first == Some(STRUGGLE) && moves.all(|m| m == STRUGGLE) {
            let target = log_turn.and_then(|(log, turn)| {
                let me = format!("{}{}", if side == SideRef::P1 { "p1" } else { "p2" }, if actor_slot == 0 { 'a' } else { 'b' });
                let (_, _, tgt) = turn_context(log, turn).moves.into_iter().find(|(a, m, _)| *a == me && m == "struggle")?;
                let t_side = match tgt.get(..2)? { "p1" => SideRef::P1, "p2" => SideRef::P2, _ => return None };
                let t_slot = match tgt.get(2..3)? { "a" => 0, "b" => 1, _ => return None };
                Some(Target { side: t_side, slot: t_slot })
            });
            *c = Choice::Move { actor_slot, move_slot: STRUGGLE, target };
        }
    }
}

fn species_slug(b: &Battle, side: SideRef, slot: usize) -> Option<&'static str> {
    b.side(side).active_mon(slot).map(|m| data::SPECIES[m.species_id as usize].slug)
}

/// Species check (the base conformance diff has no identity check), then the
/// shared state diff.
fn diff_full(b: &Battle, t: &AccTurn) -> Result<Option<Divergence>, String> {
    let mut slots: Vec<&String> = t.base.state.keys().collect();
    slots.sort();
    for slot_ref in slots {
        let exp = &t.base.state[slot_ref];
        let Some(ps_sp) = exp.species.as_deref() else { continue };
        let Some((side, slot)) = decode_slot_ref(slot_ref) else { continue };
        let eng = species_slug(b, side, slot).unwrap_or("none");
        // PS keeps a cosmetic forme's own id (florgesyellow) in state; the
        // engine loads it as its base row. Equal only for that exact pair.
        let cosmetic = b.side(side).active_mon(slot).is_some_and(|m| data::cosmetic_base(ps_sp) == Some(m.species_id));
        if eng != ps_sp && !cosmetic && !exp.fainted {
            return Ok(Some(Divergence {
                turn: t.base.turn,
                slot: slot_ref.clone(),
                field: "species",
                engine: eng.to_string(),
                ps: ps_sp.to_string(),
            }));
        }
    }
    diff_turn(b, &t.base)
}

fn diff_terminal(b: &Battle, t: &AccTurn) -> Option<Divergence> {
    let mut slots: Vec<&String> = t.base.state.keys().collect();
    slots.sort();
    for slot_ref in slots {
        let exp = &t.base.state[slot_ref];
        let (side, slot) = decode_slot_ref(slot_ref)?;
        let eng_fainted = b.side(side).active_mon(slot).map(|m| m.fainted || m.current_hp == 0).unwrap_or(true);
        if eng_fainted != exp.fainted {
            return Some(Divergence {
                turn: t.base.turn,
                slot: slot_ref.clone(),
                field: "fainted",
                engine: eng_fainted.to_string(),
                ps: exp.fainted.to_string(),
            });
        }
    }
    None
}

/// Result of replaying one battle (either mode).
#[derive(Debug, Clone, Serialize)]
pub struct Replayed {
    pub id: String,
    pub turns_total: u32,
    pub turns_compared: u32,
    /// Turns matched before the first divergence.
    pub matched_turns: u32,
    pub divergence: Option<DivOut>,
    /// Keyed mode: engine draws that missed the table, at or before the
    /// divergence turn (or overall when clean).
    pub unmatched_upto: u32,
    pub unmatched_total: u32,
    /// Keyed mode: PS-recorded outcomes the engine never consumed, at or
    /// before the divergence turn.
    pub leftover_upto: u32,
    /// Keyed mode: engine draws the repair pass paired with an unconsumed PS
    /// outcome from the same move use (see [`replay_keyed`]).
    pub repaired: u32,
    /// Keyed mode: the divergence changes when only the fallback stream for
    /// unforced draws changes — i.e. it is caused by RNG PS never supplied.
    pub rng_sensitive: bool,
    /// Keyed mode: `turn/decision/move/actor>target` of each engine miss and
    /// PS leftover at or before the divergence turn.
    pub miss_keys: Vec<String>,
    pub leftover_keys: Vec<String>,
    /// ps-rng mode: first draw where the two traces disagree.
    pub first_draw_div: Option<DrawDiv>,
    pub engine_error: Option<String>,
    pub ended_naturally: bool,
    pub ps_errors: usize,
    pub choice_log: u32,
    pub choice_fallback: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct DivOut {
    pub turn: u32,
    pub slot: String,
    pub field: String,
    pub engine: String,
    pub ps: String,
}

impl From<Divergence> for DivOut {
    fn from(d: Divergence) -> Self {
        DivOut { turn: d.turn, slot: d.slot, field: d.field.to_string(), engine: d.engine, ps: d.ps }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DrawDiv {
    /// Position in the whole-battle draw sequence.
    pub global_index: usize,
    pub turn: u32,
    /// Index of the draw within its turn.
    pub index: usize,
    pub ps: Option<String>,
    pub engine: Option<String>,
    pub ps_kind: String,
    pub engine_kind: String,
}

/// The brought-team size PS printed for `side` (`"p1"` / `"p2"`):
/// `|teamsize|<side>|<n>` at `start` (sim/battle.ts:2670-2674), after the
/// `team` actions rebuilt `side.pokemon` from the picks (sim/side.ts:
/// 1031-1095, sim/battle.ts:2750-2757). `None` when absent or malformed.
fn brought_team_size(log: &str, side: &str) -> Option<usize> {
    log.lines().find_map(|l| {
        let mut f = l.strip_prefix("|teamsize|")?.split('|');
        if f.next()? != side {
            return None;
        }
        f.next()?.trim().parse().ok()
    })
}

/// Team preview: cut each side to the mons PS brought. PS constructs every
/// exported mon at `>player` (sim/side.ts:241-246, :302-309), so this runs
/// after `Battle::with_rng` and the construction-time gender draws still
/// walk the whole export. Keeping the export's FIRST `n` mons assumes the
/// identity pick (`team 123...`) that `ps-battle.js` / `ps-dist.js` send;
/// it also keeps every original 1-based switch index valid (`ps_order` is
/// still the identity before turn 1). A size below the active slot count,
/// or at or above the export's, leaves the team as is. Not covered: an
/// Illusion lead's disguise, chosen at construction from the full export.
fn apply_team_preview(b: &mut Battle, log: &str) {
    for (side, tag) in [(SideRef::P1, "p1"), (SideRef::P2, "p2")] {
        let Some(n) = brought_team_size(log, tag) else { continue };
        let s = match side {
            SideRef::P1 => &mut b.p1,
            SideRef::P2 => &mut b.p2,
        };
        if n >= s.format.active_count() && n < s.team.len() {
            s.team.truncate(n);
        }
    }
}

/// Drive the engine through every recorded turn. `on_turn` runs before each
/// step (e.g. to label the draw trace).
fn drive(
    acc: &AccBattle,
    rng: Rng,
    before_step: impl FnMut(&mut Battle, u32),
) -> (Battle, Result<(u32, u32, Option<Divergence>, bool), String>) {
    drive_with(acc, rng, before_step, None)
}

/// Team-preview picks PS made: the identity pick of the brought size
/// (see [`apply_team_preview`]); an empty list keeps a side's team.
fn identity_picks(acc: &AccBattle, active: usize, sizes: [usize; 2]) -> [Vec<u8>; 2] {
    let pick = |tag: &str, len: usize| match brought_team_size(&acc.meta.log, tag) {
        Some(n) if n >= active && n < len => (0..n as u8).collect(),
        _ => Vec::new(),
    };
    [pick("p1", sizes[0]), pick("p2", sizes[1])]
}

fn drive_with(
    acc: &AccBattle,
    rng: Rng,
    mut before_step: impl FnMut(&mut Battle, u32),
    proto: Option<&vgc_engine_core::ProtocolOptions>,
) -> (Battle, Result<(u32, u32, Option<Divergence>, bool), String>) {
    let champions = vgc_engine_core::format_rules::is_champions_format(&acc.format);
    let p1 = build_engine_team(&acc.p1team, champions);
    let p2 = build_engine_team(&acc.p2team, champions);
    let format = if is_doubles(&acc.format) { Format::Doubles } else { Format::Singles };
    let (p1, p2) = match (p1, p2) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => {
            let dummy = Battle::new(BattleConfig { format, seed: 0 }, vec![], vec![]);
            return (dummy, Err(format!("team: {e}")));
        }
    };
    let mut b = match proto {
        None => {
            let mut b = Battle::with_rng(BattleConfig { format, seed: 0 }, rng, p1, p2);
            apply_team_preview(&mut b, &acc.meta.log);
            b
        }
        Some(opts) => {
            let picks = identity_picks(acc, format.active_count(), [p1.len(), p2.len()]);
            Battle::with_protocol(BattleConfig { format, seed: 0 }, rng, p1, p2, opts, &acc.format, Some(&picks))
        }
    };
    b.decision_phases = true;
    b.set_format_id(&acc.format);
    let mut matched = 0u32;
    let mut compared = 0u32;
    let mut ended = false;
    // PS stops the moment a side has nothing left; the engine finishes the
    // turn (residuals, end-of-turn heals, field timers) before reporting the
    // winner. On that terminal turn only who fainted is comparable. A
    // `--max-turns` cutoff also ends the battle, but at the next turn's
    // marker (`lastTurn` past every recorded turn): the last recorded turn
    // was fully played and gets the full diff. No marker: legacy reading.
    let last_state = acc.turns.iter().filter(|t| t.has_state).map(|t| t.base.turn).max();
    let terminal = match (acc.meta.ended, last_state, acc.meta.last_turn) {
        (true, Some(s), Some(marker)) if marker > s => None,
        (true, s, _) => s,
        (false, _, _) => None,
    };
    let res = (|| {
        for t in &acc.turns {
            before_step(&mut b, t.base.turn);
            let mut p1c = turn_choices(&t.base.choices.p1, &t.midturn.p1, SideRef::P1)?;
            let mut p2c = turn_choices(&t.base.choices.p2, &t.midturn.p2, SideRef::P2)?;
            let log_turn = b.rng_mut().is_oracle_keyed().then_some((acc.meta.log.as_str(), t.base.turn));
            struggle_choices(&b, SideRef::P1, &mut p1c, log_turn);
            struggle_choices(&b, SideRef::P2, &mut p2c, log_turn);
            let mut r = b.step(&p1c, &p2c);
            // Only when the engine itself is waiting for replacements: if its
            // state already diverged (nobody fainted), stepping PS's
            // replacement choices would run a whole extra turn.
            if !matches!(r, StepResult::Ended { .. })
                && (!t.replace.p1.is_empty() || !t.replace.p2.is_empty())
                && b.needs_replacements()
            {
                let rp1 = turn_choices(&t.replace.p1, &[], SideRef::P1)?;
                let rp2 = turn_choices(&t.replace.p2, &[], SideRef::P2)?;
                r = b.step(&rp1, &rp2);
            }
            if !t.has_state {
                // PS never snapshotted this turn (battle ended mid-turn or
                // hit the turn cap); nothing to compare.
                break;
            }
            compared += 1;
            let d = if Some(t.base.turn) == terminal { diff_terminal(&b, t) } else { diff_full(&b, t)? };
            if let Some(d) = d {
                return Ok((matched, compared, Some(d), ended));
            }
            matched += 1;
            if matches!(r, StepResult::Ended { .. }) {
                ended = true;
                break;
            }
        }
        Ok((matched, compared, None, ended))
    })();
    (b, res)
}

fn base_report(acc: &AccBattle) -> Replayed {
    Replayed {
        id: acc.id.clone(),
        turns_total: acc.turns.iter().filter(|t| t.has_state).count() as u32,
        turns_compared: 0,
        matched_turns: 0,
        divergence: None,
        unmatched_upto: 0,
        unmatched_total: 0,
        leftover_upto: 0,
        repaired: 0,
        rng_sensitive: false,
        miss_keys: vec![],
        leftover_keys: vec![],
        first_draw_div: None,
        engine_error: None,
        ended_naturally: false,
        ps_errors: acc.meta.errors.len(),
        choice_log: acc.meta.choice_log,
        choice_fallback: acc.meta.choice_fallback,
    }
}

// ---------------------------------------------------------------------------
// Keyed mode
// ---------------------------------------------------------------------------

/// Key under which PS's queue-sort speed-tie shuffles are stored. The engine
/// draws them with whatever move context is stale at turn start, so they are
/// only ever reached through the repair pass (paired by turn + Tiebreak).
fn tie_key(turn: u32) -> RngKey {
    RngKey { turn, actor: NO_SLOT, target: NO_SLOT, move_id: u16::MAX, decision: RngDecision::Tiebreak }
}

/// PS resolves speed ties with `PRNG.shuffle` inside `speedSort`, which never
/// goes through `Battle.random`, so the keyed envelopes miss them. Recover the
/// ones from `BattleQueue.sort` (action order — the only shuffle the engine
/// mirrors) from the raw trace: `shuffle` draws `random(i, end) = j`, and the
/// engine's Fisher-Yates step takes `j = i + v % span`, so `v = j - i`.
fn add_queue_tiebreaks(table: &mut HashMap<RngKey, VecDeque<RngEvent>>, acc: &AccBattle) {
    for d in acc.turns.iter().flat_map(|t| t.raw.iter()) {
        let queue_sort = d.op == "shuffle" && d.site.get(1).is_some_and(|s| s.contains("BattleQueue.sort"));
        if queue_sort {
            let v = (d.result - d.a).max(0.0) as u64;
            table.entry(tie_key(d.turn)).or_default().push_back(RngEvent::Tiebreak(v));
        }
    }
}

/// Battle start: the tie shuffle of PS runSwitch's `speedSort(allActive)`
/// (sim/battle-actions.ts:175-184), which orders the leads' SwitchIn
/// handlers. Every Fisher-Yates draw of that one sort counts (a three-way
/// tie draws twice, a four-way tie three times), but only `start_raw`
/// shuffles whose next frame is `BattleActions.runSwitch`: not team
/// preview's `BattleQueue.sort` or the `eachEvent` Updates. Offsets `j - i`
/// as for the queue sort, in draw order, keyed to the engine's start key
/// `tie_key(0)` (`Battle::lead_switch_in_order`).
fn start_switch_tiebreaks(start_raw: &[RawDraw]) -> Vec<RngEvent> {
    start_raw
        .iter()
        .filter(|d| d.op == "shuffle" && d.site.get(1).is_some_and(|s| s.starts_with("BattleActions.runSwitch@")))
        .map(|d| RngEvent::Tiebreak((d.result - d.a).max(0.0) as u64))
        .collect()
}

fn add_start_tiebreaks(table: &mut HashMap<RngKey, VecDeque<RngEvent>>, acc: &AccBattle) {
    for ev in start_switch_tiebreaks(&acc.start_raw) {
        table.entry(tie_key(0)).or_default().push_back(ev);
    }
}

/// The keyed envelopes, with PS's two-argument `random(m, n)` draws made
/// offsets from `m`. The envelope stores the result itself, while the
/// engine draws `range(n - m)` and adds `m` (confusion's `random(2, 6)`,
/// data/conditions.ts confusion onStart; partial trap's `random(5, 7)`,
/// durationCallback). Each turn's envelopes are its raw `random` /
/// `randomChance` calls, in order, so the raw trace gives `m`.
fn offset_two_arg_draws(acc: &AccBattle) -> Vec<DrawRecord> {
    let mut out = Vec::new();
    for t in &acc.turns {
        let raw: Vec<&RawDraw> = t.raw.iter().filter(|d| d.op == "random" || d.op == "randomChance").collect();
        let aligned = raw.len() == t.base.draws.len();
        for (i, d) in t.base.draws.iter().enumerate() {
            let mut d = d.clone();
            if aligned && raw[i].op == "random" && raw[i].a > 0.0 && raw[i].b > 0.0 {
                if let Some(v) = d.value.as_f64() {
                    d.value = serde_json::json!((v - raw[i].a).max(0.0) as u64);
                }
            }
            out.push(d);
        }
    }
    out
}

/// Sentinel move id for PS `this.sample(...)` draws made from a condition's
/// `onStart` (Champions sleep: data/mods/champions/conditions.ts slp
/// `startTime = this.sample([2, 3, 3])`). `sample` goes through the PRNG,
/// not `Battle.random`, so the keyed envelopes miss it; it is recovered from
/// the raw trace and handed to the engine's `range(n)` draw of the same turn
/// by the repair pass.
const CONDITION_SAMPLE: u16 = vgc_engine_core::rng::KEY_CONDITION_SAMPLE;

fn add_condition_samples(table: &mut Table, acc: &AccBattle) {
    for d in acc.turns.iter().flat_map(|t| t.raw.iter()) {
        let from_condition = d.op == "random"
            && d.site.first().is_some_and(|s| s.contains(".onStart@data/mods/champions/conditions.js"));
        if from_condition {
            let key = RngKey { turn: d.turn, actor: NO_SLOT, target: NO_SLOT, move_id: CONDITION_SAMPLE, decision: RngDecision::Range };
            table.entry(key).or_default().push_back(RngEvent::Range(d.result.max(0.0) as u32));
        }
    }
}

/// Sentinel move id for an ability's `this.sample(...)`: Moody's +2 and -1
/// picks (`data/abilities.ts` moody `onResidual`) and Trace's target
/// (trace `onUpdate`, also at battle start).
/// `ps-battle.js` routes `Battle.sample` through `Battle.random` from its own
/// wrapper, so the envelope loses the ability frame and lands under
/// `range/<none>` with no holder. They are recovered from the raw trace, taken
/// off the `<none>` queue, and handed to the engine's `Ability` draws of the
/// same turn by the repair pass.
const ABILITY_SAMPLE: u16 = u16::MAX - 3;

fn add_ability_samples(table: &mut Table, acc: &AccBattle) {
    for d in acc.start_raw.iter().chain(acc.turns.iter().flat_map(|t| t.raw.iter())) {
        let from_ability = d.op == "random"
            && d.site.first().is_some_and(|s| {
                s.contains(".onResidual@data/abilities.js") || s.contains(".onUpdate@data/abilities.js")
            });
        if !from_ability {
            continue;
        }
        let v = RngEvent::Range(d.result.max(0.0) as u32);
        let none = RngKey { turn: d.turn, actor: NO_SLOT, target: NO_SLOT, move_id: 0, decision: RngDecision::Range };
        if let Some(q) = table.get_mut(&none) {
            if let Some(pos) = q.iter().rposition(|e| *e == v) {
                q.remove(pos);
            }
        }
        // Battle-start draws (turn 0) go to turn 1, where the engine's
        // `turn() + 1` convention files them; FIFO keeps them first.
        table.entry(RngKey { move_id: ABILITY_SAMPLE, turn: d.turn.max(1), ..none }).or_default().push_back(v);
    }
}

/// Sentinel move id for PS `randomChance` gates recorded as a bool under
/// `range` (stall roll, full paralysis, Poison Touch, ...). The contract
/// stores them as `Range(1)` pass / `Range(0)` fail, which only
/// `Rng::chance_keyed` reads that way — the engine's `range(n) == 0` gates
/// read `Range(0)` as a pass. So they are parked under this sentinel (no
/// engine draw asks for it) and handed out by the repair pass, converted to
/// whatever the engine draw needs.
const BOOL_GATE: u16 = u16::MAX - 1;

fn park_bool_gates(table: &mut Table, acc: &AccBattle) {
    for d in acc.turns.iter().flat_map(|t| t.base.draws.iter()) {
        if d.decision != "range" || !d.value.is_boolean() {
            continue;
        }
        let actor = d.actor.as_deref().and_then(crate::parse_slot_ref).unwrap_or(NO_SLOT);
        let target = d.target.as_deref().and_then(crate::parse_slot_ref).unwrap_or(NO_SLOT);
        let Some(mv) = d.move_slug.as_deref().and_then(|m| data::MOVES.iter().position(|x| x.slug == m)) else { continue };
        // Fickle Beam's onBasePower gate is read by `Rng::chance_keyed`,
        // which decodes the direct `Range(1)` pass / `Range(0)` fail as is.
        // Parked, the repair pass would hand it a `range(n)` conversion
        // (fail -> Range(n-1)) that `chance_keyed` reads inverted. Any new
        // `chance_keyed` site must stay on its direct key the same way.
        if mv as u16 == data::move_id::FICKLEBEAM {
            continue;
        }
        let key = RngKey { turn: d.turn, actor, target, move_id: mv as u16, decision: RngDecision::Range };
        let pass = d.value.as_bool().unwrap_or(false);
        if let Some(q) = table.get_mut(&key) {
            // Remove the first matching bool encoding from the direct key.
            if let Some(pos) = q.iter().position(|e| *e == RngEvent::Range(pass as u32)) {
                q.remove(pos);
            }
        }
        table
            .entry(RngKey { move_id: BOOL_GATE, ..key })
            .or_default()
            .push_back(RngEvent::Crit(pass));
    }
}

/// Confusion's self-hit gate (`randomChance(33, 100)`, data/conditions.ts
/// confusion onBeforeMove) is the only `secondary` the driver records as a
/// bool. Its envelope carries PS's `activeTarget`, which for a move with no
/// chosen target (a spread move) is the foe `runMove` resolved at random; the
/// engine keys the gate on the chosen target, `NO_SLOT` there. Left on PS's
/// key, the move's own secondary roll on that foe consumes the gate and the
/// repair pass hands the gate the secondary's roll.
fn rekey_confusion_gates(table: &mut Table, acc: &AccBattle) {
    for d in acc.turns.iter().flat_map(|t| t.base.draws.iter()) {
        if d.decision != "secondary" || !d.raw_is_bool {
            continue;
        }
        let Some(pass) = d.value.as_bool() else { continue };
        let Some(target) = d.target.as_deref().and_then(crate::parse_slot_ref) else { continue };
        let actor = d.actor.as_deref().and_then(crate::parse_slot_ref).unwrap_or(NO_SLOT);
        let Some(mv) = d.move_slug.as_deref().and_then(|m| data::MOVES.iter().position(|x| x.slug == m)) else { continue };
        // normal, adjacentAlly, adjacentAllyOrSelf, adjacentFoe, any: the
        // choice names the target (sim/side.ts chooseMove) and both keys agree.
        if matches!(data::MOVES[mv].target, 0 | 2 | 3 | 4 | 10) {
            continue;
        }
        let key = RngKey { turn: d.turn, actor, target, move_id: mv as u16, decision: RngDecision::Secondary };
        let ev = RngEvent::PercentRoll(if pass { 1 } else { 100 });
        let Some(q) = table.get_mut(&key) else { continue };
        if let Some(pos) = q.iter().position(|e| *e == ev) {
            q.remove(pos);
            table.entry(RngKey { target: NO_SLOT, ..key }).or_default().push_back(ev);
        }
    }
}

/// Convert a PS-recorded outcome to what an engine draw of `space` expects.
fn convert(ev: RngEvent, space: &DrawSpace) -> Option<RngEvent> {
    match (space, ev) {
        (DrawSpace::Crit { .. }, RngEvent::Crit(b)) => Some(RngEvent::Crit(b)),
        (DrawSpace::UniformDamage { .. }, RngEvent::DamageRoll(v)) => Some(RngEvent::DamageRoll(v)),
        (DrawSpace::UniformPercent { .. }, RngEvent::PercentRoll(v)) => Some(RngEvent::PercentRoll(v)),
        // A `randomChance` gate PS logged as a bool under `range`.
        (DrawSpace::UniformPercent { .. }, RngEvent::Range(v)) if v <= 1 => {
            Some(RngEvent::PercentRoll(if v == 1 { 1 } else { 100 }))
        }
        (DrawSpace::UniformRange(n), RngEvent::Range(v)) if v < *n => Some(RngEvent::Range(v)),
        // A parked bool gate (see BOOL_GATE): the engine's `range(n)` gates
        // pass on 0; its percent gates pass on a low roll.
        (DrawSpace::UniformRange(n), RngEvent::Crit(b)) if *n > 1 => Some(RngEvent::Range(if b { 0 } else { n - 1 })),
        (DrawSpace::UniformPercent { .. }, RngEvent::Crit(b)) => Some(RngEvent::PercentRoll(if b { 1 } else { 100 })),
        (DrawSpace::Tiebreak { .. }, RngEvent::Tiebreak(v)) => Some(RngEvent::Tiebreak(v)),
        (DrawSpace::TieShuffle { .. }, RngEvent::Tiebreak(v)) => Some(RngEvent::Tiebreak(v)),
        // Recorded as `UniformRange(den)` before `RangeGate`; mapped the same.
        (DrawSpace::RangeGate { den, .. }, RngEvent::Range(v)) if v < *den => Some(RngEvent::Range(v)),
        (DrawSpace::RangeGate { den, .. }, RngEvent::Crit(b)) if *den > 1 => Some(RngEvent::Range(if b { 0 } else { den - 1 })),
        _ => None,
    }
}

type Table = HashMap<RngKey, VecDeque<RngEvent>>;

/// One keyed run: the engine, its outcome, its misses, and what PS recorded
/// that the engine never consumed (the last `n` entries of each queue, since
/// lookups pop from the front).
fn keyed_run(acc: &AccBattle, table: &Table) -> (Battle, Result<(u32, u32, Option<Divergence>, bool), String>, Vec<RecordedDraw>) {
    keyed_run_seeded(acc, table, 0xC0FFEE)
}

fn keyed_run_seeded(
    acc: &AccBattle,
    table: &Table,
    fallback: u64,
) -> (Battle, Result<(u32, u32, Option<Divergence>, bool), String>, Vec<RecordedDraw>) {
    let rng = Rng::oracle_keyed(table.clone(), fallback);
    let (mut b, res) = drive(acc, rng, |_, _| {});
    let misses = b.rng_mut().take_miss_log().unwrap_or_default();
    (b, res, misses)
}

/// Keyed replay with a repair pass. The keyed contract labels draws by
/// `(turn, actor, target, move, decision)`; a few engine sites carry a stale
/// or different label than PS's (ability procs PS logs as `range` bools, a
/// secondary PS keys on a different target, speed-tie shuffles PS never
/// routes through `Battle.random`). Each round pairs every engine draw that
/// missed the table in the earliest turn with an unconsumed PS outcome from
/// the SAME move use (same turn, actor and move; speed ties by turn) whose
/// value fits the engine's draw space, aliases it under the engine's key and
/// replays. Whatever still diverges once no pairing is left was not an
/// RNG-labelling problem. `repaired` counts the aliased draws.
pub fn replay_keyed(acc: &AccBattle) -> Replayed {
    let mut rep = base_report(acc);
    let (table, repaired, b, res, misses) = repaired_table(acc);
    rep.repaired = repaired;
    let mut b = b;
    keyed_finish(acc, &table, &mut rep, &mut b, res, misses);
    rep
}

/// The keyed oracle table after the repair pass, plus the final run.
#[allow(clippy::type_complexity)]
fn repaired_table(
    acc: &AccBattle,
) -> (Table, u32, Battle, Result<(u32, u32, Option<Divergence>, bool), String>, Vec<RecordedDraw>) {
    let draws = offset_two_arg_draws(acc);
    let (mut table, _unresolved) = build_table_from(draws.iter());
    add_queue_tiebreaks(&mut table, acc);
    add_start_tiebreaks(&mut table, acc);
    add_condition_samples(&mut table, acc);
    add_ability_samples(&mut table, acc);
    park_bool_gates(&mut table, acc);
    rekey_confusion_gates(&mut table, acc);
    let mut repaired = 0u32;
    let (mut b, mut res, mut misses) = keyed_run(acc, &table);
    for _round in 0..40 {
        if res.is_err() || misses.is_empty() {
            break;
        }
        // Pair misses turn by turn; once a turn yields a pairing, replay
        // before touching later turns (the replay can change them).
        let left = b.rng().keyed_leftovers().unwrap_or_default();
        let mut remaining: HashMap<RngKey, usize> = left.into_iter().collect();
        let mut progress = false;
        let mut turns: Vec<u32> = misses.iter().map(|m| m.key.turn).collect();
        turns.sort_unstable();
        turns.dedup();
        for turn in turns {
        for m in misses.iter().filter(|m| m.key.turn == turn) {
            let mk = m.key;
            // Candidate PS keys from the same move use, best label match first.
            let mut cands: Vec<RngKey> = remaining
                .iter()
                .filter(|(k, n)| {
                    // Same move use; speed ties by turn (the engine draws them
                    // at turn start under the previous turn's stale context).
                    **n > 0
                        && ((k.turn == mk.turn && k.actor == mk.actor && (k.move_id == mk.move_id || k.move_id == BOOL_GATE))
                            || (k.move_id == CONDITION_SAMPLE && k.turn == mk.turn && mk.decision == RngDecision::Range)
                            // A faint replacement's switch-in (Trace) runs
                            // in PS's turn N, after the engine's turn
                            // counter already moved on: `turn() + 1` keys it
                            // N + 1.
                            || (k.move_id == ABILITY_SAMPLE
                                && (k.turn == mk.turn || k.turn + 1 == mk.turn)
                                && mk.decision == RngDecision::Ability)
                            || (mk.decision == RngDecision::Tiebreak
                                && k.decision == RngDecision::Tiebreak
                                && (k.turn == mk.turn || k.turn == mk.turn + 1)))
                })
                .map(|(k, _)| *k)
                .collect();
            // Total order (turn, actor last) so HashMap iteration order can't pick
            // between equally good candidates: keeps runs reproducible.
            // Condition samples are the last resort: they carry no actor or
            // move, so any same-move-use candidate is a better match.
            cands.sort_by_key(|k| (k.move_id == CONDITION_SAMPLE, k.move_id != ABILITY_SAMPLE, k.turn != mk.turn, k.decision != mk.decision, k.target != mk.target, k.decision as u8, k.target, k.move_id, k.turn, k.actor));
            for k in cands {
                let n = remaining[&k];
                let q = table.get(&k).expect("leftover key in table");
                let idx = q.len() - n;
                if let Some(ev) = convert(q[idx], &m.space) {
                    table.get_mut(&k).unwrap().remove(idx);
                    table.entry(mk).or_default().push_back(ev);
                    *remaining.get_mut(&k).unwrap() -= 1;
                    repaired += 1;
                    progress = true;
                    break;
                }
            }
        }
        if progress {
            break;
        }
        }
        if !progress {
            break;
        }
        (b, res, misses) = keyed_run(acc, &table);
    }
    (table, repaired, b, res, misses)
}

fn keyed_finish(
    acc: &AccBattle,
    table: &Table,
    rep: &mut Replayed,
    b: &mut Battle,
    res: Result<(u32, u32, Option<Divergence>, bool), String>,
    misses: Vec<RecordedDraw>,
) {
    // Sensitivity: rerun with other fallback streams. Only draws PS never
    // supplied use the fallback, so a divergence that moves (or vanishes) with
    // it is caused by unforced RNG; one that is identical under every stream
    // is deterministic given PS's outcomes.
    if let Ok((_, _, first, _)) = &res {
        let sig = |d: &Option<Divergence>| d.as_ref().map(|d| (d.turn, d.slot.clone(), d.field, d.engine.clone()));
        let base = sig(first);
        let mut sensitive = false;
        for seed in [1u64, 2, 3, 0xDEAD_BEEF, 0x5EED] {
            let (_, r2, _) = keyed_run_seeded(acc, table, seed);
            if let Ok((_, _, d2, _)) = r2 {
                if sig(&d2) != base {
                    sensitive = true;
                    break;
                }
            }
        }
        rep.rng_sensitive = sensitive;
    }
    match res {
        Err(e) => rep.engine_error = Some(e),
        Ok((matched, compared, div, ended)) => {
            rep.matched_turns = matched;
            rep.turns_compared = compared;
            rep.ended_naturally = ended;
            let upto = div.as_ref().map(|d| d.turn).unwrap_or(u32::MAX);
            rep.divergence = div.map(Into::into);
            let keys: Vec<RngKey> = misses.iter().map(|r| r.key).collect();
            rep.unmatched_total = keys.len() as u32;
            rep.unmatched_upto = keys.iter().filter(|k| k.turn <= upto).count() as u32;
            let left: Vec<(RngKey, usize)> = b
                .rng()
                .keyed_leftovers()
                .unwrap_or_default()
                .into_iter()
                .filter(|(k, _)| k.turn <= upto && k.turn > 0)
                .collect();
            rep.leftover_upto = left.iter().map(|(_, n)| *n as u32).sum();
            rep.miss_keys = keys.iter().filter(|k| k.turn <= upto).map(key_str).collect();
            rep.leftover_keys = left.iter().map(|(k, n)| format!("{} x{n}", key_str(k))).collect();
            rep.leftover_keys.sort();
        }
    }
}

fn key_str(k: &RngKey) -> String {
    let mv = data::MOVES.get(k.move_id as usize).map(|m| m.slug).unwrap_or("?");
    let mv = if k.move_id == 0 { "<none>" } else { mv };
    let slot = |s: u8| match s {
        0 => "p1a",
        1 => "p1b",
        2 => "p2a",
        3 => "p2b",
        _ => "-",
    };
    format!("t{}/{:?}/{}/{}>{}", k.turn, k.decision, mv, slot(k.actor), slot(k.target))
}

// ---------------------------------------------------------------------------
// ps-rng mode
// ---------------------------------------------------------------------------

/// Normalized kind of a PS draw, from its semantic call site.
pub fn ps_kind(d: &RawDraw) -> String {
    let s0 = d.site.first().map(String::as_str).unwrap_or("");
    let s1 = d.site.get(1).map(String::as_str).unwrap_or("");
    let f = |s: &str| s.split('@').next().unwrap_or("").to_string();
    let fn0 = f(s0);
    if fn0.ends_with("speedSort") {
        let ctx = f(s1);
        let ctx = ctx.rsplit('.').next().unwrap_or("").to_string();
        return format!("shuffle:{ctx}");
    }
    if fn0.ends_with("randomizer") {
        return "damage".into();
    }
    if fn0.ends_with("getDamage") {
        return "crit".into();
    }
    if fn0.ends_with("hitStepAccuracy") || (fn0.ends_with("hitStepMoveHitLoop") && d.op == "randomChance") {
        return "accuracy".into();
    }
    if fn0.ends_with("secondaries") || fn0.ends_with("selfDrops") {
        return "secondary".into();
    }
    if fn0.ends_with("hitStepMoveHitLoop") {
        return "multihit".into();
    }
    if fn0.ends_with("randomFoe") || fn0.ends_with("getRandomTarget") {
        return "random_target".into();
    }
    let short = fn0.rsplit('.').next().unwrap_or("").to_string();
    let loc = s0.split('@').nth(1).unwrap_or("");
    format!("{}:{short}@{loc}", d.op)
}

/// PS-call equivalence of a draw: `random(n)` vs `random(m, n)`.
fn ps_args(d: &RawDraw) -> (u64, u64) {
    if d.op == "shuffle" || d.site.first().is_some_and(|s| s.starts_with("BattleQueue.insertChoice")) {
        // Fisher-Yates steps are compared by span: PS indexes the whole
        // queue / handler list, the engine only its own sub-list.
        return ((d.b - d.a) as u64, 0);
    }
    norm_args(d.a as u64, d.b as u64)
}

/// `random(m, n)` is `m + random(n - m)` on the same PRNG draw
/// (sim/prng.ts random), so compare by span: `random(0, n)`, `random(n)`
/// and the engine's `range(n - m)` + offset are the same call.
fn norm_args(a: u64, b: u64) -> (u64, u64) {
    if b > a { (b - a, 0) } else { (a, b) }
}

#[cfg(feature = "ps-rng")]
fn engine_kind(d: &vgc_engine_core::ps_rng::PsDraw) -> String {
    match d.op {
        "crit" => "crit".into(),
        "damage" => "damage".into(),
        "shuffle" => "shuffle".into(),
        "get_target" | "random_target" => "random_target".into(),
        "percent" if d.decision == "accuracy" || d.decision == "secondary" => d.decision.into(),
        _ => {
            let file = d.file.rsplit('/').next().unwrap_or(d.file);
            format!("{}:{file}:{}", d.op, d.line)
        }
    }
}

#[cfg(feature = "ps-rng")]
fn engine_args(d: &vgc_engine_core::ps_rng::PsDraw) -> (u64, u64) {
    match d.op {
        // random_chance logs (den, num); PS's PRNG sees random(den).
        "crit" | "chance" => (d.a as u64, 0),
        "shuffle" | "insert_choice" => ((d.b - d.a) as u64, 0),
        _ => norm_args(d.a as u64, d.b as u64),
    }
}

#[cfg(feature = "ps-rng")]
fn describe_engine(d: &vgc_engine_core::ps_rng::PsDraw) -> String {
    let mv = data::MOVES.get(d.move_id as usize).map(|m| m.slug).unwrap_or("?");
    let file = d.file.rsplit('/').next().unwrap_or(d.file);
    format!(
        "{}({},{})={} @{}:{} [actor {} move {} target {} {}]",
        d.op, d.a, d.b, d.result, file, d.line, d.actor, mv, d.target, d.decision
    )
}

pub fn describe_ps(d: &RawDraw) -> String {
    format!("{}({},{})={} @{}", d.op, d.a, d.b, d.result, d.site.join(" < "))
}

/// Replay under the engine's Showdown-compatible PRNG with the battle's seed.
#[cfg(feature = "ps-rng")]
pub fn replay_ps_rng(acc: &AccBattle) -> (Replayed, Vec<vgc_engine_core::ps_rng::PsDraw>) {
    let mut rep = base_report(acc);
    let seed = match &acc.seed {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(a) => a.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(","),
        _ => String::new(),
    };
    let mut rng = match Rng::ps(&seed) {
        Ok(r) => r,
        Err(e) => {
            rep.engine_error = Some(e.to_string());
            return (rep, vec![]);
        }
    };
    rng.ps_mut().expect("ps rng").enable_trace();
    let (mut b, res) = drive(acc, rng, |b, turn| {
        if let Some(p) = b.rng_mut().ps_mut() {
            p.set_trace_turn(turn);
        }
    });
    let trace = b.rng_mut().ps_mut().and_then(|p| p.take_trace()).unwrap_or_default();
    match res {
        Err(e) => rep.engine_error = Some(e),
        Ok((matched, compared, div, ended)) => {
            rep.matched_turns = matched;
            rep.turns_compared = compared;
            rep.ended_naturally = ended;
            rep.divergence = div.map(Into::into);
        }
    }
    rep.first_draw_div = first_draw_divergence(acc, &trace);
    (rep, trace)
}

/// Walk both traces turn by turn; report the first position whose PS-level
/// call (args) differs, or where one side has a draw the other lacks. Turn 0
/// (battle start) draws are engine-labelled 1 (the first `step` runs the lead
/// switch-ins' effects inside turn 1 in PS too), so compare on the global
/// sequence instead of per-turn buckets.
#[cfg(feature = "ps-rng")]
pub fn first_draw_divergence(
    acc: &AccBattle,
    eng: &[vgc_engine_core::ps_rng::PsDraw],
) -> Option<DrawDiv> {
    // Only compare within the turns the engine actually played.
    let last_turn = acc.turns.iter().filter(|t| t.has_state).map(|t| t.base.turn).max().unwrap_or(0);
    let ps: Vec<&RawDraw> = acc
        .start_raw
        .iter()
        .chain(acc.turns.iter().flat_map(|t| t.raw.iter()))
        .filter(|d| d.turn <= last_turn)
        .collect();
    let n = ps.len().max(eng.len());
    let mut turn_start: HashMap<u32, usize> = HashMap::new();
    for i in 0..n {
        let p = ps.get(i);
        let e = eng.get(i);
        let turn = p.map(|d| d.turn).or(e.map(|d| d.turn)).unwrap_or(0);
        let start = *turn_start.entry(turn).or_insert(i);
        let same = match (p, e) {
            (Some(p), Some(e)) => {
                p.turn == e.turn && ps_args(p) == engine_args(e) && kinds_compatible(&ps_kind(p), &engine_kind(e))
            }
            _ => false,
        };
        if !same {
            return Some(DrawDiv {
                global_index: i,
                turn,
                index: i - start,
                ps: p.map(|d| describe_ps(d)),
                engine: e.map(describe_engine),
                ps_kind: p.map(|d| ps_kind(d)).unwrap_or_else(|| "<none>".into()),
                engine_kind: e.map(engine_kind).unwrap_or_else(|| "<none>".into()),
            });
        }
    }
    None
}

/// Kinds agree when both name the same semantic draw, or when the engine side
/// is an unlabelled generic draw (its kind is a file:line) — args equality
/// then carries the comparison.
#[cfg(feature = "ps-rng")]
fn kinds_compatible(ps: &str, eng: &str) -> bool {
    let generic = |k: &str| k.contains(':') && !k.starts_with("shuffle");
    if ps == eng || generic(eng) || generic(ps) {
        return true;
    }
    ps.starts_with("shuffle") && eng == "shuffle"
}

// ---------------------------------------------------------------------------
// Divergence-turn context (for the taxonomy)
// ---------------------------------------------------------------------------

/// Everything that happened in PS's log during `turn`: moves used
/// (actor slot, move id), `[from]` effect names, and the protocol lines.
#[derive(Debug, Default, Clone, Serialize)]
pub struct TurnContext {
    pub moves: Vec<(String, String, String)>,
    pub effects: Vec<String>,
    pub lines: Vec<String>,
}

pub fn turn_context(log: &str, turn: u32) -> TurnContext {
    let mut ctx = TurnContext::default();
    let mut cur = 0u32;
    let start_tag = format!("|turn|{turn}");
    let _ = start_tag;
    for line in log.lines() {
        if let Some(n) = line.strip_prefix("|turn|") {
            cur = n.trim().parse().unwrap_or(cur);
            continue;
        }
        if cur != turn {
            continue;
        }
        if line.starts_with("|t:|") || line.is_empty() || line == "|" {
            continue;
        }
        ctx.lines.push(line.to_string());
        let parts: Vec<&str> = line.split('|').collect();
        if parts.get(1) == Some(&"move") {
            let actor = parts.get(2).map(|s| s.split(':').next().unwrap_or("").to_string()).unwrap_or_default();
            let mv = parts.get(3).map(|s| to_id(s)).unwrap_or_default();
            let tgt = parts.get(4).map(|s| s.split(':').next().unwrap_or("").to_string()).unwrap_or_default();
            ctx.moves.push((actor, mv, tgt));
        }
        for p in &parts {
            if let Some(e) = p.strip_prefix("[from] ") {
                ctx.effects.push(to_id(e.trim_start_matches("item: ").trim_start_matches("ability: ").trim_start_matches("move: ")));
            }
        }
        if matches!(parts.get(1), Some(&"-activate") | Some(&"-start") | Some(&"-fieldstart") | Some(&"-sidestart") | Some(&"-enditem") | Some(&"-item") | Some(&"-ability")) {
            if let Some(e) = parts.get(3) {
                let e = e.trim_start_matches("item: ").trim_start_matches("ability: ").trim_start_matches("move: ");
                ctx.effects.push(to_id(e));
            }
        }
    }
    ctx.effects.sort();
    ctx.effects.dedup();
    ctx
}

pub fn to_id(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
}

/// Species/item/ability of the mon in `slot_ref` at the start of `turn`
/// according to the PS protocol log (for offender attribution).
pub fn slot_mon_in_log(log: &str, slot_ref: &str, turn: u32) -> Option<String> {
    let mut cur = 0u32;
    let mut sp = None;
    let prefix = format!("{slot_ref}: ");
    for line in log.lines() {
        if let Some(n) = line.strip_prefix("|turn|") {
            cur = n.trim().parse().unwrap_or(cur);
            continue;
        }
        if cur > turn {
            break;
        }
        let parts: Vec<&str> = line.split('|').collect();
        if matches!(parts.get(1), Some(&"switch") | Some(&"drag") | Some(&"detailschange"))
            && parts.get(2).is_some_and(|p| p.starts_with(&prefix))
        {
            sp = parts.get(3).map(|d| to_id(d.split(',').next().unwrap_or("")));
        }
    }
    sp
}

// ---------------------------------------------------------------------------
// Debug dump: engine vs PS per slot per turn
// ---------------------------------------------------------------------------

/// Human-readable side-by-side of engine and PS state after every turn of a
/// keyed replay — the first thing to read when triaging a divergence.
pub fn dump_keyed(acc: &AccBattle) -> String {
    use std::fmt::Write;
    let (table, repaired, ..) = repaired_table(acc);
    let rng = Rng::oracle_keyed(table, 0xC0FFEE);
    let champions = vgc_engine_core::format_rules::is_champions_format(&acc.format);
    let format = if is_doubles(&acc.format) { Format::Doubles } else { Format::Singles };
    let mut out = String::new();
    let (p1, p2) = match (build_engine_team(&acc.p1team, champions), build_engine_team(&acc.p2team, champions)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return format!("team error: {e}"),
    };
    let mut b = Battle::with_rng(BattleConfig { format, seed: 0 }, rng, p1, p2);
    apply_team_preview(&mut b, &acc.meta.log);
    b.decision_phases = true;
    b.set_format_id(&acc.format);
    for t in &acc.turns {
        let p1c = turn_choices(&t.base.choices.p1, &t.midturn.p1, SideRef::P1);
        let p2c = turn_choices(&t.base.choices.p2, &t.midturn.p2, SideRef::P2);
        let (Ok(mut p1c), Ok(mut p2c)) = (p1c, p2c) else {
            let _ = writeln!(out, "turn {}: choice parse error", t.base.turn);
            break;
        };
        let _ = writeln!(out, "== turn {}  p1 {:?} mid {:?} rep {:?} | p2 {:?} mid {:?} rep {:?}", t.base.turn,
            t.base.choices.p1, t.midturn.p1, t.replace.p1, t.base.choices.p2, t.midturn.p2, t.replace.p2);
        let log_turn = Some((acc.meta.log.as_str(), t.base.turn));
        struggle_choices(&b, SideRef::P1, &mut p1c, log_turn);
        struggle_choices(&b, SideRef::P2, &mut p2c, log_turn);
        let mut r = b.step(&p1c, &p2c);
        if !matches!(r, StepResult::Ended { .. }) && (!t.replace.p1.is_empty() || !t.replace.p2.is_empty()) && b.needs_replacements() {
            let rp1 = turn_choices(&t.replace.p1, &[], SideRef::P1).unwrap_or_default();
            let rp2 = turn_choices(&t.replace.p2, &[], SideRef::P2).unwrap_or_default();
            r = b.step(&rp1, &rp2);
        }
        for (label, side, slot) in [("p1a", SideRef::P1, 0), ("p1b", SideRef::P1, 1), ("p2a", SideRef::P2, 0), ("p2b", SideRef::P2, 1)] {
            let eng = b.side(side).active_mon(slot).map(|m| {
                format!("{} {}/{} {:?} {:?}", data::SPECIES[m.species_id as usize].slug, m.current_hp, m.stats.hp, m.status, m.boosts)
            });
            let ps = t.base.state.get(label).map(|s| {
                format!("{} {}/{} {:?} {:?}", s.species.as_deref().unwrap_or("?"), s.hp, s.maxhp, s.status, s.boosts.map(|b| [b.atk, b.def, b.spa, b.spd, b.spe, b.accuracy, b.evasion]))
            });
            let _ = writeln!(out, "  {label} ENG {}\n      PS  {}", eng.unwrap_or_default(), ps.unwrap_or_default());
        }
        if matches!(r, StepResult::Ended { .. }) {
            let _ = writeln!(out, "  (engine: battle ended)");
            break;
        }
    }
    let _ = writeln!(out, "unmatched draws: {:?} (repair pass aliased {repaired})", b.rng().unmatched_draws());
    let mut left: Vec<String> = b
        .rng()
        .keyed_leftovers()
        .unwrap_or_default()
        .iter()
        .map(|(k, n)| format!("{} x{n}", key_str(k)))
        .collect();
    left.sort();
    for l in left {
        let _ = writeln!(out, "  PS-only (never consumed) {l}");
    }
    if let Some(log) = b.rng_mut().take_miss_log() {
        for m in log {
            let mv = data::MOVES.get(m.key.move_id as usize).map(|x| x.slug).unwrap_or("?");
            let _ = writeln!(out, "  miss t{} actor {} target {} {} {:?}", m.key.turn, m.key.actor, m.key.target, mv, m.key.decision);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Distribution mode (experiment 4): one turn from a fixed state, many seeds
// ---------------------------------------------------------------------------

/// Outcome of turn 1 as a comparable token per active slot plus the field:
/// `species:hp:status:boosts` (boosts as 7 signed ints), before any
/// end-of-turn replacement. PS's `ps-dist.js` emits the same tokens.
pub fn outcome_tokens(b: &Battle) -> Vec<String> {
    let mut out = Vec::with_capacity(5);
    for (side, slot) in [(SideRef::P1, 0usize), (SideRef::P1, 1), (SideRef::P2, 0), (SideRef::P2, 1)] {
        let tok = match b.side(side).active_mon(slot) {
            None => "none".to_string(),
            Some(m) => {
                let st = crate::status_token_pub(m.status).unwrap_or("none");
                let bo: Vec<String> = m.boosts.iter().map(|x| x.to_string()).collect();
                format!("{}:{}:{}:{}", data::SPECIES[m.species_id as usize].slug, m.current_hp, st, bo.join(","))
            }
        };
        out.push(tok);
    }
    out.push(format!(
        "w={}|t={}|tr={}",
        crate::weather_token_pub(b.weather).unwrap_or("none"),
        crate::terrain_token_pub(b.terrain).unwrap_or("none"),
        b.trick_room_turns > 0
    ));
    out
}

/// Run turn 1 of `acc` `k` times under independent engine seeds and count
/// each slot's outcome token. Returns `[slot] -> token -> count`.
pub fn distribution(acc: &AccBattle, k: u32, seed0: u64) -> Result<Vec<HashMap<String, u32>>, String> {
    let champions = vgc_engine_core::format_rules::is_champions_format(&acc.format);
    let format = if is_doubles(&acc.format) { Format::Doubles } else { Format::Singles };
    let p1 = build_engine_team(&acc.p1team, champions)?;
    let p2 = build_engine_team(&acc.p2team, champions)?;
    let t = acc.turns.first().ok_or("no turns")?;
    let p1c = turn_choices(&t.base.choices.p1, &[], SideRef::P1)?;
    let p2c = turn_choices(&t.base.choices.p2, &[], SideRef::P2)?;
    let mut hist: Vec<HashMap<String, u32>> = vec![HashMap::new(); 5];
    for i in 0..k {
        let seed = seed0 ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut b = Battle::with_rng(BattleConfig { format, seed }, Rng::new(seed), p1.clone(), p2.clone());
        apply_team_preview(&mut b, &acc.meta.log);
        b.decision_phases = true;
        b.set_format_id(&acc.format);
        b.step(&p1c, &p2c);
        for (j, tok) in outcome_tokens(&b).into_iter().enumerate() {
            *hist[j].entry(tok).or_default() += 1;
        }
    }
    Ok(hist)
}

/// Engine state after turn 1 (and its replacements) under the repaired keyed
/// oracle, as outcome tokens (`species:hp:status:boosts` per slot) plus each
/// slot's max HP — for the real-log comparison (experiment 1b).
pub fn turn1_state(acc: &AccBattle) -> Result<Vec<(String, u16)>, String> {
    let (table, ..) = repaired_table(acc);
    let champions = vgc_engine_core::format_rules::is_champions_format(&acc.format);
    let format = if is_doubles(&acc.format) { Format::Doubles } else { Format::Singles };
    let p1 = build_engine_team(&acc.p1team, champions)?;
    let p2 = build_engine_team(&acc.p2team, champions)?;
    let mut b = Battle::with_rng(BattleConfig { format, seed: 0 }, Rng::oracle_keyed(table, 0xC0FFEE), p1, p2);
    apply_team_preview(&mut b, &acc.meta.log);
    b.decision_phases = true;
    b.set_format_id(&acc.format);
    let t = acc.turns.first().ok_or("no turns")?;
    let p1c = turn_choices(&t.base.choices.p1, &t.midturn.p1, SideRef::P1)?;
    let p2c = turn_choices(&t.base.choices.p2, &t.midturn.p2, SideRef::P2)?;
    b.step(&p1c, &p2c);
    let toks = outcome_tokens(&b);
    let mut out = Vec::new();
    for (i, (side, slot)) in [(SideRef::P1, 0usize), (SideRef::P1, 1), (SideRef::P2, 0), (SideRef::P2, 1)].into_iter().enumerate() {
        let max = b.side(side).active_mon(slot).map(|m| m.stats.hp).unwrap_or(0);
        out.push((toks[i].clone(), max));
    }
    Ok(out)
}

#[cfg(test)]
mod start_tiebreak_tests {
    use super::*;

    fn shuffle(seq: u32, a: f64, b: f64, result: f64, caller: &str) -> RawDraw {
        RawDraw {
            seq,
            turn: 0,
            op: "shuffle".into(),
            a,
            b,
            raw: 0,
            result,
            site: vec!["Battle.speedSort@battle.js:443".into(), caller.into()],
        }
    }

    #[test]
    fn only_the_run_switch_shuffle_is_recovered_as_an_offset() {
        // Team preview's queue.sort and the start Update's eachEvent also
        // shuffle ties at battle start; only runSwitch orders the leads.
        let start_raw = [
            shuffle(4, 0.0, 2.0, 1.0, "BattleQueue.sort@battle-queue.js:120"),
            shuffle(6, 1.0, 3.0, 2.0, "BattleActions.runSwitch@battle-actions.js:178"),
            shuffle(7, 0.0, 2.0, 1.0, "Battle.eachEvent@battle.js:500"),
        ];
        assert_eq!(start_switch_tiebreaks(&start_raw), [RngEvent::Tiebreak(1)]);
        // random(1, 3) = 1 keeps the order: offset 0.
        let keep = [shuffle(6, 1.0, 3.0, 1.0, "BattleActions.runSwitch@battle-actions.js:178")];
        assert_eq!(start_switch_tiebreaks(&keep), [RngEvent::Tiebreak(0)]);
        assert!(start_switch_tiebreaks(&[]).is_empty());
        // A four-way tie: one runSwitch sort, three draws, all recovered in
        // order (random(0, 4) = 2, random(1, 4) = 1, random(2, 4) = 3).
        let rs = "BattleActions.runSwitch@battle-actions.js:178";
        let four = [shuffle(6, 0.0, 4.0, 2.0, rs), shuffle(7, 1.0, 4.0, 1.0, rs), shuffle(8, 2.0, 4.0, 3.0, rs)];
        assert_eq!(start_switch_tiebreaks(&four), [RngEvent::Tiebreak(2), RngEvent::Tiebreak(0), RngEvent::Tiebreak(1)]);
    }
}

#[cfg(test)]
mod bool_gate_tests {
    use super::*;

    /// A one-turn battle whose only draws are `draws` (actor p1a, target p2a).
    fn battle(draws: &[(&str, serde_json::Value)]) -> AccBattle {
        let draws: Vec<serde_json::Value> = draws
            .iter()
            .map(|(mv, value)| {
                serde_json::json!({"turn": 1, "actor": "p1a", "target": "p2a", "move": mv, "decision": "range", "value": value})
            })
            .collect();
        serde_json::from_value(serde_json::json!({
            "format": "gen9doublescustomgame", "p1team": "", "p2team": "",
            "turns": [{"turn": 1, "choices": {}, "draws": draws}],
        }))
        .expect("AccBattle")
    }

    /// The table `repaired_table` starts from: envelopes, then the parking.
    fn parked(acc: &AccBattle) -> Table {
        let (mut table, unresolved) = build_table_from(acc.turns.iter().flat_map(|t| t.base.draws.iter()));
        assert!(unresolved.is_empty(), "{unresolved:?}");
        park_bool_gates(&mut table, acc);
        table
    }

    fn key(move_id: u16) -> RngKey {
        let actor = crate::parse_slot_ref("p1a").unwrap();
        let target = crate::parse_slot_ref("p2a").unwrap();
        RngKey { turn: 1, actor, target, move_id, decision: RngDecision::Range }
    }

    fn slug(s: &str) -> u16 {
        data::MOVES.iter().position(|m| m.slug == s).unwrap() as u16
    }

    fn queue(table: &Table, k: RngKey) -> Vec<RngEvent> {
        table.get(&k).map(|q| q.iter().copied().collect()).unwrap_or_default()
    }

    /// Fickle Beam's bools stay on their direct key in the encoding
    /// `chance_keyed` decodes (`Range(1)` pass, `Range(0)` fail), in order,
    /// and nothing is parked for the repair pass to convert.
    #[test]
    fn fickle_beam_gates_stay_on_the_direct_key() {
        let t = parked(&battle(&[("ficklebeam", false.into()), ("ficklebeam", true.into())]));
        assert_eq!(queue(&t, key(data::move_id::FICKLEBEAM)), [RngEvent::Range(0), RngEvent::Range(1)]);
        assert!(queue(&t, key(BOOL_GATE)).is_empty());
    }

    /// Any other bool `range` gate is still moved to `BOOL_GATE` as
    /// `Crit(pass)`, in order, leaving its direct key empty.
    #[test]
    fn other_bool_gates_are_still_parked() {
        let t = parked(&battle(&[("protect", true.into()), ("protect", false.into())]));
        assert!(queue(&t, key(slug("protect"))).is_empty());
        assert_eq!(queue(&t, key(BOOL_GATE)), [RngEvent::Crit(true), RngEvent::Crit(false)]);
    }

    /// Numeric `range` draws are not gates and are never parked, Fickle Beam
    /// or not.
    #[test]
    fn numeric_range_draws_are_not_parked() {
        let t = parked(&battle(&[("protect", 3.into()), ("ficklebeam", 2.into())]));
        assert_eq!(queue(&t, key(slug("protect"))), [RngEvent::Range(3)]);
        assert_eq!(queue(&t, key(data::move_id::FICKLEBEAM)), [RngEvent::Range(2)]);
        assert!(queue(&t, key(BOOL_GATE)).is_empty());
    }

    /// A parked gate still converts for the engine's own gates: `range(n)`
    /// passes on 0, percent gates on a low roll.
    #[test]
    fn parked_gates_convert_for_range_and_percent_draws() {
        let range4 = DrawSpace::UniformRange(4);
        assert_eq!(convert(RngEvent::Crit(true), &range4), Some(RngEvent::Range(0)));
        assert_eq!(convert(RngEvent::Crit(false), &range4), Some(RngEvent::Range(3)));
        let pct = DrawSpace::UniformPercent { threshold: Some(30) };
        assert_eq!(convert(RngEvent::Crit(true), &pct), Some(RngEvent::PercentRoll(1)));
        assert_eq!(convert(RngEvent::Crit(false), &pct), Some(RngEvent::PercentRoll(100)));
    }
}

#[cfg(test)]
mod team_preview_tests {
    use super::*;

    const MON: &str = "Snorlax\nAbility: Thick Fat\nLevel: 50\n- Tackle";

    fn battle(format: Format, n: usize) -> Battle {
        let text = vec![MON; n].join("\n\n");
        let team = || crate::build_engine_team(&text, false).unwrap();
        Battle::with_rng(BattleConfig { format, seed: 0 }, Rng::new(1), team(), team())
    }

    fn sizes(b: &Battle) -> (usize, usize) {
        (b.p1.team.len(), b.p2.team.len())
    }

    #[test]
    fn team_size_line_is_read_per_side() {
        let log = "|gen|9\n|teamsize|p1|4\n|teamsize|p2|3\n|start\n";
        assert_eq!(brought_team_size(log, "p1"), Some(4));
        assert_eq!(brought_team_size(log, "p2"), Some(3));
        assert_eq!(brought_team_size(log, "p3"), None);
        assert_eq!(brought_team_size("", "p1"), None);
        for bad in ["|teamsize|p1|", "|teamsize|p1|four", "|teamsize|p1|-1", "|teamsize|p1", "|teamsize|"] {
            assert_eq!(brought_team_size(bad, "p1"), None, "{bad:?}");
        }
    }

    #[test]
    fn brought_size_cuts_doubles_and_singles() {
        let mut b = battle(Format::Doubles, 6);
        apply_team_preview(&mut b, "|teamsize|p1|4\n|teamsize|p2|4\n");
        assert_eq!(sizes(&b), (4, 4));
        assert_eq!(b.p1.random_switch_candidates().collect::<Vec<_>>(), [2, 3], "bench is the brought 3rd/4th");
        let mut b = battle(Format::Singles, 6);
        apply_team_preview(&mut b, "|teamsize|p1|3\n|teamsize|p2|1\n");
        assert_eq!(sizes(&b), (3, 1));
    }

    #[test]
    fn unsupported_sizes_leave_the_team() {
        for log in ["", "|teamsize|p1|6\n|teamsize|p2|6\n", "|teamsize|p1|9\n|teamsize|p2|9\n", "|teamsize|p1|x\n|teamsize|p2|\n"] {
            let mut b = battle(Format::Doubles, 6);
            apply_team_preview(&mut b, log);
            assert_eq!(sizes(&b), (6, 6), "{log:?}");
        }
        // Below the active slot count (doubles: 2) or zero: unchanged.
        let mut b = battle(Format::Doubles, 6);
        apply_team_preview(&mut b, "|teamsize|p1|1\n|teamsize|p2|0\n");
        assert_eq!(sizes(&b), (6, 6));
        let mut b = battle(Format::Singles, 6);
        apply_team_preview(&mut b, "|teamsize|p1|0\n");
        assert_eq!(sizes(&b), (6, 6));
    }
}

// ---------------------------------------------------------------------------
// Protocol-log diff
// ---------------------------------------------------------------------------

/// One battle's protocol-log comparison: the engine's `ps`-mode raw log
/// (with `|split|` triples, so every view is covered) against PS's
/// `battle.log`, after the keyed (forced-RNG) replay.
#[derive(Debug, Clone, Serialize)]
pub struct ProtoRecord {
    pub id: String,
    /// The keyed state replay is clean (the gate's population).
    pub state_clean: bool,
    pub has_rawlog: bool,
    pub identical: bool,
    pub ps_lines: usize,
    pub eng_lines: usize,
    /// Longest common subsequence of the two raw logs.
    pub lcs: usize,
    pub first_div: Option<ProtoDiv>,
    pub bucket: Option<String>,
    pub engine_error: Option<String>,
    /// PS captured the player streams (newer captures).
    pub has_streams: bool,
    /// PS `|request|`s on both player streams (updated requests after a
    /// rejected choice excluded) and how many the engine matched byte for
    /// byte, position by position.
    pub req_total: usize,
    pub req_match: usize,
    /// First mismatching request: the first differing JSON path.
    pub req_bucket: Option<String>,
    pub req_div: Option<ReqDiv>,
    /// p1 / p2 / spectator / omniscient streams identical, chunk by chunk.
    pub streams_identical: [bool; 4],
    /// First divergent p1 or p2 stream chunk.
    pub stream_bucket: Option<String>,
    pub stream_div: Option<ProtoDiv>,
    /// PS rejected a choice in this battle (`|error|` on a player stream).
    pub ps_choice_errors: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReqDiv {
    pub side: u8,
    pub index: usize,
    pub path: String,
    pub ps: String,
    pub eng: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProtoDiv {
    pub index: usize,
    pub turn: u32,
    pub ps: Option<String>,
    pub eng: Option<String>,
    pub ps_ctx: Vec<String>,
    pub eng_ctx: Vec<String>,
}

/// `|t:|` carries PS's wall clock; nothing can match it byte for byte.
fn norm_proto_line(l: &str) -> String {
    if l.starts_with("|t:|") {
        "|t:|".to_string()
    } else {
        l.to_string()
    }
}

fn lcs_len(a: &[String], b: &[String]) -> usize {
    // Trim the common prefix and suffix first: most logs differ little.
    let pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (a2, b2) = (&a[pre..], &b[pre..]);
    let suf = a2.iter().rev().zip(b2.iter().rev()).take_while(|(x, y)| x == y).count();
    let (a3, b3) = (&a2[..a2.len() - suf], &b2[..b2.len() - suf]);
    let mut prev = vec![0usize; b3.len() + 1];
    let mut cur = vec![0usize; b3.len() + 1];
    for x in a3 {
        for (j, y) in b3.iter().enumerate() {
            cur[j + 1] = if x == y { prev[j] + 1 } else { prev[j + 1].max(cur[j]) };
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    pre + suf + prev[b3.len()]
}

/// A divergence bucket signature for one raw line: its tag plus the effect
/// it names (`[from]` source, or the effect field of activate/start/...).
pub fn proto_sig(line: Option<&str>) -> String {
    let Some(l) = line else { return "<none>".into() };
    let parts: Vec<&str> = l.split('|').collect();
    let tag = parts.get(1).copied().unwrap_or("");
    if let Some(f) = parts.iter().find(|p| p.starts_with("[from]")) {
        return format!("{tag} {f}");
    }
    let field = match tag {
        "move" | "cant" => parts.get(3).copied(),
        "-fieldstart" | "-fieldend" | "-weather" => parts.get(2).copied(),
        "-activate" | "-start" | "-end" | "-item" | "-enditem" | "-ability" | "-singleturn" | "-singlemove"
        | "-sidestart" | "-sideend" | "-fail" | "-formechange" | "detailschange" | "-boost" | "-unboost"
        | "-setboost" => parts.get(3).copied(),
        _ => None,
    };
    match field {
        Some(f) => format!("{tag} {f}"),
        None => tag.to_string(),
    }
}

/// The secret line a raw index points at (a `|split|` marker's next line).
fn sig_line(lines: &[String], i: usize) -> Option<&str> {
    let l = lines.get(i)?;
    if l.starts_with("|split|") {
        lines.get(i + 1).map(String::as_str)
    } else {
        Some(l.as_str())
    }
}

/// Keyed replay with the protocol log on, diffed against PS's raw log.
/// PS's residual tie shuffles from the raw trace, for the protocol log's
/// residual order: `fieldEvent('Residual')`'s speedSort (kind 0) and the
/// weather's `eachEvent('Weather')` (kind 1).
fn residual_shuffles(acc: &AccBattle) -> Vec<(u32, u8, u32, u32, u32)> {
    let mut out = Vec::new();
    for d in acc.turns.iter().flat_map(|t| t.raw.iter()) {
        if d.op != "shuffle" {
            continue;
        }
        let at = |i: usize, p: &str| d.site.get(i).is_some_and(|s| s.starts_with(p));
        let kind = if at(1, "Battle.fieldEvent@") && at(2, "Battle.runAction@") {
            0
        } else if at(1, "Battle.eachEvent@") && d.site.get(2).is_some_and(|s| s.contains("onFieldResidual@")) {
            1
        } else {
            continue;
        };
        out.push((d.turn, kind, d.a as u32, d.b as u32, d.result as u32));
    }
    out
}

/// `|t:|` lines inside a stream chunk, normalized.
fn norm_chunk(c: &str) -> String {
    c.split('\n').map(norm_proto_line).collect::<Vec<_>>().join("\n")
}

/// A PS player-stream chunk the replay can't reproduce: the harness's own
/// rejected choices (`|error|`, sim/side.ts:527-537) and the updated request
/// an `[Unavailable choice]` re-sends (`"update":true`).
fn is_choice_noise(c: &str) -> bool {
    c.starts_with("|error|") || (c.starts_with("|request|") && c.contains(",\"update\":true"))
}

/// The first JSON path where two request strings differ (array indices
/// folded to `*` for bucketing), with both values.
pub fn json_first_diff(ps: &str, eng: &str) -> (String, String, String) {
    fn walk(a: &serde_json::Value, b: &serde_json::Value, path: &mut String) -> Option<(String, String)> {
        use serde_json::Value as V;
        match (a, b) {
            (V::Object(x), V::Object(y)) => {
                let kx: Vec<&String> = x.keys().collect();
                let ky: Vec<&String> = y.keys().collect();
                for k in x.keys() {
                    let Some(vy) = y.get(k) else {
                        path.push_str(&format!(".{k}"));
                        return Some((x[k].to_string(), "<missing>".into()));
                    };
                    let n = path.len();
                    path.push_str(&format!(".{k}"));
                    if let Some(d) = walk(&x[k], vy, path) {
                        return Some(d);
                    }
                    path.truncate(n);
                }
                for k in y.keys() {
                    if !x.contains_key(k) {
                        path.push_str(&format!(".{k}"));
                        return Some(("<missing>".into(), y[k].to_string()));
                    }
                }
                if kx != ky {
                    path.push_str(".<key order>");
                    return Some((format!("{kx:?}"), format!("{ky:?}")));
                }
                None
            }
            (V::Array(x), V::Array(y)) => {
                for (i, (vx, vy)) in x.iter().zip(y).enumerate() {
                    let n = path.len();
                    path.push_str(&format!("[{i}]"));
                    if let Some(d) = walk(vx, vy, path) {
                        return Some(d);
                    }
                    path.truncate(n);
                }
                if x.len() != y.len() {
                    path.push_str(".<len>");
                    return Some((x.len().to_string(), y.len().to_string()));
                }
                None
            }
            _ => (a != b).then(|| (a.to_string(), b.to_string())),
        }
    }
    let (Ok(a), Ok(b)) = (serde_json::from_str::<serde_json::Value>(ps), serde_json::from_str::<serde_json::Value>(eng)) else {
        return ("<unparsable>".into(), ps.chars().take(80).collect(), eng.chars().take(80).collect());
    };
    let mut path = String::new();
    match walk(&a, &b, &mut path) {
        Some((x, y)) => (path, x, y),
        None => ("<number format>".into(), String::new(), String::new()),
    }
}

/// Fold array indices out of a JSON path: `active[0].moves[2].pp` ->
/// `active[*].moves[*].pp`.
fn fold_indices(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut in_idx = false;
    for c in path.chars() {
        match c {
            '[' => {
                in_idx = true;
                out.push_str("[*]");
            }
            ']' => in_idx = false,
            _ if in_idx => {}
            _ => out.push(c),
        }
    }
    out
}

/// Diff PS's per-side requests and player / spectator / omniscient streams
/// against the engine's log stops.
fn compare_streams(rec: &mut ProtoRecord, st: &PsStreams, log: &vgc_engine_core::ProtocolLog) {
    use vgc_engine_core::ProtocolView;
    rec.ps_choice_errors = st.p1.iter().chain(&st.p2).filter(|c| c.starts_with("|error|")).count();
    let sides = [(&st.p1, ProtocolView::P1), (&st.p2, ProtocolView::P2), (&st.spectator, ProtocolView::Spectator), (&st.omniscient, ProtocolView::Omniscient)];
    for (k, (ps_chunks, view)) in sides.into_iter().enumerate() {
        let ps: Vec<String> = ps_chunks.iter().filter(|c| !is_choice_noise(c)).map(|c| norm_chunk(c)).collect();
        let eng: Vec<String> = log.stream(view, None).iter().map(|c| norm_chunk(c.text())).collect();
        if k < 2 {
            let pr: Vec<&String> = ps.iter().filter(|c| c.starts_with("|request|")).collect();
            let er: Vec<&String> = eng.iter().filter(|c| c.starts_with("|request|")).collect();
            rec.req_total += pr.len();
            for (i, p) in pr.iter().enumerate() {
                match er.get(i) {
                    Some(e) if e == p => rec.req_match += 1,
                    e => {
                        if rec.req_div.is_none() {
                            let e = e.map(|s| s.as_str()).unwrap_or("|request|");
                            let (path, a, b) = json_first_diff(&p[9..], &e[9..]);
                            rec.req_bucket = Some(fold_indices(&path));
                            rec.req_div = Some(ReqDiv { side: k as u8 + 1, index: i, path, ps: a, eng: b });
                        }
                    }
                }
            }
        }
        rec.streams_identical[k] = ps == eng;
        if k < 2 && ps != eng && rec.stream_div.is_none() {
            let i = ps.iter().zip(&eng).take_while(|(x, y)| x == y).count();
            let first_line_diff = |a: Option<&String>, b: Option<&String>| -> (Option<String>, Option<String>) {
                let la: Vec<&str> = a.map(|s| s.split('\n').collect()).unwrap_or_default();
                let lb: Vec<&str> = b.map(|s| s.split('\n').collect()).unwrap_or_default();
                let j = la.iter().zip(&lb).take_while(|(x, y)| x == y).count();
                (la.get(j).map(|s| s.to_string()), lb.get(j).map(|s| s.to_string()))
            };
            let (pl, el) = first_line_diff(ps.get(i), eng.get(i));
            let kind = |c: Option<&String>| match c {
                None => "<end>",
                Some(c) if c.starts_with("|request|") => "request",
                Some(_) => "update",
            };
            rec.stream_bucket = Some(format!(
                "p{} {}/{}: PS[{}] ENG[{}]",
                k + 1,
                kind(ps.get(i)),
                kind(eng.get(i)),
                proto_sig(pl.as_deref()),
                proto_sig(el.as_deref())
            ));
            rec.stream_div = Some(ProtoDiv {
                index: i,
                turn: 0,
                ps: pl,
                eng: el,
                ps_ctx: ps.get(i).map(|c| c.split('\n').take(12).map(|s| s.chars().take(300).collect()).collect()).unwrap_or_default(),
                eng_ctx: eng.get(i).map(|c| c.split('\n').take(12).map(|s| s.chars().take(300).collect()).collect()).unwrap_or_default(),
            });
        }
    }
}

/// The engine's `|request|` JSON per side, in order, from the keyed
/// protocol replay (the stops in its log).
pub fn engine_requests(acc: &AccBattle) -> [Vec<String>; 2] {
    let (table, _repaired, _b, _res, _misses) = repaired_table(acc);
    let opts = vgc_engine_core::ProtocolOptions {
        player_names: ["P1".to_string(), "P2".to_string()],
        ..vgc_engine_core::ProtocolOptions::new(vgc_engine_core::ProtocolMode::Ps)
    };
    let shuffles = residual_shuffles(acc);
    let mut fed = false;
    let (b, _res) = drive_with(
        acc,
        Rng::oracle_keyed(table, 0xC0FFEE),
        |b, _| {
            if !std::mem::replace(&mut fed, true) {
                b.protocol_set_oracle_shuffles(shuffles.clone());
            }
        },
        Some(&opts),
    );
    let mut out = [Vec::new(), Vec::new()];
    if let Some(l) = b.protocol_log() {
        for sp in l.sync_points() {
            out[0].push(sp.requests[0].clone());
            out[1].push(sp.requests[1].clone());
        }
    }
    out
}

pub fn replay_protocol(acc: &AccBattle) -> ProtoRecord {
    let (table, _repaired, b, res, misses) = repaired_table(acc);
    let state_clean = matches!(&res, Ok((_, _, None, _))) && misses.is_empty();
    let mut rec = ProtoRecord {
        id: acc.id.clone(),
        state_clean,
        has_rawlog: acc.meta.rawlog.is_some(),
        identical: false,
        ps_lines: 0,
        eng_lines: 0,
        lcs: 0,
        first_div: None,
        bucket: None,
        engine_error: res.as_ref().err().cloned(),
        has_streams: acc.meta.streams.is_some(),
        req_total: 0,
        req_match: 0,
        req_bucket: None,
        req_div: None,
        streams_identical: [false; 4],
        stream_bucket: None,
        stream_div: None,
        ps_choice_errors: 0,
    };
    drop(b);
    let Some(raw) = acc.meta.rawlog.as_deref() else { return rec };
    let opts = vgc_engine_core::ProtocolOptions {
        player_names: ["P1".to_string(), "P2".to_string()],
        ..vgc_engine_core::ProtocolOptions::new(vgc_engine_core::ProtocolMode::Ps)
    };
    let rng = Rng::oracle_keyed(table, 0xC0FFEE);
    let shuffles = residual_shuffles(acc);
    let mut fed = false;
    let (mut b, _res) = drive_with(
        acc,
        rng,
        |b, _| {
            if !std::mem::replace(&mut fed, true) {
                b.protocol_set_oracle_shuffles(shuffles.clone());
            }
        },
        Some(&opts),
    );
    let ps: Vec<String> = raw.split('\n').map(norm_proto_line).collect();
    if ps.last().is_some_and(|l| l == "|tie") {
        b.protocol_force_tie();
    }
    let eng: Vec<String> = b
        .protocol_log()
        .map(|l| l.raw_lines().iter().map(|x| norm_proto_line(x)).collect())
        .unwrap_or_default();
    if let (Some(st), Some(log)) = (acc.meta.streams.as_ref(), b.protocol_log()) {
        compare_streams(&mut rec, st, log);
        // PROTO_DUMP=<id>: print the engine's p1 / p2 streams (triage).
        if std::env::var("PROTO_DUMP").is_ok_and(|v| v == acc.id) {
            for v in [vgc_engine_core::ProtocolView::P1, vgc_engine_core::ProtocolView::P2] {
                for (i, c) in log.stream(v, None).iter().enumerate() {
                    eprintln!("=== ENG {v:?} chunk {i}\n{}", c.text());
                }
            }
        }
    }
    rec.ps_lines = ps.len();
    rec.eng_lines = eng.len();
    rec.identical = ps == eng;
    rec.lcs = if rec.identical { ps.len() } else { lcs_len(&ps, &eng) };
    if !rec.identical {
        let i = ps.iter().zip(&eng).take_while(|(x, y)| x == y).count();
        let turn = ps[..i.min(ps.len())]
            .iter()
            .rev()
            .find_map(|l| l.strip_prefix("|turn|").and_then(|n| n.parse::<u32>().ok()))
            .unwrap_or(0);
        let ctx = |v: &[String]| v[i.saturating_sub(4).min(v.len())..(i + 6).min(v.len())].to_vec();
        rec.bucket = Some(format!("PS[{}] ENG[{}]", proto_sig(sig_line(&ps, i)), proto_sig(sig_line(&eng, i))));
        rec.first_div = Some(ProtoDiv {
            index: i,
            turn,
            ps: ps.get(i).cloned(),
            eng: eng.get(i).cloned(),
            ps_ctx: ctx(&ps),
            eng_ctx: ctx(&eng),
        });
    }
    rec
}

// ---------------------------------------------------------------------------
// Session replay (phase 2): drive `PsSession` with PS's own choice strings
// ---------------------------------------------------------------------------

/// One battle replayed through [`vgc_engine_core::ps_session::PsSession`]:
/// the keyed RNG table, PS's choice strings as sent (rejected ones
/// included), and the session's p1 / p2 / spectator / omniscient streams
/// compared chunk by chunk with PS's.
#[derive(Debug, Clone, Serialize)]
pub struct SessionRecord {
    pub id: String,
    pub state_clean: bool,
    pub has_cmds: bool,
    /// The protocol-log replay is byte-identical (phase 1).
    pub log_identical: bool,
    pub identical: [bool; 4],
    pub bucket: Option<String>,
    pub div: Option<ProtoDiv>,
    /// Choice strings the session rejected / PS rejected.
    pub eng_errors: usize,
    pub ps_errors: usize,
    /// Commands left unfed when the session stopped asking.
    pub unfed: usize,
    /// p1 / p2 `|request|` and `|error|` chunks identical (formats whose
    /// updates the log can't match, e.g. a debug format's `|debug|`).
    pub side_chunks_identical: [bool; 2],
}

pub fn replay_session(acc: &AccBattle) -> SessionRecord {
    use vgc_engine_core::ps_session::PsSession;
    use vgc_engine_core::ProtocolView;
    let proto = replay_protocol(acc);
    let mut rec = SessionRecord {
        id: acc.id.clone(),
        state_clean: proto.state_clean,
        has_cmds: acc.meta.cmds.is_some() && acc.meta.streams.is_some(),
        log_identical: proto.identical,
        identical: [false; 4],
        bucket: None,
        div: None,
        eng_errors: 0,
        ps_errors: 0,
        unfed: 0,
        side_chunks_identical: [false; 2],
    };
    let (Some(cmds), Some(st)) = (acc.meta.cmds.as_ref(), acc.meta.streams.as_ref()) else { return rec };
    let (table, _repaired, _b, _res, _misses) = repaired_table(acc);
    let champions = vgc_engine_core::format_rules::is_champions_format(&acc.format);
    let (Ok(p1), Ok(p2)) = (build_engine_team(&acc.p1team, champions), build_engine_team(&acc.p2team, champions)) else { return rec };
    let format = if is_doubles(&acc.format) { Format::Doubles } else { Format::Singles };
    let opts = vgc_engine_core::ProtocolOptions {
        player_names: ["P1".to_string(), "P2".to_string()],
        ..vgc_engine_core::ProtocolOptions::new(vgc_engine_core::ProtocolMode::Ps)
    };
    let shuffles = residual_shuffles(acc);
    let fmt_id = acc.format.clone();
    let builder = move |picks: Option<&[Vec<u8>; 2]>| {
        let rng = Rng::oracle_keyed(table.clone(), 0xC0FFEE);
        let mut b = Battle::with_protocol(BattleConfig { format, seed: 0 }, rng, p1.clone(), p2.clone(), &opts, &fmt_id, picks);
        b.decision_phases = true;
        b.set_format_id(&fmt_id);
        b.protocol_set_oracle_shuffles(shuffles.clone());
        b
    };
    let mut s = PsSession::new(Box::new(builder));
    let feeds = [&cmds.p1, &cmds.p2];
    let mut cur = [0usize; 2];
    let mut open = [true, true];
    for _ in 0..10_000 {
        let mut progressed = false;
        for k in 0..2 {
            if s.is_ended() {
                break;
            }
            let side = if k == 0 { SideRef::P1 } else { SideRef::P2 };
            if (s.request(side).is_some() || !open[k]) && cur[k] < feeds[k].len() {
                let c = feeds[k][cur[k]].clone();
                cur[k] += 1;
                open[k] = s.choose(side, &c).is_ok();
                if !open[k] {
                    rec.eng_errors += 1;
                }
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }
    rec.unfed = (feeds[0].len() - cur[0]) + (feeds[1].len() - cur[1]);
    let ps_tie = acc.meta.rawlog.as_deref().is_some_and(|r| r.ends_with("|tie"));
    if ps_tie {
        s.force_tie();
    }
    rec.ps_errors = st.p1.iter().chain(&st.p2).filter(|c| c.starts_with("|error|")).count();
    let views = [(&st.p1, ProtocolView::P1), (&st.p2, ProtocolView::P2), (&st.spectator, ProtocolView::Spectator), (&st.omniscient, ProtocolView::Omniscient)];
    for (k, (ps_chunks, view)) in views.into_iter().enumerate() {
        let ps: Vec<String> = ps_chunks.iter().map(|c| norm_chunk(c)).collect();
        let eng: Vec<String> = s.stream(view).iter().map(|c| norm_chunk(c)).collect();
        rec.identical[k] = ps == eng;
        if k < 2 {
            let side_only = |v: &[String]| -> Vec<String> {
                v.iter().filter(|c| c.starts_with("|request|") || c.starts_with("|error|")).cloned().collect()
            };
            rec.side_chunks_identical[k] = side_only(&ps) == side_only(&eng);
        }
        if ps != eng && rec.div.is_none() {
            let i = ps.iter().zip(&eng).take_while(|(x, y)| x == y).count();
            let la: Vec<&str> = ps.get(i).map(|c| c.split('\n').collect()).unwrap_or_default();
            let lb: Vec<&str> = eng.get(i).map(|c| c.split('\n').collect()).unwrap_or_default();
            let j = la.iter().zip(&lb).take_while(|(x, y)| x == y).count();
            let kind = |c: Option<&String>| match c {
                None => "<end>",
                Some(c) if c.starts_with("|request|") => "request",
                Some(c) if c.starts_with("|error|") => "error",
                Some(_) => "update",
            };
            rec.bucket = Some(format!(
                "{view:?} {}/{}: PS[{}] ENG[{}]",
                kind(ps.get(i)),
                kind(eng.get(i)),
                proto_sig(la.get(j).copied()),
                proto_sig(lb.get(j).copied())
            ));
            rec.div = Some(ProtoDiv {
                index: i,
                turn: 0,
                ps: la.get(j).map(|x| x.chars().take(300).collect()),
                eng: lb.get(j).map(|x| x.chars().take(300).collect()),
                ps_ctx: la.iter().skip(j.saturating_sub(2)).take(6).map(|x| x.chars().take(200).collect()).collect(),
                eng_ctx: lb.iter().skip(j.saturating_sub(2)).take(6).map(|x| x.chars().take(200).collect()).collect(),
            });
        }
    }
    rec
}
