//! Inventory of what sits on the field in a positions file: active
//! abilities, items, statuses, volatiles and known moves, with counts.
//! Calibrates the factoring gate's allow-lists against real play.
//!
//!   factoring_inventory <positions.jsonl>
use std::collections::BTreeMap;
use std::io::BufRead;

use serde_json::Value;
use vgc_engine_core::{data, Battle, Rng};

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
    let f = std::io::BufReader::new(std::fs::File::open(&a[1]).unwrap());
    let mut abil: BTreeMap<String, usize> = BTreeMap::new();
    let mut item: BTreeMap<String, usize> = BTreeMap::new();
    let mut mv: BTreeMap<String, usize> = BTreeMap::new();
    let mut misc: BTreeMap<String, usize> = BTreeMap::new();
    for line in f.lines() {
        let line = line.unwrap();
        let Ok(rec) = serde_json::from_str::<Value>(&line) else { continue };
        let Some(b) = rec["battle"].as_str().and_then(read_battle) else { continue };
        for side in [&b.p1, &b.p2] {
            for slot in 0..2 {
                let Some(m) = side.active_mon(slot) else { continue };
                if !m.is_alive() {
                    continue;
                }
                let ab = m.effective_ability_id() as usize;
                *abil.entry(data::ABILITIES.get(ab).map(|d| d.slug).unwrap_or("?").to_string()).or_default() += 1;
                let it = m.effective_item_id() as usize;
                *item.entry(data::ITEMS.get(it).map(|d| d.slug).unwrap_or("?").to_string()).or_default() += 1;
                for &mid in m.moves.iter() {
                    if mid != 0 {
                        *mv.entry(data::MOVES.get(mid as usize).map(|d| d.slug).unwrap_or("?").to_string()).or_default() += 1;
                    }
                }
                *misc.entry(format!("status:{:?}", m.status)).or_default() += 1;
                for v in &m.volatiles.items[..m.volatiles.len as usize] {
                    *misc.entry(format!("vol:{:?}", v.kind)).or_default() += 1;
                }
            }
        }
    }
    for (name, map) in [("ability", &abil), ("item", &item), ("move", &mv), ("misc", &misc)] {
        let mut v: Vec<_> = map.iter().collect();
        v.sort_by(|x, y| y.1.cmp(x.1));
        println!("## {name}");
        for (k, n) in v {
            println!("{n:6} {k}");
        }
    }
}
