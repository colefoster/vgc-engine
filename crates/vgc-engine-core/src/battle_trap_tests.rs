//! Move traps: Mean Look / Block, Jaw Lock, Fairy Lock (PS data/moves.ts,
//! data/conditions.ts `trapped`).

use super::*;
use crate::choice::{Choice, Target};
use crate::pokemon::VolatileKind;
use crate::team::TeamBuilder;

fn t(side: SideRef, slot: u8) -> Target {
    Target { side, slot }
}

fn mv(slot: u8, move_slot: u8, target: Option<Target>) -> Choice {
    Choice::Move { actor_slot: slot, move_slot, target }
}

fn foe() -> Option<Target> {
    Some(t(SideRef::P2, 0))
}

fn logged(format: Format, p1: &str, p2: &str, seed: u64) -> Battle {
    use crate::protocol::{ProtocolMode, ProtocolOptions};
    let opts = ProtocolOptions { timestamp: Some(1), ..ProtocolOptions::new(ProtocolMode::Ps) };
    let id = if format == Format::Singles { "singles" } else { "doubles" };
    Battle::with_protocol(
        BattleConfig { format, seed },
        crate::rng::Rng::new(seed),
        TeamBuilder::from_json(p1).unwrap(),
        TeamBuilder::from_json(p2).unwrap(),
        &opts,
        id,
        None,
    )
}

fn log_lines(b: &Battle) -> Vec<String> {
    b.protocol_view(crate::protocol::ProtocolView::Omniscient).unwrap()
}

fn can_switch(b: &Battle, side: SideRef, slot: u8) -> bool {
    let mut lc = Vec::new();
    b.legal_choices_into(side, slot, &mut lc);
    lc.iter().any(|c| matches!(c, Choice::Switch { .. }))
}

const TRAPPER: &str = r#"[{"species":"umbreon","level":50,"ability":"synchronize","moves":["meanlook","block","perishsong","splash"]},
    {"species":"blissey","level":50,"ability":"naturalcure","moves":["splash","roar"]}]"#;
const VICTIM: &str = r#"[{"species":"snorlax","level":50,"ability":"thickfat","moves":["splash","uturn","batonpass","substitute"]},
    {"species":"pikachu","level":50,"ability":"static","moves":["splash"]}]"#;

// ---- Mean Look / Block ----

#[test]
fn mean_look_traps_the_target_and_removes_its_switches() {
    // PS data/moves.ts:11492 meanlook onHit: target.addVolatile('trapped',
    // source, move, 'trapper'); data/conditions.ts trapped onStart
    // `-activate|trapped`, onTrapPokemon tryTrap().
    let mut b = logged(Format::Singles, TRAPPER, VICTIM, 1);
    assert!(can_switch(&b, SideRef::P2, 0));
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert!(b.is_trapped(SideRef::P2, 0));
    assert!(!can_switch(&b, SideRef::P2, 0), "no switch while trapped");
    assert!(log_lines(&b).iter().any(|l| l == "|-activate|p2a: Snorlax|trapped"));
    // The trapper itself is free.
    assert!(can_switch(&b, SideRef::P1, 0));
}

#[test]
fn block_traps_like_mean_look() {
    // PS data/moves.ts:1511 block: the same onHit as Mean Look.
    let mut b = logged(Format::Singles, TRAPPER, VICTIM, 1);
    b.step(&[mv(0, 1, foe())], &[mv(0, 0, None)]);
    assert!(b.is_trapped(SideRef::P2, 0));
    assert!(!can_switch(&b, SideRef::P2, 0));
}

#[test]
fn a_commanded_dondozo_cannot_switch_even_with_shed_shell() {
    // PS data/conditions.ts:813-828 commanded: onTrapPokemon sets `trapped`
    // after Shed Shell's handler, and without the Ghost check of tryTrap.
    let mut b = logged(Format::Singles, TRAPPER, VICTIM, 1);
    b.p2.team[0].commanded = true;
    assert!(!can_switch(&b, SideRef::P2, 0));
    b.p2.team[0].item_id = data::item_id::SHEDSHELL;
    b.p2.team[0].sync_item();
    assert!(!can_switch(&b, SideRef::P2, 0));
}

