//! Verified outcome classes (`vgc_solver::classes`) must reproduce the full
//! cross-product frontier exactly: the same canonical states, the same
//! probability on each (within 1e-9), and the same representative battle.
//!
//! The reference is the flat enumerator with the engine's damage segments
//! off (`set_ko_split_disabled`), which replays every raw outcome of every
//! site. Cells are kept small enough (full grid <= `REF_CAP`) for debug builds.

use std::collections::HashSet;

use vgc_engine_core::{set_ko_split_disabled, Battle, BattleConfig, Choice, Format, Rng, SideRef, Target, TeamBuilder};
use vgc_solver::classes::{set_outcome_classes_disabled, take_class_stats};
use vgc_solver::{enumerate_outcomes_bounded, joint_actions, EnumerateOpts, OutcomeFrontier};

const LOSSLESS: EnumerateOpts = EnumerateOpts { lossy_damage_3bucket: false, auto_lossy_damage_threshold: None };
const REF_CAP: u64 = 40_000;

fn full(b: &Battle, p1: &[Choice], p2: &[Choice]) -> Option<OutcomeFrontier> {
    set_ko_split_disabled(true);
    let f = enumerate_outcomes_bounded(b, p1, p2, 0xC0DE, LOSSLESS, Some(REF_CAP));
    set_ko_split_disabled(false);
    f.ok()
}

fn classed(b: &Battle, p1: &[Choice], p2: &[Choice]) -> OutcomeFrontier {
    enumerate_outcomes_bounded(b, p1, p2, 0xC0DE, LOSSLESS, None).unwrap()
}

fn legacy(b: &Battle, p1: &[Choice], p2: &[Choice]) -> OutcomeFrontier {
    set_outcome_classes_disabled(true);
    let f = enumerate_outcomes_bounded(b, p1, p2, 0xC0DE, LOSSLESS, None).unwrap();
    set_outcome_classes_disabled(false);
    f
}

fn sides_json(b: &Battle) -> (String, String) {
    (serde_json::to_string(&b.p1).unwrap(), serde_json::to_string(&b.p2).unwrap())
}

/// Panics with a diff when `got` is not the reference frontier.
fn assert_same(got: &OutcomeFrontier, want: &OutcomeFrontier, what: &str) {
    let gh: Vec<u64> = got.outcomes.iter().map(|o| o.hash).collect();
    let wh: Vec<u64> = want.outcomes.iter().map(|o| o.hash).collect();
    assert_eq!(gh, wh, "{what}: canonical states differ");
    for (g, w) in got.outcomes.iter().zip(&want.outcomes) {
        assert!((g.prob - w.prob).abs() < 1e-9, "{what}: state {:x} prob {} vs {}", g.hash, g.prob, w.prob);
        assert_eq!(sides_json(&g.battle), sides_json(&w.battle), "{what}: state {:x} representative differs", g.hash);
    }
}

fn same(a: &OutcomeFrontier, b: &OutcomeFrontier) -> bool {
    a.outcomes.len() == b.outcomes.len()
        && a.outcomes.iter().zip(&b.outcomes).all(|(x, y)| x.hash == y.hash && (x.prob - y.prob).abs() < 1e-9)
}

fn doubles(p1: &str, p2: &str, hp: &[f64; 4]) -> Battle {
    let mut b = Battle::new(
        BattleConfig { format: Format::Doubles, seed: 7 },
        TeamBuilder::from_json(p1).unwrap(),
        TeamBuilder::from_json(p2).unwrap(),
    );
    b.champions = true;
    for (k, s) in [&mut b.p1, &mut b.p2].into_iter().enumerate() {
        s.conditions.tera_used = true;
        for (i, m) in s.team.iter_mut().enumerate().take(2) {
            m.current_hp = ((m.stats.hp as f64 * hp[k * 2 + i]).round() as u16).max(1);
        }
    }
    b
}

fn mv(slot: u8, move_slot: u8, side: SideRef, tslot: u8) -> Choice {
    Choice::Move { actor_slot: slot, move_slot, target: Some(Target { side, slot: tslot }) }
}
fn spread(slot: u8, move_slot: u8) -> Choice {
    Choice::Move { actor_slot: slot, move_slot, target: None }
}

