//! Accuracy round 12 (docs/accuracy/2026-12-24-rare-cases.md): state that has to
//! outlive a save, and a few of the mechanics themselves. The rest is in
//! `tools/protocol/ps-suite/`.

use super::*;
use crate::choice::{Choice, Target};
use crate::team::TeamBuilder;

fn foe(slot: u8) -> Option<Target> {
    Some(Target { side: SideRef::P2, slot })
}

fn ours(slot: u8) -> Option<Target> {
    Some(Target { side: SideRef::P1, slot })
}

fn mv(slot: u8, move_slot: u8, target: Option<Target>) -> Choice {
    Choice::Move { actor_slot: slot, move_slot, target }
}

fn doubles(p1: &str, p2: &str, seed: u64) -> Battle {
    Battle::new(
        BattleConfig { format: Format::Doubles, seed },
        TeamBuilder::from_json(p1).unwrap(),
        TeamBuilder::from_json(p2).unwrap(),
    )
}

fn reload(b: &Battle) -> Battle {
    serde_json::from_str(&serde_json::to_string(b).unwrap()).unwrap()
}

const IDLE: &str = r#"[{"species":"snorlax","level":50,"ability":"thickfat","moves":["splash","tackle"]},
    {"species":"blissey","level":50,"ability":"naturalcure","moves":["splash","tackle"]}]"#;

#[test]
fn a_reload_does_not_end_neutralizing_gas_twice() {
    // sim/battle.ts faintMessages: the gas ends once, with its holder's faint, and the
    // foe's Intimidate starts then. The holder stays in its slot when nobody replaces it.
    let mut b = doubles(
        r#"[{"species":"weezinggalar","level":50,"ability":"neutralizinggas","moves":["splash"]},
            {"species":"blissey","level":50,"ability":"naturalcure","moves":["splash"]}]"#,
        r#"[{"species":"incineroar","level":50,"ability":"intimidate","moves":["darkestlariat","splash"]},
            {"species":"snorlax","level":50,"ability":"thickfat","moves":["splash"]}]"#,
        3,
    );
    b.p1.team[0].current_hp = 1;
    b.step(&[mv(0, 0, None), mv(1, 0, None)], &[mv(0, 0, ours(0)), mv(1, 0, None)]);
    assert!(!b.p1.team[0].is_alive());
    assert_eq!(b.p1.team[1].boosts[0], -1, "Intimidate once the gas is gone");
    for _ in 0..2 {
        b = reload(&b);
        b.step(&[mv(1, 0, None)], &[mv(0, 1, None), mv(1, 0, None)]);
    }
    assert_eq!(b.p1.team[1].boosts[0], -1, "and only then");
}

#[test]
fn retaliate_doubles_for_a_faint_last_turn_not_for_an_older_one() {
    // data/moves.ts retaliate onBasePower, sim/battle.ts nextTurn.
    let p1 = r#"[{"species":"snorlax","level":50,"ability":"thickfat","moves":["retaliate","splash"]},
        {"species":"blissey","level":50,"ability":"naturalcure","moves":["splash"]},
        {"species":"miltank","level":50,"ability":"sapsipper","moves":["splash"]}]"#;
    let p2 = r#"[{"species":"aggron","level":50,"ability":"sturdy","moves":["splash"]},
        {"species":"snorlax","level":50,"ability":"thickfat","moves":["bodyslam","splash"]}]"#;
    let hit = |b: &mut Battle, p1c: &[Choice]| {
        let hp = b.p2.team[0].current_hp;
        b.step(p1c, &[mv(0, 0, None), mv(1, 1, None)]);
        hp - b.p2.team[0].current_hp
    };
    // A position whose third Pokemon fell some time ago: 70 power.
    let mut plain = doubles(p1, p2, 5);
    let mut old = plain.clone();
    old.p1.team[2].current_hp = 0;
    old.p1.team[2].fainted = true;
    let base = hit(&mut plain, &[mv(0, 0, foe(0)), mv(1, 0, None)]);
    assert!(base > 0);
    assert_eq!(hit(&mut old, &[mv(0, 0, foe(0)), mv(1, 0, None)]), base);
    // The partner fell last turn: about twice as much.
    let mut fresh = doubles(p1, p2, 5);
    fresh.decision_phases = true;
    fresh.p1.team[1].current_hp = 1;
    fresh.step(&[mv(0, 1, None), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, ours(1))]);
    assert!(!fresh.p1.team[1].is_alive());
    let mut fresh = reload(&fresh);
    assert!(fresh.needs_replacements());
    fresh.step(&[Choice::Switch { actor_slot: 1, team_index: 2 }], &[]);
    let doubled = hit(&mut fresh, &[mv(0, 0, foe(0)), mv(1, 0, None)]);
    assert!(doubled as f32 > base as f32 * 1.5, "{doubled} against {base}");
}

