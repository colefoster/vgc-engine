//! Expert-iteration value-net data (mimikyu plans/belief_v2_20261210.md).
//!
//! Same positions as `value_net_dataset` (every usable replay rebuilt with
//! `lookahead` at each move request and replacement stop), each also
//! re-solved one turn deep with the served belief-search settings on its
//! single full-information world (full-width both sides, chance compression
//! 0.02/64, outcome classes) and the given value net at the leaf. The root
//! value is the bootstrapped target. With `--children C`, up to C of the
//! states the solver sent to the leaf (positions after a joint action pair,
//! most of them off the human path) are kept per position, each re-solved
//! the same way and written as extra rows (stop = 2, label = 255).
//!
//!   find <day dirs> -name '*.json' | sort | value_net_ei_dataset --model vn.vnet --out data/ei_train \
//!       [--threads 4] [--budget-ms 150] [--children 2] [--keep 1] [--prior default]
//!
//! Writes the `value_net_dataset` files (cats, nums, meta; meta `pad` low
//! byte = depth completed, high byte = 1 when the solve was exact) plus
//! `<out>.target` (f32 per row: P1 win probability from the search, NaN when
//! no depth finished) and `<out>.leaf` (f32: the net's own value, P1 prob).
use std::io::{BufRead, Write};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use vgc_engine_core::{Battle, SideRef};
use vgc_engine_replay::position::{reconstruct, split_lines, ReconOptions, Stop};
use vgc_engine_replay::prior::Prior;
use vgc_solver::value_net::{encode, ValueNet, N_CAT, N_NUM};
use vgc_solver::{belief_solve, BeliefConfig, ChanceCompression, SolverConfig};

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

fn h64(s: &str, n: u32) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes().chain(n.to_le_bytes()) {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    h
}

struct Row {
    cats: Vec<i16>,
    nums: Vec<f32>,
    turn: u16,
    stop: u8,
    label: u8,
    hp: f32,
    alive: [u8; 2],
    depth: u8,
    exact: u8,
    target: f32,
    leaf: f32,
}

struct Done {
    id: String,
    file: String,
    rating: Value,
    label: u8,
    rows: Vec<Row>,
    skip: Option<String>,
    solves: u64,
    solve_ms: f64,
}

struct Ctx {
    net: Arc<ValueNet>,
    budget: Duration,
    children: usize,
    keep: u64,
}

/// One-turn full-information solve of `b` (P1 view), served settings. Returns
/// (P1 win prob or NaN, depth completed, exact, sampled leaf states).
fn solve(b: &Battle, ctx: &Ctx, seed: u64, want: usize) -> (f32, u8, u8, Vec<Battle>) {
    let cfg = BeliefConfig {
        solver: SolverConfig {
            max_depth: 1,
            node_budget: u64::MAX,
            deadline: Some(Instant::now() + ctx.budget),
            chance_compression: Some(ChanceCompression { mass_eps: 0.02, max_combos: 64 }),
            outcome_classes: true,
            ..SolverConfig::default()
        },
        own_menu: None,
        opp_menus: Vec::new(),
        anytime: true,
        memo_leaf: false,
        ..BeliefConfig::default()
    };
    let net = &*ctx.net;
    let mut scratch = net.new_scratch();
    let mut kept: Vec<Battle> = Vec::new();
    let mut seen: u64 = 0;
    let mut rng = seed | 1;
    let mut leaf = |states: &[&Battle]| -> Vec<f64> {
        states
            .iter()
            .map(|s| {
                if want > 0 {
                    // reservoir sample of the leaf states
                    seen += 1;
                    rng ^= rng << 13;
                    rng ^= rng >> 7;
                    rng ^= rng << 17;
                    if kept.len() < want {
                        kept.push((*s).clone());
                    } else {
                        let j = rng % seen;
                        if (j as usize) < want {
                            kept[j as usize] = (*s).clone();
                        }
                    }
                }
                net.value(s, &mut scratch)
            })
            .collect()
    };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| belief_solve(&[(b, 1.0)], SideRef::P1, &cfg, &mut leaf)));
    drop(leaf);
    match r {
        Ok(s) if s.depth_completed >= 1 && s.value.is_some() => {
            let v = s.value.unwrap();
            (((v + 1.0) / 2.0) as f32, s.depth_completed as u8, s.exact as u8, kept)
        }
        Ok(s) => (f32::NAN, s.depth_completed as u8, 0, kept),
        Err(_) => (f32::NAN, 0, 0, Vec::new()),
    }
}

fn row_of(b: &Battle, ctx: &Ctx, scratch: &mut vgc_solver::value_net::Scratch, cats: &mut [i32]) -> Row {
    let mut nums = vec![0f32; N_NUM];
    encode(b, cats, &mut nums);
    let alive = [
        b.p1.team.iter().filter(|m| m.is_alive()).count() as u8,
        b.p2.team.iter().filter(|m| m.is_alive()).count() as u8,
    ];
    let leaf = ((ctx.net.value(b, scratch) + 1.0) / 2.0) as f32;
    Row {
        cats: cats.iter().map(|&c| c as i16).collect(),
        nums,
        turn: 0,
        stop: 0,
        label: 0,
        hp: vgc_solver::hp_ratio_leaf(b) as f32,
        alive,
        depth: 0,
        exact: 0,
        target: f32::NAN,
        leaf,
    }
}

