//! Action-independence factoring census (docs/solver/action-factoring.md).
//!
//!   factoring_census <positions.jsonl> [--from A] [--to B] [--cells N] [--cap C] [--seed S]
//!
//! For sampled `(position, joint action)` cells of real doubles positions,
//! one JSON line per cell:
//! - `verdict`: the classifier's answer (`full` / `partial` / `no`).
//! - `sites`, `noslot`, `shape`: recorded draw sites, how many have no
//!   acting slot, and whether all are accuracy / crit / damage draws of an
//!   actor against its declared target (the gate's site-shape check).
//! - `ref`: the flat cross product (mutual-focus tensor off): replays and
//!   distinct states. Cells over `--cap` combinations are `capped`.
//! - `ungated`: the tensor with classifier and site-shape check off (audit
//!   mode): bail reason or replays, and whether its frontier equals `ref`
//!   (same canonical states, |Δp| < 1e-9). The share of exact cells is the
//!   most any sound classifier could factor; inexact ones show what the gate
//!   must refuse.
//! - `gated`: the shipped path (`enumerate_outcomes_factored_report`):
//!   bail reason or replays and exactness.
//!
//! Positions: mimikyu decision records (`{"battle": "<Battle JSON>", ...}`).
use std::collections::{HashMap, HashSet};
use std::io::BufRead;
use std::time::Instant;

use serde_json::{json, Value};
use vgc_engine_core::{data, Battle, Choice, Rng, RngDecision, SideRef, NO_SLOT};
use vgc_solver::budget::{replays_left, BudgetGuard};
use vgc_solver::factored::tensor_enumerate_ungated;
use vgc_solver::{
    classify_factorability, enumerate_outcomes_bounded, factorability_refusal, enumerate_outcomes_factored_report, joint_actions,
    set_joint_collapse_disabled, EnumerateOpts, Factorability, OutcomeFrontier,
};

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

/// Run `f` under a counting budget; returns (result, replays, ms).
fn counted<T>(f: impl FnOnce() -> T) -> (T, u64, f64) {
    let _g = BudgetGuard::install(None, Some(u64::MAX - 1));
    let t0 = Instant::now();
    let r = f();
    (r, u64::MAX - 1 - replays_left(), t0.elapsed().as_secs_f64() * 1e3)
}

fn same_frontier(a: &OutcomeFrontier, b: &OutcomeFrontier) -> (bool, f64) {
    let pa: HashMap<u64, f64> = a.outcomes.iter().map(|o| (o.hash, o.prob)).collect();
    let pb: HashMap<u64, f64> = b.outcomes.iter().map(|o| (o.hash, o.prob)).collect();
    let keys: HashSet<u64> = pa.keys().chain(pb.keys()).copied().collect();
    let mut l1 = 0.0;
    let mut sym = 0;
    for k in keys {
        let (x, y) = (pa.get(&k), pb.get(&k));
        if x.is_none() || y.is_none() {
            sym += 1;
        }
        l1 += (x.copied().unwrap_or(0.0) - y.copied().unwrap_or(0.0)).abs();
    }
    (sym == 0 && l1 < 1e-9, l1)
}

fn declared(p1: &[Choice], p2: &[Choice]) -> [Option<u8>; 4] {
    let mut out = [None; 4];
    for (base, cs) in [(0u8, p1), (2u8, p2)] {
        for c in cs {
            if let Choice::Move { actor_slot, target: Some(t), .. }
            | Choice::Terastallize { actor_slot, target: Some(t), .. }
            | Choice::MegaEvolve { actor_slot, target: Some(t), .. } = *c
            {
                if base + actor_slot < 4 {
                    out[(base + actor_slot) as usize] =
                        Some(match t.side { SideRef::P1 => t.slot, SideRef::P2 => 2 + t.slot });
                }
            }
        }
    }
    out
}

/// Abilities / items on the field and the chosen move slugs (for gate
/// calibration).
fn context(b: &Battle, p1: &[Choice], p2: &[Choice]) -> Value {
    let mut mons = Vec::new();
    for side in [&b.p1, &b.p2] {
        for slot in 0..2 {
            if let Some(m) = side.active_mon(slot) {
                if m.is_alive() {
                    mons.push(json!([
                        data::ABILITIES.get(m.effective_ability_id() as usize).map(|d| d.slug).unwrap_or("?"),
                        data::ITEMS.get(m.effective_item_id() as usize).map(|d| d.slug).unwrap_or("-"),
                        format!("{:?}", m.status)
                    ]));
                }
            }
        }
    }
    let mut moves = Vec::new();
    for (side, cs) in [(SideRef::P1, p1), (SideRef::P2, p2)] {
        for c in cs {
            moves.push(match *c {
                Choice::Move { actor_slot, move_slot, .. }
                | Choice::Terastallize { actor_slot, move_slot, .. }
                | Choice::MegaEvolve { actor_slot, move_slot, .. } => b
                    .side(side)
                    .active_mon(actor_slot as usize)
                    .and_then(|m| m.moves.get(move_slot as usize))
                    .and_then(|&mid| b.moves().get(mid as usize))
                    .map(|d| d.slug.to_string())
                    .unwrap_or_else(|| "?".into()),
                Choice::Switch { .. } => "switch".into(),
                Choice::Pass { .. } => "pass".into(),
            });
        }
    }
    json!({"mons": mons, "moves": moves})
}

