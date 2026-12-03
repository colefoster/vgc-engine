//! Endgame solver bench on dumped belief battles (mimikyu kcheck-mt
//! endgame driver `dump=`): one JSON object per line with a `battle` field
//! holding `Battle` JSON.
//!
//!   cargo run --release -p vgc-solver --example endgame_anytime_bench -- \
//!       <fixtures.jsonl> [--budget-ms 2000] [--mode anytime|plain] [--max-depth 16] [--limit N]
//!       [--leaf hp|<model.vnet>]
//!
//! `--leaf` picks the leaf evaluator: `hp_ratio_leaf` (default) or a
//! value-net weight file (`vgc_solver::value_net`); `leaf_ms` is the time
//! spent inside it.
//! Prints one JSON line per fixture: wall ms, completed depth, provenance,
//! value, the root argmax joint, and the profile counters.
use std::collections::HashMap;
use std::io::BufRead;
use std::time::{Duration, Instant};

use vgc_engine_core::Battle;
use vgc_solver::{endgame_solve_anytime, endgame_solve_with_tt_stats, hp_ratio_leaf, Provenance, SolverConfig, SolverStats};

fn prov(p: Provenance) -> &'static str {
    match p {
        Provenance::Terminal => "terminal",
        Provenance::Exact => "exact",
        Provenance::Estimated(vgc_solver::EstReason::DepthLimit) => "depth_limit",
        Provenance::Estimated(vgc_solver::EstReason::NodeLimit) => "node_limit",
        Provenance::Estimated(vgc_solver::EstReason::Aborted) => "aborted",
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = &args[1];
    let get = |k: &str| args.iter().position(|a| a == k).map(|i| args[i + 1].clone());
    let budget_ms: u64 = get("--budget-ms").map(|v| v.parse().unwrap()).unwrap_or(2000);
    let mode = get("--mode").unwrap_or_else(|| "anytime".into());
    let max_depth: u32 = get("--max-depth").map(|v| v.parse().unwrap()).unwrap_or(16);
    // --compress <mass_eps>,<max_combos>: chance compression (default off)
    let compress = get("--compress").map(|v| {
        let (e, c) = v.split_once(',').unwrap();
        vgc_solver::ChanceCompression { mass_eps: e.parse().unwrap(), max_combos: c.parse().unwrap() }
    });
    let node_budget: u64 = get("--node-budget").map(|v| v.parse().unwrap()).unwrap_or(u64::MAX);
    // --lossless: no auto-lossy damage collapse (the default config's
    // `auto_lossy_damage_threshold`), for an exact reference solve.
    let lossless = args.iter().any(|a| a == "--lossless");
    // --pop-bomb-ten always|never: Population Bomb always-10 assumption
    // (default: served path only).
    match get("--pop-bomb-ten").as_deref() {
        Some("always") => vgc_solver::classes::set_pop_bomb_ten(vgc_solver::classes::PopBombTen::Always),
        Some("never") => vgc_solver::classes::set_pop_bomb_ten(vgc_solver::classes::PopBombTen::Never),
        _ => {}
    }
    let skip: usize = get("--skip").map(|v| v.parse().unwrap()).unwrap_or(0);
    let limit: usize = get("--limit").map(|v| v.parse().unwrap()).unwrap_or(usize::MAX);
    let leaf_arg = get("--leaf").unwrap_or_else(|| "hp".into());
    let net = (leaf_arg != "hp").then(|| vgc_solver::ValueNet::load(std::path::Path::new(&leaf_arg)).expect("value net"));
    let mut scratch = net.as_ref().map(|n| n.new_scratch());
    let file = std::fs::File::open(path).expect("fixtures");
    for (i, line) in std::io::BufReader::new(file).lines().enumerate().skip(skip).take(limit) {
        let line = line.unwrap();
        let rec: serde_json::Value = serde_json::from_str(&line).unwrap();
        let mut b: Battle = serde_json::from_str(rec["battle"].as_str().unwrap()).unwrap();
        b.rehydrate_caches();
        let t0 = Instant::now();
        let cfg = SolverConfig {
            max_depth,
            node_budget,
            // --budget-ms 0 = no deadline (node budget only).
            deadline: (budget_ms > 0).then(|| t0 + Duration::from_millis(budget_ms)),
            chance_compression: compress,
            auto_lossy_damage_threshold: if lossless { None } else { SolverConfig::default().auto_lossy_damage_threshold },
            ..SolverConfig::default()
        };
        let mut tt = HashMap::new();
        let mut st = SolverStats::default();
        let mut leaf_ns = 0u128;
        let mut leaf = |s: &Battle| -> f64 {
            let t = Instant::now();
            let v = match (&net, scratch.as_mut()) {
                (Some(n), Some(sc)) => n.value(s, sc),
                _ => hp_ratio_leaf(s),
            };
            leaf_ns += t.elapsed().as_nanos();
            v
        };
        let (node, depth, timed_out) = if mode == "anytime" {
            let r = endgame_solve_anytime(&b, &cfg, &mut leaf, &mut tt, &mut st);
            (r.node, r.depth_completed, r.timed_out)
        } else {
            let n = endgame_solve_with_tt_stats(&b, &cfg, &mut leaf, &mut tt, &mut st);
            let to = st.timed_out;
            (if to { None } else { Some(n) }, if to { 0 } else { max_depth }, to)
        };
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        let leaf_ms = leaf_ns as f64 / 1e6;
        let (p, v, top) = match &node {
            Some(n) => {
                let top = n.row_joint_policy.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| format!("{:?}", x.0));
                (prov(n.provenance), Some(n.value), top)
            }
            None => ("none", None, None),
        };
        println!(
            "{}",
            serde_json::json!({
                "i": i, "episode": rec["episode"], "turn": rec["turn"], "n_own": rec["n_own"], "n_opp": rec["n_opp"],
                "side": rec["side"], "ms": ms, "depth": depth, "timed_out": timed_out, "prov": p, "value": v, "top": top,
                "nodes": st.nodes_visited, "tt_hits": st.tt_hits, "tt_lookups": st.tt_lookups, "cells": st.cells,
                "outcomes": st.outcomes, "raw_combos": st.raw_combos, "enum_ms": st.enumerate_ns as f64 / 1e6,
                "leaf_calls": st.leaf_calls, "leaf": leaf_arg, "label": rec["label"], "tt_size": tt.len(), "leaf_ms": leaf_ms, "dropped_max": st.chance_mass_dropped_max,
                "dropped_mean": st.chance_mass_dropped_sum / (st.cells.max(1) as f64), "cells_drop5": st.cells_dropped_over_5pct, "pop_bomb_ten_cells": st.pop_bomb_ten_cells,
            })
        );
    }
    #[cfg(feature = "key-audit")]
    {
        let (calls, classes) = vgc_engine_core::canonical_hash::key_audit::stats();
        eprintln!("key-audit: {calls} canonical_hash calls, {classes} classes, fast == reference partition");
    }
}
