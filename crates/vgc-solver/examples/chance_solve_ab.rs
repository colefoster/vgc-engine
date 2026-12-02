//! Solve-level A/B of the chance enumerators (docs/solver/chance-classes.md).
//!
//!   chance_solve_ab <positions.jsonl> [--from A] [--to B] [--depth D] [--budget R] [--modes classes,legacy,full]
//!
//! Per position and mode, one exact solve (`hp_ratio_leaf`, no auto-lossy,
//! TT on) to depth D under a replay budget of R (default 3e7). Modes:
//! `classes` (verified outcome classes, the default lossless path),
//! `legacy` (engine segments + mutual-focus tensor, the path before classes),
//! `full` (every raw outcome; the reference). One JSON line per position:
//! per mode value, replays, ms, completed.
use std::collections::HashMap;
use std::io::BufRead;
use std::time::Instant;

use serde_json::{json, Value};
use vgc_engine_core::{set_ko_split_disabled, Battle, Rng};
use vgc_solver::budget::replays_total;
use vgc_solver::classes::set_outcome_classes_disabled;
use vgc_solver::{endgame_solve_with_tt_stats, hp_ratio_leaf, set_joint_collapse_disabled, SolverConfig, SolverStats};

fn read_battle(s: &str) -> Option<Battle> {
    let mut b = serde_json::from_str::<Battle>(s).ok().or_else(|| {
        let mut v: Value = serde_json::from_str(s).ok()?;
        v["rng"] = serde_json::to_value(Rng::new(0)).ok()?;
        serde_json::from_value(v).ok()
    })?;
    b.rehydrate_caches();
    Some(b)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).map(|s| s.as_str());
    let from: usize = get("--from").map(|v| v.parse().unwrap()).unwrap_or(0);
    let to: usize = get("--to").map(|v| v.parse().unwrap()).unwrap_or(usize::MAX);
    let depth: u32 = get("--depth").map(|v| v.parse().unwrap()).unwrap_or(1);
    let budget: u64 = get("--budget").map(|v| v.parse().unwrap()).unwrap_or(30_000_000);
    let modes: Vec<String> = get("--modes").unwrap_or("classes,legacy,full").split(',').map(String::from).collect();
    let f = std::io::BufReader::new(std::fs::File::open(&a[1]).unwrap());
    for (li, line) in f.lines().enumerate() {
        if li < from {
            continue;
        }
        if li >= to {
            break;
        }
        let rec: Value = match serde_json::from_str(&line.unwrap()) { Ok(v) => v, Err(_) => continue };
        let Some(b) = rec["battle"].as_str().and_then(read_battle) else { continue };
        if b.is_terminal() {
            continue;
        }
        let mut out = json!({"pos": li, "id": rec["id"], "depth": depth});
        for m in &modes {
            let (classes_off, seg_off) = match m.as_str() {
                "classes" => (false, false),
                "legacy" => (true, false),
                "full" => (true, true),
                _ => panic!("mode {m}"),
            };
            set_outcome_classes_disabled(classes_off);
            set_ko_split_disabled(seg_off);
            set_joint_collapse_disabled(seg_off);
            let cfg = SolverConfig { max_depth: depth, node_budget: u64::MAX, auto_lossy_damage_threshold: None, replay_budget: Some(budget), ..SolverConfig::default() };
            let mut st = SolverStats::default();
            let t0 = Instant::now();
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let r0 = replays_total();
                let n = endgame_solve_with_tt_stats(&b, &cfg, hp_ratio_leaf, &mut HashMap::new(), &mut st);
                (n.value, replays_total() - r0)
            }));
            let ms = t0.elapsed().as_secs_f64() * 1e3;
            set_outcome_classes_disabled(false);
            set_ko_split_disabled(false);
            set_joint_collapse_disabled(false);
            out[m.as_str()] = match r {
                Ok((v, rep)) => json!({"value": v, "replays": rep, "ms": ms, "done": st.stop_reason.is_none(), "nodes": st.nodes_visited}),
                Err(_) => json!({"panic": true}),
            };
        }
        println!("{out}");
    }
}
