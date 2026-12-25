//! A battle that keeps a protocol log and one that doesn't are the same battle: the whole
//! serialized state is compared after every step of random games, half of them with abilities
//! whose starts and ends depend on the order mons faint in.

use serde_json::Value;
use vgc_engine_core::{
    battle::{Battle, BattleConfig, StepResult},
    data::ability_id as A,
    protocol::{ProtocolOptions, ProtocolView},
    Choice, Format, Rng, SideRef,
};
use vgc_engine_golden::fuzz::{self, LearnsetCache};

const FAINT_ABILITIES: [u16; 12] = [
    A::NEUTRALIZINGGAS, A::NEUTRALIZINGGAS, A::NEUTRALIZINGGAS, A::INTIMIDATE, A::SUPREMEOVERLORD, A::SLOWSTART,
    A::SOULHEART, A::RECEIVER, A::INTREPIDSWORD, A::CLOUDNINE, A::TRACE, A::DROUGHT,
];

/// 400 games, or as many as `LOG_GAMES` says.
fn count() -> u64 {
    std::env::var("LOG_GAMES").ok().and_then(|n| n.parse().ok()).unwrap_or(400)
}

/// Where two states differ.
fn paths(x: &Value, y: &Value, at: String, out: &mut Vec<String>) {
    match (x, y) {
        (Value::Object(a), Value::Object(b)) => a.iter().for_each(|(k, v)| paths(v, b.get(k).unwrap_or(&Value::Null), format!("{at}.{k}"), out)),
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a.iter().zip(b).enumerate().for_each(|(i, (v, w))| paths(v, w, format!("{at}[{i}]"), out)),
        _ if x != y => out.push(format!("{at} {x} with a log {y}")),
        _ => {}
    }
}

fn games(n: u64, seed_of: impl Fn(u64) -> Rng) {
    let mut cache = LearnsetCache::new();
    let mut differ = Vec::new();
    // The last two: a gas that ends inside the residual, with a Slow Start it held back.
    for i in (0..n).chain([3238, 3388].into_iter().filter(|&i| i >= n)) {
        let seed = 77_000 + i;
        let format = if i % 4 == 3 { Format::Singles } else { Format::Doubles };
        let champions = i % 5 == 4;
        let id = if champions { "gen9championsvgc2026regmd" } else { "gen9doublescustomgame" };
        let (_, mut a) = fuzz::random_team(seed * 2, champions, &mut cache);
        let (_, mut b) = fuzz::random_team(seed * 2 + 1, champions, &mut cache);
        let mut picker = Rng::new(seed ^ 0xA5A5);
        if i % 2 == 0 {
            for m in a.iter_mut().chain(b.iter_mut()) {
                m.ability_id = FAINT_ABILITIES[picker.range(12) as usize];
                m.sync_ability();
            }
        }
        let cfg = BattleConfig { format, seed };
        let mut plain = Battle::with_rng(cfg.clone(), seed_of(seed), a.clone(), b.clone());
        plain.set_format_id(id);
        let opts = ProtocolOptions { timestamp: Some(0), ..ProtocolOptions::default() };
        let mut logged = Battle::with_protocol(cfg, seed_of(seed), a, b, &opts, id, None);
        let active = format.active_count();
        let (mut p1, mut p2): (Vec<Choice>, Vec<Choice>) = (Vec::new(), Vec::new());
        for step in 0..1000 {
            let (x, y) = (serde_json::to_value(&plain).unwrap(), serde_json::to_value(&logged).unwrap());
            if x != y {
                let mut at = Vec::new();
                paths(&x, &y, String::new(), &mut at);
                let log = logged.protocol_view(ProtocolView::Omniscient).unwrap_or_default();
                let turn = log.iter().rposition(|l| l.starts_with("|move|")).map_or(0, |k| k.saturating_sub(12));
                differ.push(format!("game {i} before step {step}: {}\n    {}", at.join(", "), log[turn..].join("\n    ")));
                break;
            }
            if plain.winner().is_some() {
                break;
            }
            fuzz::pick_side_choices(&plain, SideRef::P1, active, &mut picker, &mut p1);
            fuzz::pick_side_choices(&plain, SideRef::P2, active, &mut picker, &mut p2);
            let (r, l) = (plain.step(&p1, &p2), logged.step(&p1, &p2));
            assert_eq!(matches!(r, StepResult::Continue), matches!(l, StepResult::Continue), "game {i} step {step}");
        }
    }
    assert!(differ.is_empty(), "{} of {n} games differ:\n{}", differ.len(), differ.join("\n"));
}

