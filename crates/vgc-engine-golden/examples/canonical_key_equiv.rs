//! Equivalence check for `Battle::canonical_hash` (the hand-written key walk)
//! against `Battle::canonical_hash_reference` (the serde projection that
//! defines the TT key): over every state of seeded random battles, plus
//! variants the projection deliberately merges or splits, the two keys must
//! be in one-to-one correspondence (the same equivalence classes).
//!
//!   cargo run --release -p vgc-engine-golden --example canonical_key_equiv -- --battles 2000
//!
//! Workloads as in `step_digest`: random legal Reg M-B teams in doubles and
//! singles, and full-dex random teams in doubles. Variants per state: a
//! reseeded RNG, permuted bench (team-vec order), each active mon's HP moved
//! by one, a Substitute's HP changed, and a step-transient flag set.

use std::collections::HashMap;

use vgc_engine_core::{
    battle::{Battle, BattleConfig, StepResult},
    Choice, Format, Rng, SideRef, VolatileKind,
};
use vgc_engine_golden::fuzz::{self, LearnsetCache};

#[derive(Default)]
struct Classes {
    fast_to_ref: HashMap<u64, u64>,
    ref_to_fast: HashMap<u64, u64>,
    states: u64,
}

impl Classes {
    fn add(&mut self, b: &Battle, what: &str) {
        let (f, r) = (b.canonical_hash(), b.canonical_hash_reference());
        self.states += 1;
        let r0 = *self.fast_to_ref.entry(f).or_insert(r);
        assert_eq!(r0, r, "fast key merges two reference classes ({what}, turn {})", b.turn());
        let f0 = *self.ref_to_fast.entry(r).or_insert(f);
        assert_eq!(f0, f, "fast key splits one reference class ({what}, turn {})", b.turn());
    }
}

fn variants(b: &Battle, seed: u64, out: &mut Classes) {
    out.add(b, "state");
    let mut v = b.clone();
    v.set_rng(Rng::new(seed ^ 0x5555));
    out.add(&v, "reseeded");
    for side in [SideRef::P1, SideRef::P2] {
        let mut v = b.clone();
        let s = if side == SideRef::P1 { &mut v.p1 } else { &mut v.p2 };
        let n = s.team.len();
        if n >= 2 {
            // Rotate the team vec and remap the active indices: same mons,
            // different bench order.
            s.team.rotate_left(1);
            for a in s.active.iter_mut() {
                if *a != 255 {
                    *a = ((*a as usize + n - 1) % n) as u8;
                }
            }
            out.add(&v, "bench-rotated");
        }
        for slot in 0..2 {
            fn mon(v: &mut Battle, side: SideRef, slot: usize) -> Option<&mut vgc_engine_core::Pokemon> {
                let s = if side == SideRef::P1 { &mut v.p1 } else { &mut v.p2 };
                let a = s.active[slot];
                (a != 255).then(|| &mut s.team[a as usize])
            }
            let mut v = b.clone();
            let Some(m) = mon(&mut v, side, slot) else { continue };
            if m.current_hp > 1 && m.current_hp < m.stats.hp {
                m.current_hp -= 1;
                out.add(&v, "hp-1");
            }
            let m = mon(&mut v, side, slot).unwrap();
            if let Some(i) = m.volatiles.position(VolatileKind::Substitute) {
                m.volatiles.items[i].payload += 1;
                out.add(&v, "sub-hp+1");
            }
            let m = mon(&mut v, side, slot).unwrap();
            m.last_damage_taken = m.last_damage_taken.wrapping_add(7);
            out.add(&v, "last-damage");
        }
    }
}

fn play(mut battle: Battle, seed: u64, format: Format, out: &mut Classes) {
    let active = format.active_count();
    let mut picker = Rng::new(seed ^ 0xA5A5_A5A5_5A5A_5A5A);
    let (mut p1, mut p2): (Vec<Choice>, Vec<Choice>) = (Vec::new(), Vec::new());
    variants(&battle, seed, out);
    for _ in 0..200 {
        fuzz::pick_side_choices(&battle, SideRef::P1, active, &mut picker, &mut p1);
        fuzz::pick_side_choices(&battle, SideRef::P2, active, &mut picker, &mut p2);
        let res = battle.step(&p1, &p2);
        variants(&battle, seed, out);
        if matches!(res, StepResult::Ended { .. }) {
            break;
        }
    }
}

fn main() {
    let mut battles = 500u32;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        if a == "--battles" {
            battles = it.next().unwrap().parse().unwrap();
        }
    }
    let mut cache = LearnsetCache::new();
    let mut out = Classes::default();
    for (name, format, champions) in
        [("rand-d", Format::Doubles, true), ("rand-s", Format::Singles, true), ("all-d", Format::Doubles, false)]
    {
        let before = out.states;
        for i in 0..battles {
            let seed = 9_000_000 + i as u64;
            let (_, a) = fuzz::random_team(seed.wrapping_mul(2), champions, &mut cache);
            let (_, b) = fuzz::random_team(seed.wrapping_mul(2).wrapping_add(1), champions, &mut cache);
            play(Battle::new(BattleConfig { format, seed }, a, b), seed, format, &mut out);
        }
        println!("{name}: {battles} battles, {} states hashed", out.states - before);
    }
    println!(
        "OK: {} states, {} classes; fast key and reference key give the same partition",
        out.states,
        out.fast_to_ref.len()
    );
}
