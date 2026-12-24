//! `Battle::reseed`: a clone copies the PRNG, a reseeded clone does not.

use super::*;
use crate::choice::{Choice, Target};
use crate::team::TeamBuilder;

const P1: &str = r#"[{"species":"garchomp","level":50,"ability":"roughskin","moves":["earthquake"]}]"#;
const P2: &str = r#"[{"species":"blissey","level":50,"ability":"naturalcure","moves":["splash"]}]"#;

fn battle(seed: u64) -> Battle {
    Battle::new(
        BattleConfig { format: Format::Singles, seed },
        TeamBuilder::from_json(P1).unwrap(),
        TeamBuilder::from_json(P2).unwrap(),
    )
}

/// Blissey's HP after one Earthquake: varies with the damage roll and crit.
fn hp_after_hit(mut b: Battle) -> u16 {
    let foe = Some(Target { side: SideRef::P2, slot: 0 });
    b.step(
        &[Choice::Move { actor_slot: 0, move_slot: 0, target: foe }],
        &[Choice::Move { actor_slot: 0, move_slot: 0, target: None }],
    );
    b.side(SideRef::P2).active_mon(0).unwrap().current_hp
}

#[test]
fn clone_repeats_the_roll_and_reseed_changes_it() {
    let b = battle(1);
    let real = hp_after_hit(b.clone());
    assert!(real < b.side(SideRef::P2).active_mon(0).unwrap().current_hp);

    // A plain clone sees the real game's dice.
    for _ in 0..8 {
        assert_eq!(hp_after_hit(b.clone()), real);
    }

    // Reseeded clones roll their own: 16 damage rolls plus crits.
    let mut seen = std::collections::BTreeSet::new();
    for s in 0..32u64 {
        let mut c = b.clone();
        c.reseed(s);
        seen.insert(hp_after_hit(c));
    }
    assert!(seen.len() >= 4, "reseeded clones gave {seen:?}");
}

#[test]
fn same_reseed_reproduces_and_keeps_the_hash() {
    let b = battle(1);
    for s in [0u64, 7, u64::MAX] {
        let mut x = b.clone();
        let mut y = b.clone();
        x.reseed(s);
        y.reseed(s);
        assert_eq!(x.canonical_hash(), b.canonical_hash());
        assert_eq!(x.seed(), 1);
        assert_eq!(hp_after_hit(x), hp_after_hit(y));
    }
}

#[test]
fn reseed_keeps_the_rng_family() {
    // Start elsewhere so a reseed that kept the old state would fail.
    let mut b = battle(1);
    b.set_rng(Rng::ps_gen5([9, 9, 9, 9]));
    b.reseed(0x0001_0002_0003_0004);
    let mut want = battle(1);
    want.set_rng(Rng::ps_gen5([1, 2, 3, 4]));
    assert!(matches!(b.rng(), Rng::PsGen5(_)));
    assert_eq!(hp_after_hit(b), hp_after_hit(want));

    let mut o = battle(1);
    o.set_rng(Rng::oracle(Vec::new()));
    o.reseed(9);
    assert!(matches!(o.rng(), Rng::Splitmix(9)));
}

#[cfg(feature = "ps-rng")]
#[test]
fn reseed_on_a_ps_battle_stays_on_ps() {
    for (start, s, want) in [
        ("sodium,00000000000000000000000000000001", 0xabcdu64, "sodium,0000000000000000000000000000abcd"),
        ("1,2,3,4", 0x0005_0006_0007_0008, "5,6,7,8"),
    ] {
        let mut b = battle(1);
        b.set_rng(Rng::ps(start).unwrap());
        b.reseed(s);
        assert!(b.rng().is_ps());
        let got = b.rng_mut().ps_mut().unwrap().seed_string();
        if want.starts_with("sodium,") {
            // seed_string prints the full 64-digit key: the 32 given, then zeros.
            assert_eq!(got, format!("{want:0<71}"));
        } else {
            assert_eq!(got, want);
        }

        let mut fresh = battle(1);
        fresh.set_rng(Rng::ps(want).unwrap());
        assert_eq!(hp_after_hit(b), hp_after_hit(fresh));
    }
}
