//! Plays recorded games against every mutant that the crate was built with (`tools/event-core/mutants.cjs`).
//!
//!     runner GAMES OUT SHARD/SHARDS [IDS]     GAMES: `key \t row \t hash,hash.. \t JSON list of writes` lines
//!
//! First each game without a mutant, which gives the answers to compare with and the mutants each game reaches; a game whose
//! answers are not Showdown's is reported and left out. Then each mutant (of the shard) on the games that reach it, until one
//! answers differently. OUT gets `id \t caught|timeout|survived|unreached \t games that reach it \t catching game` lines, and
//! is continued when it is there already: a mutant that hangs or takes more than 300 MB ends the process with status 9, and one
//! that overflows the stack aborts it. OUT.now names the mutant being played, so the next start can tell which one it was.

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{SystemTime, UNIX_EPOCH};
use vgc_engine_core::ps_stream::StreamOptions;
use vgc_engine_event::mutant::{ACTIVE, MAX, RECORD, SEEN};
use vgc_engine_event::stream::BattleStream;

fn text(messages: &[String]) -> String {
    let all = messages.join("\n\n");
    all.trim_end_matches('\n').split('\n').map(|l| if l.starts_with("|t:|") { "|t:|" } else { l }).collect::<Vec<&str>>().join("\n")
}
fn fnv(s: &str) -> u32 {
    s.bytes().fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}
/// Counts what is allocated: a mutant that never stops writing its log must not take the machine's memory.
struct Counting;
static LIVE: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LIVE.fetch_add(l.size() as u64, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Counting = Counting;

struct Game {
    key: String,
    writes: Vec<String>,
    want: Vec<u32>,
}
/// The first write whose answer is not the wanted one.
fn play(g: &Game) -> Option<(usize, String)> {
    let mut s = BattleStream::new(StreamOptions::default());
    for (i, w) in g.writes.iter().enumerate() {
        let r = match catch_unwind(AssertUnwindSafe(|| s.write(w).map(|_| text(&s.drain())))) {
            Ok(Ok(t)) => t,
            Ok(Err(e)) => return Some((i, e)),
            Err(_) => return Some((i, "panic".into())),
        };
        if fnv(&r) != g.want[i] {
            return Some((i, r));
        }
    }
    None
}
static SINCE: AtomicU64 = AtomicU64::new(0);
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64
}

fn main() {
    let arg: Vec<String> = std::env::args().collect();
    let (shard, shards) = arg[3].split_once('/').map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap())).unwrap();
    std::panic::set_hook(Box::new(|_| {}));
    let mut games = Vec::new();
    let mut reach: Vec<Vec<u32>> = vec![Vec::new(); MAX];
    ACTIVE.store(RECORD, Relaxed);
    for l in std::fs::read_to_string(&arg[1]).unwrap().lines() {
        let f: Vec<&str> = l.splitn(4, '\t').collect();
        let g = Game {
            key: f[0].into(),
            want: f[2].split(',').map(|h| u32::from_str_radix(h, 16).unwrap()).collect(),
            writes: serde_json::from_str(f[3]).unwrap(),
        };
        SEEN.iter().for_each(|x| x.store(0, Relaxed));
        if let Some((i, got)) = play(&g) {
            if shard == 0 {
                println!("NOT SHOWDOWN'S\t{}\twrite {i} ({:.80})\t{:.300}", g.key, g.writes[i], got.replace('\n', "\\n"));
            }
            continue;
        }
        for (n, x) in SEEN.iter().enumerate() {
            if x.load(Relaxed) != 0 {
                reach[n].push(games.len() as u32);
            }
        }
        games.push(g);
    }
    // Short games first.
    for r in &mut reach {
        r.sort_by_key(|&g| games[g as usize].writes.len());
    }
    println!("{} games agree with Showdown", games.len());
    let ids: Vec<usize> = std::fs::read_to_string(&arg[4]).unwrap().lines().map(|l| l.split('\t').next().unwrap().parse().unwrap()).collect();
    let done = std::fs::read_to_string(&arg[2]).unwrap_or_default();
    let mut last = done.lines().last().map_or(0, |l| l.split('\t').next().unwrap().parse::<usize>().unwrap());
    let mut out = std::fs::OpenOptions::new().append(true).create(true).open(&arg[2]).unwrap();
    let at = format!("{}.now", arg[2]);
    if let Some(n) = std::fs::read_to_string(&at).ok().and_then(|s| s.parse::<usize>().ok()).filter(|&n| n > last) {
        writeln!(out, "{n}\ttimeout\t1\tcrash").unwrap();
        last = n;
    }
    let base = LIVE.load(Relaxed);
    static ID: AtomicU64 = AtomicU64::new(0);
    let path = arg[2].clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(20));
            let s = SINCE.load(Relaxed);
            if s != 0 && (now() > s + 5000 || LIVE.load(Relaxed) > base + (300 << 20)) {
                let mut o = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
                writeln!(o, "{}\ttimeout\t1\t-", ID.load(Relaxed)).unwrap();
                std::process::exit(9);
            }
        }
    });
    for (_, id) in ids.iter().copied().enumerate().filter(|(i, id)| i % shards == shard && *id > last) {
        let r = &reach[id];
        ID.store(id as u64, Relaxed);
        std::fs::write(&at, id.to_string()).unwrap();
        ACTIVE.store(id as u32, Relaxed);
        let mut by = None;
        for &g in r {
            SINCE.store(now(), Relaxed);
            if play(&games[g as usize]).is_some() {
                by = Some(g);
                break;
            }
        }
        SINCE.store(0, Relaxed);
        ACTIVE.store(0, Relaxed);
        let (what, key) = match by {
            Some(g) => ("caught", games[g as usize].key.as_str()),
            None if r.is_empty() => ("unreached", "-"),
            None => ("survived", "-"),
        };
        writeln!(out, "{id}\t{what}\t{}\t{key}", r.len()).unwrap();
    }
}
