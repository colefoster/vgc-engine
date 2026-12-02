//! Debug one census cell: print the actors, the recorded draw sites and the
//! frontier difference between the flat cross product and the tensor.
//!
//!   factoring_probe <positions.jsonl> <line> <cell> [--seed S]
use std::collections::BTreeMap;
use std::io::BufRead;

use serde_json::Value;
use vgc_engine_core::{data, Battle, Choice, Rng, SideRef};
use vgc_solver::factored::tensor_enumerate_ungated;
use vgc_solver::{classify_factorability, enumerate_outcomes_bounded, joint_actions, set_joint_collapse_disabled, EnumerateOpts};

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

fn mon_line(b: &Battle) -> String {
    let mut s = String::new();
    for (name, side) in [("p1", &b.p1), ("p2", &b.p2)] {
        for slot in 0..2 {
            if let Some(m) = side.active_mon(slot) {
                s += &format!(
                    "{name}{} {} hp={}/{} {:?} boosts={:?} | ",
                    slot,
                    data::SPECIES.get(m.species_id as usize).map(|d| d.slug).unwrap_or("?"),
                    m.current_hp,
                    m.stats.hp,
                    m.status,
                    m.boosts
                );
            }
        }
    }
    s
}

fn choice_str(b: &Battle, side: SideRef, c: &Choice) -> String {
    match *c {
        Choice::Move { actor_slot, move_slot, .. }
        | Choice::Terastallize { actor_slot, move_slot, .. }
        | Choice::MegaEvolve { actor_slot, move_slot, .. } => {
            let m = b.side(side).active_mon(actor_slot as usize);
            let mid = m.and_then(|m| m.moves.get(move_slot as usize).copied()).unwrap_or(0);
            format!("{c:?} [{}]", data::MOVES.get(mid as usize).map(|d| d.slug).unwrap_or("?"))
        }
        _ => format!("{c:?}"),
    }
}

fn main() {
    // Factoring engages only where outcome classes do not apply; compare
    // like with like on the per-site-expansion path.
    vgc_solver::classes::set_outcome_classes_disabled(true);
    let a: Vec<String> = std::env::args().collect();
    let line_no: usize = a[2].parse().unwrap();
    let cell: usize = a[3].parse().unwrap();
    let seed: u64 = a.iter().position(|x| x == "--seed").map(|i| a[i + 1].parse().unwrap()).unwrap_or(0xC0DE);
    let f = std::io::BufReader::new(std::fs::File::open(&a[1]).unwrap());
    let line = f.lines().nth(line_no).unwrap().unwrap();
    let rec: Value = serde_json::from_str(&line).unwrap();
    let b = read_battle(rec["battle"].as_str().unwrap()).unwrap();
    let rows = joint_actions(&b, SideRef::P1);
    let cols = joint_actions(&b, SideRef::P2);
    let (r, c) = (&rows[cell / cols.len()], &cols[cell % cols.len()]);
    println!("id {}", rec["id"]);
    for side in [SideRef::P1, SideRef::P2] {
        for slot in 0..2 {
            if let Some(m) = b.side(side).active_mon(slot) {
                println!(
                    "{side:?}{slot}: {} ability={} item={} hp={}/{} spe={} status={:?} vols={:?}",
                    data::SPECIES.get(m.species_id as usize).map(|d| d.slug).unwrap_or("?"),
                    data::ABILITIES.get(m.effective_ability_id() as usize).map(|d| d.slug).unwrap_or("?"),
                    data::ITEMS.get(m.effective_item_id() as usize).map(|d| d.slug).unwrap_or("?"),
                    m.current_hp,
                    m.stats.hp,
                    m.stats.spe,
                    m.status,
                    &m.volatiles.items[..m.volatiles.len as usize].iter().map(|v| v.kind).collect::<Vec<_>>()
                );
            }
        }
    }
    for x in r {
        println!("P1 {}", choice_str(&b, SideRef::P1, x));
    }
    for x in c {
        println!("P2 {}", choice_str(&b, SideRef::P2, x));
    }
    println!("classifier: {:?}", classify_factorability(&b, r, c));
    let mut rb = b.clone();
    rb.set_rng(Rng::recording(seed));
    let _ = rb.step(r, c);
    for d in rb.rng_mut().take_recording_log().unwrap_or_default() {
        println!("site {:?} {:?} drawn={:?}", d.key, d.space, d.drawn);
    }
    set_joint_collapse_disabled(true);
    let rf = enumerate_outcomes_bounded(&b, r, c, seed, LOSSLESS, Some(5_000_000)).expect("ref");
    set_joint_collapse_disabled(false);
    let (tf, rep) = tensor_enumerate_ungated(&b, r, c, seed, LOSSLESS);
    println!("report {rep:?}");
    let Ok(tf) = tf else { return };
    let mut all: BTreeMap<u64, (f64, f64, String)> = BTreeMap::new();
    for o in &rf.outcomes {
        all.entry(o.hash).or_insert((0.0, 0.0, mon_line(&o.battle))).0 = o.prob;
    }
    for o in &tf.outcomes {
        let e = all.entry(o.hash).or_insert((0.0, 0.0, mon_line(&o.battle)));
        e.1 = o.prob;
    }
    for (h, (p_ref, p_t, s)) in &all {
        let mark = if (p_ref - p_t).abs() > 1e-9 { "!!" } else { "  " };
        println!("{mark} {h:016x} ref={p_ref:.6} tensor={p_t:.6} {s}");
    }
}
