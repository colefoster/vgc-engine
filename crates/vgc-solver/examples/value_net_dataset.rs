//! Value-net training data from real replays (docs/solver/value-net.md).
//!
//! Every usable replay (natural end, both sides showed 4 mons; the
//! `recon_corpus` filter) is rebuilt at each turn's move request and at each
//! faint-replacement stop, with full info from both sides' later reveals
//! (`lookahead`, no viewer; the prior fills the rest). Each position is
//! encoded with `vgc_solver::value_net::encode` and labelled with the winner.
//!
//!   find <replay day dirs> -name '*.json' | sort | \
//!     value_net_dataset --out data/train [--threads 4] [--fixtures 0]
//!
//! Writes `<out>.cats` (i16, N x N_CAT), `<out>.nums` (f32, N x N_NUM),
//! `<out>.meta` (N x 16 bytes: u32 replay, u16 turn, u8 stop (0 move,
//! 1 replace), u8 label (1 = p1 won), f32 hp_ratio_leaf, u8 p1 alive,
//! u8 p2 alive, u16 0), `<out>.replays.jsonl`, and with `--fixtures K`
//! about one in K endgame positions (both sides <= 2 alive) as
//! `endgame_anytime_bench` fixtures in `<out>.fixtures.jsonl`.
use std::io::{BufRead, Write};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use vgc_engine_replay::position::{reconstruct, split_lines, ReconOptions, Stop};
use vgc_engine_replay::prior::Prior;
use vgc_solver::value_net::{encode, N_CAT, N_NUM};

fn unusable(lines: &[String]) -> Option<&'static str> {
    if !lines.iter().any(|l| l.starts_with("|win|")) {
        return Some("no winner");
    }
    if lines.iter().any(|l| l.contains("forfeited.") || l.contains("lost due to inactivity") || l.contains("forfeited|")) {
        return Some("forfeit or timer");
    }
    for side in ["p1", "p2"] {
        let mut seen: Vec<String> = Vec::new();
        for l in lines.iter().filter(|l| l.starts_with("|switch|") || l.starts_with("|drag|") || l.starts_with("|replace|")) {
            let p: Vec<&str> = l.split('|').collect();
            if p.get(2).is_some_and(|id| id.starts_with(side)) {
                let sp = p.get(3).and_then(|d| d.split(',').next()).unwrap_or("").to_string();
                let base = sp.split("-Mega").next().unwrap_or("").to_string();
                if !seen.contains(&base) {
                    seen.push(base);
                }
            }
        }
        if seen.len() < 4 {
            return Some("fewer than 4 brought shown");
        }
    }
    None
}

fn winner_side(lines: &[String]) -> Option<u8> {
    let norm = |s: &str| s.trim().to_ascii_lowercase();
    let mut names = [String::new(), String::new()];
    for l in lines {
        let p: Vec<&str> = l.split('|').collect();
        if p.get(1) == Some(&"player") && p.len() > 3 && !p[3].is_empty() {
            match p[2] {
                "p1" => names[0] = norm(p[3]),
                "p2" => names[1] = norm(p[3]),
                _ => {}
            }
        }
    }
    let w = lines.iter().rev().find_map(|l| l.strip_prefix("|win|")).map(norm)?;
    if w == names[0] && w != names[1] {
        Some(1)
    } else if w == names[1] && w != names[0] {
        Some(0)
    } else {
        None
    }
}

struct Row {
    cats: Vec<i16>,
    nums: Vec<f32>,
    turn: u16,
    stop: u8,
    hp: f32,
    alive: [u8; 2],
}

struct Done {
    id: String,
    file: String,
    rating: Value,
    label: u8,
    rows: Vec<Row>,
    fixtures: Vec<String>,
    skip: Option<String>,
}

fn h64(s: &str, n: u32) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes().chain(n.to_le_bytes()) {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    h
}

