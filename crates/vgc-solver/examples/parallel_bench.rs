//! One position on several cores: time to finish each depth, the work done,
//! and whether the answer is the single-thread one.
//!
//!   cargo run --release -p vgc-solver --example parallel_bench -- \
//!       <fixtures.jsonl> [--threads 1,2,4,8] [--depth 2] [--budget-ms 60000]
//!       [--leaf hp|<model.vnet>] [--mons 2,2] [--limit N] [--belief K]
//!
//! Fixtures are the ones of `endgame_anytime_bench`. Chance settings are the
//! Python default (`compress`, 0.02, 64). `--belief K` runs the belief search
//! over K copies of the position instead, our side cut to its `--menu` best
//! actions one turn deep (default 8). One JSON line per solve.
use std::collections::HashMap;
use std::io::BufRead;
use std::time::{Duration, Instant};

use vgc_engine_core::{Battle, SideRef};
use vgc_solver::{belief, endgame_solve_bounded_threaded, hp_ratio_leaf, BeliefConfig, ChanceCompression, SolverConfig, SolverStats, ValueNet};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str, d: &str| args.iter().position(|a| a == k).map_or(d.to_string(), |i| args[i + 1].clone());
    let ints = |s: String| -> Vec<usize> { s.split(',').map(|x| x.parse().unwrap()).collect() };
    let threads = ints(get("--threads", "1,2,4,8"));
    let depth: u32 = get("--depth", "2").parse().unwrap();
    let budget = Duration::from_millis(get("--budget-ms", "60000").parse().unwrap());
    let mons = ints(get("--mons", "2,2"));
    let limit: usize = get("--limit", "1000000").parse().unwrap();
    let worlds: usize = get("--belief", "0").parse().unwrap();
    let menu: usize = get("--menu", "8").parse().unwrap();
    let leaf = get("--leaf", "hp");
    let net = (leaf != "hp").then(|| ValueNet::load(std::path::Path::new(&leaf)).expect("value net"));
    let make = || -> Box<dyn FnMut(&Battle) -> f64> {
        match &net {
            Some(n) => Box::new(n.leaf()),
            None => Box::new(hp_ratio_leaf),
        }
    };
    let file = std::fs::File::open(&args[1]).expect("fixtures");
    let mut done = 0;
    for (i, line) in std::io::BufReader::new(file).lines().enumerate() {
        let rec: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
        if rec["n_own"] != mons[0] || rec["n_opp"] != mons[1] || done == limit {
            continue;
        }
        done += 1;
        let mut v: serde_json::Value = serde_json::from_str(rec["battle"].as_str().unwrap()).unwrap();
        // Dumps from a `ps-rng` build; the solver re-seeds every replay anyway.
        v["rng"] = serde_json::to_value(vgc_engine_core::Rng::new(0)).unwrap();
        let mut b: Battle = serde_json::from_value(v).unwrap();
        b.rehydrate_caches();
        let side = if rec["side"] == "p2" { SideRef::P2 } else { SideRef::P1 };
        let ws: Vec<(&Battle, f64)> = (0..worlds).map(|_| (&b, 1.0)).collect();
        let own_menu = (worlds > 0).then(|| {
            let solver = SolverConfig { max_depth: 1, chance_compression: Some(ChanceCompression::default()), ..SolverConfig::default() };
            let cfg = BeliefConfig { solver, ..Default::default() };
            let mut best = belief::belief_solve(&ws[..1], side, &cfg, &mut belief::batch_leaf(make())).action_values;
            best.sort_by(|a, b| b.1.total_cmp(&a.1));
            best.into_iter().take(menu).map(|x| x.0).collect::<Vec<_>>()
        });
        for &n in &threads {
            let t0 = Instant::now();
            let cfg = SolverConfig {
                max_depth: depth,
                node_budget: u64::MAX,
                deadline: Some(t0 + budget),
                chance_compression: Some(ChanceCompression::default()),
                ..SolverConfig::default()
            };
            let (st, reached, value, top, answer);
            if worlds > 0 {
                let cfg = BeliefConfig { solver: cfg, own_menu: own_menu.clone(), anytime: true, ..Default::default() };
                let r = belief::belief_solve_threaded(&ws, side, &cfg, n, &|| Box::new(belief::batch_leaf(make())));
                (st, reached, value) = (r.stats.solver, r.depth_completed, r.value.unwrap_or(f64::NAN));
                top = format!("{:?}", r.chosen);
                answer = format!("{:?}{:?}", r.policy, r.opp_policies);
            } else {
                let mut s = SolverStats::default();
                let r = endgame_solve_bounded_threaded(&b, &cfg, n, &make, &mut HashMap::new(), &mut s);
                let best = |p: &[(Vec<vgc_engine_core::Choice>, f64)]| p.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| format!("{:?}", x.0));
                top = format!("{:?} {:?}", best(&r.node.row_joint_policy), best(&r.node.col_joint_policy));
                (st, reached, value) = (s, r.depth_completed, r.node.value);
                answer = format!("{:?}{:?}", r.node.row_joint_policy, r.node.col_joint_policy);
            }
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut h = DefaultHasher::new();
            answer.hash(&mut h);
            println!(
                "{}",
                serde_json::json!({
                    "i": i, "threads": n, "leaf": if net.is_some() { "vn" } else { "hp" }, "ms": t0.elapsed().as_secs_f64() * 1e3,
                    "depth": reached, "timed_out": st.stop_reason.is_some(), "value": value, "value_bits": format!("{:x}", value.to_bits()),
                    "top": top, "policy_hash": format!("{:x}", h.finish()), "cells": st.cells, "raw_combos": st.raw_combos,
                    "nodes": st.nodes_visited, "outcomes": st.outcomes, "tt_lookups": st.tt_lookups, "tt_hits": st.tt_hits,
                    "batches": st.par_batches, "tasks": st.par_tasks, "busy_ms": st.par_busy_ns as f64 / 1e6, "par_wall_ms": st.par_wall_ns as f64 / 1e6,
                })
            );
        }
    }
}
