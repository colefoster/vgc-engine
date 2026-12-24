//! Speed, allocations and state size of the event core next to the current engine's, on the same two teams (gen 8 sets
//! that gen 9 also has), without a log. Both sides choose uniformly from every legal move, target and switch.
//!
//!   cargo run --release -p vgc-engine-event --example bench -- [--battles 2000] [--singles] [--gen 8] [--only event|current] [--ps]
//!
//! `--ps`: the current engine draws random numbers in Showdown's order, as this core always does (its slower mode).
//! On a busy machine compare instructions: `/usr/bin/time -l` on macOS, with `--only`.
//!
//! A turn is one full turn, what `perf_bench` calls a step. The current engine picks forced switches itself; here each
//! is a request of its own, counted in the turn. Choosing is timed too, as in `perf_bench`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use vgc_engine_core::battle::{Battle as Current, BattleConfig, StepResult};
use vgc_engine_core::ps_teams::{normalize_set, to_id, unpack};
use vgc_engine_core::{Choice, Format, Rng, SideRef, TeamBuilder};
use vgc_engine_event::battle::Battle;
use vgc_engine_event::dex::Dex;
use vgc_engine_event::state::{Extra, MoveReq, Req, SW_NO};
use vgc_engine_event::team;

static ALLOCS: AtomicU64 = AtomicU64::new(0);
struct Counting;
// SAFETY: every call is forwarded unchanged to the system allocator; only a counter is added.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the caller's layout, as given.
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: the caller's pointer and layout, as given.
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static A: Counting = Counting;

const TEAM_A: &str = "Incineroar||SitrusBerry|Intimidate|FakeOut,FlareBlitz,DarkestLariat,WillOWisp|Jolly|244,4,4,,4,252||||50|]Rillaboom||AssaultVest|GrassySurge|FakeOut,WoodHammer,Uturn,HighHorsepower|Adamant|252,252,,,4,||||50|]Amoonguss||SitrusBerry|Regenerator|Spore,GigaDrain,SludgeBomb,Protect|Bold|244,,156,,100,||||50|]Garchomp||BabiriBerry|RoughSkin|Earthquake,DragonClaw,StoneEdge,Protect|Jolly|,252,,,4,252||||50|]Volcarona||ChartiBerry|FlameBody|HeatWave,BugBuzz,QuiverDance,Protect|Timid|4,,,252,,252||||50|]Hatterene||ColburBerry|MagicBounce|DazzlingGleam,Psychic,TrickRoom,CalmMind|Modest|244,,4,252,4,4||||50|";
const TEAM_B: &str = "Lucario||ChopleBerry|InnerFocus|MeteorMash,CloseCombat,ExtremeSpeed,Protect|Jolly|4,252,,,,252||||50|]Gyarados||LumBerry|MoldBreaker|Waterfall,DragonDance,Taunt,Protect|Jolly|4,252,,,,252||||50|]Tornadus||CobaBerry|Prankster|HeatWave,AirSlash,Protect,Taunt|Timid|252,,,4,,252||||50|]Tyranitar||Leftovers|SandStream|Crunch,IcePunch,Protect,RockSlide|Careful|252,4,,,252,||||50|]Dragapult||ChoiceSpecs|ClearBody|ShadowBall,DracoMeteor,Uturn,Flamethrower|Timid|4,,,252,,252||||50|]Zapdos||SitrusBerry|Pressure|Thunderbolt,Hurricane,Roost,Protect|Calm|252,,100,,156,||||50|";

fn pick(b: &mut Battle, s: u8, r: &mut Rng) {
    let si = s as usize;
    match b.sides[si].req {
        Req::None => {}
        Req::TeamPreview => b.choose_team(s, "").expect("the team as it is"),
        Req::Switch => {
            for i in 0..b.per_half as usize {
                let p = b.sides[si].active[i];
                if b.p(p).switch_flag != SW_NO && !switch(b, s, r) {
                    b.choose_pass(s).expect("nobody is left");
                }
            }
        }
        Req::Move => {
            for i in 0..b.per_half as usize {
                let p = b.sides[si].active[i];
                if b.p(p).fainted {
                    continue;
                }
                // (move, target), or a move of 9: a switch.
                let mut l = [(0u8, 0i8); 40];
                let mut n = 0;
                let q = b.sides[si].move_req[i];
                for (k, m) in q.list().iter().enumerate().filter(|m| !m.1.disabled) {
                    match m.tg.filter(|t| !q.locked && b.per_half > 1 && t.choosable()) {
                        None => {
                            l[n] = (k as u8, 0);
                            n += 1;
                        }
                        Some(t) => {
                            for loc in [-2, -1, 1, 2] {
                                if b.valid_target_loc(loc, p, t) {
                                    l[n] = (k as u8, loc);
                                    n += 1;
                                }
                            }
                        }
                    }
                }
                if !q.trapped {
                    for slot in b.per_half..b.sides[si].n_pokemon {
                        if !b.p(b.sides[si].order[slot as usize]).fainted {
                            l[n] = (9, 0);
                            n += 1;
                        }
                    }
                }
                let (k, loc) = l[r.range(n as u32) as usize];
                if k == 9 && switch(b, s, r) {
                    continue;
                }
                let k = if k == 9 { 0 } else { k as usize };
                let first = |q: &MoveReq| q.list().iter().position(|m| !m.disabled);
                let f = move |q: &MoveReq| if q.list().get(k).is_some_and(|m| !m.disabled) { Some(k) } else { first(q) }.map(|k| (k, Extra::None, false));
                if b.choose_move(s, Some(&f), loc, Extra::None).is_err() {
                    b.choose_move(s, None, 0, Extra::None).expect("a legal move");
                }
            }
        }
    }
}
/// A random Pokemon that can still come in.
fn switch(b: &mut Battle, s: u8, r: &mut Rng) -> bool {
    let (from, n) = (b.per_half as usize, b.sides[s as usize].n_pokemon as usize);
    let at = r.range((n - from) as u32) as usize;
    (0..n - from).any(|i| {
        let slot = from + (at + i) % (n - from);
        let side = &b.sides[s as usize];
        !b.p(side.order[slot]).fainted && side.choice.switch_ins >> slot & 1 == 0 && b.choose_switch(s, slot).is_ok()
    })
}