/// The bug the classes fix: the engine segments a single-target hit by the
/// defender's post-hit HP bucket, but Leftovers then moves that HP before the
/// turn ends, so rolls in one segment end in different buckets. Sweeps the
/// defender's HP so some case straddles a bucket edge after the heal; at least
/// one must show the old segmented frontier was wrong, and every classed
/// frontier must be exact.
#[test]
fn residual_heal_after_segmented_hit_is_exact() {
    const P1: &str = r#"[
        {"species":"garchomp","level":50,"ability":"roughskin","item":"choiceband","nature":"adamant","moves":["dragonclaw"],"evs":{"atk":252,"spe":252}},
        {"species":"amoonguss","level":50,"ability":"regenerator","item":"rockyhelmet","nature":"calm","moves":["protect"]}
    ]"#;
    const P2: &str = r#"[
        {"species":"snorlax","level":50,"ability":"thickfat","item":"leftovers","nature":"careful","moves":["protect"],"evs":{"hp":252,"def":4}},
        {"species":"amoonguss","level":50,"ability":"regenerator","item":"rockyhelmet","nature":"calm","moves":["protect"]}
    ]"#;
    let mut legacy_wrong = 0;
    for pct in (40..=100).step_by(3) {
        let b = doubles(P1, P2, &[1.0, 1.0, pct as f64 / 100.0, 1.0]);
        let p1 = [mv(0, 0, SideRef::P2, 0), mv(1, 0, SideRef::P1, 1)];
        let p2 = [mv(0, 0, SideRef::P2, 0), mv(1, 0, SideRef::P2, 1)];
        // Snorlax uses Protect only on odd steps; otherwise it takes the hit.
        let p2 = if pct % 2 == 0 { p2 } else { [Choice::Pass { actor_slot: 0 }, mv(1, 0, SideRef::P2, 1)] };
        let want = full(&b, &p1, &p2).expect("small grid");
        assert_same(&classed(&b, &p1, &p2), &want, &format!("leftovers defender at {pct}%"));
        legacy_wrong += !same(&legacy(&b, &p1, &p2), &want) as u32;
    }
    assert!(legacy_wrong > 0, "no case exercised the residual shift; adjust the sweep");
}

/// A spread move into two foes, one holding Focus Sash at full HP, from a
/// Life Orb attacker (recoil): the unsegmented sites the classes target.
#[test]
fn spread_sash_and_life_orb_are_exact_and_cheaper() {
    const P1: &str = r#"[
        {"species":"garchomp","level":50,"ability":"roughskin","item":"lifeorb","nature":"jolly","moves":["earthquake"],"evs":{"atk":252,"spe":252}},
        {"species":"rotom-wash","level":50,"ability":"levitate","nature":"calm","moves":["protect"]}
    ]"#;
    const P2: &str = r#"[
        {"species":"whimsicott","level":50,"ability":"prankster","item":"focussash","nature":"timid","moves":["moonblast"],"evs":{"hp":4,"spe":252}},
        {"species":"tyranitar","level":50,"ability":"sandstream","item":"sitrusberry","nature":"careful","moves":["protect"],"evs":{"hp":252,"spd":252}}
    ]"#;
    for ttar in [0.55, 0.8, 1.0] {
        let b = doubles(P1, P2, &[0.5, 1.0, 1.0, ttar]);
        let p1 = [spread(0, 0), Choice::Pass { actor_slot: 1 }];
        let p2 = [Choice::Pass { actor_slot: 0 }, Choice::Pass { actor_slot: 1 }];
        let want = full(&b, &p1, &p2).expect("small grid");
        let _ = take_class_stats();
        let got = classed(&b, &p1, &p2);
        let st = take_class_stats();
        assert_same(&got, &want, &format!("earthquake, tyranitar at {ttar}"));
        assert!(st.replays * 4 < want.raw_combos as u64, "classes replayed {} vs full {}", st.replays, want.raw_combos);
    }
}

