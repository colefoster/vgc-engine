//! Chance-site census for matrix cells (docs/solver/chance-classes.md).
//!
//!   chance_census <positions.jsonl> [--from A] [--to B] [--cells N] [--cap C] [--no-ref]
//!
//! Per sampled `(position, joint action)` cell, one JSON line:
//! - `sites`: every recorded draw site of the record pass as
//!   `[kind, current outcomes, raw outcomes, classes with others pinned]`.
//!   "classes with others pinned" = distinct canonical states when only this
//!   site varies over its raw outcomes and every other site keeps the
//!   recorded value: the most a per-site outcome-class split could save.
//! - `cur`: the lossless enumerator as shipped (segments + mutual-focus
//!   tensor): replays (lazy passes included), distinct states.
//! - `ref`: the full cross product (segments and tensor off): replays,
//!   states, and whether `cur`'s frontier equals it (same canonical states,
//!   probabilities within 1e-9).
//! Cells over `--cap` combinations are reported as `over`.
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::BufRead;
use std::time::Instant;

use serde_json::{json, Value};
use vgc_engine_core::{set_ko_split_disabled, Battle, DrawSpace, Rng, RngEvent, RngKey, SideRef};
use vgc_solver::budget::{replays_left, BudgetGuard};
use vgc_solver::{enumerate_outcomes_bounded, joint_actions, set_joint_collapse_disabled, EnumerateOpts, OutcomeFrontier};

const LOSSLESS: EnumerateOpts = EnumerateOpts { lossy_damage_3bucket: false, auto_lossy_damage_threshold: None };

fn read_battle(s: &str) -> Option<Battle> {
    let mut b = serde_json::from_str::<Battle>(s).ok().or_else(|| {
        let mut v: Value = serde_json::from_str(s).ok()?;
        v["rng"] = serde_json::to_value(Rng::new(0)).ok()?;
        serde_json::from_value(v).ok()
    })?;
    b.rehydrate_caches();
    Some(b)
}

fn kind(d: &vgc_engine_core::RecordedDraw) -> String {
    match d.space {
        DrawSpace::UniformRange(n) => format!("range{n}:{:?}:{}", d.key.decision, d.key.move_id),
        DrawSpace::UniformDamage { segments: Some(_), .. } => "dmg_seg".into(),
        DrawSpace::UniformDamage { segments: None, .. } => "dmg_unseg".into(),
        DrawSpace::UniformPercent { threshold: None } => "pct_full".into(),
        DrawSpace::UniformPercent { .. } => "pct_thr".into(),
        DrawSpace::Crit { .. } => "crit".into(),
        DrawSpace::Tiebreak { speeds_tied: true } => "tie".into(),
        DrawSpace::Tiebreak { .. } => "tie_none".into(),
        DrawSpace::TieShuffle { span } => format!("tie{span}"),
        DrawSpace::RangeGate { den, .. } => format!("gate{den}:{}", d.key.move_id),
    }
}

fn cur_count(s: &DrawSpace) -> u64 {
    match s {
        DrawSpace::UniformRange(n) => *n as u64,
        DrawSpace::UniformDamage { segments: Some(g), .. } => g.len as u64,
        DrawSpace::UniformDamage { .. } => 16,
        DrawSpace::UniformPercent { threshold: None } => 100,
        DrawSpace::UniformPercent { threshold: Some(t) } => if *t == 0 || *t >= 100 { 1 } else { 2 },
        DrawSpace::Crit { .. } => 2,
        DrawSpace::Tiebreak { speeds_tied } => if *speeds_tied { 2 } else { 1 },
        DrawSpace::TieShuffle { span } => *span as u64,
        DrawSpace::RangeGate { .. } => 2,
    }
}

/// Raw outcome values of a site (damage: all 16 rolls).
fn raw_values(d: &vgc_engine_core::RecordedDraw) -> Vec<RngEvent> {
    match d.space {
        DrawSpace::UniformRange(n) => (0..n).map(RngEvent::Range).collect(),
        DrawSpace::UniformDamage { .. } => (0..16u8).map(RngEvent::DamageRoll).collect(),
        DrawSpace::UniformPercent { threshold: None } => (1..=100u8).map(RngEvent::PercentRoll).collect(),
        DrawSpace::UniformPercent { threshold: Some(t) } => {
            if t == 0 || t >= 100 { vec![d.drawn] } else { vec![RngEvent::PercentRoll(1), RngEvent::PercentRoll(t + 1)] }
        }
        DrawSpace::Crit { .. } => vec![RngEvent::Crit(true), RngEvent::Crit(false)],
        DrawSpace::Tiebreak { speeds_tied: true } => match d.drawn {
            RngEvent::Tiebreak(v) => vec![RngEvent::Tiebreak(v), RngEvent::Tiebreak(v ^ 1)],
            e => vec![e],
        },
        DrawSpace::Tiebreak { .. } => vec![d.drawn],
        DrawSpace::TieShuffle { span } => (0..span as u64).map(RngEvent::Tiebreak).collect(),
        DrawSpace::RangeGate { pass, fail, .. } => vec![RngEvent::Range(pass), RngEvent::Range(fail)],
    }
}