fn report(what: &str, battles: usize, t0: Instant, turns: u64, allocs: u64) -> f64 {
    let ns = t0.elapsed().as_nanos() as f64 / turns as f64;
    println!("{what}: {battles} games, {turns} turns, {ns:.0} ns/turn, {allocs} allocations in a turn");
    ns
}
fn event(gen_: &str, doubles: bool, battles: usize) -> f64 {
    let id = format!("gen{gen_}{}", if doubles { "doublesubers@@@!Species Clause,!Nickname Clause,!OHKO Clause,!Evasion Moves Clause" } else { "anythinggoes" });
    let (dex, format) = Dex::format(&id).expect("a format");
    let team = |t: &str| {
        let mut l = unpack(t).expect("a team");
        l.iter_mut().for_each(|s| normalize_set(s).expect("a set"));
        l
    };
    let (x, y) = (team(TEAM_A), team(TEAM_B));
    // Built first, so the timed part is play only.
    let games: Vec<Battle> = (0..battles.min(200)).map(|i| team::battle(dex, format, &format!("sodium,{i:032x}"), [&x, &y], None).expect("a battle")).collect();
    let (mut turns, mut stepped) = (0u64, 0u64);
    let mut r = Rng::new(1);
    let t0 = Instant::now();
    for i in 0..battles {
        let mut b = games[i % games.len()].clone();
        b.start();
        while !b.ended && b.turn < 1000 {
            pick(&mut b, 0, &mut r);
            pick(&mut b, 1, &mut r);
            assert!(b.all_choices_done(), "both sides chose");
            let a = ALLOCS.load(Ordering::Relaxed);
            b.commit_choices().expect("all ported");
            stepped += ALLOCS.load(Ordering::Relaxed) - a;
        }
        turns += b.turn as u64;
    }
    report(&format!("event core, gen {gen_}, Battle {} bytes", std::mem::size_of::<Battle>()), battles, t0, turns, stepped)
}
fn current(doubles: bool, battles: usize, ps: bool) -> f64 {
    let team = |t: &str| {
        let sets: Vec<String> = unpack(t)
            .expect("a team")
            .iter()
            .map(|s| {
                let id = |k: &str| to_id(s.str_of(k));
                let moves = s.get("moves").map(|m| m.stringify().to_lowercase()).unwrap_or_default();
                let evs = s.get("evs").map(|e| e.stringify()).unwrap_or_default();
                format!(r#"{{"species":"{}","level":50,"ability":"{}","item":"{}","nature":"{}","moves":{},"evs":{evs}}}"#, id("species"), id("ability"), id("item"), id("nature"), moves.replace([' ', '-'], ""))
            })
            .collect();
        TeamBuilder::from_json(&format!("[{}]", sets.join(","))).expect("a team")
    };
    let (x, y) = (team(TEAM_A), team(TEAM_B));
    let format = if doubles { Format::Doubles } else { Format::Singles };
    let n = format.active_count();
    let (mut turns, mut stepped) = (0u64, 0u64);
    let mut bufs = [Vec::with_capacity(2), Vec::with_capacity(2)];
    let mut legal: Vec<Choice> = Vec::with_capacity(64);
    let mut r = Rng::new(1);
    let t0 = Instant::now();
    for i in 0..battles {
        let mut b = Current::with_rng(BattleConfig { format, seed: i as u64 }, if ps { Rng::ps(&format!("sodium,{i:032x}")).expect("a seed") } else { Rng::new(i as u64) }, x.clone(), y.clone());
        for _ in 0..1000 {
            for (side, buf) in [SideRef::P1, SideRef::P2].into_iter().zip(&mut bufs) {
                buf.clear();
                for slot in 0..n {
                    b.legal_choices_into(side, slot as u8, &mut legal);
                    buf.push(legal[r.range(legal.len() as u32) as usize]);
                }
            }
            let a = ALLOCS.load(Ordering::Relaxed);
            let res = b.step(&bufs[0], &bufs[1]);
            stepped += ALLOCS.load(Ordering::Relaxed) - a;
            turns += 1;
            if matches!(res, StepResult::Ended { .. }) {
                break;
            }
        }
    }
    report("current engine, gen 9", battles, t0, turns, stepped)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |k: &str, d: &str| args.iter().position(|a| a == k).map_or(d.to_string(), |i| args[i + 1].clone());
    let battles: usize = arg("--battles", "2000").parse().expect("a number");
    let doubles = !args.iter().any(|a| a == "--singles");
    let only = arg("--only", "");
    let new = (only != "current").then(|| event(&arg("--gen", "8"), doubles, battles));
    let old = (only != "event").then(|| current(doubles, battles, args.iter().any(|a| a == "--ps")));
    if let (Some(a), Some(b)) = (new, old) {
        println!("{:.2} times the current engine's time", a / b);
    }
}