#[test]
fn sturdy_holds_against_a_future_sight() {
    // data/abilities.ts sturdy onDamage, data/conditions.ts futuremove onEnd.
    let mut b = doubles(
        r#"[{"species":"mewtwo","level":100,"ability":"pressure","moves":["futuresight","splash"]},
            {"species":"blissey","level":50,"ability":"naturalcure","moves":["splash"]}]"#,
        r#"[{"species":"geodude","level":5,"ability":"sturdy","moves":["splash"]},
            {"species":"snorlax","level":50,"ability":"thickfat","moves":["splash"]}]"#,
        1,
    );
    b.step(&[mv(0, 0, foe(0)), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    for _ in 0..2 {
        b.step(&[mv(0, 1, None), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    }
    assert_eq!(b.p2.team[0].current_hp, 1);
}

#[test]
fn magic_guard_stops_liquid_ooze_from_strength_sap() {
    // data/abilities.ts liquidooze onSourceTryHeal, magicguard onDamage.
    let team = |ability: &str| {
        format!(
            r#"[{{"species":"clefable","level":50,"ability":"{ability}","moves":["strengthsap"]}},
            {{"species":"blissey","level":50,"ability":"naturalcure","moves":["splash"]}}]"#
        )
    };
    let ooze = r#"[{"species":"tentacruel","level":50,"ability":"liquidooze","moves":["splash"]},
        {"species":"snorlax","level":50,"ability":"thickfat","moves":["splash"]}]"#;
    let after = |ability: &str| {
        let mut b = doubles(&team(ability), ooze, 2);
        b.step(&[mv(0, 0, foe(0)), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
        b.p1.team[0].stats.hp - b.p1.team[0].current_hp
    };
    assert_eq!(after("magicguard"), 0);
    assert!(after("unaware") > 0);
}

#[test]
fn the_tt_key_tells_a_recent_faint_apart_where_retaliate_can_run() {
    let with = r#"[{"species":"snorlax","level":50,"ability":"thickfat","moves":["metronome"]},
        {"species":"blissey","level":50,"ability":"naturalcure","moves":["splash"]}]"#;
    for (team, differ) in [(with, true), (IDLE, false)] {
        let mut a = doubles(team, IDLE, 1);
        a.p1.team[1].current_hp = 0;
        a.p1.team[1].fainted = true;
        let mut b = a.clone();
        b.fainted_seen = [1, 0];
        assert_eq!(a.canonical_hash() != b.canonical_hash(), differ);
        assert_eq!(a.canonical_hash_reference() != b.canonical_hash_reference(), differ);
    }
}

#[test]
fn a_flower_gift_partner_the_same_spread_move_fells_still_counts() {
    // sim/battle-actions.ts spreadMoveHit: every target's damage comes before any HP loss.
    let taken = |cherrim_hp: Option<u16>| {
        let mut b = doubles(
            r#"[{"species":"cherrimsunshine","level":50,"ability":"flowergift","moves":["splash"]},
                {"species":"blissey","level":50,"ability":"naturalcure","moves":["splash"]}]"#,
            r#"[{"species":"gardevoir","level":50,"ability":"trace","moves":["dazzlinggleam"]},
                {"species":"snorlax","level":50,"ability":"thickfat","moves":["splash"]}]"#,
            3,
        );
        b.set_weather(crate::weather::Weather::Sun);
        b.weather_turns = 5;
        if let Some(hp) = cherrim_hp {
            b.p1.team[0].current_hp = hp;
        }
        b.step(&[mv(0, 0, None), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
        assert_eq!(b.p1.team[0].is_alive(), cherrim_hp.is_none());
        b.p1.team[1].stats.hp - b.p1.team[1].current_hp
    };
    assert!(taken(None) > 0);
    assert_eq!(taken(Some(1)), taken(None));
}