/// Two attackers on one defender (coupled rolls), with a crit possible on both.
#[test]
fn focus_fire_is_exact() {
    const P1: &str = r#"[
        {"species":"weavile","level":50,"ability":"pressure","nature":"jolly","moves":["iceshard"],"evs":{"atk":252,"spe":252}},
        {"species":"scizor","level":50,"ability":"technician","nature":"adamant","moves":["bulletpunch"],"evs":{"atk":252}}
    ]"#;
    const P2: &str = r#"[
        {"species":"garchomp","level":50,"ability":"roughskin","item":"leftovers","nature":"jolly","moves":["dragonclaw"],"evs":{"hp":252}},
        {"species":"rotom","level":50,"ability":"levitate","nature":"calm","moves":["thunderbolt"],"evs":{"hp":252}}
    ]"#;
    for hp in [0.35, 0.55, 0.8] {
        let b = doubles(P1, P2, &[1.0, 1.0, hp, 1.0]);
        let p1 = [mv(0, 0, SideRef::P2, 0), mv(1, 0, SideRef::P2, 0)];
        let p2 = [Choice::Pass { actor_slot: 0 }, Choice::Pass { actor_slot: 1 }];
        let want = full(&b, &p1, &p2).expect("small grid");
        assert_same(&classed(&b, &p1, &p2), &want, &format!("focus at {hp}"));
    }
}

/// Multi-hit (Double Hit: accuracy, then a crit and roll per hit) and drain
/// (attacker HP depends on the roll).
#[test]
fn multihit_and_drain_are_exact() {
    const P1: &str = r#"[
        {"species":"breloom","level":50,"ability":"technician","item":"lifeorb","nature":"jolly","moves":["doublehit","drainpunch"],"evs":{"atk":252,"spe":252}},
        {"species":"amoonguss","level":50,"ability":"regenerator","nature":"calm","moves":["protect"]}
    ]"#;
    const P2: &str = r#"[
        {"species":"rotom-wash","level":50,"ability":"levitate","item":"leftovers","nature":"calm","moves":["protect"],"evs":{"hp":252}},
        {"species":"tyranitar","level":50,"ability":"sandstream","nature":"careful","moves":["protect"],"evs":{"hp":252}}
    ]"#;
    let b = doubles(P1, P2, &[0.6, 1.0, 0.7, 0.9]);
    let p2 = [Choice::Pass { actor_slot: 0 }, Choice::Pass { actor_slot: 1 }];
    let p1 = [mv(0, 1, SideRef::P2, 1), mv(1, 0, SideRef::P1, 1)];
    let want = full(&b, &p1, &p2).expect("drain grid");
    assert_same(&classed(&b, &p1, &p2), &want, "drain punch");
    let p1 = [mv(0, 0, SideRef::P2, 0), mv(1, 0, SideRef::P1, 1)];
    let want = full(&b, &p1, &p2).expect("double hit grid");
    assert_same(&classed(&b, &p1, &p2), &want, "double hit");
}

// ---- generated positions ---------------------------------------------------