#[test]
fn a_tatsugiri_that_faints_in_the_mouth_is_replaced() {
    // PS faintMessages: clearVolatile ends `commanding` (sim/battle.ts), so the
    // slot gets a switch request while its Dondozo stays in.
    let p1 = r#"[{"species":"dondozo","level":50,"ability":"unaware","moves":["splash"]},
        {"species":"tatsugiri","level":50,"ability":"commander","moves":["splash"]},
        {"species":"blissey","level":50,"ability":"naturalcure","moves":["splash"]}]"#;
    for phases in [false, true] {
        let mut b = logged(Format::Doubles, p1, VICTIM, 1);
        b.decision_phases = phases;
        assert!(b.p1.team[1].commanding);
        b.p1.team[1].current_hp = 1;
        b.p1.team[1].status = Status::Burn;
        b.sync_status_dot_bit(SideRef::P1, 1);
        b.step(&[mv(0, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
        assert!(!b.p1.team[1].is_alive() && b.p1.team[0].is_alive());
        assert_eq!(b.legal_choices(SideRef::P1, 1), [Choice::Switch { actor_slot: 1, team_index: 2 }], "phases {phases}");
        assert!(b.p1.team[0].commanded, "Dondozo keeps its volatile");
    }
}

#[test]
fn torment_and_cannot_use_twice_moves_are_not_offered_again() {
    // data/moves.ts torment onDisableMove; the cantusetwice check of
    // sim/battle.ts endTurn (Gigaton Hammer, Blood Moon).
    let p1 = r#"[{"species":"tinkaton","level":50,"ability":"owntempo","moves":["gigatonhammer","splash"]}]"#;
    let mut b = logged(Format::Singles, p1, VICTIM, 1);
    let offered = |b: &Battle, slot: u8| {
        b.legal_choices(SideRef::P1, 0).iter().any(|c| matches!(c, Choice::Move { move_slot, .. } if *move_slot == slot))
    };
    b.p2.team[0].stats.hp = 900;
    b.p2.team[0].current_hp = 900;
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert!(!offered(&b, 0) && offered(&b, 1), "Gigaton Hammer twice in a row");
    b.step(&[mv(0, 1, None)], &[mv(0, 0, None)]);
    assert!(offered(&b, 0) && offered(&b, 1));
    let _ = b.p1.team[0].volatiles.add(crate::pokemon::Volatile { kind: VolatileKind::Torment, turns_remaining: 0, payload: 0 });
    assert!(offered(&b, 0) && !offered(&b, 1), "Torment");
}

#[test]
fn a_commanded_dondozo_does_not_leave_by_its_own_move() {
    // sim/battle-actions.ts runMoveEffects: no switchFlag while `commanded`;
    // Teleport then did nothing and fails.
    for (k, id) in ["uturn", "partingshot", "teleport", "chillyreception"].into_iter().enumerate() {
        let p1 = format!(r#"[{{"species":"dondozo","level":50,"ability":"unaware","moves":["{id}"]}},
            {{"species":"tatsugiri","level":50,"ability":"commander","moves":["splash"]}},
            {{"species":"blissey","level":50,"ability":"naturalcure","moves":["splash"]}}]"#);
        let mut b = logged(Format::Doubles, &p1, VICTIM, 1);
        assert!(b.p1.team[0].commanded);
        let c = mv(0, 0, if k < 2 { foe() } else { None });
        assert!(b.mid_turn_picks(SideRef::P1, c).is_empty(), "{id}: no pick to make");
        b.step(&[c, Choice::Switch { actor_slot: 0, team_index: 2 }], &[mv(0, 0, None), mv(1, 0, None)]);
        assert_eq!(b.p1.active[0], 0, "{id}");
        let failed = log_lines(&b).iter().any(|l| l == "|-fail|p1a: Dondozo");
        assert_eq!(failed, id == "teleport", "{id}: {:?}", log_lines(&b));
    }
}

#[test]
fn mean_look_fails_on_a_ghost() {
    // Since Showdown 75b873fd9 Mean Look's onTryImmunity runs
    // runTrappingImmunity: a Ghost target is immune in hitStepTryImmunity,
    // which prints `-immune` (data/moves.ts meanlook, sim/battle-actions.ts).
    let p2 = r#"[{"species":"gengar","level":50,"ability":"cursedbody","moves":["splash"]},
        {"species":"pikachu","level":50,"ability":"static","moves":["splash"]}]"#;
    let mut b = logged(Format::Singles, TRAPPER, p2, 1);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert!(!b.p2.team[0].volatiles.has(VolatileKind::Trapped));
    assert!(can_switch(&b, SideRef::P2, 0));
    let log = log_lines(&b);
    assert!(log.iter().any(|l| l == "|-immune|p2a: Gengar"), "{log:?}");
    assert!(!log.iter().any(|l| l.starts_with("|-fail|")), "{log:?}");
}

#[test]
fn mean_look_fails_on_an_already_trapped_target() {
    // addVolatile returns false on an existing `trapped` (no onRestart).
    let mut b = logged(Format::Singles, TRAPPER, VICTIM, 1);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    b.step(&[mv(0, 1, foe())], &[mv(0, 0, None)]);
    let log = log_lines(&b);
    let fails = log.iter().filter(|l| *l == "|-fail|p1a: Umbreon").count();
    assert_eq!(fails, 1, "{log:?}");
    assert!(b.is_trapped(SideRef::P2, 0));
}

#[test]
fn mean_look_is_stopped_by_a_substitute() {
    // No bypasssub: substitute onTryPrimaryHit fails the move.
    let mut b = logged(Format::Singles, TRAPPER, VICTIM, 1);
    b.p2.team[0].set_substitute_hp(50);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert!(!b.is_trapped(SideRef::P2, 0));
}

#[test]
fn mean_look_trap_ends_when_its_source_leaves() {
    // sim/pokemon.ts clearVolatile -> removeLinkedVolatiles: the trapper's
    // switch-out deletes the linked `trapped`.
    let mut b = logged(Format::Singles, TRAPPER, VICTIM, 1);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert!(b.is_trapped(SideRef::P2, 0));
    b.step(&[Choice::Switch { actor_slot: 0, team_index: 1 }], &[mv(0, 0, None)]);
    assert!(!b.p2.team[0].volatiles.has(VolatileKind::Trapped));
    assert!(can_switch(&b, SideRef::P2, 0), "released");
}

#[test]
fn shed_shell_escapes_mean_look() {
    // data/items.ts shedshell onTrapPokemon (priority -10): trapped = false.
    let p2 = r#"[{"species":"snorlax","level":50,"ability":"thickfat","item":"shedshell","moves":["splash"]},
        {"species":"pikachu","level":50,"ability":"static","moves":["splash"]}]"#;
    let mut b = logged(Format::Singles, TRAPPER, p2, 1);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert!(b.p2.team[0].volatiles.has(VolatileKind::Trapped), "the volatile still lands");
    assert!(can_switch(&b, SideRef::P2, 0));
}