#[test]
fn a_log_changes_nothing() {
    games(count(), Rng::new);
}

#[cfg(feature = "ps-rng")]
#[test]
fn a_log_changes_nothing_under_showdowns_dice() {
    games(count(), |s| Rng::ps(&format!("{},2,3,4", s as u16)).unwrap());
}

/// Two tied mons' Attract ends in the Update whose draws a held Starf Berry pulled forward:
/// the log's own shuffle for those two lines must not draw a second time.
#[cfg(feature = "ps-rng")]
#[test]
fn a_tied_attract_end_beside_a_starf_berry_draws_once() {
    use vgc_engine_core::TeamBuilder;
    let p1 = r#"[
        {"species":"nidoking","level":100,"gender":"M","ability":"rivalry","nature":"hardy","moves":["attract","memento","splash","protect"]},
        {"species":"blissey","level":100,"gender":"F","ability":"serenegrace","nature":"hardy","item":"starfberry","moves":["splash","protect","attract","softboiled"]},
        {"species":"snorlax","level":100,"gender":"M","ability":"immunity","nature":"hardy","moves":["splash","protect","rest","bodyslam"]}
    ]"#;
    let foe = r#"{"species":"sableye","level":100,"gender":"F","ability":"unnerve","nature":"hardy","moves":["splash","protect","recover","taunt"]}"#;
    let p2 = format!("[{foe},{foe}]");
    let hit = |slot| Some(vgc_engine_core::Target { side: SideRef::P2, slot });
    let mv = |actor_slot, move_slot, target| Choice::Move { actor_slot, move_slot, target };
    for seed in 1..=8 {
        let (a, b) = (TeamBuilder::from_json(p1).unwrap(), TeamBuilder::from_json(&p2).unwrap());
        let cfg = BattleConfig { format: Format::Doubles, seed };
        let dice = || Rng::ps(&format!("{seed},2,3,4")).unwrap();
        let id = "gen9doublescustomgame";
        let mut plain = Battle::with_rng(cfg.clone(), dice(), a.clone(), b.clone());
        plain.set_format_id(id);
        let opts = ProtocolOptions { timestamp: Some(0), ..ProtocolOptions::default() };
        let mut logged = Battle::with_protocol(cfg, dice(), a, b, &opts, id, None);
        for battle in [&mut plain, &mut logged] {
            let m = &mut battle.p1.team[1];
            m.current_hp = m.stats.hp / 8;
        }
        for (move_slot, target) in [(0, hit(0)), (0, hit(1)), (1, hit(0))] {
            let ours = [mv(0, move_slot, target), mv(1, 0, None)];
            let theirs = [mv(0, 0, None), mv(1, 0, None)];
            plain.step(&ours, &theirs);
            logged.step(&ours, &theirs);
        }
        let log = logged.protocol_view(ProtocolView::Omniscient).unwrap_or_default();
        assert_eq!(log.iter().filter(|l| l.contains("|-end|") && l.contains("|Attract|")).count(), 2, "{}", log.join("\n"));
        assert_eq!(serde_json::to_value(&plain).unwrap(), serde_json::to_value(&logged).unwrap(), "seed {seed}");
    }
}