fn run_one(file: &str, prior: &Prior, fixtures: u64) -> Done {
    let mut d = Done { id: String::new(), file: file.to_string(), rating: Value::Null, label: 0, rows: vec![], fixtures: vec![], skip: None };
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => {
            d.skip = Some(format!("read: {e}"));
            return d;
        }
    };
    let v: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            d.skip = Some(format!("json: {e}"));
            return d;
        }
    };
    d.id = v.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    d.rating = v.get("rating").cloned().unwrap_or(Value::Null);
    let Some(log) = v.get("log").and_then(Value::as_str) else {
        d.skip = Some("no log".into());
        return d;
    };
    let lines = split_lines(log);
    if let Some(why) = unusable(&lines) {
        d.skip = Some(why.into());
        return d;
    }
    let Some(label) = winner_side(&lines) else {
        d.skip = Some("winner name".into());
        return d;
    };
    d.label = label;
    let turns: Vec<u32> = lines.iter().filter_map(|l| l.strip_prefix("|turn|")).filter_map(|t| t.parse().ok()).collect();
    let mut cats = vec![0i32; N_CAT];
    for &n in &turns {
        for stop in [Stop::Move, Stop::Replace] {
            let mut o = ReconOptions::new(n);
            o.stop = stop;
            o.lookahead = true;
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| reconstruct(&lines, &o, prior)));
            let Ok(Ok(rec)) = r else { continue };
            let b = rec.battle;
            let mut nums = vec![0f32; N_NUM];
            encode(&b, &mut cats, &mut nums);
            let alive = [
                b.p1.team.iter().filter(|m| m.is_alive()).count() as u8,
                b.p2.team.iter().filter(|m| m.is_alive()).count() as u8,
            ];
            if fixtures > 0 && alive[0] <= 2 && alive[1] <= 2 && h64(&d.id, n * 2 + (stop == Stop::Replace) as u32) % fixtures == 0 {
                if let Ok(bj) = serde_json::to_string(&b) {
                    d.fixtures.push(
                        json!({"battle": bj, "episode": d.id, "turn": n, "stop": if stop == Stop::Move {"move"} else {"replace"},
                               "n_own": alive[0], "n_opp": alive[1], "side": "p1", "label": label})
                        .to_string(),
                    );
                }
            }
            d.rows.push(Row {
                cats: cats.iter().map(|&c| c as i16).collect(),
                nums,
                turn: n as u16,
                stop: (stop == Stop::Replace) as u8,
                hp: vgc_solver::hp_ratio_leaf(&b) as f32,
                alive,
            });
        }
    }
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let threads: usize = get("--threads").and_then(|s| s.parse().ok()).unwrap_or(4);
    let fixtures: u64 = get("--fixtures").and_then(|s| s.parse().ok()).unwrap_or(0);
    let out = get("--out").expect("--out PREFIX");
    let prior = Arc::new(Prior::load(&get("--prior").unwrap_or_else(|| "default".into())).expect("prior"));
    std::fs::write(format!("{out}.spec.json"), vgc_solver::value_net::spec_json().to_string()).expect("spec");
    let (tx, rx) = mpsc::sync_channel::<String>(256);
    let rx = Arc::new(Mutex::new(rx));
    let (dtx, drx) = mpsc::sync_channel::<Done>(64);
    let workers: Vec<_> = (0..threads)
        .map(|_| {
            let (rx, dtx, prior) = (rx.clone(), dtx.clone(), prior.clone());
            std::thread::Builder::new()
                .stack_size(64 << 20)
                .spawn(move || loop {
                    let Ok(f) = rx.lock().unwrap().recv() else { break };
                    dtx.send(run_one(&f, &prior, fixtures)).unwrap();
                })
                .unwrap()
        })
        .collect();
    drop(dtx);
    let out2 = out.clone();
    let writer = std::thread::spawn(move || {
        let open = |ext: &str| std::io::BufWriter::with_capacity(1 << 22, std::fs::File::create(format!("{out2}.{ext}")).expect("create"));
        let (mut fc, mut fn_, mut fm, mut fr, mut ff) = (open("cats"), open("nums"), open("meta"), open("replays.jsonl"), open("fixtures.jsonl"));
        let (mut n_rep, mut n_pos, mut n_skip) = (0u32, 0u64, std::collections::BTreeMap::<String, u64>::new());
        let t0 = std::time::Instant::now();
        for d in drx {
            if let Some(s) = d.skip {
                *n_skip.entry(s.split(':').next().unwrap_or("").to_string()).or_default() += 1;
                continue;
            }
            if d.rows.is_empty() {
                *n_skip.entry("no positions".into()).or_default() += 1;
                continue;
            }
            for r in &d.rows {
                for c in &r.cats {
                    fc.write_all(&c.to_le_bytes()).unwrap();
                }
                for x in &r.nums {
                    fn_.write_all(&x.to_le_bytes()).unwrap();
                }
                fm.write_all(&n_rep.to_le_bytes()).unwrap();
                fm.write_all(&r.turn.to_le_bytes()).unwrap();
                fm.write_all(&[r.stop, d.label]).unwrap();
                fm.write_all(&r.hp.to_le_bytes()).unwrap();
                fm.write_all(&[r.alive[0], r.alive[1], 0, 0]).unwrap();
            }
            writeln!(fr, "{}", json!({"idx": n_rep, "id": d.id, "file": d.file, "rating": d.rating, "label": d.label, "positions": d.rows.len()})).unwrap();
            for f in &d.fixtures {
                writeln!(ff, "{f}").unwrap();
            }
            n_rep += 1;
            n_pos += d.rows.len() as u64;
            if n_rep % 2000 == 0 {
                eprintln!("{n_rep} replays, {n_pos} positions, {:.0}s", t0.elapsed().as_secs_f64());
            }
        }
        for f in [&mut fc, &mut fn_, &mut fm, &mut fr, &mut ff] {
            f.flush().unwrap();
        }
        eprintln!("done: {n_rep} replays, {n_pos} positions, skipped {n_skip:?}, {:.0}s", t0.elapsed().as_secs_f64());
    });
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        if !line.trim().is_empty() {
            tx.send(line.trim().to_string()).unwrap();
        }
    }
    drop(tx);
    for w in workers {
        w.join().unwrap();
    }
    writer.join().unwrap();
}