#[test]
fn a_trapped_mon_still_pivots_out_with_u_turn() {
    // selfSwitch ignores trapping (sim/battle-actions.ts switchIn path).
    let mut b = logged(Format::Singles, TRAPPER, VICTIM, 1);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    b.step(
        &[mv(0, 3, None)],
        &[mv(0, 1, Some(t(SideRef::P1, 0))), Choice::Switch { actor_slot: 0, team_index: 1 }],
    );
    assert_eq!(b.p2.active[0], 1, "U-turn switched the trapped mon out");
}

#[test]
fn baton_pass_leaves_the_trap_behind() {
    // `trapped` is noCopy (data/conditions.ts), so copyVolatileFrom skips it.
    let mut b = logged(Format::Singles, TRAPPER, VICTIM, 1);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    b.step(&[mv(0, 3, None)], &[mv(0, 2, None), Choice::Switch { actor_slot: 0, team_index: 1 }]);
    assert_eq!(b.p2.active[0], 1, "Baton Pass switched the trapped mon out");
    assert!(!b.p2.team[1].volatiles.has(VolatileKind::Trapped));
    assert!(can_switch(&b, SideRef::P2, 0));
}

#[test]
fn roar_drags_out_a_trapped_mon() {
    // dragIn does not consult trapping (sim/battle-actions.ts dragIn).
    let p1 = r#"[{"species":"umbreon","level":50,"ability":"synchronize","nature":"timid","evs":{"spe":252},"moves":["meanlook","roar"]}]"#;
    let mut b = logged(Format::Singles, p1, VICTIM, 1);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert!(b.is_trapped(SideRef::P2, 0));
    b.step(&[mv(0, 1, foe())], &[mv(0, 0, None)]);
    assert_eq!(b.p2.active[0], 1, "Roar dragged the trapped mon out");
}

