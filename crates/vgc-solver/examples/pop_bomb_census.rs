//! Population Bomb cells with and without the always-10-hits assumption
//! (docs/solver/chance-classes.md).
//!
//!   pop_bomb_census <positions.jsonl> [--cells N] [--cap C]
//!
//! For every cell where a side uses Population Bomb (up to N per position),
//! one JSON line: the lossless enumerator exact (`exact`) and under the
//! assumption (`assumed`), each finished within C replays or not, with
//! replays and ms; and the served compressed path without (`served_off`)
//! and with it (`served_on`): replays, ms, reported dropped mass.
use std::io::BufRead;
use std::time::Instant;

use serde_json::{json, Value};
use vgc_engine_core::{data::move_id::POPULATIONBOMB, Battle, Choice, Rng, SideRef};
use vgc_solver::budget::replays_total;
use vgc_solver::classes::{set_pop_bomb_ten, PopBombTen};
use vgc_solver::{enumerate_outcomes_bounded, enumerate_outcomes_compressed, joint_actions, ChanceCompression, EnumerateOpts};

fn read_battle(s: &str) -> Option<Battle> {
    let mut b = serde_json::from_str::<Battle>(s).ok().or_else(|| {
        let mut v: Value = serde_json::from_str(s).ok()?;
        v["rng"] = serde_json::to_value(Rng::new(0)).ok()?;
        serde_json::from_value(v).ok()
    })?;
    b.rehydrate_caches();
    Some(b)
}

fn uses_pop_bomb(b: &Battle, side: SideRef, cs: &[Choice]) -> bool {
    cs.iter().any(|c| match *c {
        Choice::Move { actor_slot, move_slot, .. } | Choice::Terastallize { actor_slot, move_slot, .. } | Choice::MegaEvolve { actor_slot, move_slot, .. } => b
            .side(side)
            .active_mon(actor_slot as usize)
            .is_some_and(|m| m.moves.get(move_slot as usize) == Some(&POPULATIONBOMB)),
        _ => false,
    })
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).map(|s| s.as_str());
    let max_cells: usize = get("--cells").map(|v| v.parse().unwrap()).unwrap_or(8);
    let cap: u64 = get("--cap").map(|v| v.parse().unwrap()).unwrap_or(200_000);
    let lossless = EnumerateOpts { lossy_damage_3bucket: false, auto_lossy_damage_threshold: None };
    let f = std::io::BufReader::new(std::fs::File::open(&a[1]).unwrap());
    for (li, line) in f.lines().enumerate() {
        let rec: Value = match serde_json::from_str(&line.unwrap()) { Ok(v) => v, Err(_) => continue };
        let Some(b) = rec["battle"].as_str().and_then(read_battle) else { continue };
        if b.is_terminal() {
            continue;
        }
        let rows = joint_actions(&b, SideRef::P1);
        let cols = joint_actions(&b, SideRef::P2);
        let cells: Vec<(usize, usize)> = (0..rows.len())
            .flat_map(|r| (0..cols.len()).map(move |c| (r, c)))
            .filter(|&(r, c)| uses_pop_bomb(&b, SideRef::P1, &rows[r]) || uses_pop_bomb(&b, SideRef::P2, &cols[c]))
            .collect();
        if cells.is_empty() {
            continue;
        }
        let stride = (cells.len() / max_cells.max(1)).max(1);
        for &(ri, ci) in cells.iter().step_by(stride).take(max_cells) {
            let (r, c) = (&rows[ri], &cols[ci]);
            let mut out = json!({"pos": li, "id": rec["id"], "row": ri, "col": ci});
            for (name, mode) in [("exact", PopBombTen::Never), ("assumed", PopBombTen::Always)] {
                set_pop_bomb_ten(mode);
                let (r0, t0) = (replays_total(), Instant::now());
                let res = enumerate_outcomes_bounded(&b, r, c, 0xC0DE, lossless, Some(cap));
                out[name] = json!({"done": res.is_ok(), "replays": replays_total() - r0, "ms": t0.elapsed().as_secs_f64() * 1e3,
                    "states": res.as_ref().map(|f| f.outcomes.len()).unwrap_or(0)});
            }
            for (name, mode) in [("served_off", PopBombTen::Never), ("served_on", PopBombTen::Served)] {
                set_pop_bomb_ten(mode);
                let (r0, t0) = (replays_total(), Instant::now());
                let (_, dropped) = enumerate_outcomes_compressed(&b, r, c, 0xC0DE, ChanceCompression::default());
                out[name] = json!({"replays": replays_total() - r0, "ms": t0.elapsed().as_secs_f64() * 1e3, "dropped": dropped});
            }
            set_pop_bomb_ten(PopBombTen::Served);
            println!("{out}");
        }
    }
}
