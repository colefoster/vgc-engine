//! Served-path chance enumeration per cell, legacy vs verified classes
//! (docs/solver/chance-classes.md).
//!
//!   compress_census <positions.jsonl> [--from A] [--to B] [--cells N] [--cap C] [--compress eps,combos]
//!
//! Per sampled cell, one JSON line with, for `legacy` (3-roll collapse +
//! segments) and `classes`: replays (every `step()`, record pass included),
//! reported dropped mass, and the total-variation distance to the full cross
//! product when that fits in `--cap` replays.
use std::collections::HashMap;
use std::io::BufRead;

use serde_json::{json, Value};
use vgc_engine_core::{set_ko_split_disabled, Battle, Rng, SideRef};
use vgc_solver::budget::replays_total;
use vgc_solver::classes::set_outcome_classes_disabled;
use vgc_solver::{
    enumerate_outcomes_bounded, enumerate_outcomes_compressed, joint_actions, ChanceCompression, EnumerateOpts, OutcomeFrontier,
};

fn read_battle(s: &str) -> Option<Battle> {
    let mut b = serde_json::from_str::<Battle>(s).ok().or_else(|| {
        let mut v: Value = serde_json::from_str(s).ok()?;
        v["rng"] = serde_json::to_value(Rng::new(0)).ok()?;
        serde_json::from_value(v).ok()
    })?;
    b.rehydrate_caches();
    Some(b)
}

fn tv(a: &OutcomeFrontier, b: &OutcomeFrontier) -> f64 {
    let mut m: HashMap<u64, f64> = HashMap::new();
    for o in &a.outcomes {
        *m.entry(o.hash).or_default() += o.prob;
    }
    for o in &b.outcomes {
        *m.entry(o.hash).or_default() -= o.prob;
    }
    0.5 * m.values().map(|x| x.abs()).sum::<f64>()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).map(|s| s.as_str());
    let from: usize = get("--from").map(|v| v.parse().unwrap()).unwrap_or(0);
    let to: usize = get("--to").map(|v| v.parse().unwrap()).unwrap_or(usize::MAX);
    let max_cells: usize = get("--cells").map(|v| v.parse().unwrap()).unwrap_or(12);
    let cap: u64 = get("--cap").map(|v| v.parse().unwrap()).unwrap_or(100_000);
    let cc = get("--compress").map_or(ChanceCompression::default(), |v| {
        let (e, c) = v.split_once(',').unwrap();
        ChanceCompression { mass_eps: e.parse().unwrap(), max_combos: c.parse().unwrap() }
    });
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
        let rows = joint_actions(&b, SideRef::P1);
        let cols = joint_actions(&b, SideRef::P2);
        let n = rows.len() * cols.len();
        let stride = (n / max_cells.max(1)).max(1);
        for ci in (0..n).step_by(stride).take(max_cells) {
            let (r, c) = (&rows[ci / cols.len()], &cols[ci % cols.len()]);
            let run = |legacy: bool| {
                set_outcome_classes_disabled(legacy);
                let r0 = replays_total();
                let t0 = std::time::Instant::now();
                let (fr, dropped) = enumerate_outcomes_compressed(&b, r, c, 0xC0DE, cc);
                let us = t0.elapsed().as_secs_f64() * 1e6;
                set_outcome_classes_disabled(false);
                (fr, dropped, replays_total() - r0, us)
            };
            let (fl, dl, rl, ul) = run(true);
            let (fc, dc, rc, uc) = run(false);
            set_ko_split_disabled(true);
            let full = enumerate_outcomes_bounded(&b, r, c, 0xC0DE, EnumerateOpts { lossy_damage_3bucket: false, auto_lossy_damage_threshold: None }, Some(cap)).ok();
            set_ko_split_disabled(false);
            let mut out = json!({"pos": li, "cell": ci,
                "legacy": {"replays": rl, "dropped": dl, "states": fl.outcomes.len(), "us": ul},
                "classes": {"replays": rc, "dropped": dc, "states": fc.outcomes.len(), "us": uc}});
            if let Some(full) = full {
                out["full_states"] = json!(full.outcomes.len());
                out["legacy"]["tv"] = json!(tv(&fl, &full));
                out["classes"]["tv"] = json!(tv(&fc, &full));
            }
            println!("{out}");
        }
    }
}