#[test]
fn eject_button_switches_out_a_trapped_holder() {
    // data/items.ts ejectbutton onAfterMoveSecondary checks canSwitch only.
    let p1 = r#"[{"species":"umbreon","level":50,"ability":"synchronize","moves":["meanlook","tackle"]}]"#;
    let p2 = r#"[{"species":"snorlax","level":50,"ability":"thickfat","item":"ejectbutton","moves":["splash"]},
        {"species":"pikachu","level":50,"ability":"static","moves":["splash"]}]"#;
    let mut b = logged(Format::Singles, p1, p2, 1);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert!(b.is_trapped(SideRef::P2, 0));
    b.step(&[mv(0, 1, foe())], &[mv(0, 0, None)]);
    assert_eq!(b.p2.active[0], 1, "Eject Button switched the trapped holder out");
}

#[test]
fn perish_song_faints_a_mean_looked_mon() {
    // data/moves.ts perishsong: perish3 on every active; the trapped foe
    // cannot leave and faints at the count's end (data/conditions.ts
    // perishsong onEnd faint).
    let mut b = logged(Format::Singles, TRAPPER, VICTIM, 1);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    b.step(&[mv(0, 2, None)], &[mv(0, 0, None)]);
    for _ in 0..2 {
        assert!(!can_switch(&b, SideRef::P2, 0));
        b.step(&[mv(0, 3, None)], &[mv(0, 0, None)]);
    }
    assert!(!can_switch(&b, SideRef::P2, 0));
    b.step(&[mv(0, 3, None)], &[mv(0, 0, None)]);
    assert!(!b.p2.team[0].is_alive(), "perish count ran out on the trapped foe");
    assert!(!b.p1.team[0].is_alive(), "and on the trapper");
}

