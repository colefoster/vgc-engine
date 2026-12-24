//! Output-identity check for performance work: plays seeded random battles and
//! prints one digest per battle covering the full serialized `Battle` state and
//! the `StepResult` after every `step()`, plus the protocol log for logged runs.
//! Run the same command on two builds and `diff` the outputs: any line that
//! differs names the first battle whose play changed.
//!
//!   cargo run --release -p vgc-engine-golden --example step_digest -- --battles 2000 > a.txt
//!
//! Workloads (each battle gets its own line, `<workload> <index> <digest>`):
//!   bench    perf_bench's two fixed teams, doubles, perf_bench's seeds
//!   rand-d   random legal Reg M-B teams (vgc_engine_golden::fuzz), doubles
//!   rand-s   the same, singles
//!   all-d    random teams from the full dex, doubles
//!   log-d    rand-d teams with the protocol log on (digests the log text too)
//!   md-d     random legal Reg M-B teams under Reg M-D rules, with Megas
//!   std-d    full-dex teams with random Tera types under standard gen 9 rules
//!   md-log, std-log   the same two with the protocol log on
//! `rand-d` and `rand-s` play Champions teams by standard rules; md-d is the
//! Champions check.
//! The last line is a digest over every battle.

use vgc_engine_core::{
    battle::{Battle, BattleConfig, StepResult},
    protocol::{ProtocolOptions, ProtocolView},
    Choice, Format, Pokemon, Rng, SideRef,
};
use vgc_engine_golden::fuzz::{self, LearnsetCache};

#[path = "common/perf_teams.rs"]
mod teams;

struct Fnv(u64);
impl Fnv {
    fn new() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn eat(&mut self, b: &[u8]) {
        for &x in b {
            self.0 ^= x as u64;
            self.0 = self.0.wrapping_mul(0x100_0000_01b3);
        }
    }
}

fn play(mut battle: Battle, seed: u64, format: Format, logged: bool) -> u64 {
    let active = format.active_count();
    let mut picker = Rng::new(seed ^ 0xA5A5_A5A5_5A5A_5A5A);
    let mut h = Fnv::new();
    let (mut p1, mut p2): (Vec<Choice>, Vec<Choice>) = (Vec::new(), Vec::new());
    for _ in 0..1000 {
        fuzz::pick_side_choices(&battle, SideRef::P1, active, &mut picker, &mut p1);
        fuzz::pick_side_choices(&battle, SideRef::P2, active, &mut picker, &mut p2);
        let res = battle.step(&p1, &p2);
        h.eat(format!("{res:?}").as_bytes());
        h.eat(&serde_json::to_vec(&battle).expect("battle serializes"));
        if matches!(res, StepResult::Ended { .. }) {
            break;
        }
    }
    if logged {
        for line in battle.protocol_view(ProtocolView::Omniscient).unwrap_or_default() {
            h.eat(line.as_bytes());
            h.eat(b"\n");
        }
    }
    h.0
}

fn main() {
    let mut battles = 1000u32;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        if a == "--battles" {
            battles = it.next().unwrap().parse().unwrap();
        }
    }
    let team_a = vgc_engine_core::TeamBuilder::from_showdown_text(teams::TEAM_A).expect("team A");
    let team_b = vgc_engine_core::TeamBuilder::from_showdown_text(teams::TEAM_B).expect("team B");
    let mut cache = LearnsetCache::new();
    let mut total = Fnv::new();
    let mut emit = |name: &str, i: u32, d: u64| {
        println!("{name} {i} {d:016x}");
        total.eat(&d.to_le_bytes());
    };
    let rand_teams = |cache: &mut LearnsetCache, seed: u64, champions: bool| -> (Vec<Pokemon>, Vec<Pokemon>) {
        let (_, a) = fuzz::random_team(seed.wrapping_mul(2), champions, cache);
        let (_, b) = fuzz::random_team(seed.wrapping_mul(2).wrapping_add(1), champions, cache);
        (a, b)
    };
    for i in 0..battles {
        let seed = 1u64.wrapping_add((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let cfg = BattleConfig { format: Format::Doubles, seed };
        emit("bench", i, play(Battle::new(cfg, team_a.clone(), team_b.clone()), seed, Format::Doubles, false));
    }
    for (name, format, champions) in
        [("rand-d", Format::Doubles, true), ("rand-s", Format::Singles, true), ("all-d", Format::Doubles, false)]
    {
        for i in 0..battles {
            let seed = 7_000_000 + i as u64;
            let (a, b) = rand_teams(&mut cache, seed, champions);
            let cfg = BattleConfig { format, seed };
            emit(name, i, play(Battle::new(cfg, a, b), seed, format, false));
        }
    }
    for i in 0..battles / 4 {
        let seed = 7_000_000 + i as u64;
        let (a, b) = rand_teams(&mut cache, seed, true);
        let cfg = BattleConfig { format: Format::Doubles, seed };
        let opts = ProtocolOptions { timestamp: Some(0), ..ProtocolOptions::default() };
        let battle = Battle::with_protocol(cfg, Rng::new(seed), a, b, &opts, "gen9championsvgc2026regmb", None);
        emit("log-d", i, play(battle, seed, Format::Doubles, true));
    }
    for (name, champions, id) in [("md", true, "gen9championsvgc2026regmd"), ("std", false, "gen9vgc2025regi")] {
        for i in 0..battles {
            let seed = 9_000_000 + i as u64;
            let (mut a, mut b) = rand_teams(&mut cache, seed, champions);
            if !champions {
                let mut tera = Rng::new(seed ^ 0x7E4A);
                for m in a.iter_mut().chain(b.iter_mut()) {
                    m.tera_type = tera.range(18) as u8;
                }
            }
            let cfg = BattleConfig { format: Format::Doubles, seed };
            let mut battle = Battle::new(cfg.clone(), a.clone(), b.clone());
            battle.set_format_id(id);
            emit(&format!("{name}-d"), i, play(battle, seed, Format::Doubles, false));
            if i % 4 == 0 {
                let opts = ProtocolOptions { timestamp: Some(0), ..ProtocolOptions::default() };
                let battle = Battle::with_protocol(cfg, Rng::new(seed), a, b, &opts, id, None);
                emit(&format!("{name}-log"), i, play(battle, seed, Format::Doubles, true));
            }
        }
    }
    println!("TOTAL {:016x}", total.0);
}
