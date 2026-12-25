//! A turn without a log allocates nothing, and goes as it does with one: the recorded games of `tests/gate/` played by
//! two battles side by side. `GATE_DIR` names other games (`gate.cjs --record --out DIR`).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use vgc_engine_core::ps_json::Json;
use vgc_engine_core::ps_teams;
use vgc_engine_event::battle::Battle;
use vgc_engine_event::dex::Dex;
use vgc_engine_event::team;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static COUNT: Cell<u64> = const { Cell::new(0) };
    static FIRST: RefCell<String> = const { RefCell::new(String::new()) };
}
struct Counting;
fn count() {
    if COUNTING.replace(false) {
        COUNT.set(COUNT.get() + 1);
        if FIRST.with_borrow(String::is_empty) {
            let t = std::backtrace::Backtrace::force_capture().to_string();
            let at: Vec<&str> = t.lines().filter(|l| l.contains("vgc_engine_event") && !l.contains("allocations")).take(6).map(str::trim).collect();
            FIRST.set(at.join("\n    "));
        }
        COUNTING.set(true);
    }
}
// SAFETY: every call is forwarded unchanged to the system allocator; only a counter is added.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count();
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

fn state(b: &Battle) -> impl PartialEq + std::fmt::Debug {
    let l: Vec<_> = b.pokes.iter().map(|p| (p.species, p.hp, p.status, p.item, p.ability, p.boosts)).collect();
    (b.turn, b.ended, b.field.weather, b.field.terrain, l)
}

#[test]
fn turns_do_not_allocate() {
    let dir = std::env::var("GATE_DIR").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/gate").into());
    let mut played: BTreeMap<u8, (u32, u32)> = BTreeMap::new();
    let mut bad: BTreeMap<String, (u64, String)> = BTreeMap::new();
    for f in std::fs::read_dir(dir).expect("recorded games") {
        let file = std::fs::read_to_string(f.unwrap().path()).unwrap();
        for game in file.split("# ").filter(|g| !g.is_empty()) {
            let mut lines = game.lines();
            let key = lines.next().unwrap_or("");
            let (mut start, mut teams, mut pair) = (Json::Null, Vec::new(), None::<[Battle; 2]>);
            for l in lines {
                let write: String = serde_json::from_str(l.split_once(' ').expect("hash and write").1).expect("a JSON string");
                for w in write.lines().filter_map(|w| w.strip_prefix('>')) {
                    let (ty, rest) = w.split_once(' ').unwrap_or((w, ""));
                    match ty {
                        "start" => start = Json::parse(rest).unwrap(),
                        "player" => {
                            let o = Json::parse(rest.split_once(' ').unwrap().1).unwrap();
                            let mut t = match o.get("team") {
                                Some(Json::Arr(list)) => list.clone(),
                                _ => ps_teams::unpack(o.str_of("team")).expect("a team"),
                            };
                            t.iter_mut().for_each(|s| ps_teams::normalize_set(s).expect("a set"));
                            teams.push(t);
                            if teams.len() == 2 {
                                let (dex, format) = Dex::format(start.str_of("formatid")).expect("a format");
                                let new = |names| team::battle(dex, format, start.str_of("seed"), [&teams[0], &teams[1]], names).expect("a battle");
                                let mut two = [new(None), new(Some(["A", "B"]))];
                                two.iter_mut().for_each(Battle::start);
                                played.entry(dex.gen_).or_default().0 += 1;
                                pair = Some(two);
                            }
                        }
                        "p1" | "p2" => {
                            let Some(two) = pair.as_mut() else { continue };
                            for (i, b) in two.iter_mut().enumerate() {
                                let s = ty.as_bytes()[1] - b'1';
                                if rest == "undo" {
                                    let _ = b.undo(s);
                                } else if b.choose(s, rest).is_ok() && b.all_choices_done() {
                                    COUNTING.set(i == 0);
                                    let r = b.commit_choices();
                                    COUNTING.set(false);
                                    assert!(r.is_ok(), "{key}: {r:?}");
                                    if i == 0 {
                                        played.entry(b.gen_).or_default().1 += 1;
                                    }
                                }
                            }
                            if COUNT.get() > 0 {
                                bad.entry(FIRST.take()).or_insert((0, key.into())).0 += COUNT.take();
                            }
                            assert_eq!(state(&two[0]), state(&two[1]), "{key}: the log changes the battle");
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    println!("games and commits by generation: {played:?}");
    assert_eq!(played.len(), 9, "generations played: {played:?}");
    assert!(bad.is_empty(), "allocations in a turn (count, first game):\n{}", bad.iter().map(|(at, (n, key))| format!("{n} in {key}:\n    {at}\n")).collect::<String>());
}