#[test]
fn mean_look_in_doubles_hits_the_chosen_foe_and_can_target_an_ally() {
    let p1 = r#"[{"species":"umbreon","level":50,"ability":"synchronize","moves":["meanlook"]},
        {"species":"blissey","level":50,"ability":"naturalcure","moves":["splash"]},
        {"species":"pikachu","level":50,"ability":"static","moves":["splash"]}]"#;
    let p2 = r#"[{"species":"snorlax","level":50,"ability":"thickfat","moves":["splash"]},
        {"species":"rillaboom","level":50,"ability":"grassysurge","moves":["splash"]},
        {"species":"pikachu","level":50,"ability":"static","moves":["splash"]}]"#;
    let mut b = logged(Format::Doubles, p1, p2, 1);
    b.step(&[mv(0, 0, Some(t(SideRef::P2, 1))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert!(b.is_trapped(SideRef::P2, 1));
    assert!(!b.is_trapped(SideRef::P2, 0));
    // An ally trap is released when the (same-side) source leaves.
    b.step(&[mv(0, 0, Some(t(SideRef::P1, 1))), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert!(b.is_trapped(SideRef::P1, 1));
    b.step(&[Choice::Switch { actor_slot: 0, team_index: 2 }, mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert!(!b.is_trapped(SideRef::P1, 1));
    assert!(!b.is_trapped(SideRef::P2, 1));
}

// ---- Jaw Lock ----

const BITER: &str = r#"[{"species":"tyranitar","level":50,"ability":"unnerve","moves":["jawlock","splash"]},
    {"species":"blissey","level":50,"ability":"naturalcure","moves":["splash"]}]"#;
const BITTEN: &str = r#"[{"species":"snorlax","level":50,"ability":"thickfat","moves":["splash","uturn"],"evs":{"hp":252,"def":252}},
    {"species":"pikachu","level":50,"ability":"static","moves":["splash"]}]"#;

#[test]
fn jaw_lock_traps_both_user_and_target() {
    // PS data/moves.ts:9789 jawlock onHit: source first, then target.
    let mut b = logged(Format::Singles, BITER, BITTEN, 1);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert!(b.is_trapped(SideRef::P1, 0) && b.is_trapped(SideRef::P2, 0));
    assert!(!can_switch(&b, SideRef::P1, 0) && !can_switch(&b, SideRef::P2, 0));
    let log = log_lines(&b);
    let user = log.iter().position(|l| l == "|-activate|p1a: Tyranitar|trapped");
    let target = log.iter().position(|l| l == "|-activate|p2a: Snorlax|trapped");
    assert!(user.is_some() && target.is_some() && user < target, "{log:?}");
}

#[test]
fn jaw_lock_traps_neither_when_either_is_a_ghost() {
    // Since Showdown 75b873fd9 (data/moves.ts jawlock onHit) Jaw Lock traps
    // neither side if either one fails runTrappingImmunity.
    let ghost_target = r#"[{"species":"gengar","level":50,"ability":"cursedbody","moves":["splash"],"evs":{"hp":252,"def":252}},
        {"species":"pikachu","level":50,"ability":"static","moves":["splash"]}]"#;
    let mut b = logged(Format::Singles, BITER, ghost_target, 1);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert!(!b.is_trapped(SideRef::P1, 0), "user not trapped");
    assert!(!b.p2.team[0].volatiles.has(VolatileKind::Trapped), "Ghost target not trapped");

    let ghost_user = r#"[{"species":"gengar","level":50,"ability":"cursedbody","moves":["jawlock"]},
        {"species":"blissey","level":50,"ability":"naturalcure","moves":["splash"]}]"#;
    let mut b = logged(Format::Singles, ghost_user, BITTEN, 1);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert!(!b.p1.team[0].volatiles.has(VolatileKind::Trapped), "Ghost user not trapped");
    assert!(!b.is_trapped(SideRef::P2, 0), "target not trapped");
}

#[test]
fn jaw_lock_releases_the_user_when_the_target_leaves() {
    // The target U-turns out (selfSwitch ignores the trap); its link on the
    // user is removed with it.
    let mut b = logged(Format::Singles, BITER, BITTEN, 1);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    b.step(&[mv(0, 1, None)], &[mv(0, 1, Some(t(SideRef::P1, 0))), Choice::Switch { actor_slot: 0, team_index: 1 }]);
    assert_eq!(b.p2.active[0], 1);
    assert!(!b.p1.team[0].volatiles.has(VolatileKind::Trapped));
    assert!(can_switch(&b, SideRef::P1, 0), "user released");
}

#[test]
fn jaw_lock_that_kos_traps_nobody() {
    // addVolatile: a fainted holder (`!this.hp`) and a fainted linked
    // source (`linkedStatus && !source.hp`) both fail.
    let mut b = logged(Format::Singles, BITER, BITTEN, 1);
    b.p2.team[0].current_hp = 1;
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert!(!b.p2.team[0].is_alive());
    assert!(!b.p1.team[0].volatiles.has(VolatileKind::Trapped));
}

#[test]
fn jaw_lock_into_a_substitute_traps_nobody() {
    // The Substitute's HIT_SUBSTITUTE drops the target before runMoveEffects.
    let mut b = logged(Format::Singles, BITER, BITTEN, 1);
    b.p2.team[0].set_substitute_hp(200);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert!(!b.p1.team[0].volatiles.has(VolatileKind::Trapped));
    assert!(!b.p2.team[0].volatiles.has(VolatileKind::Trapped));
}

// ---- Fairy Lock ----

#[test]
fn fairy_lock_traps_every_active_for_the_next_turn_only() {
    // PS data/moves.ts:5050 fairylock: pseudoWeather duration 2, field
    // onTrapPokemon tryTrap() on every active; Ghosts are immune.
    let p1 = r#"[{"species":"klefki","level":50,"ability":"prankster","moves":["fairylock","splash"]},
        {"species":"snorlax","level":50,"ability":"thickfat","moves":["splash"]},
        {"species":"blissey","level":50,"ability":"naturalcure","moves":["splash"]}]"#;
    let p2 = r#"[{"species":"rillaboom","level":50,"ability":"overgrow","moves":["splash"]},
        {"species":"gengar","level":50,"ability":"cursedbody","moves":["splash"]},
        {"species":"pikachu","level":50,"ability":"static","moves":["splash"]}]"#;
    let mut b = logged(Format::Doubles, p1, p2, 1);
    b.step(&[mv(0, 0, None), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    assert!(log_lines(&b).iter().any(|l| l == "|-fieldactivate|move: Fairy Lock"));
    assert!(!can_switch(&b, SideRef::P1, 0) && !can_switch(&b, SideRef::P1, 1));
    assert!(!can_switch(&b, SideRef::P2, 0), "Rillaboom locked");
    assert!(can_switch(&b, SideRef::P2, 1), "Gengar (Ghost) free");
    let b2: Battle = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
    assert_eq!(b2.fairy_lock_turns, 1, "round-trips");
    // Used again while it is up: addPseudoWeather fails -> `-fail`.
    b.step(&[mv(0, 0, None), mv(1, 0, None)], &[mv(0, 0, None), mv(1, 0, None)]);
    let log = log_lines(&b);
    assert_eq!(log.iter().filter(|l| *l == "|-fieldactivate|move: Fairy Lock").count(), 1, "{log:?}");
    assert!(log.iter().any(|l| l == "|-fail|p1a: Klefki"), "{log:?}");
    // It ended at the second turn's residual.
    assert_eq!(b.fairy_lock_turns, 0);
    assert!(can_switch(&b, SideRef::P1, 0) && can_switch(&b, SideRef::P2, 0));
}

#[test]
fn shed_shell_escapes_fairy_lock() {
    let p1 = r#"[{"species":"klefki","level":50,"ability":"prankster","moves":["fairylock"]},
        {"species":"snorlax","level":50,"ability":"thickfat","moves":["splash"]}]"#;
    let p2 = r#"[{"species":"rillaboom","level":50,"ability":"overgrow","item":"shedshell","moves":["splash"]},
        {"species":"pikachu","level":50,"ability":"static","moves":["splash"]}]"#;
    let mut b = logged(Format::Singles, p1, p2, 1);
    b.step(&[mv(0, 0, None)], &[mv(0, 0, None)]);
    assert!(!can_switch(&b, SideRef::P1, 0));
    assert!(can_switch(&b, SideRef::P2, 0));
}

