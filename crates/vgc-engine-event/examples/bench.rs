//! Speed, allocations and state size of the event core on random games of the prototype's pool, no log.
//!
//!   cargo run --release -p vgc-engine-event --example bench -- [--battles 500] [--format gen4ubers] [--sodium]
//!
//! A turn is one full turn, the unit `perf_bench` calls a step (there a forced switch is chosen by the
//! engine; here it is a request of its own, counted in the turn). Choosing is timed too, as in `perf_bench`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use vgc_engine_core::ps_json::Json;
use vgc_engine_event::battle::Battle;
use vgc_engine_event::dex::Dex;
use vgc_engine_event::pokemon::NATURES;
use vgc_engine_event::state::{MoveReq, Req};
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

const SPECIES: &str = "Tyranitar,Garchomp,Metagross,Gengar,Starmie,Skarmory,Blissey,Swampert,Breloom,Infernape,Jolteon,Vaporeon,Gyarados,Heatran,Bronzong,Machamp,Weavile,Togekiss,Hippowdon,Clefable";
const MOVES: &str = "earthquake,stoneedge,crunch,pursuit,outrage,dragonclaw,meteormash,explosion,shadowball,hypnosis,surf,thunderbolt,icebeam,spikes,stealthrock,whirlwind,roost,softboiled,seismictoss,toxic,thunderwave,willowisp,spore,focuspunch,substitute,closecombat,fakeout,uturn,batonpass,wish,protect,dragondance,swordsdance,waterfall,hydropump,fireblast,lavaplume,gyroball,trickroom,dynamicpunch,encore,taunt,iceshard,airslash,rest,sleeptalk,knockoff,leechseed,reflect,raindance";
const ITEMS: &str = "leftovers,lifeorb,choiceband,choicescarf,choicespecs,lumberry,sitrusberry,focussash,expertbelt,blacksludge,custapberry,shucaberry,flameorb,toxicorb,damprock";

struct Rnd(u64);
impl Rnd {
    fn n(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (((z ^ (z >> 31)) >> 32) as usize * n) >> 32
    }
    fn sample<'a>(&mut self, k: usize, all: &'a str) -> Vec<&'a str> {
        let mut v: Vec<&str> = all.split(',').collect();
        (0..k).map(|_| v.swap_remove(self.n(v.len()))).collect()
    }
}

fn team(r: &mut Rnd, dex: &Dex) -> Vec<Json> {
    let s = |x: &str| Json::Str(x.to_string());
    r.sample(6, SPECIES)
        .into_iter()
        .map(|name| {
            let sp = dex.species.iter().find(|x| x.eff.name == name).expect("species");
            let ab: Vec<u16> = sp.abilities[..2].iter().copied().filter(|&a| a != 0).collect();
            let mut o = Json::obj();
            o.set("name", s(name));
            o.set("species", s(name));
            o.set("item", s(r.sample(1, ITEMS)[0]));
            o.set("ability", s(vgc_engine_event::ids::ab::NAMES[ab[r.n(ab.len())] as usize]));
            o.set("moves", Json::Arr(r.sample(4, MOVES).into_iter().map(s).collect()));
            o.set("nature", s(NATURES[r.n(25)]));
            let mut ev = [0u32; 6];
            for _ in 0..127 {
                let i = r.n(6);
                if ev[i] < 252 {
                    ev[i] += 4;
                }
            }
            for (key, vals) in [("evs", ev), ("ivs", [31; 6])] {
                let mut t = Json::obj();
                ["hp", "atk", "def", "spa", "spd", "spe"].iter().zip(vals).for_each(|(k, v)| t.set(k, Json::Num(v as f64)));
                o.set(key, t);
            }
            o.set("level", Json::Num(100.0));
            o
        })
        .collect()
}

fn pick(b: &mut Battle, s: u8, r: &mut Rnd) {
    let side = &b.sides[s as usize];
    if side.req == Req::None {
        return;
    }
    if side.req == Req::TeamPreview {
        return b.choose_team(s, "").expect("the team as it is");
    }
    let n = side.n_pokemon as usize;
    if side.req == Req::Switch || r.n(10) == 0 {
        // A random Pokemon that can come in; when it is refused (trapped), a move.
        let from = r.n(n - 1);
        for i in 0..n - 1 {
            let slot = 1 + (from + i) % (n - 1);
            if !b.p(b.sides[s as usize].order[slot]).fainted {
                if b.choose_switch(s, slot).is_ok() {
                    return;
                }
                break;
            }
        }
    }
    let q = b.sides[s as usize].move_req[0];
    let ok = q.list().iter().filter(|m| !m.disabled).count();
    let k = r.n(ok.max(1));
    let f = move |q: &MoveReq| q.list().iter().enumerate().filter(|m| !m.1.disabled).nth(k).map(|m| (m.0, vgc_engine_event::state::Extra::None, false));
    b.choose_move(s, Some(&f), 0, vgc_engine_event::state::Extra::None).expect("a legal move");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |k: &str, d: &str| args.iter().position(|a| a == k).map_or(d.to_string(), |i| args[i + 1].clone());
    let battles: usize = arg("--battles", "500").parse().expect("a number");
    let sodium = args.iter().any(|a| a == "--sodium");
    let (dex, format) = Dex::format(&arg("--format", "gen4ubers")).expect("a format");
    assert!(!format.doubles, "singles only");
    let mut r = Rnd(1);
    // Built first, so the timed part is play only.
    let games: Vec<Battle> = (0..battles.min(200))
        .map(|i| {
            let seed = if sodium { format!("sodium,{i:032x}") } else { format!("{},{},{},{}", i + 1, 7 * i + 3, 11, 13) };
            let (x, y) = (team(&mut r, dex), team(&mut r, dex));
            team::battle(dex, format, &seed, [&x, &y], None).expect("a battle")
        })
        .collect();
    let (mut turns, mut decisions, mut done, mut stepped) = (0u64, 0u64, 0u64, 0u64);
    let before = ALLOCS.load(Ordering::Relaxed);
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
            decisions += 1;
        }
        done += b.ended as u64;
        turns += b.turn as u64;
    }
    let ns = t0.elapsed().as_nanos() as f64;
    let allocs = ALLOCS.load(Ordering::Relaxed) - before;
    println!(
        "{battles} games ({done} ended), {turns} turns, {decisions} decisions: {:.0} ns/turn, {:.0} ns/decision, {} allocations in commit_choices, {} more around it (refused switches word their error), Battle {} bytes",
        ns / turns as f64,
        ns / decisions as f64,
        stepped,
        allocs - stepped,
        std::mem::size_of::<Battle>()
    );
}
