//! Replays the recorded games of `tests/gate/` (made by `tools/event-core/gate.cjs`, which explains the format) and
//! checks every answer against a hash of Showdown's.

use vgc_engine_core::ps_stream::StreamOptions;
use vgc_engine_event::stream::BattleStream;

/// The answer as `gate.cjs` hashes it.
fn text(messages: &[String]) -> String {
    let all = messages.join("\n\n");
    let line = |l| match str::find(l, ",\"inputLog\":[") {
        Some(i) => &l[..i],
        None if l.starts_with("|t:|") => "|t:|",
        None => l,
    };
    all.trim_end_matches('\n').split('\n').map(line).collect::<Vec<&str>>().join("\n")
}
fn fnv(s: &str) -> u32 {
    s.bytes().fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

#[test]
fn recorded_games() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/gate");
    let (mut files, mut writes, mut failures) = (0, 0, Vec::new());
    for f in std::fs::read_dir(dir).expect("recorded games") {
        let file = std::fs::read_to_string(f.unwrap().path()).unwrap();
        files += 1;
        for game in file.split("# ").filter(|g| !g.is_empty()) {
            let mut lines = game.lines();
            let key = lines.next().unwrap_or("");
            let mut s = BattleStream::new(StreamOptions::default());
            for (n, l) in lines.enumerate() {
                let (want, write) = l.split_once(' ').expect("hash and write");
                let write: String = serde_json::from_str(write).expect("a JSON string");
                let r = s.write(&write);
                let got = text(&s.drain());
                writes += 1;
                if r.is_err() || fnv(&got) != u32::from_str_radix(want, 16).unwrap() {
                    let got: String = got.chars().take(3000).collect();
                    failures.push(format!("{key}, write {n} ({write:.80}): {}\n{got}\n", r.err().unwrap_or_else(|| "differs from Showdown".into())));
                    break;
                }
            }
        }
    }
    assert!(files >= 18 && writes > 900, "only {files} files, {writes} writes");
    assert!(
        failures.is_empty(),
        "{} games differ. Showdown's side: node tools/event-core/gate.cjs --show 'ROW|KIND|N'\n\n{}",
        failures.len(),
        failures.join("\n")
    );
}