struct Sm(u64);
impl Sm {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

const POOL: &[(&str, &str, &str, &[&str])] = &[
    ("garchomp", "roughskin", "lifeorb", &["dragonclaw", "earthquake", "rockslide", "protect"]),
    ("incineroar", "intimidate", "sitrusberry", &["flareblitz", "fakeout", "knockoff"]),
    ("amoonguss", "regenerator", "rockyhelmet", &["pollenpuff", "ragepowder", "protect"]),
    ("dragonite", "multiscale", "choiceband", &["extremespeed", "firepunch"]),
    ("pelipper", "drizzle", "focussash", &["hurricane", "weatherball", "uturn"]),
    ("tyranitar", "sandstream", "leftovers", &["rockslide", "crunch"]),
    ("rillaboom", "grassysurge", "assaultvest", &["grassyglide", "woodhammer", "fakeout"]),
    ("snorlax", "thickfat", "leftovers", &["bodyslam", "highhorsepower"]),
    ("sinistcha", "hospitality", "sitrusberry", &["matchagotcha", "shadowball"]),
    ("gholdengo", "goodasgold", "choicespecs", &["makeitrain", "shadowball"]),
    ("breloom", "technician", "focussash", &["bulletseed", "machpunch"]),
    ("talonflame", "galewings", "sharpbeak", &["bravebird", "flareblitz"]),
];

fn gen_battle(rng: &mut Sm) -> Battle {
    let mut team = |rng: &mut Sm| {
        let mut used = HashSet::new();
        let mut mons = Vec::new();
        while mons.len() < 2 {
            let (sp, ab, it, moves) = POOL[(rng.next() % POOL.len() as u64) as usize];
            if !used.insert(sp) {
                continue;
            }
            let ms: Vec<&str> = moves.iter().copied().filter(|_| rng.next() % 2 == 0).take(2).collect();
            let ms = if ms.is_empty() { vec![moves[0]] } else { ms };
            mons.push(serde_json::json!({"species": sp, "level": 50, "ability": ab, "item": it, "nature": "serious", "moves": ms}));
        }
        serde_json::Value::Array(mons).to_string()
    };
    let (t1, t2) = (team(rng), team(rng));
    let mut b = Battle::new(BattleConfig { format: Format::Doubles, seed: rng.next() }, TeamBuilder::from_json(&t1).unwrap(), TeamBuilder::from_json(&t2).unwrap());
    b.champions = true;
    for s in [&mut b.p1, &mut b.p2] {
        s.conditions.tera_used = true;
        for m in s.team.iter_mut() {
            let frac = 0.2 + 0.8 * ((rng.next() % 1000) as f64 / 1000.0);
            m.current_hp = ((m.stats.hp as f64 * frac).round() as u16).max(1);
        }
    }
    b.set_rng(Rng::new(0));
    b
}

/// Many generated 2v2 cells: every one whose full grid fits `REF_CAP` must
/// match exactly.
#[test]
fn generated_doubles_cells_are_exact() {
    let mut rng = Sm(20261202);
    let mut checked = 0;
    for _ in 0..80 {
        if checked >= 30 {
            break;
        }
        let b = gen_battle(&mut rng);
        let rows = joint_actions(&b, SideRef::P1);
        let cols = joint_actions(&b, SideRef::P2);
        let n = rows.len() * cols.len();
        for k in 0..8 {
            let ci = (rng.next() % n as u64) as usize;
            let _ = k;
            let (r, c) = (&rows[ci / cols.len()], &cols[ci % cols.len()]);
            if let Some(want) = full(&b, r, c) {
                assert_same(&classed(&b, r, c), &want, &format!("generated cell {r:?} x {c:?}"));
                checked += 1;
            }
        }
    }
    assert!(checked >= 30, "only {checked} cells under the reference cap");
}

/// A 3-way speed tie: three identical Garchomp at 1 HP; whoever moves first
/// KOs its target. Garchomp C (P2) KOs A; A and B both target C. C moves
/// first in 1/3 of the 3! orders (then A faints too); C always faints.
/// Before `TieShuffle` the span-3 shuffle step expanded to 2 values only.
#[test]
fn three_way_speed_tie_enumerates_every_order() {
    const P1: &str = r#"[
        {"species":"garchomp","level":50,"ability":"sandveil","nature":"jolly","moves":["dragonclaw"],"evs":{"atk":252,"spe":252}},
        {"species":"garchomp","level":50,"ability":"sandveil","nature":"jolly","moves":["dragonclaw"],"evs":{"atk":252,"spe":252}}
    ]"#;
    const P2: &str = r#"[
        {"species":"garchomp","level":50,"ability":"sandveil","nature":"jolly","moves":["dragonclaw"],"evs":{"atk":252,"spe":252}},
        {"species":"snorlax","level":50,"ability":"thickfat","nature":"brave","moves":["protect"],"evs":{"hp":252}}
    ]"#;
    let mut b = doubles(P1, P2, &[0.0, 0.0, 0.0, 1.0]);
    let p1 = [mv(0, 0, SideRef::P2, 0), mv(1, 0, SideRef::P2, 0)];
    let p2 = [mv(0, 0, SideRef::P1, 0), Choice::Pass { actor_slot: 1 }];
    b.set_rng(Rng::new(0));
    // (The full grid is ~1e10 here: every order discovers more hit sites,
    // e.g. B's Dragon Claw retargeting Snorlax once C is down.)
    let f = classed(&b, &p1, &p2);
    let p_a_down: f64 = f.outcomes.iter().filter(|o| o.battle.p1.team[0].current_hp == 0).map(|o| o.prob).sum();
    let p_c_down: f64 = f.outcomes.iter().filter(|o| o.battle.p2.team[0].current_hp == 0).map(|o| o.prob).sum();
    assert!((p_a_down - 1.0 / 3.0).abs() < 1e-9, "P(A faints) = {p_a_down}, want 1/3");
    assert!((p_c_down - 1.0).abs() < 1e-9, "P(C faints) = {p_c_down}, want 1");
}

