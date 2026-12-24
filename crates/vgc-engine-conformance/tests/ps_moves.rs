//! Every legal standard gen 9 move against Showdown: the battles tools/protocol/ps-moves.js
//! recorded, replayed without Showdown. A move that differs must be in known-failures.json, and
//! a listed one must still differ. `node tools/protocol/ps-moves.js --only <move>` shows both
//! sides of a difference.
#![cfg(feature = "ps-rng")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::Value;
use vgc_engine_core::ps_stream::{BattleStream, StreamOptions};

fn read(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/protocol/ps-moves").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn fnv(lines: &[String]) -> String {
    let hash = lines.join("\n").bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    format!("{hash:016x}")
}

/// The first difference from the recorded battle, if any.
fn difference(battle: &Value) -> Option<String> {
    let mut stream = BattleStream::new(StreamOptions::default());
    let mut log: Vec<String> = Vec::new();
    let mut requests = [Vec::new(), Vec::new()];
    for input in battle["input_log"].as_array().expect("input_log") {
        if let Err(e) = stream.write(input.as_str().unwrap_or("")) {
            return Some(format!("{input}: {e:?}"));
        }
        while let Some(message) = stream.read() {
            let mut lines = message.trim_end_matches('\n').split('\n');
            match lines.next() {
                Some("update") => log.extend(
                    lines
                        .filter(|l| !l.is_empty() && *l != "|" && !l.starts_with("|debug|"))
                        .map(|l| if l.starts_with("|t:|") { "|t:|".to_string() } else { l.to_string() }),
                ),
                Some("sideupdate") => {
                    let seat = (lines.next() == Some("p2")) as usize;
                    requests[seat].extend(lines.next().filter(|l| l.starts_with("|request|")).map(str::to_string));
                }
                _ => {}
            }
        }
    }
    let start = log.iter().position(|l| l == "|start").unwrap_or(0);
    let expected: Vec<&str> = battle["log"].as_array().expect("log").iter().filter_map(Value::as_str).collect();
    let got = &log[start..];
    if let Some(i) = (0..expected.len().max(got.len())).find(|&i| expected.get(i).copied() != got.get(i).map(String::as_str)) {
        return Some(format!("Showdown {:?}, engine {:?}", expected.get(i), got.get(i)));
    }
    let [p1, p2] = requests;
    (fnv(&[p1, p2].concat()) != battle["requests"].as_str().unwrap_or("")).then(|| "a request differs".to_string())
}

#[test]
fn every_standard_move_matches_showdown_or_is_a_known_failure() {
    let known: BTreeMap<String, String> = serde_json::from_str(&read("known-failures.json")).expect("known-failures.json");
    let mut moves = BTreeSet::new();
    let mut failing = BTreeMap::new();
    for line in read("battles.jsonl").lines() {
        let battle: Value = serde_json::from_str(line).expect("battle");
        let id = battle["move"].as_str().expect("move").to_string();
        if let Some(diff) = difference(&battle) {
            failing.entry(id.clone()).or_insert(diff);
        }
        moves.insert(id);
    }
    assert!(moves.len() > 600, "only {} moves recorded", moves.len());
    let new: Vec<_> = failing.iter().filter(|(id, _)| !known.contains_key(*id)).collect();
    let stale: Vec<_> = known.keys().filter(|id| !failing.contains_key(*id)).collect();
    assert!(new.is_empty(), "{} moves newly differ from Showdown: {new:#?}", new.len());
    assert!(stale.is_empty(), "no longer differ, remove from known-failures.json: {stale:?}");
}
