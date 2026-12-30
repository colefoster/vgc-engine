//! Several cores on one position (`vgc_solver::parallel`) give the
//! single-thread answer, under the caller's thread-local modes, and stop at
//! the deadline or replay budget.
use std::collections::HashMap;
use std::time::{Duration, Instant};

use vgc_engine_core::{set_crit_refine_disabled, set_ko_split_disabled, Battle, BattleConfig, Format, Rng, SideRef, TeamBuilder};
use vgc_solver::belief::{batch_leaf, belief_solve_threaded};
use vgc_solver::budget::replays_total;
use vgc_solver::classes::{set_outcome_classes_disabled, set_pop_bomb_ten, take_class_stats, PopBombTen};
use vgc_solver::{
    endgame_solve_bounded, endgame_solve_bounded_threaded, hp_ratio_leaf, joint_actions, set_joint_collapse_disabled, BeliefConfig,
    BoundedSolve, ChanceCompression, RootMenu, SolverConfig, SolverStats, Truncation,
};

/// Two real 2v2 belief battles.
fn real() -> Vec<Battle> {
    include_str!("fixtures/budget_repro_2v2.jsonl")
        .lines()
        .map(|l| {
            let rec: serde_json::Value = serde_json::from_str(l).unwrap();
            let mut v: serde_json::Value = serde_json::from_str(rec["battle"].as_str().unwrap()).unwrap();
            v["rng"] = serde_json::to_value(Rng::new(0)).unwrap();
            let mut b: Battle = serde_json::from_value(v).unwrap();
            b.rehydrate_caches();
            b
        })
        .collect()
}

/// A 2v2 with a 10-hit Population Bomb, spread moves and focus fire, small
/// enough to solve two turns deep.
fn small() -> Battle {
    let p1 = TeamBuilder::from_json(r#"[
        {"species":"maushold","level":50,"ability":"technician","item":"","nature":"jolly","moves":["populationbomb","bite"]},
        {"species":"garchomp","level":50,"ability":"roughskin","item":"lifeorb","nature":"jolly","moves":["rockslide","dragonclaw"]}
    ]"#).unwrap();
    let p2 = TeamBuilder::from_json(r#"[
        {"species":"rillaboom","level":50,"ability":"overgrow","item":"","nature":"adamant","moves":["woodhammer","fakeout"]},
        {"species":"incineroar","level":50,"ability":"blaze","item":"sitrusberry","nature":"careful","moves":["flareblitz","knockoff"]}
    ]"#).unwrap();
    let mut b = Battle::new(BattleConfig { format: Format::Doubles, seed: 3 }, p1, p2);
    b.p1.conditions.tera_used = true;
    b.p2.conditions.tera_used = true;
    b.p2.team[0].current_hp = 90;
    b.p2.team[1].current_hp = 120;
    b
}

fn cfg(max_depth: u32) -> SolverConfig {
    SolverConfig {
        max_depth,
        node_budget: u64::MAX,
        chance_compression: Some(ChanceCompression { mass_eps: 0.1, max_combos: 8 }),
        ..SolverConfig::default()
    }
}

/// `b` with the root cut to every `k`th action a side, to keep depth 2 short.
fn thin(b: &Battle, cfg: SolverConfig, k: usize) -> SolverConfig {
    let menu = |s| Some(joint_actions(b, s).into_iter().step_by(k).collect());
    SolverConfig { root_menu: Some(RootMenu { rows: menu(SideRef::P1), cols: menu(SideRef::P2), ..RootMenu::default() }), ..cfg }
}

fn solve(b: &Battle, cfg: &SolverConfig, threads: usize) -> (BoundedSolve, SolverStats) {
    let mut st = SolverStats::default();
    let r = endgame_solve_bounded_threaded(b, cfg, threads, &|| Box::new(hp_ratio_leaf), &mut HashMap::new(), &mut st);
    (r, st)
}

/// Everything a solve reports, floats by their bits.
fn answer(r: &BoundedSolve) -> String {
    let vals = r.root_values.as_ref().map(|v| format!("{:?}{:?}", v.row, v.col));
    format!("{:x} {:?} {:?} {:?} {:?} {}", r.node.value.to_bits(), r.node.provenance, r.node.row_joint_policy, r.node.col_joint_policy, vals, r.depth_completed)
}

fn work(s: &SolverStats) -> [u64; 8] {
    [s.nodes_visited, s.tt_lookups, s.tt_hits, s.cells, s.outcomes, s.raw_combos, s.leaf_calls, s.pop_bomb_ten_cells]
}