/// Protect's stall gate reads only `range(3^k) == 0`: the second Protect in
/// a row succeeds with probability 1/3, enumerated as 2 outcomes.
#[test]
fn consecutive_protect_gate_is_one_third() {
    const P1: &str = r#"[
        {"species":"garchomp","level":50,"ability":"roughskin","nature":"jolly","moves":["dragonclaw"],"evs":{"atk":252,"spe":252}},
        {"species":"amoonguss","level":50,"ability":"regenerator","nature":"calm","moves":["protect"]}
    ]"#;
    const P2: &str = r#"[
        {"species":"snorlax","level":50,"ability":"thickfat","nature":"careful","moves":["protect"],"evs":{"hp":252}},
        {"species":"amoonguss","level":50,"ability":"regenerator","nature":"calm","moves":["protect"]}
    ]"#;
    let mut b = doubles(P1, P2, &[1.0, 1.0, 1.0, 1.0]);
    b.set_rng(Rng::new(1));
    let p1 = [mv(0, 0, SideRef::P2, 0), Choice::Pass { actor_slot: 1 }];
    let p2 = [mv(0, 0, SideRef::P2, 0), Choice::Pass { actor_slot: 1 }];
    let _ = b.step(&p1, &p2);
    let hp = b.p2.team[0].current_hp;
    assert_eq!(hp, b.p2.team[0].stats.hp, "first Protect always works");
    let f = classed(&b, &p1, &p2);
    let blocked: f64 = f.outcomes.iter().filter(|o| o.battle.p2.team[0].current_hp == hp).map(|o| o.prob).sum();
    assert!((blocked - 1.0 / 3.0).abs() < 1e-9, "P(second Protect holds) = {blocked}");
    assert_same(&f, &full(&b, &p1, &p2).expect("small grid"), "second protect");
}

// ---- served (compressed) path ---------------------------------------------

/// Total variation between two frontiers (by canonical state).
fn tv(a: &OutcomeFrontier, b: &OutcomeFrontier) -> f64 {
    let mut m: std::collections::HashMap<u64, f64> = std::collections::HashMap::new();
    for o in &a.outcomes {
        *m.entry(o.hash).or_default() += o.prob;
    }
    for o in &b.outcomes {
        *m.entry(o.hash).or_default() -= o.prob;
    }
    0.5 * m.values().map(|x| x.abs()).sum::<f64>()
}

/// Generated 2v2 cells on the served path: uncapped it is exact (states and
/// masses of the full cross product, nothing reported dropped); at the served
/// caps the reported dropped mass bounds the distance to the full frontier.
#[test]
fn compressed_classes_are_exact_uncapped_and_honest_capped() {
    use vgc_solver::{enumerate_outcomes_compressed, ChanceCompression};
    let mut rng = Sm(20261203);
    let (mut checked, mut capped) = (0, 0);
    for _ in 0..80 {
        if checked >= 30 {
            break;
        }
        let b = gen_battle(&mut rng);
        let rows = joint_actions(&b, SideRef::P1);
        let cols = joint_actions(&b, SideRef::P2);
        let n = rows.len() * cols.len();
        for _ in 0..8 {
            let ci = (rng.next() % n as u64) as usize;
            let (r, c) = (&rows[ci / cols.len()], &cols[ci % cols.len()]);
            let Some(want) = full(&b, r, c) else { continue };
            let (f, dropped) = enumerate_outcomes_compressed(&b, r, c, 0xC0DE, ChanceCompression { mass_eps: 0.0, max_combos: 1 << 40 });
            assert!(dropped < 1e-12, "uncapped dropped {dropped}");
            assert!(same(&f, &want), "uncapped compressed != full: {r:?} x {c:?} (tv {})", tv(&f, &want));
            let (f, dropped) = enumerate_outcomes_compressed(&b, r, c, 0xC0DE, ChanceCompression::default());
            let d = tv(&f, &want);
            assert!(d <= dropped + 1e-9, "served: tv {d} > reported {dropped} for {r:?} x {c:?}");
            capped += (dropped > 0.0) as u32;
            checked += 1;
        }
    }
    assert!(checked >= 30, "only {checked} cells under the reference cap");
    eprintln!("{checked} cells, {capped} with mass reported dropped at the served caps");
}