/// Slot 0 pivots and takes its partner, slot 1 takes the bench, as `joint_actions`
/// lists it. When slot 0 goes first its partner is still out, so it takes the bench
/// and slot 1 gets the mon that left: never one mon in both slots.
#[test]
fn a_pick_still_on_the_field_becomes_the_first_one_on_the_bench() {
    let sw = |actor_slot, team_index| Choice::Switch { actor_slot, team_index };
    for phases in [true, false] {
        for foe in ["protect", "splash"] {
            for picks in [[1u8, 2], [2, 0]] {
                let p1 = TeamBuilder::from_json(r#"[
                    {"species":"jolteon","level":50,"moves":["uturn"]},
                    {"species":"slowbro","level":50,"moves":["uturn"]},
                    {"species":"clefable","level":50,"moves":["splash"]}
                ]"#).unwrap();
                let p2 = TeamBuilder::from_json(&format!(r#"[
                    {{"species":"snorlax","level":50,"moves":["{foe}"]}},
                    {{"species":"blissey","level":50,"moves":["splash"]}}
                ]"#)).unwrap();
                let mut b = Battle::new(BattleConfig { format: Format::Doubles, seed: 1 }, p1, p2);
                b.decision_phases = phases;
                let aim = |actor_slot, slot| Choice::Move { actor_slot, move_slot: 0, target: Some(Target { side: SideRef::P2, slot }) };
                let foes = [Choice::Move { actor_slot: 0, move_slot: 0, target: None }, Choice::Move { actor_slot: 1, move_slot: 0, target: None }];
                b.step(&[aim(0, 0), aim(1, 1), sw(0, picks[0]), sw(1, picks[1])], &foes);
                let out = [b.p1.active[0], b.p1.active[1]];
                assert_ne!(out[0], out[1], "{foe}, picks {picks:?}, phases {phases}");
                // Protect stops Jolteon: Slowbro's pick of it falls to Clefable.
                let want = if foe == "protect" { [0, 2] } else { [2, 0] };
                assert_eq!(out, want, "{foe}, picks {picks:?}, phases {phases}");
            }
        }
    }
}

/// spreadMoveHit gives a commanded user no switchFlag, Revival Blessing's included
/// (sim/battle-actions.ts runMoveEffects).
#[test]
fn a_commanded_dondozo_revives_nobody() {
    let p1 = TeamBuilder::from_json(r#"[
        {"species":"dondozo","level":50,"ability":"oblivious","moves":["revivalblessing"]},
        {"species":"tatsugiri","level":50,"ability":"commander","moves":["splash"]},
        {"species":"eevee","level":50,"moves":["splash"]}
    ]"#).unwrap();
    let p2 = TeamBuilder::from_json(r#"[
        {"species":"snorlax","level":50,"moves":["splash"]},
        {"species":"blissey","level":50,"moves":["splash"]}
    ]"#).unwrap();
    for phases in [true, false] {
        let mut b = Battle::new(BattleConfig { format: Format::Doubles, seed: 1 }, p1.clone(), p2.clone());
        b.decision_phases = phases;
        assert!(b.p1.team[0].commanded, "Tatsugiri is in the mouth");
        b.p1.team[2].current_hp = 0;
        b.p1.team[2].fainted = true;
        let mv = |actor_slot| Choice::Move { actor_slot, move_slot: 0, target: None };
        assert!(b.mid_turn_picks(SideRef::P1, mv(0)).is_empty(), "no pick to make");
        b.step(&[mv(0), Choice::Pass { actor_slot: 1 }], &[mv(0), mv(1)]);
        assert!(!b.p1.team[2].is_alive(), "phases {phases}");
    }
}

/// The flung Pecha Berry cures its target; debug builds check status_dot at the residual.
#[test]
fn a_cure_from_a_flung_berry_ends_the_status_bit() {
    let p1 = TeamBuilder::from_json(r#"[{"species":"garchomp","level":50,"item":"pechaberry","moves":["fling"]}]"#).unwrap();
    let p2 = TeamBuilder::from_json(r#"[{"species":"snorlax","level":50,"moves":["splash"]}]"#).unwrap();
    let mut b = Battle::new(BattleConfig { format: Format::Singles, seed: 1 }, p1, p2);
    b.p2.team[0].status = Status::Poison;
    b.sync_status_dot_bit(SideRef::P2, 0);
    b.step(&[mv(0, 0, foe())], &[mv(0, 0, None)]);
    assert_eq!(b.p2.team[0].status, Status::None);
    assert_eq!(b.residual_index.status_dot, 0);
}