/// The same in the residual: Future Sight sets off a Red Card, the drag takes the Attract's source out, and the
/// two tied mons' Attract ends in the Update whose draws a due Figy Berry pulled forward.
#[cfg(feature = "ps-rng")]
#[test]
fn a_tied_attract_end_after_a_residual_drag_draws_once() {
    use vgc_engine_core::TeamBuilder;
    let p1 = r#"[
        {"species":"gardevoir","level":100,"gender":"M","ability":"telepathy","nature":"hardy","moves":["attract","futuresight","splash"]},
        {"species":"salazzle","level":100,"gender":"M","ability":"corrosion","nature":"hardy","moves":["splash","superfang","toxic"]},
        {"species":"magikarp","level":100,"ability":"swiftswim","nature":"hardy","moves":["splash"]}
    ]"#;
    let p2 = r#"[
        {"species":"blissey","level":100,"gender":"F","ability":"serenegrace","item":"redcard","nature":"modest","moves":["splash"]},
        {"species":"blissey","level":100,"gender":"F","ability":"gluttony","item":"figyberry","nature":"modest","moves":["splash"]},
        {"species":"magikarp","level":100,"ability":"swiftswim","nature":"hardy","moves":["splash"]}
    ]"#;
    let mv = |actor_slot, move_slot, foe: u8| Choice::Move { actor_slot, move_slot, target: Some(vgc_engine_core::Target { side: SideRef::P2, slot: foe }) };
    let idle = |actor_slot| Choice::Move { actor_slot, move_slot: 0, target: None };
    let rest = |actor_slot| Choice::Move { actor_slot, move_slot: 2, target: None };
    let mut met = 0;
    for seed in 1..=24 {
        let (a, b) = (TeamBuilder::from_json(p1).unwrap(), TeamBuilder::from_json(p2).unwrap());
        let cfg = BattleConfig { format: Format::Doubles, seed };
        let dice = || Rng::ps(&format!("{seed},8,8,8")).unwrap();
        let id = "gen9doublescustomgame";
        let mut plain = Battle::with_rng(cfg.clone(), dice(), a.clone(), b.clone());
        plain.set_format_id(id);
        let opts = ProtocolOptions { timestamp: Some(0), ..ProtocolOptions::default() };
        let mut logged = Battle::with_protocol(cfg, dice(), a, b, &opts, id, None);
        for ours in [
            [mv(0, 0, 0), idle(1)], [mv(0, 0, 1), idle(1)], [mv(0, 1, 0), idle(1)],
            [rest(0), mv(1, 1, 1)], [rest(0), mv(1, 2, 1)], [idle(0), idle(1)], [idle(0), idle(1)],
        ] {
            let theirs = [idle(0), idle(1)];
            plain.step(&ours, &theirs);
            logged.step(&ours, &theirs);
            assert_eq!(serde_json::to_value(&plain).unwrap(), serde_json::to_value(&logged).unwrap(), "seed {seed}");
        }
        let log = logged.protocol_view(ProtocolView::Omniscient).unwrap_or_default();
        let ends = log.iter().filter(|l| l.contains("|-end|") && l.contains("|Attract|")).count();
        met += (ends == 2 && log.iter().any(|l| l.contains("|Figy Berry|[eat]"))) as u32;
    }
    assert!(met > 0, "no seed had both Attracts end beside an eaten Figy Berry");
}

/// A rise heard before the last foe fell to a Rocky Helmet is not copied any more, log or not
/// (sim/battle.ts boost: `!target.side.foePokemonLeft()`).
#[cfg(feature = "ps-rng")]
#[test]
fn no_copied_rise_after_the_last_foe_fell() {
    use vgc_engine_core::TeamBuilder;
    for (ability, item) in [("opportunist", "leftovers"), ("immunity", "mirrorherb")] {
        let p1 = format!(r#"[
            {{"species":"blissey","level":100,"gender":"F","ability":"serenegrace","nature":"hardy","item":"rockyhelmet","moves":["splash"]}},
            {{"species":"snorlax","level":100,"gender":"M","ability":"{ability}","nature":"hardy","item":"{item}","moves":["splash"]}}
        ]"#);
        let p2 = r#"[
            {"species":"lucario","level":100,"gender":"M","ability":"innerfocus","nature":"hardy","moves":["poweruppunch","splash"]},
            {"species":"crobat","level":100,"gender":"M","ability":"infiltrator","nature":"hardy","moves":["memento","splash"]}
        ]"#;
        let mv = |actor_slot, target| Choice::Move { actor_slot, move_slot: 0, target };
        let hit = Some(vgc_engine_core::Target { side: SideRef::P1, slot: 0 });
        let (a, b) = (TeamBuilder::from_json(&p1).unwrap(), TeamBuilder::from_json(p2).unwrap());
        let cfg = BattleConfig { format: Format::Doubles, seed: 1 };
        let dice = || Rng::ps("1,2,3,4").unwrap();
        let id = "gen9doublescustomgame";
        let mut plain = Battle::with_rng(cfg.clone(), dice(), a.clone(), b.clone());
        plain.set_format_id(id);
        let opts = ProtocolOptions { timestamp: Some(0), ..ProtocolOptions::default() };
        let mut logged = Battle::with_protocol(cfg, dice(), a, b, &opts, id, None);
        for battle in [&mut plain, &mut logged] {
            battle.p2.team[0].current_hp = 1;
            battle.step(&[mv(0, None), mv(1, None)], &[mv(0, hit), mv(1, hit)]);
        }
        let log = logged.protocol_view(ProtocolView::Omniscient).unwrap_or_default().join("\n");
        assert!(log.contains("|-boost|p2a: Lucario|atk|1") && log.contains("|win|"), "{log}");
        assert_eq!(plain.p1.team[1].boosts, [0; 7], "{ability} {item}");
        assert_eq!(serde_json::to_value(&plain).unwrap(), serde_json::to_value(&logged).unwrap(), "{ability} {item}");
    }
}