/// The spread + Sash + Life Orb cell at the served caps: honest, and no worse
/// than the legacy 3-roll path's distance to the full frontier.
#[test]
fn compressed_classes_beat_the_three_roll_collapse() {
    use vgc_solver::{enumerate_outcomes_compressed, ChanceCompression};
    const P1: &str = r#"[
        {"species":"garchomp","level":50,"ability":"roughskin","item":"lifeorb","nature":"jolly","moves":["earthquake"],"evs":{"atk":252,"spe":252}},
        {"species":"rotom-wash","level":50,"ability":"levitate","nature":"calm","moves":["protect"]}
    ]"#;
    const P2: &str = r#"[
        {"species":"whimsicott","level":50,"ability":"prankster","item":"focussash","nature":"timid","moves":["moonblast"],"evs":{"hp":4,"spe":252}},
        {"species":"tyranitar","level":50,"ability":"sandstream","item":"sitrusberry","nature":"careful","moves":["protect"],"evs":{"hp":252,"spd":252}}
    ]"#;
    for ttar in [0.55, 0.8, 1.0] {
        let b = doubles(P1, P2, &[0.5, 1.0, 1.0, ttar]);
        let p1 = [spread(0, 0), Choice::Pass { actor_slot: 1 }];
        let p2 = [Choice::Pass { actor_slot: 0 }, Choice::Pass { actor_slot: 1 }];
        let want = full(&b, &p1, &p2).expect("small grid");
        let (f, dropped) = enumerate_outcomes_compressed(&b, &p1, &p2, 0xC0DE, ChanceCompression::default());
        set_outcome_classes_disabled(true);
        let (old, old_dropped) = enumerate_outcomes_compressed(&b, &p1, &p2, 0xC0DE, ChanceCompression::default());
        set_outcome_classes_disabled(false);
        let (d, d_old) = (tv(&f, &want), tv(&old, &want));
        assert!(d <= dropped + 1e-9, "tv {d} > reported {dropped}");
        assert!(d <= d_old + 1e-9, "classes tv {d} worse than 3-roll tv {d_old} (reported {old_dropped})");
    }
}

/// The served path respects its replay caps: per pass at most 4 × max_combos
/// plus one bisection in flight, and more replays verify more mass.
#[test]
fn compressed_classes_respect_the_replay_cap() {
    use vgc_solver::{enumerate_outcomes_compressed, ChanceCompression};
    const P1: &str = r#"[
        {"species":"garchomp","level":50,"ability":"roughskin","item":"lifeorb","nature":"jolly","moves":["rockslide"],"evs":{"atk":252,"spe":252}},
        {"species":"tyranitar","level":50,"ability":"sandstream","nature":"adamant","moves":["rockslide"],"evs":{"atk":252}}
    ]"#;
    const P2: &str = r#"[
        {"species":"whimsicott","level":50,"ability":"prankster","item":"focussash","nature":"timid","moves":["moonblast"],"evs":{"hp":4,"spe":252}},
        {"species":"incineroar","level":50,"ability":"intimidate","item":"sitrusberry","nature":"careful","moves":["flareblitz"],"evs":{"hp":252}}
    ]"#;
    let b = doubles(P1, P2, &[1.0, 1.0, 0.7, 0.6]);
    let p1 = [spread(0, 0), spread(1, 0)];
    let p2 = [mv(0, 0, SideRef::P1, 0), mv(1, 0, SideRef::P1, 1)];
    let mut last = 1.0;
    for max in [4usize, 16, 64] {
        let (f, dropped) = enumerate_outcomes_compressed(&b, &p1, &p2, 0xC0DE, ChanceCompression { mass_eps: 0.0, max_combos: max });
        let total: f64 = f.outcomes.iter().map(|o| o.prob).sum();
        assert!((total - 1.0).abs() < 1e-9, "renormalized mass {total}");
        assert!(f.raw_combos <= (4 * max + 16) * (f.lazy_iterations as usize + 1) + 1, "max {max}: {} replays", f.raw_combos);
        assert!(dropped <= last + 1e-12, "max {max}: dropped {dropped} after {last}");
        last = dropped;
    }
}

// ---- Population Bomb: always 10 hits (Cole, 2026-12-03) ---------------------

fn pop_bomb_battle() -> Battle {
    // Wide Lens Maushold's Population Bomb into Amoonguss: at 30% ten hits
    // always KO it (around the third), fewer may not.
    const P1: &str = r#"[
        {"species":"maushold","level":50,"ability":"technician","item":"widelens","nature":"jolly","moves":["populationbomb"],"evs":{"atk":252,"spe":252}},
        {"species":"amoonguss","level":50,"ability":"regenerator","nature":"calm","moves":["protect"]}
    ]"#;
    const P2: &str = r#"[
        {"species":"amoonguss","level":50,"ability":"regenerator","nature":"bold","moves":["protect"],"evs":{"hp":252,"def":252}},
        {"species":"amoonguss","level":50,"ability":"regenerator","nature":"calm","moves":["protect"]}
    ]"#;
    doubles(P1, P2, &[1.0, 1.0, 0.3, 1.0])
}