fn main() {
    // Factoring engages only where outcome classes do not apply; compare
    // like with like on the per-site-expansion path.
    vgc_solver::classes::set_outcome_classes_disabled(true);
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).map(|s| s.as_str());
    let from: usize = get("--from").map(|v| v.parse().unwrap()).unwrap_or(0);
    let to: usize = get("--to").map(|v| v.parse().unwrap()).unwrap_or(usize::MAX);
    let max_cells: usize = get("--cells").map(|v| v.parse().unwrap()).unwrap_or(24);
    let cap: u64 = get("--cap").map(|v| v.parse().unwrap()).unwrap_or(200_000);
    let seed: u64 = get("--seed").map(|v| v.parse().unwrap()).unwrap_or(0xC0DE);
    let f = std::io::BufReader::new(std::fs::File::open(&a[1]).unwrap());
    for (li, line) in f.lines().enumerate() {
        if li < from {
            continue;
        }
        if li >= to {
            break;
        }
        let line = line.unwrap();
        let rec: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let Some(b) = rec["battle"].as_str().and_then(read_battle) else {
            println!("{}", json!({"pos": li, "error": "decode"}));
            continue;
        };
        if b.is_terminal() || b.format().active_count() < 2 {
            continue;
        }
        let rows = joint_actions(&b, SideRef::P1);
        let cols = joint_actions(&b, SideRef::P2);
        let n = rows.len() * cols.len();
        if n == 0 {
            continue;
        }
        let alive = |s: &vgc_engine_core::Side| s.team.iter().filter(|m| m.current_hp > 0).count();
        let (a1, a2) = (alive(&b.p1), alive(&b.p2));
        // Deterministic sample spread over the matrix (odd stride so rows
        // and columns both vary).
        let stride = ((n / max_cells.max(1)) | 1).max(1);
        for ci in (0..n).step_by(stride).take(max_cells) {
            let (r, c) = (&rows[ci / cols.len()], &cols[ci % cols.len()]);
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let verdict = match classify_factorability(&b, r, c) {
                    Factorability::FullyFactor => "full",
                    Factorability::PartialFactor { .. } => "partial",
                    Factorability::NoFactor => "no",
                };
                let mut rb = b.clone();
                rb.set_rng(Rng::recording(seed));
                let _ = rb.step(r, c);
                let log = rb.rng_mut().take_recording_log().unwrap_or_default();
                let decl = declared(r, c);
                let noslot = log.iter().filter(|d| d.key.actor == NO_SLOT).count();
                let shape = log.iter().all(|d| {
                    matches!(d.key.decision, RngDecision::Accuracy | RngDecision::Crit | RngDecision::Damage)
                        && d.key.actor < 4
                        && decl[d.key.actor as usize] == Some(d.key.target)
                });
                let mut actors: Vec<u8> = log.iter().map(|d| d.key.actor).collect();
                actors.sort_unstable();
                actors.dedup();

                set_joint_collapse_disabled(true);
                let (rf, ref_rep, ref_ms) = counted(|| enumerate_outcomes_bounded(&b, r, c, seed, LOSSLESS, Some(cap)));
                set_joint_collapse_disabled(false);
                let rf = match rf {
                    Ok(f) => f,
                    Err(combos) => {
                        // Too big to verify: report what the gated path would do.
                        let (_, grep) = {
                            let _g = BudgetGuard::install(None, Some(cap));
                            enumerate_outcomes_factored_report(&b, r, c, seed, LOSSLESS)
                        };
                        let gated = match grep.bail {
                            None => json!({"replays": grep.replays(), "unverified": true}),
                            Some(bail) => json!({"bail": bail.as_str()}),
                        };
                        return json!({"verdict": verdict, "sites": log.len(), "noslot": noslot, "shape": shape,
                            "actors": actors.len(), "ref": {"capped": combos}, "gated": gated});
                    }
                };
                let ((ug, urep), _, ug_ms) = counted(|| tensor_enumerate_ungated(&b, r, c, seed, LOSSLESS));
                let ungated = match &ug {
                    Ok(f) => {
                        let (eq, l1) = same_frontier(f, &rf);
                        json!({"replays": urep.replays(), "group": urep.group_replays, "product": urep.product_replays,
                            "classes": urep.classes, "exact": eq, "l1": l1, "ms": ug_ms})
                    }
                    Err(bail) => json!({"bail": bail.as_str(), "groups": urep.groups}),
                };
                let ((gf, grep), g_total, g_ms) = counted(|| enumerate_outcomes_factored_report(&b, r, c, seed, LOSSLESS));
                let gated = match grep.bail {
                    None => {
                        let (eq, l1) = same_frontier(&gf, &rf);
                        json!({"replays": grep.replays(), "exact": eq, "l1": l1, "ms": g_ms})
                    }
                    Some(bail) => json!({"bail": bail.as_str(), "replays": g_total, "ms": g_ms}),
                };
                json!({"verdict": verdict, "sites": log.len(), "noslot": noslot, "shape": shape, "actors": actors.len(),
                    "ref": {"replays": ref_rep, "states": rf.outcomes.len(), "ms": ref_ms},
                    "ungated": ungated, "gated": gated})
            }));
            let mut out = match res {
                Ok(mut v) => {
                    v["refusal"] = json!(factorability_refusal(&b, r, c));
                    v["ctx"] = context(&b, r, c);
                    v
                }
                Err(_) => json!({"panic": true}),
            };
            out["pos"] = json!(li);
            out["cell"] = json!(ci);
            out["alive"] = json!([a1, a2]);
            println!("{out}");
        }
    }
}