fn counted(f: impl FnOnce() -> Result<OutcomeFrontier, u64>) -> (Result<OutcomeFrontier, u64>, u64, f64) {
    let _g = BudgetGuard::install(None, Some(u64::MAX - 1));
    let t0 = Instant::now();
    let r = f();
    (r, u64::MAX - 1 - replays_left(), t0.elapsed().as_secs_f64() * 1e3)
}

fn same_frontier(a: &OutcomeFrontier, b: &OutcomeFrontier) -> (bool, usize, f64) {
    let pa: HashMap<u64, f64> = a.outcomes.iter().map(|o| (o.hash, o.prob)).collect();
    let pb: HashMap<u64, f64> = b.outcomes.iter().map(|o| (o.hash, o.prob)).collect();
    let keys: HashSet<u64> = pa.keys().chain(pb.keys()).copied().collect();
    let mut sym = 0;
    let mut l1 = 0.0;
    for k in keys {
        let (x, y) = (pa.get(&k), pb.get(&k));
        if x.is_none() || y.is_none() { sym += 1; }
        l1 += (x.copied().unwrap_or(0.0) - y.copied().unwrap_or(0.0)).abs();
    }
    (sym == 0 && l1 < 1e-9, sym, l1)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).map(|s| s.as_str());
    let from: usize = get("--from").map(|v| v.parse().unwrap()).unwrap_or(0);
    let to: usize = get("--to").map(|v| v.parse().unwrap()).unwrap_or(usize::MAX);
    let max_cells: usize = get("--cells").map(|v| v.parse().unwrap()).unwrap_or(24);
    let cap: u64 = get("--cap").map(|v| v.parse().unwrap()).unwrap_or(200_000);
    let do_ref = !a.iter().any(|x| x == "--no-ref");
    let f = std::io::BufReader::new(std::fs::File::open(&a[1]).unwrap());
    for (li, line) in f.lines().enumerate() {
        if li < from { continue; }
        if li >= to { break; }
        let line = line.unwrap();
        let rec: Value = match serde_json::from_str(&line) { Ok(v) => v, Err(_) => continue };
        let id = rec["id"].as_str().unwrap_or("").to_string();
        let Some(b) = rec["battle"].as_str().and_then(read_battle) else {
            println!("{}", json!({"pos": li, "id": id, "error": "decode"}));
            continue;
        };
        if b.is_terminal() { continue; }
        let rows = joint_actions(&b, SideRef::P1);
        let cols = joint_actions(&b, SideRef::P2);
        let n = rows.len() * cols.len();
        if n == 0 { continue; }
        let stride = (n / max_cells.max(1)).max(1);
        let alive = |s: &vgc_engine_core::Side| s.team.iter().filter(|m| m.current_hp > 0).count();
        let (a1, a2) = (alive(&b.p1), alive(&b.p2));
        for ci in (0..n).step_by(stride).take(max_cells) {
            let (r, c) = (&rows[ci / cols.len()], &cols[ci % cols.len()]);
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut rec_b = b.clone();
                rec_b.set_rng(Rng::recording(0xC0DE));
                let _ = rec_b.step(r, c);
                let log = rec_b.rng_mut().take_recording_log().unwrap_or_default();
                // Per-site classes with every other site pinned to its recorded value.
                let mut sites = Vec::new();
                for (i, d) in log.iter().enumerate() {
                    let vals = raw_values(d);
                    let mut hs = HashSet::new();
                    if vals.len() > 1 {
                        for v in &vals {
                            let mut t: HashMap<RngKey, VecDeque<RngEvent>> = HashMap::new();
                            for (j, e) in log.iter().enumerate() {
                                t.entry(e.key).or_default().push_back(if i == j { *v } else { e.drawn });
                            }
                            let mut x = b.clone();
                            x.set_rng(Rng::oracle_keyed(t, 0xC0DE));
                            let _ = x.step(r, c);
                            hs.insert(x.canonical_hash());
                        }
                    }
                    sites.push(json!([kind(d), cur_count(&d.space), vals.len(), hs.len().max(1)]));
                }
                let tcur: u64 = log.iter().map(|d| cur_count(&d.space)).fold(1u64, |x, y| x.saturating_mul(y));
                let traw: u64 = log.iter().map(|d| raw_values(d).len() as u64).fold(1u64, |x, y| x.saturating_mul(y));
                // `old`: the flat path as shipped before classes (segments +
                // mutual-focus tensor); `cur`: verified outcome classes.
                vgc_solver::classes::set_outcome_classes_disabled(true);
                let (old, old_rep, old_ms) = counted(|| enumerate_outcomes_bounded(&b, r, c, 0xC0DE, LOSSLESS, Some(cap)));
                vgc_solver::classes::set_outcome_classes_disabled(false);
                let _ = vgc_solver::classes::take_class_stats();
                let (cur, cur_rep, cur_ms) = counted(|| enumerate_outcomes_bounded(&b, r, c, 0xC0DE, LOSSLESS, Some(cap)));
                let cst = vgc_solver::classes::take_class_stats();
                let mut out = json!({"pos": li, "id": id, "alive": [a1, a2], "rows": rows.len(), "cols": cols.len(), "cell": ci,
                    "sites": sites, "tensor_cur": tcur, "tensor_raw": traw});
                match &cur {
                    Ok(fr) => out["cur"] = json!({"replays": cur_rep, "states": fr.outcomes.len(), "ms": cur_ms, "unmatched": fr.unmatched_total,
                        "probes": cst.probes, "refinements": cst.refinements}),
                    Err(t) => out["cur"] = json!({"over": t}),
                }
                match &old {
                    Ok(fr) => out["old"] = json!({"replays": old_rep, "states": fr.outcomes.len(), "ms": old_ms}),
                    Err(t) => out["old"] = json!({"over": t}),
                }
                if do_ref {
                    set_ko_split_disabled(true);
                    set_joint_collapse_disabled(true);
                    let (rf, ref_rep, ref_ms) = counted(|| enumerate_outcomes_bounded(&b, r, c, 0xC0DE, LOSSLESS, Some(cap)));
                    set_ko_split_disabled(false);
                    set_joint_collapse_disabled(false);
                    match (&rf, &cur) {
                        (Ok(fr), Ok(fc)) => {
                            let (eq, sym, l1) = same_frontier(fc, fr);
                            // Representative battles: same exact state as the full enumerator's.
                            let rep_eq = fc.outcomes.iter().zip(&fr.outcomes).all(|(x, y)| x.hash == y.hash
                                && serde_json::to_string(&x.battle.p1).ok() == serde_json::to_string(&y.battle.p1).ok()
                                && serde_json::to_string(&x.battle.p2).ok() == serde_json::to_string(&y.battle.p2).ok());
                            out["ref"] = json!({"replays": ref_rep, "states": fr.outcomes.len(), "ms": ref_ms, "eq": eq, "sym": sym, "l1": l1, "rep_eq": rep_eq});
                            if let Ok(fo) = &old {
                                let (e, sy, l) = same_frontier(fo, fr);
                                out["ref"]["old_eq"] = json!(e);
                                out["ref"]["old_sym"] = json!(sy);
                                out["ref"]["old_l1"] = json!(l);
                            }
                            if !eq && a.iter().any(|x| x == "--diag") {
                                // Which collapse breaks it: segments alone, tensor alone.
                                for (name, seg_off, joint_off) in [("seg_only", false, true), ("tensor_only", true, false)] {
                                    set_ko_split_disabled(seg_off);
                                    set_joint_collapse_disabled(joint_off);
                                    let x = enumerate_outcomes_bounded(&b, r, c, 0xC0DE, LOSSLESS, Some(cap));
                                    set_ko_split_disabled(false);
                                    set_joint_collapse_disabled(false);
                                    if let Ok(x) = x {
                                        let (e, s, l) = same_frontier(&x, fr);
                                        out[name] = json!({"eq": e, "sym": s, "l1": l});
                                    }
                                }
                                out["choices"] = json!(format!("{r:?} x {c:?}"));
                            }
                        }
                        (Ok(fr), Err(_)) => out["ref"] = json!({"replays": ref_rep, "states": fr.outcomes.len(), "ms": ref_ms}),
                        (Err(t), _) => out["ref"] = json!({"over": t}),
                    }
                }
                out
            }));
            match res {
                Ok(o) => println!("{o}"),
                Err(_) => {
                    set_ko_split_disabled(false);
                    set_joint_collapse_disabled(false);
                    println!("{}", json!({"pos": li, "id": id, "cell": ci, "error": "panic"}))
                }
            }
        }
    }
}
