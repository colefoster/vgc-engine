//! Rust policy-head scores on the records of a `policy_net_dataset` split,
//! for a parity check against torch (`tools/value-net/pnet.py`).
//!
//!   policy_net_parity --vnet model.vnet --pnet model.pnet --data data/test [--out scores.f32] [--limit N]
//!
//! For every `.pol` record (in order) the position is rebuilt from its
//! replay as the dataset built it (`.meta` replay index + turn,
//! `.replays.jsonl` file, `reconstruct` at the move stop with lookahead).
//! Writes 64 f32 per record to `--out` (default `<data>.rs_scores`): slot
//! a's candidate scores then slot b's, 32 each, 0 past `na` / `nb`. Also
//! counts records whose rebuilt candidates or trunk features differ from
//! the files (they should not).
use std::collections::HashMap;
use std::io::Write;
use std::sync::Arc;

use vgc_engine_core::SideRef;
use vgc_engine_replay::position::{reconstruct, split_lines, ReconOptions, Stop};
use vgc_engine_replay::prior::Prior;
use vgc_solver::policy_net::{PolicyNet, MAXC, POL_RECORD};
use vgc_solver::value_net::{encode, N_CAT, N_NUM};
use vgc_solver::ValueNet;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let data = get("--data").expect("--data PREFIX");
    let vnet = Arc::new(ValueNet::load(std::path::Path::new(&get("--vnet").expect("--vnet"))).expect("vnet"));
    let net = PolicyNet::load(std::path::Path::new(&get("--pnet").expect("--pnet")), vnet).expect("pnet");
    let out = get("--out").unwrap_or_else(|| format!("{data}.rs_scores"));
    let limit: usize = get("--limit").and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
    let prior = Prior::load(&get("--prior").unwrap_or_else(|| "default".into())).expect("prior");

    let pol = std::fs::read(format!("{data}.pol")).expect("pol");
    let meta = std::fs::read(format!("{data}.meta")).expect("meta");
    let cats_f = std::fs::read(format!("{data}.cats")).expect("cats");
    let nums_f = std::fs::read(format!("{data}.nums")).expect("nums");
    let files: HashMap<u32, String> = std::fs::read_to_string(format!("{data}.replays.jsonl"))
        .expect("replays.jsonl")
        .lines()
        .map(|l| {
            let v: serde_json::Value = serde_json::from_str(l).unwrap();
            (v["idx"].as_u64().unwrap() as u32, v["file"].as_str().unwrap().to_string())
        })
        .collect();
    let n = (pol.len() / POL_RECORD).min(limit);
    let mut w = std::io::BufWriter::new(std::fs::File::create(&out).expect("out"));
    let mut lines_cache: (u32, Vec<String>) = (u32::MAX, Vec::new());
    let mut battle_cache: Option<(u32, vgc_engine_core::Battle)> = None;
    let (mut cand_diff, mut feat_diff, mut failed) = (0u64, 0u64, 0u64);
    let mut s = net.new_scratch();
    let t0 = std::time::Instant::now();
    for r in 0..n {
        let rec = &pol[r * POL_RECORD..(r + 1) * POL_RECORD];
        let pos = u32::from_le_bytes(rec[0..4].try_into().unwrap());
        let side = if rec[4] == 0 { SideRef::P1 } else { SideRef::P2 };
        let (na, nb) = (rec[5] as usize, rec[6] as usize);
        let m = &meta[pos as usize * 16..pos as usize * 16 + 16];
        let rep = u32::from_le_bytes(m[0..4].try_into().unwrap());
        let turn = u16::from_le_bytes(m[4..6].try_into().unwrap()) as u32;
        if battle_cache.as_ref().map(|c| c.0) != Some(pos) {
            if lines_cache.0 != rep {
                let text = std::fs::read_to_string(&files[&rep]).expect("replay");
                let v: serde_json::Value = serde_json::from_str(&text).unwrap();
                lines_cache = (rep, split_lines(v["log"].as_str().unwrap()));
            }
            let mut o = ReconOptions::new(turn);
            o.stop = Stop::Move;
            o.lookahead = true;
            battle_cache = reconstruct(&lines_cache.1, &o, &prior).ok().map(|x| (pos, x.battle));
            if let Some((_, b)) = &battle_cache {
                let (mut c, mut x) = (vec![0i32; N_CAT], vec![0f32; N_NUM]);
                encode(b, &mut c, &mut x);
                let fc = &cats_f[pos as usize * N_CAT * 2..(pos as usize + 1) * N_CAT * 2];
                let fx = &nums_f[pos as usize * N_NUM * 4..(pos as usize + 1) * N_NUM * 4];
                let same = c.iter().enumerate().all(|(i, &v)| i16::from_le_bytes([fc[2 * i], fc[2 * i + 1]]) as i32 == v)
                    && x.iter().enumerate().all(|(i, &v)| f32::from_le_bytes(fx[4 * i..4 * i + 4].try_into().unwrap()).to_bits() == v.to_bits());
                feat_diff += !same as u64;
            }
        }
        let mut row = [0f32; 2 * MAXC];
        match &battle_cache {
            None => failed += 1,
            Some((_, b)) => {
                let sc = net.side_scores(b, side, &mut s);
                for (k, (_, cands, scores)) in sc.iter().enumerate() {
                    let nk = if k == 0 { na } else { nb };
                    let off = 8 + k * MAXC * 10;
                    let file_cands: Vec<[i16; 5]> = (0..nk)
                        .map(|i| std::array::from_fn(|f| i16::from_le_bytes([rec[off + i * 10 + 2 * f], rec[off + i * 10 + 2 * f + 1]])))
                        .collect();
                    if cands.len().min(MAXC) != nk || cands[..nk] != file_cands[..] {
                        cand_diff += 1;
                    }
                    for (i, &v) in scores.iter().take(nk).enumerate() {
                        row[k * MAXC + i] = v;
                    }
                }
            }
        }
        for v in row {
            w.write_all(&v.to_le_bytes()).unwrap();
        }
    }
    w.flush().unwrap();
    eprintln!(
        "{n} records -> {out} in {:.1}s; slot candidate mismatches {cand_diff}, positions with feature mismatches {feat_diff}, rebuild failures {failed}",
        t0.elapsed().as_secs_f64()
    );
}
