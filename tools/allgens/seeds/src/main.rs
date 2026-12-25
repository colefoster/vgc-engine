//! Games on stdin: one write a line, an empty line after each game. For every write one line on stdout: the generator's
//! state as Showdown's `getSeed()` gives it, `-` before the battle has begun, `~` where the core cannot tell, or `!` and an
//! error, which ends that game.

use std::io::{BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use vgc_engine_core::ps_json::Json;
use vgc_engine_core::ps_stream::{self, StreamOptions};
use vgc_engine_core::{Rng, SyncKind};
use vgc_engine_event::{dex::Dex, stream};

enum Core {
    Event(stream::BattleStream),
    Engine(ps_stream::BattleStream),
}

/// The event core keeps its generator to itself, but prints it: `Prng { b: Sodium([1, 2, ...]) }` or `Gen5(1)`.
fn printed(text: &str) -> Option<String> {
    let inner = |name: &str| Some(text.split_once(name)?.1.split([')', ']']).next()?.trim_start_matches('[').to_string());
    if let Some(bytes) = inner("Sodium(") {
        let hex: Vec<String> = bytes.split(',').map(|b| b.trim().parse::<u8>().map(|b| format!("{b:02x}"))).collect::<Result<_, _>>().ok()?;
        return (hex.len() == 32).then(|| format!("sodium,{}", hex.concat()));
    }
    let s: u64 = inner("Gen5(")?.parse().ok()?;
    Some([48, 32, 16, 0].map(|n| ((s >> n) as u16).to_string()).join(","))
}

impl Core {
    /// `vgc sim` picks the core in the same way (vgc-engine-event, run_simulate_battle).
    fn new(start: &str) -> Core {
        let ours = start.strip_prefix(">start ").and_then(|j| Json::parse(j).ok()).is_some_and(|j| Dex::gen_of(j.str_of("formatid")).is_some());
        if ours { Core::Event(stream::BattleStream::new(StreamOptions::default())) } else { Core::Engine(ps_stream::BattleStream::new(StreamOptions::default())) }
    }
    fn write(&mut self, line: &str) -> Result<String, String> {
        let seed = match self {
            Core::Event(s) => {
                s.write(line)?;
                s.drain();
                s.battle().map(|b| printed(&format!("{:?}", b.prng)).ok_or("its generator prints in another way"))
            }
            Core::Engine(s) => {
                s.write(line)?;
                s.drain();
                // At team preview and at a switch request within a turn this core shows the state before the turn, which it
                // plays again from its start once the answer is there.
                s.session().map(|x| match (x.battle().rng(), x.stop_kind()) {
                    (_, SyncKind::TeamPreview | SyncKind::MidTurn(_)) if !x.is_ended() => Ok("~".to_string()),
                    (Rng::Ps(p), _) => Ok(p.seed_string()),
                    _ => Err("not Showdown's generator"),
                })
            }
        };
        Ok(seed.transpose()?.unwrap_or_else(|| "-".to_string()))
    }
}

fn main() {
    let out = std::io::stdout();
    let mut out = std::io::BufWriter::new(out.lock());
    let mut core: Option<Core> = None;
    let mut broken = false;
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("stdin");
        if line.is_empty() {
            core = None;
            broken = false;
            out.flush().expect("stdout");
            continue;
        }
        if broken {
            writeln!(out, "!").expect("stdout");
            continue;
        }
        let answer = catch_unwind(AssertUnwindSafe(|| core.get_or_insert_with(|| Core::new(&line)).write(&line))).unwrap_or_else(|_| Err("it panicked".to_string()));
        broken = answer.is_err();
        writeln!(out, "{}", answer.unwrap_or_else(|e| format!("!{}", e.replace('\n', " ")))).expect("stdout");
    }
}
