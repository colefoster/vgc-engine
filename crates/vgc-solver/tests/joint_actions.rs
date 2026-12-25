//! `joint_actions` against the two judges of a side's turn: Showdown's own
//! choice rules (`PsSession::choose`, sim/side.ts) and
//! `Battle::check_choices_strict`. Every joint listed must be accepted, and a
//! side that has something to choose must get a joint.

use vgc_engine_core::battle::{Battle, BattleConfig, StepResult};
use vgc_engine_core::ps_request::{ReqState, SideReq};
use vgc_engine_core::ps_session::PsSession;
use vgc_engine_core::{Choice, Format, Pokemon, ProtocolMode, ProtocolOptions, Rng, SideRef, TeamBuilder};
use vgc_solver::joint_actions;

const SIDES: [SideRef; 2] = [SideRef::P1, SideRef::P2];

fn team(mons: &[&str]) -> Vec<Pokemon> {
    let text: Vec<String> = mons
        .iter()
        .map(|m| {
            let (head, moves) = m.split_once(": ").unwrap();
            let (mon, ability) = head.split_once('/').unwrap();
            let moves: String = moves.split(", ").map(|v| format!("- {v}\n")).collect();
            format!("{mon}\nAbility: {ability}\nLevel: 50\n{moves}")
        })
        .collect();
    TeamBuilder::from_showdown_text(&text.join("\n")).expect("team")
}

fn boomers() -> Vec<Pokemon> {
    team(&[
        "Electrode/Static: Explosion, Volt Switch",
        "Forretress/Sturdy: Explosion, Gyro Ball",
        "Pawmot/Volt Absorb: Revival Blessing, Close Combat, Volt Switch",
        "Golisopod/Emergency Exit: Liquidation, First Impression",
    ])
}

fn mixed() -> Vec<Pokemon> {
    team(&[
        "Golisopod @ Sitrus Berry/Emergency Exit: Leech Life, Explosion",
        "Garchomp @ Choice Scarf/Rough Skin: Earthquake, Outrage, Rock Slide",
        "Gyarados @ Gyaradosite/Intimidate: Waterfall, Protect, Thunder Wave",
        "Charizard @ Charizardite Y/Blaze: Heat Wave, Hyper Beam, Protect",
        "Dondozo/Unaware: Wave Crash, Yawn",
        "Tatsugiri/Commander: Draco Meteor, Muddy Water",
    ])
}

fn with(format: Format, seed: u64, p1: Vec<Pokemon>, p2: Vec<Pokemon>, phases: bool) -> Battle {
    let mut b = Battle::new(BattleConfig { format, seed }, p1, p2);
    b.decision_phases = phases;
    b
}

/// Both leads explode and `left` mons stay on the bench.
fn after_double_explosion(left: usize, phases: bool) -> Battle {
    let mut p1 = team(&["Electrode/Static: Explosion", "Electrode/Static: Explosion", "Garchomp/Rough Skin: Protect", "Gyarados/Intimidate: Protect"]);
    p1.truncate(2 + left);
    let foe = team(&["Gengar/Cursed Body: Protect", "Gengar/Cursed Body: Protect", "Gengar/Cursed Body: Protect"]);
    let mut b = with(Format::Doubles, 1, p1, foe, phases);
    let boom = [0, 1].map(|actor_slot| Choice::Move { actor_slot, move_slot: 0, target: None });
    b.step(&boom, &[Choice::Pass { actor_slot: 0 }, Choice::Pass { actor_slot: 1 }]);
    assert!((0..2).all(|slot| !b.p1.active_mon(slot).unwrap().is_alive()));
    b
}

#[test]
fn two_fainted_and_one_left_is_a_switch_and_a_pass_in_either_slot() {
    // sim/side.ts:1137-1138: one forced switch and one forced pass.
    for phases in [false, true] {
        let got = joint_actions(&after_double_explosion(1, phases), SideRef::P1);
        let sw = |actor_slot| Choice::Switch { actor_slot, team_index: 2 };
        let pass = |actor_slot| Choice::Pass { actor_slot };
        assert_eq!(got.len(), 2, "phases {phases}: {got:?}");
        assert!(got.contains(&vec![sw(0), pass(1)]) && got.contains(&vec![pass(0), sw(1)]), "phases {phases}: {got:?}");
    }
}

