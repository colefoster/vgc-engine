//! `step()` without a log does not touch the heap, on the default dice and on Showdown's own
//! (`--features ps-rng`). Random games; every second one adds the moves and abilities whose log
//! lines need text worked out beforehand. `ALLOC_GAMES` sets the number of games.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use vgc_engine_core::{
    battle::{Battle, BattleConfig, StepResult},
    data::{ability_id as A, move_id as M},
    Choice, Format, Rng, SideRef,
};
use vgc_engine_golden::fuzz::{self, LearnsetCache};

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static COUNT: Cell<u64> = const { Cell::new(0) };
    /// Where the heap was used, and how often.
    static SITES: RefCell<BTreeMap<String, u64>> = const { RefCell::new(BTreeMap::new()) };
}

struct Counting;

fn count() {
    if COUNTING.replace(false) {
        COUNT.set(COUNT.get() + 1);
        if COUNT.get() <= 200 {
            let t = std::backtrace::Backtrace::force_capture().to_string();
            let l: Vec<&str> = t.lines().map(str::trim).collect();
            let at: Vec<String> = l.windows(2)
                .filter(|w| w[0].contains("vgc_engine_core") && w[1].starts_with("at "))
                .take(3)
                .map(|w| format!("{} {}", w[0], w[1]))
                .collect();
            SITES.with_borrow_mut(|s| *s.entry(at.join("\n    ")).or_default() += 1);
        }
        COUNTING.set(true);
    }
}

// SAFETY: every call goes unchanged to the system allocator; only a count is added.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count();
        // SAFETY: the caller's layout, as given.
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        count();
        // SAFETY: the caller's layout, as given.
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count();
        // SAFETY: the caller's pointer, layout and size, as given.
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: the caller's pointer and layout, as given.
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const MOVES: [u16; 19] = [
    M::DEFOG, M::HOWL, M::SHELLSIDEARM, M::TERABLAST, M::IVYCUDGEL, M::LIFEDEW, M::FISSURE, M::SUBSTITUTE, M::THUNDERWAVE, M::GROWL,
    M::EARTHQUAKE, M::PSYCHICTERRAIN, M::REFLECT, M::SPIKES,
    M::REVIVALBLESSING, M::COURTCHANGE, M::TRANSFORM, M::DOODLE, M::CONVERSION2,
];
const ABILITIES: [u16; 8] = [A::ARMORTAIL, A::MIMICRY, A::PRANKSTER, A::PICKPOCKET, A::GOODASGOLD, A::STORMDRAIN, A::OPPORTUNIST, A::MAGICBOUNCE];

fn games(seed_of: impl Fn(u64) -> Rng) {
    let n: u64 = std::env::var("ALLOC_GAMES").ok().and_then(|n| n.parse().ok()).unwrap_or(600);
    let mut cache = LearnsetCache::new();
    let mut steps = 0u64;
    for i in 0..n {
        let seed = 88_000 + i;
        let format = if i % 4 == 3 { Format::Singles } else { Format::Doubles };
        let champions = i % 5 == 4;
        let (_, mut a) = fuzz::random_team(seed * 2, champions, &mut cache);
        let (_, mut b) = fuzz::random_team(seed * 2 + 1, champions, &mut cache);
        let mut picker = Rng::new(seed ^ 0xA5A5);
        if i % 2 == 0 {
            for m in a.iter_mut().chain(b.iter_mut()) {
                m.moves[0] = MOVES[picker.range(MOVES.len() as u32) as usize];
                m.moves[1] = MOVES[picker.range(MOVES.len() as u32) as usize];
                if picker.range(2) == 0 {
                    m.ability_id = ABILITIES[picker.range(8) as usize];
                    m.sync_ability();
                }
            }
        }
        let mut battle = Battle::with_rng(BattleConfig { format, seed }, seed_of(seed), a, b);
        battle.set_format_id(if champions { "gen9championsvgc2026regmd" } else { "gen9doublescustomgame" });
        let (mut p1, mut p2): (Vec<Choice>, Vec<Choice>) = (Vec::new(), Vec::new());
        for _ in 0..500 {
            fuzz::pick_side_choices(&battle, SideRef::P1, format.active_count(), &mut picker, &mut p1);
            fuzz::pick_side_choices(&battle, SideRef::P2, format.active_count(), &mut picker, &mut p2);
            COUNTING.set(true);
            let r = battle.step(&p1, &p2);
            COUNTING.set(false);
            steps += 1;
            if matches!(r, StepResult::Ended { .. }) {
                break;
            }
        }
    }
    let sites: Vec<String> = SITES.with_borrow(|s| s.iter().map(|(at, k)| format!("{k}x {at}")).collect());
    assert_eq!(COUNT.get(), 0, "allocations in {steps} steps, the first 200 by place:\n{}", sites.join("\n"));
    println!("{steps} steps, no allocation");
}

#[test]
fn a_step_does_not_allocate() {
    games(Rng::new);
}

#[cfg(feature = "ps-rng")]
#[test]
fn a_step_does_not_allocate_under_showdowns_dice() {
    games(|s| Rng::ps(&format!("sodium,{s:032x}")).unwrap());
}
