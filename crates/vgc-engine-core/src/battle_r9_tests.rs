//! Accuracy round 9 (docs/accuracy/fix-log.md).

use super::*;
use crate::choice::{Choice, Target};
use crate::team::TeamBuilder;

fn t(side: SideRef, slot: u8) -> Target {
    Target { side, slot }
}

fn mv(slot: u8, move_slot: u8, target: Option<Target>) -> Choice {
    Choice::Move { actor_slot: slot, move_slot, target }
}

#[cfg(feature = "ps-rng")]
fn ps_doubles(p1: &str, p2: &str) -> Battle {
    let mut rng = crate::rng::Rng::ps("sodium,00000000000000000000000000000007").unwrap();
    rng.ps_mut().unwrap().enable_trace();
    Battle::with_rng(
        BattleConfig { format: Format::Doubles, seed: 0 },
        rng,
        TeamBuilder::from_json(p1).unwrap(),
        TeamBuilder::from_json(p2).unwrap(),
    )
}

#[cfg(feature = "ps-rng")]
#[test]
fn ps_rng_a_charged_move_resolves_at_its_stored_target_without_a_draw() {
    // sim/side.ts:675-688: a mon locked into a two-turn move gets an action
    // with targetLoc = its stored target, so resolveAction
    // (sim/battle-queue.ts) makes no getRandomTarget draw for it.
    let mut b = ps_doubles(
        r#"[{"species":"archaludon","level":50,"moves":["electroshot"]},{"species":"snorlax","level":50,"moves":["calmmind"]}]"#,
        r#"[{"species":"blissey","level":50,"moves":["calmmind"]},{"species":"chansey","level":50,"moves":["calmmind"]}]"#,
    );
    b.step(&[mv(0, 0, Some(t(SideRef::P2, 0))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert!(b.p1.team[0].charging_turns > 0, "Electro Shot should be charging");
    let _ = b.rng_mut().ps_mut().unwrap().take_trace();
    b.step(&[mv(0, 0, None), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    let trace = b.rng_mut().ps_mut().unwrap().take_trace().unwrap();
    assert_eq!(trace.iter().filter(|d| d.op == "random_target").count(), 0);
}

fn doubles(p1: &str, p2: &str, seed: u64) -> Battle {
    Battle::new(
        BattleConfig { format: Format::Doubles, seed },
        TeamBuilder::from_json(p1).unwrap(),
        TeamBuilder::from_json(p2).unwrap(),
    )
}

// ---- Battle start: the leads' SwitchIn handlers run in Speed order ----
//
// sim/battle-actions.ts:172-184 runSwitch batches every pending switch-in
// and runs their SwitchIn handlers through a speed-sorted fieldEvent, so the
// slowest Surge / weather setter goes last and its field effect stays.

#[test]
fn battle_start_surges_resolve_fastest_first_so_the_slowest_wins() {
    // P1 Pincurchin (Electric Surge, base 15 Spe) is far slower than P2
    // Rillaboom (Grassy Surge, base 85): Grassy goes up first, then Electric.
    let b = doubles(
        r#"[{"species":"pincurchin","level":50,"ability":"electricsurge","moves":["protect"]},{"species":"snorlax","level":50,"moves":["protect"]}]"#,
        r#"[{"species":"rillaboom","level":50,"ability":"grassysurge","moves":["protect"]},{"species":"chansey","level":50,"moves":["protect"]}]"#,
        1,
    );
    assert_eq!(b.terrain, crate::terrain::Terrain::Electric);
}

// ---- Sucker Punch checks the target it actually hits ----
//
// runMove retargets a move aimed at a fainted foe (sim/battle.ts:2437
// getTarget) and useMoveInner applies redirection before the move's onTry
// (data/moves.ts suckerpunch onTry), so the "is it attacking" check reads the
// retargeted / redirected target.

#[test]
fn sucker_punch_at_a_fainted_foe_checks_the_retargeted_foe() {
    // Weavile's Ice Shard KOs the level-1 Magikarp first; Kingambit's Sucker
    // Punch aimed at that slot retargets to Snorlax, which is attacking.
    let mut b = doubles(
        r#"[{"species":"kingambit","level":50,"moves":["suckerpunch"]},{"species":"weavile","level":50,"moves":["iceshard"]}]"#,
        r#"[{"species":"magikarp","level":1,"moves":["splash"]},{"species":"snorlax","level":50,"moves":["tackle"]}]"#,
        3,
    );
    b.step(
        &[mv(0, 0, Some(t(SideRef::P2, 0))), mv(1, 0, Some(t(SideRef::P2, 0)))],
        &[mv(0, 0, None), mv(1, 0, Some(t(SideRef::P1, 1)))],
    );
    assert!(!b.p2.team[0].is_alive(), "Ice Shard should KO the Magikarp");
    let snorlax = &b.p2.team[1];
    assert!(snorlax.current_hp < snorlax.stats.hp, "Sucker Punch should hit the attacking Snorlax");
}

// ---- Toxic: floor(maxhp / 16) * stage ----
//
// data/conditions.ts:159 tox onResidual:
// `this.damage(this.clampIntRange(pokemon.baseMaxhp / 16, 1) * stage)`;
// clampIntRange floors before the multiply.

#[test]
fn toxic_damage_floors_the_sixteenth_before_multiplying() {
    let mut b = doubles(
        r#"[{"species":"snorlax","level":50,"moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        r#"[{"species":"blissey","level":50,"moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        1,
    );
    let hp = b.p1.team[0].stats.hp;
    assert!(hp % 16 >= 8, "fixture needs maxhp % 16 >= 8 (got {hp})");
    b.p1.team[0].status = crate::pokemon::Status::Toxic;
    b.p1.team[0].set_toxic_counter(2);
    b.sync_status_dot_bit(SideRef::P1, 0);
    let before = b.p1.team[0].current_hp;
    b.step(&[mv(0, 0, None), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert_eq!(before - b.p1.team[0].current_hp, (hp / 16) * 2);
}

// ---- A gained ability's onStart runs (Skill Swap, Role Play, Trace) ----
//
// Pokemon.setAbility runs the new ability's Start event (sim/pokemon.ts:1943);
// Battle.skillSwap does so for both mons (sim/battle.ts:1311).

#[test]
fn skill_swapped_psychic_surge_sets_the_terrain() {
    // Alakazam Skill Swaps with Indeedee (terrain cleared first): the
    // Psychic Surge it gains sets Psychic Terrain.
    let mut b = doubles(
        r#"[{"species":"alakazam","level":50,"ability":"innerfocus","moves":["skillswap"]},{"species":"snorlax","level":50,"moves":["splash"]}]"#,
        r#"[{"species":"indeedee","level":50,"ability":"psychicsurge","moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        1,
    );
    b.terrain = crate::terrain::Terrain::None;
    b.terrain_turns = 0;
    b.sync_weather_terrain_cache();
    b.step(&[mv(0, 0, Some(t(SideRef::P2, 0))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert_eq!(b.p1.team[0].effective_ability_id(), data::ability_id::PSYCHICSURGE);
    assert_eq!(b.terrain, crate::terrain::Terrain::Psychic);
}

#[test]
fn traced_drought_sets_the_sun() {
    // Gardevoir switches in against two Drought leads (weather cleared
    // first) and traces Drought, whose onStart sets the sun.
    let mut b = doubles(
        r#"[{"species":"snorlax","level":50,"moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]},{"species":"gardevoir","level":50,"ability":"trace","moves":["splash"]}]"#,
        r#"[{"species":"torkoal","level":50,"ability":"drought","moves":["splash"]},{"species":"ninetales","level":50,"ability":"drought","moves":["splash"]}]"#,
        1,
    );
    b.weather = crate::weather::Weather::None;
    b.weather_turns = 0;
    b.sync_weather_terrain_cache();
    b.step(&[Choice::Switch { actor_slot: 0, team_index: 2 }, mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert_eq!(b.p1.team[2].effective_ability_id(), data::ability_id::DROUGHT);
    assert_eq!(b.weather, crate::weather::Weather::Sun);
}

// ---- Trace / Mummy / Wandering Spirit set the current ability only ----
//
// setAbility changes `pokemon.ability`, not `baseAbility`; switching out
// restores the base (sim/pokemon.ts clearVolatile: `this.ability =
// this.baseAbility`).

#[test]
fn a_traced_ability_is_lost_on_switch_out() {
    let mut b = doubles(
        r#"[{"species":"snorlax","level":50,"moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]},{"species":"gardevoir","level":50,"ability":"trace","moves":["splash"]}]"#,
        r#"[{"species":"torkoal","level":50,"ability":"drought","moves":["splash"]},{"species":"ninetales","level":50,"ability":"drought","moves":["splash"]}]"#,
        1,
    );
    b.step(&[Choice::Switch { actor_slot: 0, team_index: 2 }, mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert_eq!(b.p1.team[2].effective_ability_id(), data::ability_id::DROUGHT);
    b.step(&[Choice::Switch { actor_slot: 0, team_index: 0 }, mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert_eq!(b.p1.team[2].effective_ability_id(), data::ability_id::TRACE);
}

// ---- Trace copies from a foe holding Ability Shield ----
//
// Ability Shield (data/items.ts:2-17) only has onSetAbility, which blocks a
// change to the HOLDER's ability; it has no onCopyAbility. Trace
// (data/abilities.ts:5136-5145) filters candidates on the noTrace / noability
// flags only, samples one and calls `pokemon.setAbility(ability, target)`,
// whose SetAbility event runs on the Trace user (sim/pokemon.ts:1915-1931).
// So a shielded foe stays a candidate; a shielded Trace user copies nothing
// (`ability_shield_blocks_trace_on_user` in battle.rs).

const TRACE_SHIELD_P1: &str = r#"[{"species":"porygon2","level":50,"ability":"trace","moves":["splash"]},{"species":"snorlax","level":50,"ability":"thickfat","moves":["splash"]}]"#;
const TRACE_SHIELD_P2: &str = r#"[{"species":"miltank","level":50,"ability":"sapsipper","moves":["splash"]},{"species":"lanturn","level":50,"ability":"voltabsorb","item":"abilityshield","moves":["splash"]}]"#;

#[test]
fn trace_copies_a_shielded_lone_foe_and_uses_it() {
    // Singles: Porygon2 traces Volt Absorb off the shielded Lanturn, so
    // Lanturn's Thunderbolt is absorbed (no damage, no paralysis).
    for seed in 0..8 {
        let mut b = Battle::new(
            BattleConfig { format: Format::Singles, seed },
            TeamBuilder::from_json(r#"[{"species":"porygon2","level":50,"ability":"trace","moves":["splash"]}]"#).unwrap(),
            TeamBuilder::from_json(r#"[{"species":"lanturn","level":50,"ability":"voltabsorb","item":"abilityshield","moves":["thunderbolt"]}]"#).unwrap(),
        );
        assert_eq!(b.p1.team[0].effective_ability_id(), data::ability_id::VOLTABSORB, "seed {seed}");
        b.step(&[mv(0, 0, None)], &[mv(0, 0, Some(t(SideRef::P1, 0)))]);
        let porygon = &b.p1.team[0];
        assert_eq!(porygon.current_hp, porygon.stats.hp, "seed {seed}: Thunderbolt should be absorbed");
        assert_eq!(porygon.status, crate::pokemon::Status::None, "seed {seed}");
        // The shield stays on its holder and its own ability is untouched.
        assert_eq!(b.p2.team[0].effective_ability_id(), data::ability_id::VOLTABSORB);
    }
}

#[test]
fn trace_keeps_a_shielded_foe_in_the_sample() {
    // Doubles, two candidates: Miltank (p2a, Sap Sipper) and the shielded
    // Lanturn (p2b, Volt Absorb). The keyed pick (turn 1, holder p1a, Trace,
    // Ability) selects either one and is consumed.
    use crate::rng::{Rng, RngDecision, RngEvent, RngKey, NO_SLOT};
    let key = RngKey { turn: 1, actor: 0, target: NO_SLOT, move_id: data::ability_id::TRACE, decision: RngDecision::Ability };
    for (pick, want) in [(0, data::ability_id::SAPSIPPER), (1, data::ability_id::VOLTABSORB)] {
        let mut table = std::collections::HashMap::new();
        table.insert(key, std::collections::VecDeque::from([RngEvent::Range(pick)]));
        let mut b = Battle::with_rng(
            BattleConfig { format: Format::Doubles, seed: 0 },
            Rng::oracle_keyed(table, 0),
            TeamBuilder::from_json(TRACE_SHIELD_P1).unwrap(),
            TeamBuilder::from_json(TRACE_SHIELD_P2).unwrap(),
        );
        assert_eq!(b.p1.team[0].effective_ability_id(), want, "pick {pick}");
        assert!(b.rng().keyed_leftovers().unwrap().iter().all(|(k, _)| *k != key), "pick {pick}: not consumed");
        let misses = b.rng_mut().take_miss_log().unwrap();
        assert!(misses.iter().all(|m| m.key.move_id != data::ability_id::TRACE || m.key.decision != RngDecision::Ability));
    }
}

#[test]
fn trace_draws_over_both_candidates_with_a_shielded_foe() {
    // The chance enumeration's recording pass sees one Trace draw over two
    // outcomes (the shielded foe included).
    use crate::rng::{DrawSpace, Rng, RngDecision};
    let mut b = Battle::with_rng(
        BattleConfig { format: Format::Doubles, seed: 0 },
        Rng::recording(7),
        TeamBuilder::from_json(TRACE_SHIELD_P1).unwrap(),
        TeamBuilder::from_json(TRACE_SHIELD_P2).unwrap(),
    );
    let log = b.rng_mut().take_recording_log().unwrap();
    let traces: Vec<_> = log
        .iter()
        .filter(|d| d.key.move_id == data::ability_id::TRACE && d.key.decision == RngDecision::Ability)
        .collect();
    assert_eq!(traces.len(), 1, "{log:?}");
    assert_eq!((traces[0].key.turn, traces[0].key.actor), (1, 0));
    assert_eq!(traces[0].space, DrawSpace::UniformRange(2));
}

#[cfg(feature = "ps-rng")]
#[test]
fn ps_rng_trace_samples_a_shielded_foe() {
    // PS `this.sample(possibleTargets)` over both foes: one `random(0, 2)`
    // draw, and its result picks the copied ability.
    for seed in 1..=8 {
        let mut rng = crate::rng::Rng::ps(&format!("sodium,{seed:032x}")).unwrap();
        rng.ps_mut().unwrap().enable_trace();
        let mut b = Battle::with_rng(
            BattleConfig { format: Format::Doubles, seed: 0 },
            rng,
            TeamBuilder::from_json(TRACE_SHIELD_P1).unwrap(),
            TeamBuilder::from_json(TRACE_SHIELD_P2).unwrap(),
        );
        let trace = b.rng_mut().ps_mut().unwrap().take_trace().unwrap();
        let samples: Vec<_> = trace.iter().filter(|d| d.op == "sample").collect();
        assert_eq!(samples.len(), 1, "seed {seed}: {trace:?}");
        assert_eq!((samples[0].a, samples[0].b), (0, 2), "seed {seed}");
        let want = [data::ability_id::SAPSIPPER, data::ability_id::VOLTABSORB][samples[0].result as usize];
        assert_eq!(b.p1.team[0].effective_ability_id(), want, "seed {seed}");
    }
}

#[test]
fn a_mummy_ability_is_lost_on_switch_out() {
    let mut b = doubles(
        r#"[{"species":"snorlax","level":50,"ability":"thickfat","moves":["crunch"]},{"species":"chansey","level":50,"moves":["splash"]},{"species":"blissey","level":50,"moves":["splash"]}]"#,
        r#"[{"species":"cofagrigus","level":50,"ability":"mummy","moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        1,
    );
    b.step(&[mv(0, 0, Some(t(SideRef::P2, 0))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert_eq!(b.p1.team[0].effective_ability_id(), data::ability_id::MUMMY);
    b.step(&[Choice::Switch { actor_slot: 0, team_index: 2 }, mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert_eq!(b.p1.team[0].effective_ability_id(), data::ability_id::THICKFAT);
}

// ---- Hit-time ability checks read the current ability ----
//
// PS runEvent / hasAbility read pokemon.getAbility() (the current, possibly
// swapped ability), e.g. data/abilities.ts soundproof onTryHit.

#[test]
fn a_skill_swapped_soundproof_blocks_sound_moves() {
    let mut b = doubles(
        r#"[{"species":"alakazam","level":50,"ability":"innerfocus","moves":["skillswap","splash"]},{"species":"snorlax","level":50,"moves":["splash"]}]"#,
        r#"[{"species":"exploud","level":50,"ability":"soundproof","moves":["splash"]},{"species":"exploud","level":50,"ability":"scrappy","moves":["hypervoice","splash"]}]"#,
        1,
    );
    b.step(&[mv(0, 0, Some(t(SideRef::P2, 0))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 1, None)]);
    assert_eq!(b.p1.team[0].effective_ability_id(), data::ability_id::SOUNDPROOF);
    let before = b.p1.team[0].current_hp;
    b.step(&[mv(0, 1, None), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert!(b.p1.team[1].current_hp < b.p1.team[1].stats.hp, "Hyper Voice should hit Snorlax");
    assert_eq!(b.p1.team[0].current_hp, before, "Soundproof (swapped in) blocks Hyper Voice");
}

// ---- Single-target status moves resolve their target like attacks ----
//
// runMove's getTarget retargets a fainted foe (sim/battle.ts:2437) or keeps
// a fainted ally (the move then fails), and useMoveInner's RedirectTarget
// (Follow Me / Rage Powder, data/moves.ts followme onFoeRedirectTarget)
// applies to status moves too. Magic Bounce reflects only the move aimed at
// its holder (data/abilities.ts magicbounce onTryHit).

#[test]
fn follow_me_redirects_a_status_move() {
    let mut b = doubles(
        r#"[{"species":"indeedeef","level":50,"ability":"owntempo","moves":["followme"]},{"species":"snorlax","level":50,"moves":["splash"]}]"#,
        r#"[{"species":"arbok","level":50,"ability":"intimidate","moves":["glare"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        1,
    );
    b.step(&[mv(0, 0, None), mv(1, 0, None)], &[mv(0, 0, Some(t(SideRef::P1, 1))), mv(1, 0, None)]);
    assert_eq!(b.p1.team[0].status, crate::pokemon::Status::Paralysis, "Glare redirected to Follow Me's user");
    assert_eq!(b.p1.team[1].status, crate::pokemon::Status::None);
}

#[test]
fn magic_bounce_reflects_only_the_move_aimed_at_its_holder() {
    let mut b = doubles(
        r#"[{"species":"arbok","level":50,"ability":"intimidate","moves":["glare"]},{"species":"snorlax","level":50,"moves":["splash"]}]"#,
        r#"[{"species":"hatterene","level":50,"ability":"magicbounce","moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        1,
    );
    b.step(&[mv(0, 0, Some(t(SideRef::P2, 1))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert_eq!(b.p2.team[1].status, crate::pokemon::Status::Paralysis, "Glare at Chansey lands");
    assert_eq!(b.p1.team[0].status, crate::pokemon::Status::None, "nothing bounced back");
}

// ---- Explosion / Self-Destruct / Misty Explosion faint the user ----
//
// sim/battle-actions.ts:500: `if (move.selfdestruct === 'always')
// this.battle.faint(pokemon, pokemon, move)` before the hit, so the user
// faints even when every target protects.

#[test]
fn explosion_faints_its_user_even_into_protect() {
    let mut b = doubles(
        r#"[{"species":"snorlax","level":50,"moves":["explosion"]},{"species":"chansey","level":50,"moves":["splash"]},{"species":"blissey","level":50,"moves":["splash"]}]"#,
        r#"[{"species":"snorlax","level":50,"moves":["protect"]},{"species":"chansey","level":50,"moves":["protect"]}]"#,
        1,
    );
    b.step(&[mv(0, 0, None), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert!(!b.p1.team[0].is_alive(), "Explosion's user faints");
    assert_eq!(b.p2.team[0].current_hp, b.p2.team[0].stats.hp);
}

#[test]
fn a_protected_magic_bounce_holder_does_not_reflect() {
    let mut b = doubles(
        r#"[{"species":"arbok","level":50,"ability":"intimidate","moves":["glare"]},{"species":"snorlax","level":50,"moves":["splash"]}]"#,
        r#"[{"species":"hatterene","level":50,"ability":"magicbounce","moves":["protect"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        1,
    );
    b.step(&[mv(0, 0, Some(t(SideRef::P2, 0))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert_eq!(b.p1.team[0].status, crate::pokemon::Status::None, "Protect blocks before Magic Bounce");
    assert_eq!(b.p2.team[0].status, crate::pokemon::Status::None);
}

// ---- Partial trap and Leech Seed need a live source ----
//
// data/conditions.ts:238 partiallytrapped onResidual ends silently when the
// source is no longer active or has fainted; data/moves.ts leechseed
// onResidual does nothing when the mon in the seeder's slot has fainted.

fn trap_battle() -> Battle {
    doubles(
        r#"[{"species":"toxapex","level":50,"moves":["infestation","splash"]},{"species":"snorlax","level":50,"moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        r#"[{"species":"blissey","level":50,"moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        1,
    )
}

#[test]
fn partial_trap_ends_when_its_source_switches_out() {
    let mut b = trap_battle();
    b.step(&[mv(0, 0, Some(t(SideRef::P2, 0))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert!(b.p2.team[0].volatiles.has(crate::pokemon::VolatileKind::PartialTrap));
    let before = b.p2.team[0].current_hp;
    b.step(&[Choice::Switch { actor_slot: 0, team_index: 2 }, mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert_eq!(b.p2.team[0].current_hp, before, "no Infestation chip once Toxapex left");
    assert!(!b.p2.team[0].volatiles.has(crate::pokemon::VolatileKind::PartialTrap));
}

#[test]
fn leech_seed_does_nothing_while_the_seeders_slot_is_fainted() {
    let mut b = doubles(
        r#"[{"species":"ferrothorn","level":50,"moves":["leechseed"]},{"species":"snorlax","level":50,"moves":["splash"]}]"#,
        r#"[{"species":"blissey","level":50,"moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        1,
    );
    b.step(&[mv(0, 0, Some(t(SideRef::P2, 0))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert!(b.p2.team[0].volatiles.has(crate::pokemon::VolatileKind::LeechSeed), "Leech Seed should land");
    b.p1.team[0].current_hp = 0;
    b.p1.team[0].fainted = true;
    let before = b.p2.team[0].current_hp;
    b.step(&[Choice::Pass { actor_slot: 0 }, mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert_eq!(b.p2.team[0].current_hp, before, "nothing to leech into");
}

// ---- Knock Off removes the item after the DamagingHit reactions ----
//
// data/mods/champions/scripts.ts spreadMoveHit: runEvent('DamagingHit')
// (Rocky Helmet, Rough Skin ...) runs before the move's AfterHit (Knock Off
// takes the item), and the pinch-berry Update comes after both.

#[test]
fn knock_off_into_rocky_helmet_still_takes_the_helmet_damage() {
    let mut b = doubles(
        r#"[{"species":"incineroar","level":50,"moves":["knockoff"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        r#"[{"species":"snorlax","level":50,"item":"rockyhelmet","moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        1,
    );
    b.step(&[mv(0, 0, Some(t(SideRef::P2, 0))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert_eq!(b.p2.team[0].item_id, u16::MAX, "Knock Off removes the helmet");
    let inc = &b.p1.team[0];
    assert_eq!(inc.stats.hp - inc.current_hp, inc.stats.hp / 6, "Rocky Helmet hits first");
}

#[test]
fn knock_off_takes_a_sitrus_berry_before_it_can_be_eaten() {
    let mut b = doubles(
        r#"[{"species":"incineroar","level":50,"moves":["knockoff"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        r#"[{"species":"snorlax","level":50,"item":"sitrusberry","moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        1,
    );
    b.p2.team[0].current_hp = b.p2.team[0].stats.hp / 2 + 5;
    let before = b.p2.team[0].current_hp;
    b.step(&[mv(0, 0, Some(t(SideRef::P2, 0))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert_eq!(b.p2.team[0].item_id, u16::MAX);
    assert!(b.p2.team[0].current_hp < before, "no Sitrus heal");
}

// ---- Lum Berry cures confusion ----
//
// data/items.ts lumberry: onUpdate eats when `pokemon.status ||
// pokemon.volatiles['confusion']`; onEat cures both.

#[test]
fn lum_berry_cures_confusion() {
    let mut b = doubles(
        r#"[{"species":"gengar","level":50,"moves":["swagger"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        r#"[{"species":"snorlax","level":50,"item":"lumberry","moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        1,
    );
    b.set_force_accuracy_hit(Some(true));
    b.step(&[mv(0, 0, Some(t(SideRef::P2, 0))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert!(!b.p2.team[0].volatiles.has(crate::pokemon::VolatileKind::Confusion), "Lum Berry cures confusion");
    assert_eq!(b.p2.team[0].item_id, u16::MAX, "and is eaten");
}

#[cfg(feature = "ps-rng")]
#[test]
fn ps_rng_a_charged_move_draws_no_target_in_the_first_resort() {
    // The re-sort before the first move runs getActionSpeed -> getTarget per
    // queued move; the locked move's stored target is alive, so no draw.
    let mut b = ps_doubles(
        r#"[{"species":"archaludon","level":50,"moves":["electroshot"]},{"species":"snorlax","level":50,"moves":["calmmind"]}]"#,
        r#"[{"species":"blissey","level":50,"moves":["calmmind"]},{"species":"chansey","level":50,"moves":["calmmind"]}]"#,
    );
    b.step(&[mv(0, 0, Some(t(SideRef::P2, 0))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    let _ = b.rng_mut().ps_mut().unwrap().take_trace();
    b.step(&[mv(0, 0, None), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    let trace = b.rng_mut().ps_mut().unwrap().take_trace().unwrap();
    assert_eq!(trace.iter().filter(|d| d.op == "get_target").count(), 0);
}

#[cfg(feature = "ps-rng")]
#[test]
fn ps_rng_a_non_ghost_curse_draws_no_target() {
    // Champions Curse is a self move for a non-Ghost user: neither
    // resolveAction nor the re-sort's getTarget draws for it.
    let mut b = ps_doubles(
        r#"[{"species":"snorlax","level":50,"moves":["curse"]},{"species":"chansey","level":50,"moves":["calmmind"]}]"#,
        r#"[{"species":"blissey","level":50,"moves":["calmmind"]},{"species":"chansey","level":50,"moves":["calmmind"]}]"#,
    );
    b.champions = true;
    let _ = b.rng_mut().ps_mut().unwrap().take_trace();
    b.step(&[mv(0, 0, None), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    let trace = b.rng_mut().ps_mut().unwrap().take_trace().unwrap();
    assert_eq!(trace.iter().filter(|d| d.op == "get_target" || d.op == "random_target").count(), 0);
}

#[cfg(feature = "ps-rng")]
#[test]
fn ps_rng_tied_replacements_draw_an_insert_choice() {
    // Two equally fast replacements: the second instaswitch's runSwitch ties
    // the first in insertChoice (sim/battle-queue.ts), one random(0, 2).
    let draws = |p1_bench: &str| {
        let mut b = ps_doubles(
            &format!(r#"[{{"species":"snorlax","level":50,"moves":["splash"]}},{{"species":"chansey","level":50,"moves":["splash"]}},{{"species":"blissey","level":50,"moves":["splash"]}},{p1_bench}]"#),
            r#"[{"species":"blissey","level":50,"moves":["splash"]},{"species":"chansey","level":50,"moves":["splash"]}]"#,
        );
        b.decision_phases = true;
        for i in 0..2 {
            b.p1.team[i].current_hp = 0;
            b.p1.team[i].fainted = true;
        }
        let _ = b.rng_mut().ps_mut().unwrap().take_trace();
        b.step(
            &[Choice::Switch { actor_slot: 0, team_index: 2 }, Choice::Switch { actor_slot: 1, team_index: 3 }],
            &[Choice::Pass { actor_slot: 0 }, Choice::Pass { actor_slot: 1 }],
        );
        let trace = b.rng_mut().ps_mut().unwrap().take_trace().unwrap();
        trace.iter().filter(|d| d.op == "insert_choice").count()
    };
    assert_eq!(draws(r#"{"species":"blissey","level":50,"moves":["splash"]}"#), 1);
    assert_eq!(draws(r#"{"species":"snorlax","level":50,"moves":["splash"]}"#), 0);
}

#[cfg(feature = "ps-rng")]
#[test]
fn ps_rng_a_recharging_mon_redraws_its_target_in_every_get_target() {
    // A mon recharging from Hyper Beam acts with 'recharge', a move not in
    // the dex: it keeps its last target loc (no resolveAction draw), but its
    // undefined target never validates, so each getTarget draws a randomFoe.
    let mut b = ps_doubles(
        r#"[{"species":"snorlax","level":50,"moves":["hyperbeam"]},{"species":"chansey","level":50,"moves":["calmmind"]}]"#,
        r#"[{"species":"blissey","level":50,"moves":["calmmind"]},{"species":"chansey","level":50,"moves":["calmmind"]}]"#,
    );
    b.p1.team[0].must_recharge = true;
    b.p1.team[0].last_used_move_slot = 0;
    b.p1.team[0].last_used_move_target = 2;
    let _ = b.rng_mut().ps_mut().unwrap().take_trace();
    b.step(&[mv(0, 0, None), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    let trace = b.rng_mut().ps_mut().unwrap().take_trace().unwrap();
    assert_eq!(trace.iter().filter(|d| d.op == "random_target").count(), 0);
    assert!(trace.iter().filter(|d| d.op == "get_target").count() >= 2, "resolveAction and the first re-sort");
}