#[test]
fn two_fainted_and_two_left_must_both_be_replaced() {
    for phases in [false, true] {
        let got = joint_actions(&after_double_explosion(2, phases), SideRef::P1);
        assert_eq!(got.len(), 2, "phases {phases}: {got:?}");
        assert!(got.iter().flatten().all(|c| matches!(c, Choice::Switch { .. })));
    }
}

/// With one mon left on the bench the slot that leaves later gets its partner back.
#[test]
fn two_ways_out_with_one_on_the_bench() {
    let foe = || team(&["Gengar/Cursed Body: Protect", "Gengar/Cursed Body: Protect"]);
    let p1 = team(&["Electrode/Static: Volt Switch", "Dragapult/Infiltrator: U-turn", "Garchomp/Rough Skin: Protect"]);
    let b = with(Format::Doubles, 1, p1, foe(), true);
    let sw = |actor_slot, team_index| Choice::Switch { actor_slot, team_index };
    let joints = joint_actions(&b, SideRef::P1);
    let is_move = |j: &[Choice], slot: usize| matches!(j[slot], Choice::Move { .. });
    for want in [vec![sw(0, 2), sw(1, 0)], vec![sw(0, 1), sw(1, 2)]] {
        assert!(joints.iter().any(|j| is_move(j, 0) && is_move(j, 1) && j[2..] == want[..]), "both pivot, {want:?}");
    }
    assert!(joints.iter().any(|j| j[0] == sw(0, 2) && is_move(j, 1) && j[2..] == [sw(1, 0)]), "slot 0 switches, slot 1 pivots");
    assert!(joints.iter().any(|j| is_move(j, 0) && j[1] == sw(1, 2) && j[2..] == [sw(0, 1)]), "slot 1 switches, slot 0 pivots");
    for j in &joints {
        b.check_choices_strict(SideRef::P1, j).unwrap();
    }

    // Two Revival Blessings and one fainted mon: whoever moves first revives it.
    let p1 = team(&["Pawmot/Volt Absorb: Revival Blessing", "Rabsca/Synchronize: Revival Blessing", "Garchomp/Rough Skin: Protect"]);
    let mut b = with(Format::Doubles, 1, p1, foe(), true);
    b.p1.team[2].current_hp = 0;
    b.p1.team[2].fainted = true;
    let joints = joint_actions(&b, SideRef::P1);
    assert!(joints.iter().any(|j| is_move(j, 0) && is_move(j, 1) && j[2..] == [sw(0, 2), sw(1, 2)]), "{joints:?}");
    assert!(joints.iter().any(|j| is_move(j, 0) && j[2..].contains(&Choice::Pass { actor_slot: 0 })), "no living bench: the pick may be passed");
    for j in &joints {
        b.check_choices_strict(SideRef::P1, j).unwrap();
    }
}

/// Every turn of random games: no side without a joint, and the strict check
/// takes each joint listed.
#[test]
fn every_joint_passes_the_strict_check() {
    let mut short = 0;
    for format in [Format::Singles, Format::Doubles] {
        for seed in 0..120u64 {
            let (a, b) = if seed % 2 == 0 { (boomers(), mixed()) } else { (mixed(), boomers()) };
            let mut battle = with(format, seed, a, b, seed % 4 < 2);
            let mut rng = Rng::new(seed ^ 0x5EED);
            for _ in 0..60 {
                let picks = SIDES.map(|side| {
                    let joints = joint_actions(&battle, side);
                    assert!(!joints.is_empty(), "{format:?} seed {seed} {side:?}: no joint");
                    for j in &joints {
                        if let Err(e) = battle.check_choices_strict(side, j) {
                            panic!("{format:?} seed {seed} {side:?} {j:?}: {e}");
                        }
                    }
                    let s = battle.side(side);
                    let down = format == Format::Doubles && (0..2).all(|i| !s.active_mon(i).unwrap().is_alive());
                    short += (down && s.switch_candidates(0).count() == 1) as u32;
                    joints[rng.range(joints.len() as u32) as usize].clone()
                });
                if matches!(battle.step(&picks[0], &picks[1]), StepResult::Ended { .. }) {
                    break;
                }
            }
        }
    }
    assert!(short > 5, "only {short} turns with two fainted and one left");
}

