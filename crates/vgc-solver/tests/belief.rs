//! Belief search over opponent worlds (`belief_solve`).
//!
//! Run in release: `cargo test --release -p vgc-solver --test belief`.
use std::collections::HashMap;
use std::time::{Duration, Instant};

use vgc_engine_core::{Battle, BattleConfig, Choice, Format, Rng, SideRef, TeamBuilder};
use vgc_solver::belief::batch_leaf;
use vgc_solver::{belief_solve, NodePolicy, endgame_solve_bounded, endgame_solve_worlds, hp_ratio_leaf, BeliefConfig, ChanceCompression, SolverConfig, SolverStats};

fn repro_fixtures() -> Vec<Battle> {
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

fn det_cfg(replays: u64) -> SolverConfig {
    SolverConfig {
        max_depth: 1,
        node_budget: u64::MAX,
        deadline: Some(Instant::now() + Duration::from_secs(300)),
        replay_budget: Some(replays),
        chance_compression: Some(ChanceCompression { mass_eps: 0.02, max_combos: 64 }),
        ..SolverConfig::default()
    }
}

fn bcfg(depth: u32, replays: u64) -> BeliefConfig {
    BeliefConfig { solver: SolverConfig { max_depth: depth, ..det_cfg(replays) }, ..BeliefConfig::default() }
}

/// 1v1 singles: our Garchomp vs a Bronzong whose ability is hidden.
fn bronzong(ability: &str) -> Battle {
    let p1 = TeamBuilder::from_json(r#"[
        {"species":"garchomp","level":50,"ability":"roughskin","item":"","nature":"adamant","evs":{"atk":252,"spe":252,"hp":4},"moves":["earthquake","fireblast"]}
    ]"#).unwrap();
    let p2 = TeamBuilder::from_json(&format!(r#"[
        {{"species":"bronzong","level":50,"ability":"{ability}","item":"","nature":"relaxed","evs":{{"hp":252,"def":252}},"moves":["gyroball","trickroom"]}}
    ]"#)).unwrap();
    Battle::new(BattleConfig { format: Format::Singles, seed: 5 }, p1, p2)
}

fn move_slot(j: &[Choice]) -> u8 {
    match j[0] {
        Choice::Move { move_slot, .. } | Choice::Terastallize { move_slot, .. } => move_slot,
        other => panic!("expected a move, got {other:?}"),
    }
}

#[test]
fn one_world_matches_the_plain_solve() {
    let mut dragonite: Battle = serde_json::from_str(include_str!("fixtures/bucket_rep_dragonite_1v1.json")).unwrap();
    dragonite.rehydrate_caches();
    let small = [dragonite, bronzong("levitate"), bronzong("heatproof")];
    let mut cases: Vec<(&Battle, u32)> = Vec::new();
    let fx = repro_fixtures();
    for b in &fx {
        cases.push((b, 1));
    }
    for b in &small {
        cases.push((b, 1));
        cases.push((b, 2));
    }
    let (mut compared, mut skipped) = (0, 0);
    for (b, depth) in cases {
        let plain = endgame_solve_bounded(
            b,
            &SolverConfig { max_depth: depth, ..det_cfg(5_000_000) },
            hp_ratio_leaf,
            &mut HashMap::new(),
            &mut SolverStats::default(),
            false,
        );
        if plain.truncated.is_some() || plain.depth_completed == 0 {
            skipped += 1;
            continue;
        }
        for side in [SideRef::P1, SideRef::P2] {
            let sign = if side == SideRef::P1 { 1.0 } else { -1.0 };
            let r = belief_solve(&[(b, 1.0)], side, &bcfg(depth, 5_000_000), &mut batch_leaf(hp_ratio_leaf));
            assert!(r.truncated.is_none());
            assert!(r.converged);
            assert_eq!(r.depth_completed, depth);
            let v = r.value.unwrap();
            assert!((v - sign * plain.node.value).abs() < 1e-6, "depth {depth} side {side:?}: belief {v} plain {}", plain.node.value);
            assert!(r.exploitability.unwrap() < 1e-6, "exploitability {:?}", r.exploitability);
            // Our chosen action is in our equilibrium support and scores the value.
            let chosen = r.chosen.clone().unwrap();
            let av = r.action_values.iter().find(|x| x.0 == chosen).unwrap().1;
            assert!((av - v).abs() < 1e-6);
            compared += 1;
        }
    }
    eprintln!("compared {compared}, skipped {skipped}");
    assert!(compared >= 8, "only {compared}");
}

#[test]
fn hidden_ability_weights_the_pick() {
    let lev = bronzong("levitate");
    let heat = bronzong("heatproof");
    let pick = |worlds: &[(&Battle, f64)]| {
        let r = belief_solve(worlds, SideRef::P1, &bcfg(1, 1_000_000), &mut batch_leaf(hp_ratio_leaf));
        assert!(r.converged);
        move_slot(r.chosen.as_ref().unwrap())
    };
    // slot 0 = Earthquake, slot 1 = Fire Blast
    assert_eq!(pick(&[(&heat, 1.0)]), 0, "Heatproof: Earthquake");
    assert_eq!(pick(&[(&lev, 1.0)]), 1, "Levitate: Fire Blast");
    assert_eq!(pick(&[(&heat, 0.9), (&lev, 0.1)]), 0);
    assert_eq!(pick(&[(&heat, 0.2), (&lev, 0.8)]), 1);
    // A world with zero weight is ignored.
    assert_eq!(pick(&[(&heat, 1.0), (&lev, 0.0)]), 0);
    // Here the opponent's reply barely matters, so the root game is close
    // to the averaging rule of crate::worlds: they agree.
    for w in [0.1, 0.5, 0.9] {
        let worlds = [(&heat, 1.0 - w), (&lev, w)];
        let avg = endgame_solve_worlds(&worlds, SideRef::P1, &SolverConfig { max_depth: 1, ..det_cfg(1_000_000) }, hp_ratio_leaf);
        assert_eq!(move_slot(avg.chosen.as_ref().unwrap()), pick(&worlds), "lev weight {w}");
    }
}

/// Singles 1v1, our Cinccino (Skill Link, faster) against an Alakazam that
/// may hold a Focus Sash. Double-Edge (100% accurate) KOs a sashless
/// Alakazam but leaves a sashed one at 1 HP to Focus Blast us; Tail Slap
/// (five hits, 85% accurate) breaks the sash and KOs either way.
fn alakazam(item: &str) -> Battle {
    let p1 = TeamBuilder::from_json(r#"[
        {"species":"cinccino","level":50,"ability":"skilllink","item":"","nature":"jolly","evs":{"atk":252,"spe":252,"hp":4},"moves":["doubleedge","tailslap"]}
    ]"#).unwrap();
    let p2 = TeamBuilder::from_json(&format!(r#"[
        {{"species":"alakazam","level":50,"ability":"innerfocus","item":"{item}","nature":"modest","evs":{{"spa":252,"hp":4}},"moves":["focusblast","psychic"]}}
    ]"#)).unwrap();
    Battle::new(BattleConfig { format: Format::Singles, seed: 9 }, p1, p2)
}

#[test]
fn hidden_focus_sash_changes_the_right_play() {
    let sash = alakazam("focussash");
    let none = alakazam("");
    let pick = |worlds: &[(&Battle, f64)]| {
        let r = belief_solve(worlds, SideRef::P1, &bcfg(1, 1_000_000), &mut batch_leaf(hp_ratio_leaf));
        assert!(r.converged);
        let vals: Vec<(u8, f64)> = r.action_values.iter().map(|(a, v)| (move_slot(a), *v)).collect();
        eprintln!("worlds {:?}: chosen {} values {vals:?}", worlds.iter().map(|w| w.1).collect::<Vec<_>>(), move_slot(r.chosen.as_ref().unwrap()));
        move_slot(r.chosen.as_ref().unwrap())
    };
    // slot 0 = Double-Edge, slot 1 = Tail Slap
    assert_eq!(pick(&[(&none, 1.0)]), 0, "no sash: the sure KO");
    assert_eq!(pick(&[(&sash, 1.0)]), 1, "sash: break it");
    // The prior-modal world (no sash) alone says Double-Edge; a real chance
    // of a sash flips it.
    assert_eq!(pick(&[(&none, 0.95), (&sash, 0.05)]), 0);
    assert_eq!(pick(&[(&none, 0.5), (&sash, 0.5)]), 1);
}

#[test]
fn one_deadline_for_all_worlds() {
    let fx = repro_fixtures();
    let worlds: Vec<(&Battle, f64)> = fx.iter().chain(fx.iter()).take(4).map(|b| (b, 1.0)).collect();
    for budget_ms in [200u64, 800] {
        let cfg = BeliefConfig {
            solver: SolverConfig {
                max_depth: 3,
                node_budget: u64::MAX,
                deadline: Some(Instant::now() + Duration::from_millis(budget_ms)),
                chance_compression: Some(ChanceCompression { mass_eps: 0.02, max_combos: 64 }),
                ..SolverConfig::default()
            },
            anytime: true,
            ..BeliefConfig::default()
        };
        let t0 = Instant::now();
        let r = belief_solve(&worlds, SideRef::P1, &cfg, &mut batch_leaf(hp_ratio_leaf));
        let el = t0.elapsed();
        assert!(el <= Duration::from_millis(budget_ms) + Duration::from_millis(150), "{budget_ms} ms budget took {el:?}");
        eprintln!("{budget_ms} ms: depth {} converged {} chosen {}", r.depth_completed, r.converged, r.chosen.is_some());
    }
    // Replay-bounded is deterministic.
    let a = belief_solve(&worlds, SideRef::P2, &bcfg(1, 20_000), &mut batch_leaf(hp_ratio_leaf));
    let b = belief_solve(&worlds, SideRef::P2, &bcfg(1, 20_000), &mut batch_leaf(hp_ratio_leaf));
    assert_eq!(a.chosen, b.chosen);
    assert_eq!(a.value, b.value);
}

#[test]
fn leaf_memo_and_batching() {
    let fx = repro_fixtures();
    let worlds: Vec<(&Battle, f64)> = fx.iter().take(2).map(|b| (b, 1.0)).collect();
    let mut calls = 0usize;
    let mut states = 0usize;
    let mut leaf = |s: &[&Battle]| {
        calls += 1;
        states += s.len();
        s.iter().map(|b| hp_ratio_leaf(b)).collect::<Vec<f64>>()
    };
    let plain = belief_solve(&worlds, SideRef::P1, &bcfg(1, 2_000_000), &mut batch_leaf(hp_ratio_leaf));
    let cfg = BeliefConfig { memo_leaf: true, ..bcfg(1, 2_000_000) };
    let r = belief_solve(&worlds, SideRef::P1, &cfg, &mut leaf);
    assert_eq!(r.stats.leaf_batches as usize, calls);
    assert_eq!(r.stats.leaf_states as usize, states);
    assert!(calls <= r.stats.root_cells as usize, "one leaf call per root cell at most");
    eprintln!("cells {} leaf calls {calls} states {states} memo hits {}", r.stats.root_cells, r.stats.leaf_memo_hits);
    // Memoized by canonical hash: the HP buckets can merge states, so the
    // value may move a little, never the structure of the answer.
    assert!((r.value.unwrap() - plain.value.unwrap()).abs() < 0.05);
}

/// Singles 1v1: our Chandelure (Flamethrower, Hex) against a Heatran whose ability is Flash Fire or Flame
/// Body. Flamethrower is the stronger hit unless Flash Fire absorbs it. Once the belief holds Flash Fire (revealed:
/// every world has it), the search must not fire into it. (Tera Steel, so a defensive Tera cannot make Fire
/// resisted and muddy the comparison.)
fn heatran(ability: &str) -> Battle {
    let p1 = TeamBuilder::from_json(r#"[
        {"species":"chandelure","level":50,"ability":"flamebody","item":"","nature":"modest","evs":{"spa":252,"spe":252,"hp":4},"moves":["flamethrower","hex"]}
    ]"#).unwrap();
    let p2 = TeamBuilder::from_json(&format!(r#"[
        {{"species":"heatran","level":50,"ability":"{ability}","item":"","nature":"calm","teratype":"Steel","evs":{{"hp":252,"spd":252}},"moves":["earthpower","flashcannon"]}}
    ]"#)).unwrap();
    Battle::new(BattleConfig { format: Format::Singles, seed: 11 }, p1, p2)
}

#[test]
fn revealed_flash_fire_stops_fire_moves() {
    let ff = heatran("flashfire");
    let fb = heatran("flamebody");
    let pick = |worlds: &[(&Battle, f64)]| {
        let r = belief_solve(worlds, SideRef::P1, &bcfg(1, 1_000_000), &mut batch_leaf(hp_ratio_leaf));
        assert!(r.converged);
        move_slot(r.chosen.as_ref().unwrap())
    };
    // slot 0 = Flamethrower, slot 1 = Hex
    assert_eq!(pick(&[(&fb, 1.0)]), 0, "Flame Body: Flamethrower");
    assert_eq!(pick(&[(&ff, 1.0)]), 1, "revealed Flash Fire: no Fire move");
    assert_eq!(pick(&[(&ff, 1.0), (&ff, 1.0), (&ff, 1.0), (&ff, 1.0)]), 1, "every world has it");
}

/// Pinned before the interior node menus landed (commit a073f1f0): with
/// `node_policy: None` the belief search is bit-identical, including a
/// replay-bounded depth-2 doubles solve that runs interior nodes.
#[test]
fn no_node_policy_reproduces_pinned_values() {
    let (a, b, c, d) = (bronzong("levitate"), bronzong("heatproof"), alakazam("focussash"), alakazam(""));
    let pins = [0x3fe69bb7a1a7fbeeu64, 0x3fe666666666666a];
    for (worlds, pin) in [vec![(&a, 0.3), (&b, 0.7)], vec![(&c, 0.5), (&d, 0.5)]].into_iter().zip(pins) {
        let r = belief_solve(&worlds, SideRef::P1, &bcfg(2, 3_000_000), &mut batch_leaf(hp_ratio_leaf));
        assert_eq!(r.depth_completed, 2);
        assert_eq!(r.value.unwrap().to_bits(), pin, "{:?}", r.value);
    }
    let fx = repro_fixtures();
    let worlds: Vec<(&Battle, f64)> = fx.iter().map(|b| (b, 1.0)).collect();
    let cfg = BeliefConfig { anytime: false, ..bcfg(2, 150_000) };
    let r = belief_solve(&worlds, SideRef::P1, &cfg, &mut batch_leaf(hp_ratio_leaf));
    assert_eq!(r.value.unwrap().to_bits(), 0xbfe5b2eaad36b779, "{:?}", r.value);
    assert_eq!((r.stats.solver.nodes_visited, r.stats.root_cells), (15465, 68));
    assert_eq!(r.stats.interior_menu_calls, 0);
}

/// Interior menus: a random top-k at depth 2 on the 2v2 fixtures finishes
/// inside its deadline, calls the menu at interior nodes only, and a
/// depth-1 search is unchanged by a node policy.
#[test]
fn interior_node_menus() {
    let fx = repro_fixtures();
    let worlds: Vec<(&Battle, f64)> = fx.iter().map(|b| (b, 1.0)).collect();
    let mk = |depth: u32, ms: u64, policy: Option<NodePolicy>| BeliefConfig {
        solver: SolverConfig {
            max_depth: depth,
            node_budget: u64::MAX,
            deadline: Some(Instant::now() + Duration::from_millis(ms)),
            chance_compression: Some(ChanceCompression { mass_eps: 0.02, max_combos: 64 }),
            ..SolverConfig::default()
        },
        anytime: true,
        node_policy: policy,
        ..BeliefConfig::default()
    };
    let rnd = |k| Some(NodePolicy::Random { seed: 7, k });
    // Depth 1: identical with and without a policy.
    let plain = belief_solve(&worlds, SideRef::P1, &BeliefConfig { anytime: false, ..bcfg(1, 2_000_000) }, &mut batch_leaf(hp_ratio_leaf));
    let menu = belief_solve(&worlds, SideRef::P1, &BeliefConfig { anytime: false, node_policy: rnd(3), ..bcfg(1, 2_000_000) }, &mut batch_leaf(hp_ratio_leaf));
    assert_eq!(plain.value.unwrap().to_bits(), menu.value.unwrap().to_bits());
    assert_eq!(menu.stats.interior_menu_calls, 0);
    // Depth 2 with k = 3 under a deadline.
    let budget = 8_000u64;
    let t0 = Instant::now();
    let r = belief_solve(&worlds, SideRef::P1, &mk(2, budget, rnd(3)), &mut batch_leaf(hp_ratio_leaf));
    let el = t0.elapsed();
    eprintln!(
        "depth {} in {el:?}: menu calls {} fallbacks {} leaf states {} batches {} nodes {} trunc {:?}",
        r.depth_completed, r.stats.interior_menu_calls, r.stats.interior_menu_fallbacks, r.stats.leaf_states, r.stats.leaf_batches, r.stats.solver.nodes_visited, r.truncated
    );
    assert!(el <= Duration::from_millis(budget + 300), "took {el:?}");
    assert!(r.chosen.is_some());
    assert!(r.stats.interior_menu_calls > 0);
    assert_eq!(r.stats.interior_menu_fallbacks, 0);
    assert_eq!(r.depth_completed, 2, "random k=3 depth 2 should finish in {budget} ms");
    // k at least every list size: the menu keeps everything (a no-op).
    let wide = belief_solve(&worlds, SideRef::P1, &BeliefConfig { anytime: false, node_policy: rnd(10_000), ..bcfg(2, 150_000) }, &mut batch_leaf(hp_ratio_leaf));
    assert!(wide.stats.interior_menu_calls > 0);
    assert_eq!(wide.stats.interior_menu_fallbacks, 0);
}