fn assert_same_at_every_count(b: &Battle, cfg: &SolverConfig, what: &str) -> BoundedSolve {
    let mut st = SolverStats::default();
    let one = endgame_solve_bounded(b, cfg, hp_ratio_leaf, &mut HashMap::new(), &mut st, true);
    for threads in [1, 2, 3, 8] {
        let (r, s) = solve(b, cfg, threads);
        assert_eq!(answer(&one), answer(&r), "{what}, {threads} threads");
        assert_eq!(work(&st), work(&s), "{what}, {threads} threads");
        assert_eq!(s.par_batches > 0, threads > 1, "{what}, {threads} threads: {s:?}");
    }
    one
}

#[test]
fn any_thread_count_gives_the_same_bits() {
    for (i, b) in real().iter().enumerate() {
        let r = assert_same_at_every_count(b, &thin(b, cfg(2), 5), &format!("real {i}"));
        assert_eq!(r.depth_completed, 2);
    }
    let b = small();
    assert_same_at_every_count(&b, &cfg(2), "small");
    assert_same_at_every_count(&b, &SolverConfig { chance_samples: Some(3), ..cfg(3) }, "sampled, depth 3");
    assert_same_at_every_count(&b, &SolverConfig { outcome_classes: true, ..cfg(2) }, "outcome classes");
    let menu = SolverConfig { exact_hp: true, ..thin(&b, SolverConfig { chance_samples: Some(2), ..cfg(2) }, 3) };
    assert_same_at_every_count(&b, &menu, "no table");
}

#[test]
fn the_node_budget_cuts_at_the_same_node() {
    let b = small();
    let c = SolverConfig { chance_samples: Some(3), ..cfg(2) };
    let (_, st) = solve(&b, &c, 1);
    for part in [50, 1_000, st.nodes_visited / 2, st.nodes_visited - 1] {
        assert_same_at_every_count(&b, &SolverConfig { node_budget: part, ..c.clone() }, &format!("node budget {part}"));
    }
}

/// Two single-target attackers with one foe left to focus: small enough for
/// the lossless enumerator with its collapses off.
fn focus(foe_hp: u16) -> Battle {
    let p1 = TeamBuilder::from_json(r#"[
        {"species":"snorlax","level":50,"ability":"thickfat","item":"","nature":"careful","moves":["tackle"],"evs":{"hp":252,"atk":252}},
        {"species":"miltank","level":50,"ability":"thickfat","item":"","nature":"adamant","moves":["tackle"],"evs":{"hp":252,"atk":252}}
    ]"#).unwrap();
    let p2 = TeamBuilder::from_json(r#"[
        {"species":"blissey","level":50,"ability":"naturalcure","item":"","nature":"calm","moves":["softboiled"]},
        {"species":"chansey","level":50,"ability":"naturalcure","item":"","nature":"calm","moves":["softboiled"]}
    ]"#).unwrap();
    let mut b = Battle::new(BattleConfig { format: Format::Doubles, seed: 3 }, p1, p2);
    b.p1.conditions.tera_used = true;
    b.p2.conditions.tera_used = true;
    b.p2.team[0].current_hp = foe_hp;
    b
}

/// Every thread-local mode has to reach the workers. Each one is set alone,
/// checked to change a solve, and checked to change it the same way on
/// several threads.
#[test]
fn workers_run_under_the_callers_thread_local_modes() {
    let served = cfg(2);
    let lossless = SolverConfig { chance_compression: None, auto_lossy_damage_threshold: None, ..cfg(1) };
    let modes: [(&str, bool, fn(bool)); 5] = [
        ("outcome classes off", true, |on| set_outcome_classes_disabled(on)),
        ("ten Population Bomb hits off", true, |on| set_pop_bomb_ten(if on { PopBombTen::Never } else { PopBombTen::Served })),
        ("damage segments off", true, |on| set_ko_split_disabled(on)),
        ("joint tensor off", false, |on| set_joint_collapse_disabled(on)),
        ("crit refinement off", false, |on| set_crit_refine_disabled(on)),
    ];
    let seen = |b: &Battle, c: &SolverConfig, threads| {
        let before = replays_total();
        let (r, s) = solve(b, c, threads);
        (answer(&r), work(&s), replays_total() - before)
    };
    for (name, pop_bomb, set) in modes {
        let boards = if pop_bomb { vec![small()] } else { [60, 100, 130, 180, 200, 330].map(focus).to_vec() };
        let c = if pop_bomb { &served } else { &lossless };
        let mut noticed = false;
        for b in &boards {
            set_outcome_classes_disabled(!pop_bomb);
            set(false);
            let default = seen(b, c, 1);
            set(true);
            let (one, four) = (seen(b, c, 1), seen(b, c, 4));
            set(false);
            noticed |= default != one;
            assert_eq!(one, four, "{name}: lost on the way to the workers");
        }
        set_outcome_classes_disabled(false);
        assert!(noticed, "{name}: no board notices this mode");
    }
}