fn run_one(file: &str, prior: &Prior, ctx: &Ctx) -> Done {
    let mut d = Done { id: String::new(), file: file.to_string(), rating: Value::Null, label: 0, rows: vec![], skip: None, solves: 0, solve_ms: 0.0 };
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
    let mut scratch = ctx.net.new_scratch();
    for &n in &turns {
        for stop in [Stop::Move, Stop::Replace] {
            let key = n * 2 + (stop == Stop::Replace) as u32;
            if ctx.keep > 1 && h64(&d.id, key) % ctx.keep != 0 {
                continue;
            }
            let mut o = ReconOptions::new(n);
            o.stop = stop;
            o.lookahead = true;
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| reconstruct(&lines, &o, prior)));
            let Ok(Ok(rec)) = r else { continue };
            let b = rec.battle;
            let t0 = Instant::now();
            let (target, depth, exact, kids) = solve(&b, ctx, h64(&d.id, key ^ 0x5bd1e995), ctx.children);
            d.solves += 1;
            let mut row = row_of(&b, ctx, &mut scratch, &mut cats);
            row.turn = n as u16;
            row.stop = (stop == Stop::Replace) as u8;
            row.label = label;
            row.depth = depth;
            row.exact = exact;
            row.target = target;
            d.rows.push(row);
            for (ci, kb) in kids.iter().enumerate() {
                if kb.winner().is_some() {
                    continue;
                }
                let (t, dep, ex, _) = solve(kb, ctx, h64(&d.id, key * 31 + ci as u32 + 7), 0);
                d.solves += 1;
                let mut cr = row_of(kb, ctx, &mut scratch, &mut cats);
                cr.turn = n as u16;
                cr.stop = 2;
                cr.label = 255;
                cr.depth = dep;
                cr.exact = ex;
                cr.target = t;
                d.rows.push(cr);
            }
            d.solve_ms += t0.elapsed().as_secs_f64() * 1e3;
        }
    }
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let threads: usize = get("--threads").and_then(|s| s.parse().ok()).unwrap_or(4);
    let out = get("--out").expect("--out PREFIX");
    let model = get("--model").expect("--model M.vnet");
    let net = Arc::new(ValueNet::load(std::path::Path::new(&model)).expect("model"));
    let ctx = Arc::new(Ctx {
        net,
        budget: Duration::from_millis(get("--budget-ms").and_then(|s| s.parse().ok()).unwrap_or(150)),
        children: get("--children").and_then(|s| s.parse().ok()).unwrap_or(0),
        keep: get("--keep").and_then(|s| s.parse().ok()).unwrap_or(1),
    });
    let prior = Arc::new(Prior::load(&get("--prior").unwrap_or_else(|| "default".into())).expect("prior"));
    std::fs::write(format!("{out}.spec.json"), vgc_solver::value_net::spec_json().to_string()).expect("spec");
    let (tx, rx) = mpsc::sync_channel::<String>(256);
    let rx = Arc::new(Mutex::new(rx));
    let (dtx, drx) = mpsc::sync_channel::<Done>(64);
    let workers: Vec<_> = (0..threads)
        .map(|_| {
            let (rx, dtx, prior, ctx) = (rx.clone(), dtx.clone(), prior.clone(), ctx.clone());
            std::thread::Builder::new()
                .stack_size(64 << 20)
                .spawn(move || loop {
                    let Ok(f) = rx.lock().unwrap().recv() else { break };
                    dtx.send(run_one(&f, &prior, &ctx)).unwrap();
                })
                .unwrap()
        })
        .collect();
    drop(dtx);
    let out2 = out.clone();
    let writer = std::thread::spawn(move || {
        let open = |ext: &str| std::io::BufWriter::with_capacity(1 << 22, std::fs::File::create(format!("{out2}.{ext}")).expect("create"));
        let (mut fc, mut fn_, mut fm, mut fr, mut ft, mut fl) =
            (open("cats"), open("nums"), open("meta"), open("replays.jsonl"), open("target"), open("leaf"));
        let (mut n_rep, mut n_pos, mut n_solve, mut ms, mut n_skip) = (0u32, 0u64, 0u64, 0f64, std::collections::BTreeMap::<String, u64>::new());
        let t0 = Instant::now();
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
                fm.write_all(&[r.stop, r.label]).unwrap();
                fm.write_all(&r.hp.to_le_bytes()).unwrap();
                fm.write_all(&[r.alive[0], r.alive[1], r.depth, r.exact]).unwrap();
                ft.write_all(&r.target.to_le_bytes()).unwrap();
                fl.write_all(&r.leaf.to_le_bytes()).unwrap();
            }
            writeln!(fr, "{}", json!({"idx": n_rep, "id": d.id, "file": d.file, "rating": d.rating, "label": d.label, "positions": d.rows.len()})).unwrap();
            n_rep += 1;
            n_pos += d.rows.len() as u64;
            n_solve += d.solves;
            ms += d.solve_ms;
            if n_rep % 500 == 0 {
                eprintln!("{n_rep} replays, {n_pos} rows, {n_solve} solves, {:.1} ms/solve, {:.0}s", ms / n_solve.max(1) as f64, t0.elapsed().as_secs_f64());
            }
        }
        for f in [&mut fc, &mut fn_, &mut fm, &mut fr, &mut ft, &mut fl] {
            f.flush().unwrap();
        }
        eprintln!("done: {n_rep} replays, {n_pos} rows, {n_solve} solves, {:.1} ms/solve, skipped {n_skip:?}, {:.0}s", ms / n_solve.max(1) as f64, t0.elapsed().as_secs_f64());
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
