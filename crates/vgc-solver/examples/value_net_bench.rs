//! Value-net encode / inference timing and Rust-vs-torch parity input.
//!
//!   value_net_bench [--model M.vnet] [--data PREFIX --n 20000 --logits-out F]
//!                   [--fixtures F.jsonl --limit 500]
//!
//! `--data`: the first N rows of a `value_net_dataset` split; times
//! `logit_encoded` per row and writes the logits (f32 LE) for comparison
//! with the torch model. `--fixtures`: Battle JSON lines; times `encode` and
//! the full `value` (encode + net) per battle. Single thread.
use std::io::{BufRead, Write};
use std::time::Instant;

use vgc_engine_core::Battle;
use vgc_solver::value_net::{encode, ValueNet, N_CAT, N_NUM};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let net = get("--model").map(|p| ValueNet::load(std::path::Path::new(&p)).expect("model"));
    if let Some(n) = &net {
        println!("model: {} params, meta {}", n.param_count(), n.meta);
    }
    if let Some(prefix) = get("--data") {
        let n: usize = get("--n").and_then(|s| s.parse().ok()).unwrap_or(20000);
        let cats_raw = std::fs::read(format!("{prefix}.cats")).expect("cats");
        let nums_raw = std::fs::read(format!("{prefix}.nums")).expect("nums");
        let rows = (cats_raw.len() / (2 * N_CAT)).min(n);
        let cats: Vec<i32> = cats_raw[..rows * 2 * N_CAT].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as i32).collect();
        let nums: Vec<f32> = nums_raw[..rows * 4 * N_NUM].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        if let Some(net) = &net {
            let mut s = net.new_scratch();
            let mut out = vec![0f32; rows];
            let t0 = Instant::now();
            for r in 0..rows {
                out[r] = net.logit_encoded(&cats[r * N_CAT..(r + 1) * N_CAT], &nums[r * N_NUM..(r + 1) * N_NUM], &mut s);
            }
            let us = t0.elapsed().as_secs_f64() * 1e6 / rows as f64;
            println!("{{\"what\":\"logit_encoded\",\"rows\":{rows},\"us_per_position\":{us:.3}}}");
            if let Some(p) = get("--logits-out") {
                let mut f = std::io::BufWriter::new(std::fs::File::create(p).unwrap());
                for x in out {
                    f.write_all(&x.to_le_bytes()).unwrap();
                }
            }
        }
    }
    if let Some(path) = get("--fixtures") {
        let limit: usize = get("--limit").and_then(|s| s.parse().ok()).unwrap_or(500);
        let mut battles = Vec::new();
        for line in std::io::BufReader::new(std::fs::File::open(&path).unwrap()).lines().take(limit) {
            let rec: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
            let mut b: Battle = serde_json::from_str(rec["battle"].as_str().unwrap()).unwrap();
            b.rehydrate_caches();
            battles.push(b);
        }
        let reps = (200_000 / battles.len().max(1)).max(1);
        let (mut cats, mut nums) = (vec![0i32; N_CAT], vec![0f32; N_NUM]);
        let t0 = Instant::now();
        let mut sink = 0f32;
        for _ in 0..reps {
            for b in &battles {
                encode(b, &mut cats, &mut nums);
                sink += nums[1];
            }
        }
        let us = t0.elapsed().as_secs_f64() * 1e6 / (reps * battles.len()) as f64;
        println!("{{\"what\":\"encode\",\"battles\":{},\"reps\":{reps},\"us_per_state\":{us:.3},\"sink\":{sink}}}", battles.len());
        let t0 = Instant::now();
        let mut sink = 0f64;
        for b in &battles {
            sink += vgc_solver::hp_ratio_leaf(b);
        }
        let us = t0.elapsed().as_secs_f64() * 1e6 / battles.len() as f64;
        println!("{{\"what\":\"hp_ratio_leaf\",\"us_per_state\":{us:.3},\"sink\":{sink}}}");
        if let Some(net) = &net {
            let mut s = net.new_scratch();
            let reps = (20_000 / battles.len().max(1)).max(1);
            let t0 = Instant::now();
            let mut sink = 0f64;
            for _ in 0..reps {
                for b in &battles {
                    sink += net.value(b, &mut s);
                }
            }
            let us = t0.elapsed().as_secs_f64() * 1e6 / (reps * battles.len()) as f64;
            println!("{{\"what\":\"value (encode+net)\",\"us_per_state\":{us:.3},\"sink\":{sink}}}");
        }
    }
}
