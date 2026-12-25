//! vgc-engine throughput benchmark.
//!
//! Runs N random battles to completion (random legal choices each turn, fixed
//! seed) and reports battles/sec, steps/sec, and per-step latency (ns). One
//! `step()` == one full turn (both sides choose), which is the unit compared
//! against pokemon-showdown's "turn" in `tools/perf/ps_bench.js`.
//!
//! A counting global allocator is installed so the bench can verify the claim
//! that `step()` is heap-free (AGENTS.md rule 4). It snapshots allocation
//! counts around each `step()` call and reports allocations attributable to the
//! hot loop separately from driver overhead. The driver enumerates actions via
//! `legal_choices_into` (a reused buffer), so it is heap-free too.
//!
//! Run (release is mandatory for meaningful numbers):
//!   cargo run --release -p vgc-engine-golden --example perf_bench -- --battles 500
//!
//! Args:
//!   --battles N     number of battles to run to completion (default 500)
//!   --seed S        base u64 seed (default 1)
//!   --format F      "doubles" (default) or "singles"
//!   --max-turns T   safety cap per battle (default 1000)
//!   --legal-pairs   pick slot 1's action from those that fit slot 0's: not the same
//!                   switch target, not a second Terastallization or Mega Evolution.
//!                   Off by default: each slot then picks alone, so some turns are ones
//!                   Showdown refuses, and CI and docs/perf compare on that workload
//!   --audit-pairs   after the timed run, replay the same games and count the turns
//!                   whose choices `Battle::check_choices_strict` refuses
//!   --json          emit a machine-readable VGCBENCH_JSON line on stdout

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use vgc_engine_core::{
    battle::{Battle, BattleConfig, StepResult},
    Choice, Format, Pokemon, Rng, SideRef, TeamBuilder,
};

// --- counting allocator: lets us prove step() is heap-free ----------------

static ALLOCS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

struct CountingAlloc;

// SAFETY: this is a thin pass-through to the System allocator; it only adds two
// relaxed atomic counters and forwards every call unchanged, preserving all of
// System's allocator invariants (alignment, size, pointer provenance).
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(l.size() as u64, Ordering::Relaxed);
        // SAFETY: forwarding the caller's valid Layout to System.
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: forwarding the caller's valid (ptr, Layout) pair to System.
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(new as u64, Ordering::Relaxed);
        // SAFETY: forwarding the caller's valid (ptr, Layout, new_size) to System.
        unsafe { System.realloc(p, l, new) }
    }
}

#[global_allocator]
static GA: CountingAlloc = CountingAlloc;

#[inline]
fn alloc_count() -> u64 {
    ALLOCS.load(Ordering::Relaxed)
}

#[path = "common/perf_teams.rs"]
mod perf_teams;
use perf_teams::{TEAM_A, TEAM_B};

struct Args {
    battles: u32,
    seed: u64,
    format: Format,
    max_turns: u32,
    legal_pairs: bool,
    audit_pairs: bool,
    json: bool,
}

fn parse_args() -> Args {
    let mut a = Args { battles: 500, seed: 1, format: Format::Doubles, max_turns: 1000, legal_pairs: false, audit_pairs: false, json: false };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--battles" => a.battles = it.next().unwrap().parse().unwrap(),
            "--seed" => a.seed = it.next().unwrap().parse().unwrap(),
            "--format" => {
                a.format = match it.next().unwrap().as_str() {
                    "singles" => Format::Singles,
                    _ => Format::Doubles,
                }
            }
            "--max-turns" => a.max_turns = it.next().unwrap().parse().unwrap(),
            "--legal-pairs" => a.legal_pairs = true,
            "--audit-pairs" => a.audit_pairs = true,
            "--json" => a.json = true,
            other => eprintln!("ignoring unknown arg: {other}"),
        }
    }
    a
}

/// Build a full set of random legal choices (one per active slot) for `side`,
/// using `picker` for selection. Returns the choices plus whether all slots
/// were forced to Pass (a signal the side can't act). Each slot picks alone unless
/// `legal_pairs` is set.
fn pick_side(
    battle: &Battle,
    side: SideRef,
    active: usize,
    picker: &mut Rng,
    buf: &mut Vec<Choice>,
    lc: &mut Vec<Choice>,
    legal_pairs: bool,
) {
    buf.clear();
    for slot in 0..active {
        // Allocation-free: fills the reused `lc` buffer instead of returning a
        // fresh Vec per slot (legal_choices_into clears + writes in place).
        battle.legal_choices_into(side, slot as u8, lc);
        if legal_pairs && slot > 0 {
            let first = buf[0];
            lc.retain(|&c| fits(first, c));
            if lc.is_empty() {
                // Both mons down and one left to send: slot 0 took it.
                buf.push(Choice::Pass { actor_slot: slot as u8 });
                continue;
            }
        }
        let idx = picker.range(lc.len() as u32) as usize;
        buf.push(lc[idx]);
    }
}