#[test]
fn the_callers_counters_include_the_workers() {
    let b = small();
    let count = |threads| {
        take_class_stats();
        let before = replays_total();
        solve(&b, &cfg(2), threads);
        (replays_total() - before, take_class_stats())
    };
    assert_eq!(count(1), count(4));
}

#[test]
fn the_deadline_keeps_the_last_finished_depth_and_stops_the_workers() {
    let b = &real()[0];
    let full = SolverConfig { chance_compression: Some(ChanceCompression::default()), ..cfg(1) };
    let (one_ply, _) = solve(b, &full, 1);
    for ms in [0, 1, 30, 1_500] {
        for threads in [2, 8] {
            let budget = Duration::from_millis(ms);
            let t0 = Instant::now();
            let (r, _) = solve(b, &SolverConfig { max_depth: 16, deadline: Some(t0 + budget), ..full.clone() }, threads);
            let el = t0.elapsed();
            // `solve` returns after its workers are joined.
            assert!(el < budget + Duration::from_millis(150), "{ms} ms, {threads} threads: {el:?}");
            assert_eq!(r.truncated, Some(Truncation::Deadline), "{ms} ms, {threads} threads");
            if r.depth_completed == 1 {
                assert_eq!(answer(&one_ply), answer(&r));
            }
        }
    }
}

#[test]
fn the_replay_budget_is_shared_to_the_last_replay() {
    let b = small();
    let c = cfg(2);
    let before = replays_total();
    solve(&b, &c, 1);
    let needs = replays_total() - before;
    for threads in [1, 4] {
        let (r, _) = solve(&b, &SolverConfig { replay_budget: Some(needs), ..c.clone() }, threads);
        assert_eq!((r.depth_completed, r.truncated), (2, None), "{threads} threads");
        let (r, _) = solve(&b, &SolverConfig { replay_budget: Some(needs - 1), ..c.clone() }, threads);
        assert_eq!((r.depth_completed, r.truncated), (1, Some(Truncation::ReplayBudget)), "{threads} threads");
    }
}

#[test]
fn a_panic_in_a_worker_reaches_the_caller() {
    let b = small();
    let c = cfg(2);
    let caller = std::thread::current().id();
    let r = std::panic::catch_unwind(|| {
        let leaf = |b: &Battle| if std::thread::current().id() == caller { hp_ratio_leaf(b) } else { panic!("worker leaf") };
        endgame_solve_bounded_threaded(&b, &c, 4, &|| Box::new(leaf), &mut HashMap::new(), &mut SolverStats::default());
    });
    assert_eq!(r.unwrap_err().downcast_ref::<&str>(), Some(&"worker leaf"));
}

#[test]
fn belief_search_gives_the_same_bits_two_plies_deep() {
    let b = small();
    let mut b2 = b.clone();
    b2.p2.team[1].current_hp = 60;
    let worlds = [(&b, 0.7), (&b2, 0.3)];
    let prior = joint_actions(&b, SideRef::P1)[..2].iter().map(|j| (j.clone(), 0.5)).collect::<Vec<_>>();
    for (depth, side, a) in [(2, SideRef::P1, 0.0), (2, SideRef::P2, 0.4), (3, SideRef::P2, 0.0)] {
        let chance_samples = (depth == 3).then_some(2);
        let c = BeliefConfig {
            solver: SolverConfig { chance_samples, ..cfg(depth) },
            anytime: true,
            opp_prior: vec![prior.clone(), Vec::new()],
            opp_prior_weight: a,
            ..BeliefConfig::default()
        };
        let run = |threads| {
            let r = belief_solve_threaded(&worlds, side, &c, threads, &|| Box::new(batch_leaf(hp_ratio_leaf)));
            assert_eq!(r.depth_completed, depth);
            assert_eq!(r.stats.solver.par_batches > 0, threads > 1);
            let st = &r.stats;
            let counts = (st.root_cells, st.leaf_states, work(&st.solver));
            format!("{:?} {:?} {:?} {:?} {:?} {:?} {counts:?}", r.value, r.chosen, r.policy, r.action_values, r.opp_policies, r.exploitability)
        };
        let one = run(1);
        for threads in [2, 5] {
            assert_eq!(one, run(threads), "depth {depth}, {threads} threads");
        }
    }
}
