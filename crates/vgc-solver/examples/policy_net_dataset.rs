//! Policy-head training data from real replays (docs/solver/policy-net.md).
//!
//! Same replay filter, threading and `reconstruct(lookahead, no viewer)` as
//! `value_net_dataset`, but move stops only. Per kept position: the trunk
//! features (`<out>.cats` / `.nums` / `.meta` / `.replays.jsonl`, as the
//! value-net dataset; row = `pos`), and per side one `POL_DTYPE` record in
//! `<out>.pol` (tools/value-net/pnet.py): the slot candidates, the legal
//! joints and the joints consistent with the turn's log.
//!
//!   find <replay day dirs> -name '*.json' | sort | \
//!     policy_net_dataset --out data/train [--threads 4]
//!
//! `POLDEBUG=1` prints every unconstrained slot with its parsed action.
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, Write};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use vgc_engine_core::{data, Battle, Choice, SideRef};
use vgc_engine_replay::position::{reconstruct, split_lines, ReconOptions, Stop};
use vgc_engine_replay::prior::Prior;
use vgc_solver::policy_net::{candidates, joint_index, slot_choices, Cand, MAXC, POL_RECORD};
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

fn debug() -> bool {
    static D: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *D.get_or_init(|| std::env::var("POLDEBUG").is_ok())
}

fn slug(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
}

/// Species base for forme-tolerant matching: the part before the first '-'.
fn base_slug(name: &str) -> String {
    slug(name.split('-').next().unwrap_or(name))
}

// ---------------------------------------------------------------------------
// Turn log -> per-slot actions
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct SlotAct {
    /// Move slug and logged target `(side, slot)` (None: no pokemon target).
    mv: Option<(String, Option<(usize, usize)>)>,
    /// Voluntary switch-in species (log name).
    switch_in: Option<String>,
    mega: bool,
    tera: bool,
}

/// `pXy: Name` -> (side, letter slot, name).
fn ident(s: &str) -> Option<(usize, usize, &str)> {
    let b = s.as_bytes();
    if b.len() < 4 || b[0] != b'p' || !(b[1] == b'1' || b[1] == b'2') {
        return None;
    }
    let side = (b[1] - b'1') as usize;
    let slot = match b[2] {
        b'a' => 0,
        b'b' => 1,
        _ => return None,
    };
    let name = s.get(3..).unwrap_or("").trim_start_matches(':').trim();
    Some((side, slot, name))
}