/// Whether Showdown takes `a` and `b` as one side's two choices, each being legal for
/// its own slot (sim/side.ts chooseSwitch, chooseMove).
fn fits(a: Choice, b: Choice) -> bool {
    match (a, b) {
        (Choice::Switch { team_index: x, .. }, Choice::Switch { team_index: y, .. }) => x != y,
        (Choice::Terastallize { .. }, Choice::Terastallize { .. }) => false,
        (Choice::MegaEvolve { .. }, Choice::MegaEvolve { .. }) => false,
        _ => true,
    }
}

/// Replays the timed run's games and counts what `Battle::check_choices_strict` refuses.
fn audit_pairs(args: &Args, team_a: &[Pokemon], team_b: &[Pokemon]) {
    let active = args.format.active_count();
    let (mut p1, mut p2, mut lc) = (Vec::new(), Vec::new(), Vec::new());
    let (mut steps, mut turns, mut bad_steps, mut bad_games) = (0u64, 0u64, 0u64, 0u64);
    let mut reasons = std::collections::BTreeMap::<String, u64>::new();
    for b in 0..args.battles {
        let seed = args.seed.wrapping_add((b as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut battle = Battle::new(BattleConfig { format: args.format, seed }, team_a.to_vec(), team_b.to_vec());
        let mut picker = Rng::new(seed ^ 0xA5A5_A5A5_5A5A_5A5A);
        let mut bad_game = false;
        for _ in 0..args.max_turns {
            let mut bad = false;
            for (side, buf) in [(SideRef::P1, &mut p1), (SideRef::P2, &mut p2)] {
                pick_side(&battle, side, active, &mut picker, buf, &mut lc, args.legal_pairs);
                if let Err(e) = battle.check_choices_strict(side, buf) {
                    let kind = e.trim_end_matches(|c: char| c.is_ascii_digit());
                    *reasons.entry(kind.to_string()).or_default() += 1;
                    bad = true;
                }
            }
            steps += 1;
            bad_steps += bad as u64;
            bad_game |= bad;
            let ended = matches!(battle.step(&p1, &p2), StepResult::Ended { .. });
            if ended {
                break;
            }
        }
        turns += battle.turn() as u64;
        bad_games += bad_game as u64;
    }
    eprintln!(
        "  refused choices: {bad_steps} of {steps} steps ({:.2}%), {bad_games} of {} battles ({:.1}%); {turns} turns",
        100.0 * bad_steps as f64 / steps as f64,
        args.battles,
        100.0 * bad_games as f64 / args.battles as f64
    );
    for (why, n) in reasons {
        eprintln!("    {n} x {why}");
    }
}

fn main() {
    let args = parse_args();

    let team_a = TeamBuilder::from_showdown_text(TEAM_A).expect("team A loads");
    let team_b = TeamBuilder::from_showdown_text(TEAM_B).expect("team B loads");
    let active = args.format.active_count();

    // Reusable choice buffers so the driver itself doesn't churn the heap each
    // turn. `lc_buf` is the per-slot legal-choice scratch filled by
    // legal_choices_into — reusing it makes action enumeration heap-free too.
    let mut p1_buf: Vec<Choice> = Vec::with_capacity(active);
    let mut p2_buf: Vec<Choice> = Vec::with_capacity(active);
    let mut lc_buf: Vec<Choice> = Vec::with_capacity(16);

    // --- warmup (let the CPU/branch predictors settle; not timed) ---------
    {
        let mut warm = Battle::new(
            BattleConfig { format: args.format, seed: args.seed },
            team_a.clone(),
            team_b.clone(),
        );
        let mut picker = Rng::new(args.seed ^ 0xDEAD_BEEF);
        for _ in 0..50 {
            pick_side(&warm, SideRef::P1, active, &mut picker, &mut p1_buf, &mut lc_buf, args.legal_pairs);
            pick_side(&warm, SideRef::P2, active, &mut picker, &mut p2_buf, &mut lc_buf, args.legal_pairs);
            if matches!(warm.step(&p1_buf, &p2_buf), StepResult::Ended { .. }) {
                break;
            }
        }
    }

    // --- timed run --------------------------------------------------------
    let mut total_steps: u64 = 0;
    let mut completed: u64 = 0;
    let mut capped: u64 = 0;
    let mut step_allocs: u64 = 0; // allocations charged to step() itself

    let t0 = Instant::now();
    for b in 0..args.battles {
        let seed = args.seed.wrapping_add((b as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let cfg = BattleConfig { format: args.format, seed };
        // `PS_RNG=1` (with `--features vgc-engine-core/ps-rng`) runs every
        // battle on Showdown's PRNG instead of SplitMix, for the ps-rng perf
        // comparison in docs/accuracy/ps-rng.md.
        #[cfg(feature = "ps-rng")]
        let mut battle = if std::env::var("PS_RNG").is_ok() {
            let s = format!("sodium,{:032x}", seed as u128);
            Battle::with_rng(cfg, Rng::ps(&s).unwrap(), team_a.clone(), team_b.clone())
        } else {
            Battle::new(cfg, team_a.clone(), team_b.clone())
        };
        #[cfg(not(feature = "ps-rng"))]
        let mut battle = Battle::new(cfg, team_a.clone(), team_b.clone());
        let mut picker = Rng::new(seed ^ 0xA5A5_A5A5_5A5A_5A5A);

        let mut turn = 0u32;
        loop {
            if turn >= args.max_turns {
                capped += 1;
                break;
            }
            pick_side(&battle, SideRef::P1, active, &mut picker, &mut p1_buf, &mut lc_buf, args.legal_pairs);
            pick_side(&battle, SideRef::P2, active, &mut picker, &mut p2_buf, &mut lc_buf, args.legal_pairs);

            // Isolate allocations attributable to the hot loop. The action
            // enumeration above is now heap-free (legal_choices_into into a
            // reused buffer); anything between these two snapshots is step()'s
            // own heap traffic.
            let a_before = alloc_count();
            let res = battle.step(&p1_buf, &p2_buf);
            step_allocs += alloc_count() - a_before;

            total_steps += 1;
            turn += 1;
            if matches!(res, StepResult::Ended { .. }) {
                completed += 1;
                break;
            }
        }
    }
    let elapsed = t0.elapsed();

    let secs = elapsed.as_secs_f64();
    let battles_per_sec = args.battles as f64 / secs;
    let steps_per_sec = total_steps as f64 / secs;
    let ns_per_step = elapsed.as_nanos() as f64 / total_steps as f64;
    let avg_turns = total_steps as f64 / args.battles as f64;

    eprintln!(
        "vgc-engine ({}): {} battles, {} steps in {:.3}s",
        match args.format { Format::Doubles => "doubles", Format::Singles => "singles" },
        args.battles, total_steps, secs
    );
    eprintln!(
        "  {:.1} battles/s | {:.0} steps/s | {:.0} ns/step | avg {:.1} turns/battle",
        battles_per_sec, steps_per_sec, ns_per_step, avg_turns
    );
    let allocs_per_step = step_allocs as f64 / total_steps as f64;
    eprintln!(
        "  completed: {completed}, hit max-turns cap: {capped} | step() allocations: {step_allocs} \
         (={allocs_per_step:.3}/step)"
    );
    if allocs_per_step > 0.01 {
        eprintln!(
            "  NOTE: step() is NOT heap-free — ~{allocs_per_step:.2} alloc/step. Source: \
             order::action_order builds a Vec<ScheduledAction> per turn (order.rs). \
             AGENTS.md rule 4 (\"no allocations in the hot loop\") is not currently met."
        );
    }

    if args.audit_pairs {
        audit_pairs(&args, &team_a, &team_b);
    }

    if args.json {
        println!(
            "VGCBENCH_JSON {{\"engine\":\"vgc-engine\",\"format\":\"{}\",\"battles\":{},\
\"total_steps\":{},\"avg_turns_per_battle\":{:.4},\"elapsed_s\":{:.6},\
\"battles_per_sec\":{:.4},\"steps_per_sec\":{:.4},\"ns_per_step\":{:.4},\
\"step_allocs_total\":{},\"completed\":{},\"capped\":{}}}",
            match args.format { Format::Doubles => "doubles", Format::Singles => "singles" },
            args.battles, total_steps, avg_turns, secs,
            battles_per_sec, steps_per_sec, ns_per_step, step_allocs, completed, capped
        );
    }
}