fn pop_bomb_cell() -> ([Choice; 2], [Choice; 2]) {
    ([mv(0, 0, SideRef::P2, 0), Choice::Pass { actor_slot: 1 }], [Choice::Pass { actor_slot: 0 }, Choice::Pass { actor_slot: 1 }])
}

/// P(defender untouched, damaged but alive, fainted) over a frontier.
fn pop_bomb_split(f: &OutcomeFrontier, start_hp: u16) -> (f64, f64, f64) {
    let (mut full, mut hurt, mut down) = (0.0, 0.0, 0.0);
    for o in &f.outcomes {
        let m = &o.battle.p2.team[0];
        if m.current_hp == 0 {
            down += o.prob;
        } else if m.current_hp == start_hp {
            full += o.prob;
        } else {
            hurt += o.prob;
        }
    }
    (full, hurt, down)
}

/// Under the assumption only "first check missed" and "every hit landed"
/// remain: no frontier state has the defender hurt but standing. The lossless
/// default keeps those states.
#[test]
fn pop_bomb_always_ten_is_visible_in_the_frontier() {
    use vgc_solver::classes::{set_pop_bomb_ten, PopBombTen};
    let b = pop_bomb_battle();
    let (p1, p2) = pop_bomb_cell();
    set_pop_bomb_ten(PopBombTen::Always);
    let assumed = classed(&b, &p1, &p2);
    set_pop_bomb_ten(PopBombTen::Served);
    let hp0 = b.p2.team[0].current_hp;
    let (full, hurt, down) = pop_bomb_split(&assumed, hp0);
    assert!(hurt == 0.0, "always-10 frontier has a partial volley: {full} / {hurt} / {down}");
    assert!(full > 0.0 && full < 0.05 && (full + down - 1.0).abs() < 1e-9, "the first check can still miss: {full} / {down}");
    let exact = classed(&b, &p1, &p2);
    let (_, hurt, _) = pop_bomb_split(&exact, hp0);
    assert!(hurt > 0.0, "lossless default lost the partial volleys");
}

/// A Population Bomb cell that does not fit a replay cap exactly fits it
/// under the assumption; on the served path the assumption's probability is
/// reported in the dropped mass and the cell is counted.
#[test]
fn pop_bomb_cell_finishes_under_the_assumption() {
    use vgc_solver::classes::{assumed_cells, set_pop_bomb_ten, PopBombTen};
    use vgc_solver::{enumerate_outcomes_compressed, ChanceCompression};
    let b = pop_bomb_battle();
    let (p1, p2) = pop_bomb_cell();
    // Measured: ~12k replays exact, ~3.5k assumed.
    const CAP: u64 = 8_000;
    assert!(enumerate_outcomes_bounded(&b, &p1, &p2, 0xC0DE, LOSSLESS, Some(CAP)).is_err(), "exact cell already fits");
    set_pop_bomb_ten(PopBombTen::Always);
    let fits = enumerate_outcomes_bounded(&b, &p1, &p2, 0xC0DE, LOSSLESS, Some(CAP));
    set_pop_bomb_ten(PopBombTen::Served);
    assert!(fits.is_ok(), "assumed cell over {CAP} replays");

    let n0 = assumed_cells();
    let (f, dropped) = enumerate_outcomes_compressed(&b, &p1, &p2, 0xC0DE, ChanceCompression::default());
    assert!(assumed_cells() > n0, "served cell not counted");
    // Every pinned later check hits with probability 0.99 (Wide Lens).
    assert!(dropped >= 1.0 - 0.99 - 1e-9, "dropped {dropped} hides the assumption");
    assert_eq!(pop_bomb_split(&f, b.p2.team[0].current_hp).1, 0.0, "served frontier has a partial volley");
    set_pop_bomb_ten(PopBombTen::Never);
    let n1 = assumed_cells();
    let _ = enumerate_outcomes_compressed(&b, &p1, &p2, 0xC0DE, ChanceCompression::default());
    set_pop_bomb_ten(PopBombTen::Served);
    assert_eq!(assumed_cells(), n1, "Never still assumed");
}