/// `joint` in Showdown's choice syntax, without its mid-turn picks (Showdown asks for those later).
fn ps_choice(req: &SideReq, side: SideRef, joint: &[Choice]) -> String {
    let one = |c: &Choice| match *c {
        Choice::Pass { .. } => "pass".to_string(),
        Choice::Switch { team_index, .. } => {
            format!("switch {}", 1 + req.mons.iter().position(|m| m.team_idx == team_index).unwrap())
        }
        Choice::Move { actor_slot, move_slot, target }
        | Choice::Terastallize { actor_slot, move_slot, target }
        | Choice::MegaEvolve { actor_slot, move_slot, target } => {
            let active = req.active[actor_slot as usize].as_ref().unwrap();
            // A locked mon or one with nothing left is offered one entry.
            let n = if active.moves.len() == 1 { 1 } else { move_slot + 1 };
            let aim = match target {
                Some(t) if n == move_slot + 1 && t.side == side => format!(" -{}", t.slot + 1),
                Some(t) if n == move_slot + 1 => format!(" {}", t.slot + 1),
                _ => String::new(),
            };
            let extra = match c {
                Choice::Terastallize { .. } => " terastallize",
                Choice::MegaEvolve { .. } => " mega",
                _ => "",
            };
            format!("move {n}{aim}{extra}")
        }
    };
    let n = req.n_active as usize;
    (0..n).map(|slot| one(joint.iter().find(|c| c.actor_slot() as usize == slot).unwrap())).collect::<Vec<_>>().join(", ")
}

/// Showdown's choice rules take every joint listed, at move and replacement requests.
#[test]
fn choose_takes_every_joint() {
    let (mut taken, mut replaced) = (0u32, 0u32);
    for (format, id) in [(Format::Doubles, "gen9doublescustomgame"), (Format::Singles, "gen9customgame")] {
        for seed in 0..60u64 {
            let (a, b) = if seed % 2 == 0 { (boomers(), mixed()) } else { (mixed(), boomers()) };
            let opts = ProtocolOptions::new(ProtocolMode::Ps);
            let mut s = PsSession::new(Box::new(move |picks| {
                let cfg = BattleConfig { format, seed };
                Battle::with_protocol(cfg, Rng::new(seed), a.clone(), b.clone(), &opts, id, picks)
            }));
            let mut rng = Rng::new(seed ^ 0x5EED);
            for _ in 0..150 {
                if s.is_ended() {
                    break;
                }
                for side in SIDES {
                    if s.request(side).is_none() {
                        continue;
                    }
                    let req = s.side_request(side).clone();
                    let own_turn = matches!(req.state, ReqState::Move)
                        || (matches!(req.state, ReqState::Switch) && s.battle().needs_replacements());
                    if !own_turn {
                        s.choose(side, "default").unwrap();
                        continue;
                    }
                    let joints = joint_actions(s.battle(), side);
                    assert!(!joints.is_empty(), "{id} seed {seed} {side:?}: no joint");
                    // A later choice replaces the side's earlier one, so while the other side
                    // still has to answer, try them all; then keep one.
                    let open = s.request(side.opposing()).is_some();
                    let keep = &joints[rng.range(joints.len() as u32) as usize];
                    for j in joints.iter().take(if open { joints.len() } else { 0 }).chain([keep]) {
                        let text = ps_choice(&req, side, j);
                        if let Err(e) = s.choose(side, &text) {
                            panic!("{id} seed {seed} {side:?} {text:?} {j:?}: {e:?}\n{}", req.to_json());
                        }
                        taken += 1;
                    }
                    replaced += matches!(req.state, ReqState::Switch) as u32;
                }
            }
        }
    }
    assert!(taken > 10_000 && replaced > 100, "{taken} joints, {replaced} replacement requests");
}