/// Per turn N: the four slots' actions from the lines between `|turn|N`
/// and the next `|turn|` / `|win|`.
fn turn_actions(lines: &[String]) -> HashMap<u32, [[SlotAct; 2]; 2]> {
    let mut out = HashMap::new();
    // Name in each position (for Ally Switch / name -> turn-start slot).
    let mut pos: [[String; 2]; 2] = Default::default();
    let mut i = 0;
    while i < lines.len() {
        let l = &lines[i];
        let p: Vec<&str> = l.split('|').collect();
        match p.get(1).copied() {
            Some("switch") | Some("drag") | Some("replace") => {
                if let Some((s, k, name)) = p.get(2).and_then(|x| ident(x)) {
                    pos[s][k] = name.to_string();
                }
            }
            Some("swap") => {
                if let Some((s, k, _)) = p.get(2).and_then(|x| ident(x)) {
                    if let Some(to) = p.get(3).and_then(|x| x.parse::<usize>().ok()) {
                        if to < 2 && to != k {
                            pos[s].swap(k, to);
                        }
                    }
                }
            }
            Some("turn") => {
                let Some(n) = p.get(2).and_then(|x| x.parse::<u32>().ok()) else {
                    i += 1;
                    continue;
                };
                let start = pos.clone();
                let slot_of = |s: usize, name: &str, letter: usize| -> usize {
                    (0..2).find(|&k| start[s][k] == name).unwrap_or(letter)
                };
                let mut acts: [[SlotAct; 2]; 2] = Default::default();
                let mut moved = [[false; 2]; 2];
                let mut pre_move = true;
                let mut j = i + 1;
                while j < lines.len() {
                    let lj = &lines[j];
                    if lj.starts_with("|turn|") || lj.starts_with("|win|") {
                        break;
                    }
                    let q: Vec<&str> = lj.split('|').collect();
                    match q.get(1).copied() {
                        Some("move") => {
                            pre_move = false;
                            let from = q.iter().skip(4).any(|x| x.starts_with("[from]"));
                            if let Some((s, k, name)) = q.get(2).and_then(|x| ident(x)) {
                                let k = slot_of(s, name, k);
                                if !moved[s][k] && !from {
                                    moved[s][k] = true;
                                    let tgt = q.get(4).and_then(|x| ident(x)).map(|(ts, tk, _)| (ts, tk));
                                    acts[s][k].mv = Some((slug(q.get(3).unwrap_or(&"")), tgt));
                                } else if !moved[s][k] && q.iter().any(|x| x.starts_with("[from]lockedmove")) {
                                    moved[s][k] = true;
                                }
                            }
                        }
                        Some("upkeep") => pre_move = false,
                        Some("switch") if pre_move => {
                            if let Some((s, k, _)) = q.get(2).and_then(|x| ident(x)) {
                                if acts[s][k].switch_in.is_none() {
                                    acts[s][k].switch_in = Some(q.get(3).and_then(|d| d.split(',').next()).unwrap_or("").to_string());
                                }
                            }
                        }
                        Some("-mega") | Some("-terastallize") => {
                            if let Some((s, k, name)) = q.get(2).and_then(|x| ident(x)) {
                                let k = slot_of(s, name, k);
                                if q[1] == "-mega" {
                                    acts[s][k].mega = true;
                                } else {
                                    acts[s][k].tera = true;
                                }
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
                out.insert(n, acts);
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// Candidates of slot `k` consistent with its logged action, or `None`
/// (unconstrained).
fn allowed(b: &Battle, side: SideRef, k: usize, ch: &[Choice], act: &SlotAct) -> Option<Vec<usize>> {
    let s = if side == SideRef::P1 { 0 } else { 1 };
    let mon = b.side(side).active_mon(k);
    if let Some(sp) = &act.switch_in {
        let team = &b.side(side).team;
        let matches = |exact: bool| -> Vec<usize> {
            ch.iter()
                .enumerate()
                .filter(|(_, c)| match c {
                    Choice::Switch { team_index, .. } => team.get(*team_index as usize).is_some_and(|m| {
                        let d = &data::SPECIES[m.species_id as usize];
                        if exact { slug(d.name) == slug(sp) } else { base_slug(d.name) == base_slug(sp) }
                    }),
                    _ => false,
                })
                .map(|(i, _)| i)
                .collect()
        };
        let e = matches(true);
        let v = if e.is_empty() { matches(false) } else { e };
        return if v.is_empty() { None } else { Some(v) };
    }
    let kind_ok = |c: &Choice| match c {
        Choice::MegaEvolve { .. } => act.mega,
        Choice::Terastallize { .. } => act.tera,
        Choice::Move { .. } => !act.mega && !act.tera,
        _ => false,
    };
    let Some((mv, tgt)) = &act.mv else {
        // Mega'd (or tera'd) but never moved: any move with that mechanic.
        if act.mega || act.tera {
            let v: Vec<usize> = ch.iter().enumerate().filter(|(_, c)| !matches!(c, Choice::Move { .. }) && kind_ok(c)).map(|(i, _)| i).collect();
            return if v.is_empty() { None } else { Some(v) };
        }
        return None;
    };
    let mon = mon?;
    // Matching candidates, with the logged target checked or not. The engine
    // offers no ally targets for "normal" moves, so a move logged at the ally
    // keeps its move with any target.
    let pick = |check_target: bool| -> Vec<usize> {
        let mut v = Vec::new();
        for (i, c) in ch.iter().enumerate() {
            let (Choice::Move { move_slot, target, .. } | Choice::MegaEvolve { move_slot, target, .. } | Choice::Terastallize { move_slot, target, .. }) = *c else {
                continue;
            };
            if !kind_ok(c) {
                continue;
            }
            let id = if move_slot == vgc_engine_core::STRUGGLE_MOVE_SLOT {
                data::move_id::STRUGGLE
            } else {
                match mon.moves.get(move_slot as usize) {
                    Some(&id) if id != u16::MAX => id,
                    _ => continue,
                }
            };
            if data::MOVES[id as usize].slug != mv.as_str() && slug(data::MOVES[id as usize].name) != *mv {
                continue;
            }
            // Single-target candidate: the logged target position must match.
            if let (true, Some(t), Some((ts, tk))) = (check_target, target, tgt) {
                let tside = if t.side == SideRef::P1 { 0 } else { 1 };
                let single = tside != s || t.slot as usize != k;
                let logged_self = *ts == s && *tk == k;
                if single && !logged_self && (tside != *ts || t.slot as usize != *tk) {
                    continue;
                }
            }
            v.push(i);
        }
        v
    };
    let mut v = pick(true);
    if v.is_empty() {
        v = pick(false);
    }
    if v.is_empty() { None } else { Some(v) }
}

// ---------------------------------------------------------------------------

struct Row {
    cats: Vec<i16>,
    nums: Vec<f32>,
    turn: u16,
    hp: f32,
    alive: [u8; 2],
}

#[derive(Default)]
struct Counters {
    records: u64,
    skips: BTreeMap<&'static str, u64>,
    legal_sum: u64,
    label_sum: u64,
    slots: u64,
    slots_unconstrained: u64,
    truncated_slots: u64,
    label_hist: BTreeMap<u32, u64>,
}

struct Done {
    id: String,
    file: String,
    rating: Value,
    label: u8,
    rows: Vec<Row>,
    /// (local row, record bytes)
    pol: Vec<(u32, Vec<u8>)>,
    c: Counters,
    skip: Option<String>,
}

fn bit(m: &mut [u8], ia: usize, ib: usize) {
    let k = ia * MAXC + ib;
    m[k >> 3] |= 1 << (k & 7);
}

/// One `.pol` record for `side` at `b` (without `pos`), or the skip reason.
fn record(b: &Battle, side: SideRef, act: &[SlotAct; 2], c: &mut Counters) -> Result<Vec<u8>, &'static str> {
    let ch = slot_choices(b, side);
    let mut cands: [Vec<Cand>; 2] = [candidates(b, side, 0, &ch[0]), candidates(b, side, 1, &ch[1])];
    let mut flags = 0u8;
    let mut allow: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    for k in 0..2 {
        if cands[k].len() > MAXC {
            c.truncated_slots += 1;
            cands[k].truncate(MAXC);
        }
        let n = cands[k].len();
        if ch[k].len() == 1 {
            allow[k] = vec![0];
            continue;
        }
        c.slots += 1;
        match allowed(b, side, k, &ch[k], &act[k]) {
            Some(v) => {
                if v.iter().any(|&i| i >= MAXC) {
                    return Err("truncated label");
                }
                allow[k] = v;
            }
            None => {
                if debug() {
                    let mon = b.side(side).active_mon(k).map(|m| (data::SPECIES[m.species_id as usize].name, m.moves.iter().filter(|&&x| x != u16::MAX).map(|&x| data::MOVES[x as usize].slug).collect::<Vec<_>>()));
                    eprintln!("UNC t{} {:?} slot{} act={:?} mon={:?} ch={:?}", b.turn(), side, k, act[k], mon, ch[k]);
                }
                c.slots_unconstrained += 1;
                flags |= 1 << k;
                allow[k] = (0..n).collect();
            }
        }
    }
    if flags == 3 {
        return Err("both unconstrained");
    }
    let mut legal = vec![0u8; MAXC * MAXC / 8];
    let mut label = vec![0u8; MAXC * MAXC / 8];
    let (mut n_legal, mut n_label) = (0u32, 0u32);
    let mut seen = vec![false; MAXC * MAXC];
    for j in vgc_solver::joint_actions(b, side) {
        let Some((ia, ib)) = joint_index(&j, &ch[0], &ch[1]) else { continue };
        if ia >= MAXC || ib >= MAXC || seen[ia * MAXC + ib] {
            continue;
        }
        seen[ia * MAXC + ib] = true;
        bit(&mut legal, ia, ib);
        n_legal += 1;
        if allow[0].contains(&ia) && allow[1].contains(&ib) {
            bit(&mut label, ia, ib);
            n_label += 1;
        }
    }
    if n_label == 0 {
        return Err("empty label");
    }
    if n_label == n_legal {
        return Err("label = legal");
    }
    let mut r = Vec::with_capacity(POL_RECORD);
    r.extend(0u32.to_le_bytes());
    r.push(if side == SideRef::P1 { 0 } else { 1 });
    r.push(cands[0].len() as u8);
    r.push(cands[1].len() as u8);
    r.push(flags);
    for k in 0..2 {
        for i in 0..MAXC {
            let row: Cand = cands[k].get(i).copied().unwrap_or([-1; 5]);
            for x in row {
                r.extend(x.to_le_bytes());
            }
        }
    }
    r.extend(&legal);
    r.extend(&label);
    debug_assert_eq!(r.len(), POL_RECORD);
    c.records += 1;
    c.legal_sum += n_legal as u64;
    c.label_sum += n_label as u64;
    *c.label_hist.entry(n_label.min(10)).or_default() += 1;
    Ok(r)
}

fn run_one(file: &str, prior: &Prior) -> Done {
    let mut d = Done { id: String::new(), file: file.to_string(), rating: Value::Null, label: 0, rows: vec![], pol: vec![], c: Counters::default(), skip: None };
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
    let acts = turn_actions(&lines);
    let turns: Vec<u32> = lines.iter().filter_map(|l| l.strip_prefix("|turn|")).filter_map(|t| t.parse().ok()).collect();
    let mut cats = vec![0i32; N_CAT];
    for &n in &turns {
        let Some(act) = acts.get(&n) else { continue };
        let mut o = ReconOptions::new(n);
        o.stop = Stop::Move;
        o.lookahead = true;
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| reconstruct(&lines, &o, prior)));
        let Ok(Ok(rec)) = r else {
            *d.c.skips.entry("reconstruct").or_default() += 1;
            continue;
        };
        let b = rec.battle;
        if debug() {
            eprintln!("FILE {file} turn {n}");
        }
        let mut recs = Vec::new();
        for (s, side) in [SideRef::P1, SideRef::P2].into_iter().enumerate() {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut c = Counters::default();
                let r = record(&b, side, &act[s], &mut c);
                (r, c)
            })) {
                Ok((Ok(r), c)) => {
                    merge(&mut d.c, c);
                    recs.push(r);
                }
                Ok((Err(why), c)) => {
                    merge(&mut d.c, c);
                    *d.c.skips.entry(why).or_default() += 1;
                }
                Err(_) => *d.c.skips.entry("panic").or_default() += 1,
            }
        }
        if recs.is_empty() {
            continue;
        }
        let mut nums = vec![0f32; N_NUM];
        encode(&b, &mut cats, &mut nums);
        let row = d.rows.len() as u32;
        for r in recs {
            d.pol.push((row, r));
        }
        d.rows.push(Row {
            cats: cats.iter().map(|&c| c as i16).collect(),
            nums,
            turn: n as u16,
            hp: vgc_solver::hp_ratio_leaf(&b) as f32,
            alive: [
                b.p1.team.iter().filter(|m| m.is_alive()).count() as u8,
                b.p2.team.iter().filter(|m| m.is_alive()).count() as u8,
            ],
        });
    }
    d
}

fn merge(a: &mut Counters, b: Counters) {
    a.records += b.records;
    for (k, v) in b.skips {
        *a.skips.entry(k).or_default() += v;
    }
    a.legal_sum += b.legal_sum;
    a.label_sum += b.label_sum;
    a.slots += b.slots;
    a.slots_unconstrained += b.slots_unconstrained;
    a.truncated_slots += b.truncated_slots;
    for (k, v) in b.label_hist {
        *a.label_hist.entry(k).or_default() += v;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let threads: usize = get("--threads").and_then(|s| s.parse().ok()).unwrap_or(4);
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
                    dtx.send(run_one(&f, &prior)).unwrap();
                })
                .unwrap()
        })
        .collect();
    drop(dtx);
    let out2 = out.clone();
    let writer = std::thread::spawn(move || {
        let open = |ext: &str| std::io::BufWriter::with_capacity(1 << 22, std::fs::File::create(format!("{out2}.{ext}")).expect("create"));
        let (mut fc, mut fn_, mut fm, mut fr, mut fp) = (open("cats"), open("nums"), open("meta"), open("replays.jsonl"), open("pol"));
        let (mut n_rep, mut n_pos, mut n_skip) = (0u32, 0u64, BTreeMap::<String, u64>::new());
        let mut tot = Counters::default();
        let t0 = std::time::Instant::now();
        for d in drx {
            if let Some(s) = d.skip {
                *n_skip.entry(s.split(':').next().unwrap_or("").to_string()).or_default() += 1;
                continue;
            }
            merge(&mut tot, d.c);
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
                fm.write_all(&[0, d.label]).unwrap();
                fm.write_all(&r.hp.to_le_bytes()).unwrap();
                fm.write_all(&[r.alive[0], r.alive[1], 0, 0]).unwrap();
            }
            for (row, rec) in &d.pol {
                let pos = (n_pos + *row as u64) as u32;
                fp.write_all(&pos.to_le_bytes()).unwrap();
                fp.write_all(&rec[4..]).unwrap();
            }
            writeln!(fr, "{}", json!({"idx": n_rep, "id": d.id, "file": d.file, "rating": d.rating, "label": d.label, "positions": d.rows.len(), "records": d.pol.len()})).unwrap();
            n_rep += 1;
            n_pos += d.rows.len() as u64;
            if n_rep % 2000 == 0 {
                eprintln!("{n_rep} replays, {n_pos} positions, {} records, {:.0}s", tot.records, t0.elapsed().as_secs_f64());
            }
        }
        for f in [&mut fc, &mut fn_, &mut fm, &mut fr, &mut fp] {
            f.flush().unwrap();
        }
        let r = tot.records.max(1) as f64;
        eprintln!("done: {n_rep} replays, {n_pos} positions, {} records, {:.0}s", tot.records, t0.elapsed().as_secs_f64());
        eprintln!("replays skipped: {n_skip:?}");
        eprintln!("records skipped: {:?}", tot.skips);
        eprintln!(
            "mean legal joints {:.1}, mean label size {:.2}, label-size hist (10 = 10+) {:?}",
            tot.legal_sum as f64 / r,
            tot.label_sum as f64 / r,
            tot.label_hist
        );
        eprintln!(
            "slots with >1 choice: {}, unconstrained {} ({:.1}%), truncated slots {}",
            tot.slots,
            tot.slots_unconstrained,
            100.0 * tot.slots_unconstrained as f64 / tot.slots.max(1) as f64,
            tot.truncated_slots
        );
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
