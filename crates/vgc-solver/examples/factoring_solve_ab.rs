//! Solve A/B for action-independence factoring: the same position solved
//! with `use_action_independence_factoring` off and on.
//!
//!   factoring_solve_ab <positions.jsonl> [--from A] [--to B] [--depth D]
//!       [--replays R] [--lossy] [--every K]
//!
//! One JSON line per position: per arm the value, top row joint, replays
//! (every `step()` the enumerators made), wall ms and cells; and the value
//! delta. Arms alternate order per position. Positions where either arm
//! exhausts the replay budget are reported as `budget`. Lossless chance
//! enumeration unless `--lossy` (the solver default auto-lossy threshold).
use std::collections::HashMap;
use std::io::BufRead;
use std::time::Instant;

use serde_json::{json, Value};
use vgc_engine_core::{Battle, Rng};
use vgc_solver::budget::replays_total;
use vgc_solver::{endgame_solve_with_tt_stats, hp_ratio_leaf, SolverConfig, SolverStats};

fn read_battle(s: &str) -> Option<Battle> {
    let mut b = serde_json::from_str::<Battle>(s).ok().or_else(|| {
        let mut v: Value = serde_json::from_str(s).ok()?;
        v["rng"] = serde_json::to_value(Rng::new(0)).ok()?;
        serde_json::from_value(v).ok()
    })?;
    b.rehydrate_caches();
    Some(b)
}

fn arm(b: &Battle, cfg: &SolverConfig, budget: u64) -> Value {
    let r0 = replays_total();
    let t0 = Instant::now();
    let mut tt = HashMap::new();
    let mut st = SolverStats::default();
    let cfg = SolverConfig { replay_budget: Some(budget), ..cfg.clone() };
    let node = endgame_solve_with_tt_stats(b, &cfg, hp_ratio_leaf, &mut tt, &mut st);
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    let replays = replays_total() - r0;
    if st.stop_reason.is_some() {
        return json!({"budget": true, "ms": ms});
    }
    let top = node.row_joint_policy.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| format!("{:?}", x.0));
    json!({"value": node.value, "top": top, "ms": ms, "replays": replays, "raw_combos": st.raw_combos, "cells": st.cells,
        "outcomes": st.outcomes, "enum_ms": st.enumerate_ns as f64 / 1e6, "nodes": st.nodes_visited})
}

fn main() {
    // Factoring engages only where outcome classes do not apply; compare
    // like with like on the per-site-expansion path.
    vgc_solver::classes::set_outcome_classes_disabled(true);
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).map(|s| s.as_str());
    let from: usize = get("--from").map(|v| v.parse().unwrap()).unwrap_or(0);
    let to: usize = get("--to").map(|v| v.parse().unwrap()).unwrap_or(usize::MAX);
    let depth: u32 = get("--depth").map(|v| v.parse().unwrap()).unwrap_or(1);
    let budget: u64 = get("--replays").map(|v| v.parse().unwrap()).unwrap_or(2_000_000);
    let every: usize = get("--every").map(|v| v.parse().unwrap()).unwrap_or(1);
    let lossy = a.iter().any(|x| x == "--lossy");
    let base = SolverConfig {
        max_depth: depth,
        node_budget: u64::MAX,
        auto_lossy_damage_threshold: if lossy { SolverConfig::default().auto_lossy_damage_threshold } else { None },
        ..SolverConfig::default()
    };
    let f = std::io::BufReader::new(std::fs::File::open(&a[1]).unwrap());
    for (li, line) in f.lines().enumerate() {
        if li < from || li % every != 0 {
            continue;
        }
        if li >= to {
            break;
        }
        let Ok(rec) = serde_json::from_str::<Value>(&line.unwrap()) else { continue };
        let Some(b) = rec["battle"].as_str().and_then(read_battle) else { continue };
        if b.is_terminal() {
            continue;
        }
        let off = SolverConfig { use_action_independence_factoring: false, ..base.clone() };
        let on = SolverConfig { use_action_independence_factoring: true, ..base.clone() };
        let (r_off, r_on) = if li % 2 == 0 {
            let x = arm(&b, &off, budget);
            (x, arm(&b, &on, budget))
        } else {
            let y = arm(&b, &on, budget);
            (arm(&b, &off, budget), y)
        };
        let alive = |s: &vgc_engine_core::Side| s.team.iter().filter(|m| m.current_hp > 0).count();
        let dv = match (r_off["value"].as_f64(), r_on["value"].as_f64()) {
            (Some(x), Some(y)) => json!(y - x),
            _ => Value::Null,
        };
        println!("{}", json!({"pos": li, "alive": [alive(&b.p1), alive(&b.p2)], "off": r_off, "on": r_on, "dv": dv,
            "same_top": r_off["top"] == r_on["top"]}));
    }
}
