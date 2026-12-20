//! The volatiles a replay line can name, by every label Showdown writes for
//! them and by the bare id (`ENCORE`) some producers of Showdown-style logs
//! write instead.

use vgc_engine_core::{Pokemon, SideRef, VolatileKind};
use vgc_engine_replay::position::{reconstruct, ReconOptions, Reconstruction};
use vgc_engine_replay::prior::Prior;

/// A doubles game up to the decision of turn 3: each side's leads are out,
/// `turn1` and `turn2` are the lines of those turns before their upkeep.
fn log(p1: [&str; 2], turn1: &[&str], turn2: &[&str]) -> Vec<String> {
    let mut l: Vec<String> = ["|gametype|doubles", "|player|p1|A", "|player|p2|B", "|gen|9", "|tier|[Gen 9 Champions] VGC 2026 Reg M-D", "|clearpoke"].map(String::from).to_vec();
    let p1 = [p1[0], p1[1], "Incineroar", "Kingambit"];
    let p2 = ["Sableye", "Garchomp", "Rotom-Wash", "Primarina"];
    for (s, team) in [("p1", p1), ("p2", p2)] {
        l.extend(team.iter().map(|m| format!("|poke|{s}|{m}, L50|")));
    }
    l.extend(["|teampreview|4", "|teamsize|p1|4", "|teamsize|p2|4", "|start"].map(String::from));
    for (s, team) in [("p1", p1), ("p2", p2)] {
        for (slot, m) in ["a", "b"].iter().zip(team) {
            l.push(format!("|switch|{s}{slot}: {m}|{m}, L50|100/100"));
            if m == "Regigigas" {
                l.push(format!("|-start|{s}{slot}: {m}|ability: Slow Start"));
            }
        }
    }
    l.push("|turn|1".into());
    for (n, lines) in [(2, turn1), (3, turn2)] {
        l.extend(lines.iter().map(|x| x.to_string()));
        l.extend(["|".to_string(), "|upkeep".to_string(), format!("|turn|{n}")]);
    }
    l
}

fn rec(lines: &[String], turn: u32) -> Reconstruction {
    reconstruct(lines, &ReconOptions::new(turn), &Prior::embedded()).unwrap_or_else(|e| panic!("turn {turn}: {e}"))
}

fn p1a(r: &Reconstruction) -> &Pokemon {
    let sd = r.battle.side(SideRef::P1);
    &sd.team[sd.active[0] as usize]
}

const LEADS: [&str; 2] = ["Rillaboom", "Whimsicott"];
const MOVE: &str = "|move|p1a: Rillaboom|Wood Hammer|p2b: Garchomp";

/// Showdown's `-start` label, its `-end` labels (data/moves.ts,
/// data/abilities.ts, data/items.ts at fffbaec2), the bare id, the volatile.
const LABELS: &[(&str, &[&str], &str, VolatileKind)] = &[
    ("move: Taunt", &["move: Taunt"], "TAUNT", VolatileKind::Taunt),
    ("Encore", &["Encore"], "ENCORE|Wood Hammer", VolatileKind::Encore),
    ("Disable|Wood Hammer", &["Disable"], "DISABLE|Wood Hammer", VolatileKind::Disable),
    ("move: Yawn", &["move: Yawn"], "YAWN", VolatileKind::Yawn),
    ("Throat Chop", &["Throat Chop"], "THROATCHOP", VolatileKind::ThroatChop),
    ("move: Heal Block", &["move: Heal Block"], "HEALBLOCK", VolatileKind::HealBlock),
    ("Magnet Rise", &["Magnet Rise"], "MAGNETRISE", VolatileKind::MagnetRise),
    ("confusion", &["confusion"], "CONFUSION", VolatileKind::Confusion),
    // Rapid Spin and Mortal Spin end it as `Leech Seed`.
    ("move: Leech Seed", &["Leech Seed|[from] move: Rapid Spin|[of] p1a: Rillaboom"], "LEECHSEED", VolatileKind::LeechSeed),
    ("Salt Cure", &["Salt Cure"], "SALTCURE", VolatileKind::SaltCure),
    // Mental Herb and Oblivious end it as `move: Attract`.
    ("Attract", &["Attract|[silent]", "move: Attract|[from] item: Mental Herb"], "ATTRACT", VolatileKind::Attract),
    ("Torment", &["Torment"], "TORMENT", VolatileKind::Torment),
    ("move: Imprison", &[], "IMPRISON", VolatileKind::Imprison),
    ("move: Focus Energy", &[], "FOCUSENERGY", VolatileKind::FocusEnergy),
    ("Smack Down", &[], "SMACKDOWN", VolatileKind::SmackdownGrounded),
];

#[test]
fn every_showdown_label_and_the_bare_id_start_the_volatile() {
    for (ps, _, id, kind) in LABELS {
        let of = |label: &str| {
            let start = format!("|-start|p1a: Rillaboom|{label}");
            rec(&log(LEADS, &[MOVE, &start], &[MOVE]), 2)
        };
        let (a, b) = (of(ps), of(id));
        assert!(p1a(&a).volatiles.has(*kind), "{ps}");
        // Same position, counters included.
        assert_eq!(a.battle_json(), b.battle_json(), "{id}");
    }
}

#[test]
fn every_showdown_end_label_and_the_bare_id_end_the_volatile() {
    for (ps, ends, id, kind) in LABELS {
        for end in ends.iter().copied().chain((!ends.is_empty()).then(|| id.split('|').next().unwrap())) {
            let (start, end) = (format!("|-start|p1a: Rillaboom|{ps}"), format!("|-end|p1a: Rillaboom|{end}"));
            let r = rec(&log(LEADS, &[MOVE, &start], &[MOVE, &end]), 3);
            assert!(!p1a(&r).volatiles.has(*kind), "{ps} ended by {end}");
        }
    }
}

#[test]
fn a_substitute_by_its_bare_id() {
    let at = |start: &str, end: &[&str]| {
        let mut t2 = vec![MOVE];
        t2.extend(end);
        rec(&log(LEADS, &["|move|p1a: Rillaboom|Substitute|p1a: Rillaboom", start], &t2), 3)
    };
    let a = at("|-start|p1a: Rillaboom|Substitute", &[]);
    let b = at("|-start|p1a: Rillaboom|SUBSTITUTE", &[]);
    assert!(p1a(&a).substitute_hp() > 0);
    assert_eq!(a.battle_json(), b.battle_json());
    assert_eq!(p1a(&at("|-start|p1a: Rillaboom|SUBSTITUTE", &["|-end|p1a: Rillaboom|SUBSTITUTE"])).substitute_hp(), 0);
}

#[test]
fn slow_start_counts_down_and_ends() {
    let leads = ["Regigigas", "Whimsicott"];
    let lines = log(leads, &[], &[]);
    // data/abilities.ts slowstart: 5 turns, one ticked at each residual.
    for (turn, left) in [(1, 5), (2, 4), (3, 3)] {
        assert_eq!(p1a(&rec(&lines, turn)).slow_start_active_turns, left, "turn {turn}");
    }
    // `-end|...|Slow Start` drops the `ability: ` its start has.
    let r = rec(&log(leads, &[], &["|-end|p1a: Regigigas|Slow Start"]), 3);
    assert_eq!(p1a(&r).slow_start_active_turns, 0);
}

/// Volatiles Showdown never ends with a line of its own (they go with the
/// switch): a producer that writes one by the bare id still ends them.
#[test]
fn the_volatiles_showdown_ends_silently_end_by_their_id() {
    for (start, id, kind) in [
        ("Aqua Ring", "AQUARING", VolatileKind::AquaRing),
        ("move: Ingrain", "INGRAIN", VolatileKind::Ingrain),
        ("move: Focus Energy", "FOCUSENERGY", VolatileKind::FocusEnergy),
        ("move: Dragon Cheer", "DRAGONCHEER", VolatileKind::DragonCheer),
        ("move: No Retreat", "NORETREAT", VolatileKind::NoRetreat),
        ("move: Imprison", "IMPRISON", VolatileKind::Imprison),
        ("Smack Down", "SMACKDOWN", VolatileKind::SmackdownGrounded),
        ("Curse", "CURSE", VolatileKind::Curse),
    ] {
        let start = format!("|-start|p1a: Rillaboom|{start}");
        let end = format!("|-end|p1a: Rillaboom|{id}");
        assert!(p1a(&rec(&log(LEADS, &[MOVE, &start], &[MOVE]), 3)).volatiles.has(kind), "{id} starts");
        assert!(!p1a(&rec(&log(LEADS, &[MOVE, &start], &[MOVE, &end]), 3)).volatiles.has(kind), "{id} ends");
    }
}

#[test]
fn slow_start_after_a_mid_turn_entry_skips_that_turns_residual() {
    // data/abilities.ts slowstart onResidual: `if (pokemon.activeTurns && ...)`.
    let lines = log(
        LEADS,
        &[
            "|switch|p1a: Regigigas|Regigigas, L50|100/100",
            "|-start|p1a: Regigigas|ability: Slow Start",
            "|move|p1b: Whimsicott|Tailwind|p1b: Whimsicott",
        ],
        &["|move|p1b: Whimsicott|Moonblast|p2b: Garchomp"],
    );
    let lines: Vec<String> = lines.into_iter().map(|l| if l == "|poke|p1|Kingambit, L50|" { "|poke|p1|Regigigas, L50|".into() } else { l }).collect();
    for (turn, left) in [(2, 5), (3, 4)] {
        assert_eq!(p1a(&rec(&lines, turn)).slow_start_active_turns, left, "turn {turn}");
    }
}

fn refusal(lines: &[String], turn: u32) -> String {
    reconstruct(lines, &ReconOptions::new(turn), &Prior::embedded()).err().unwrap_or_else(|| panic!("turn {turn} was rebuilt")).to_string()
}

/// The slot a Disable or Encore holds, as the move's name.
fn held(r: &Reconstruction, kind: VolatileKind) -> &'static str {
    let m = p1a(r);
    let slot = m.volatiles.get(kind).unwrap().payload & 0xFF;
    vgc_engine_core::data::MOVES[m.moves[slot as usize] as usize].name
}

/// Rillaboom used Fake Out after Wood Hammer was disabled.
#[test]
fn disable_holds_the_move_it_names_not_the_last_one() {
    let later = "|move|p1a: Rillaboom|Fake Out|p2b: Garchomp";
    for label in ["Disable|Wood Hammer", "DISABLE|Wood Hammer", "Disable|Wood Hammer|[from] ability: Cursed Body|[of] p2b: Garchomp"] {
        let start = format!("|-start|p1a: Rillaboom|{label}");
        assert_eq!(held(&rec(&log(LEADS, &[MOVE, &start], &[later]), 3), VolatileKind::Disable), "Wood Hammer", "{label}");
    }
}

#[test]
fn a_disable_that_names_no_move_is_refused_until_it_ends() {
    for label in ["DISABLE", "Disable", "Disable|[from] ability: Cursed Body|[of] p2b: Garchomp"] {
        let start = format!("|-start|p1a: Rillaboom|{label}");
        let e = refusal(&log(LEADS, &[MOVE, &start], &[MOVE]), 3);
        assert!(e.contains("unsupported: volatile disable"), "{label}: {e}");
        rec(&log(LEADS, &[MOVE, &start], &[MOVE, "|-end|p1a: Rillaboom|Disable"]), 3);
        rec(&log(LEADS, &[MOVE, &start], &["|switch|p1a: Incineroar|Incineroar, L50|100/100"]), 3);
    }
}

#[test]
fn encore_holds_the_last_move_of_a_showdown_log() {
    for label in ["Encore", "move: Encore", "ENCORE|Wood Hammer"] {
        let start = format!("|-start|p1a: Rillaboom|{label}");
        assert_eq!(held(&rec(&log(LEADS, &[MOVE, &start], &[]), 2), VolatileKind::Encore), "Wood Hammer", "{label}");
    }
    // A name wins over the last move read.
    let read = "|move|p1a: Rillaboom|Protect|p1a: Rillaboom";
    let lines = log(LEADS, &[read, "|-start|p1a: Rillaboom|ENCORE|Wood Hammer"], &[MOVE]);
    assert_eq!(held(&rec(&lines, 3), VolatileKind::Encore), "Wood Hammer");
}

#[test]
fn an_encore_whose_move_the_log_does_not_give_is_refused() {
    // No move read at all, and a bare id, whose writer may have missed one.
    for (moves, label) in [(None, "Encore"), (None, "ENCORE"), (Some(MOVE), "ENCORE")] {
        let start = format!("|-start|p1a: Rillaboom|{label}");
        let turn1: Vec<&str> = moves.into_iter().chain([start.as_str()]).collect();
        let e = refusal(&log(LEADS, &turn1, &[]), 2);
        assert!(e.contains("unsupported: volatile encore"), "{label}: {e}");
    }
}

#[test]
fn a_named_lock_reveals_a_move_the_log_never_showed() {
    for (label, kind) in [("Disable|Wood Hammer", VolatileKind::Disable), ("ENCORE|Wood Hammer", VolatileKind::Encore)] {
        let start = format!("|-start|p1a: Rillaboom|{label}");
        let r = rec(&log(LEADS, &["|move|p1a: Rillaboom|Fake Out|p2b: Garchomp", &start], &[]), 2);
        assert_eq!(held(&r, kind), "Wood Hammer", "{label}");
    }
}

/// Ditto has copied Garchomp: both locks are on a copied move.
#[test]
fn locks_on_a_transformed_mon_hold_the_copied_move() {
    let leads = ["Ditto", "Whimsicott"];
    for (start, kind) in [("Disable|Earthquake", VolatileKind::Disable), ("Encore", VolatileKind::Encore)] {
        let start = format!("|-start|p1a: Ditto|{start}");
        let turn1 = ["|-transform|p1a: Ditto|p2b: Garchomp|[from] ability: Imposter", "|move|p2b: Garchomp|Earthquake|p1a: Ditto", "|move|p1a: Ditto|Earthquake|p2b: Garchomp", &start];
        let lines = log(leads, &turn1, &["|move|p1a: Ditto|Earthquake|p2b: Garchomp"]);
        let r = rec(&lines, 2);
        assert_eq!(held(&r, kind), "Earthquake", "{start}");
        // The target had moved: Encore has 3 turns left after this one, Disable 4.
        let left = |r: &Reconstruction| match kind {
            VolatileKind::Encore => p1a(r).volatiles.get(kind).unwrap().payload >> 8,
            _ => p1a(r).volatiles.get(kind).unwrap().turns_remaining as u32,
        };
        let full = if kind == VolatileKind::Encore { 3 } else { 4 };
        assert_eq!((left(&r), left(&rec(&lines, 3))), (full, full - 1), "{start}");
    }
}

/// Both locks predate the copy, on a move Garchomp doesn't show: Disable shuts no
/// copied move, and an Encore has nothing left to hold.
#[test]
fn locks_older_than_the_transform_do_not_move_to_a_copied_move() {
    let copy = ["|-transform|p1a: Rillaboom|p2b: Garchomp"];
    let m = rec(&log(LEADS, &[MOVE, "|-start|p1a: Rillaboom|Disable|Wood Hammer"], &copy), 3);
    let d = p1a(&m);
    assert!(d.volatiles.has(VolatileKind::Disable));
    assert_eq!(d.disabled_move_slot(), vgc_engine_core::DISABLE_NO_SLOT);
    let e = refusal(&log(LEADS, &[MOVE, "|-start|p1a: Rillaboom|ENCORE|Wood Hammer"], &copy), 3);
    assert!(e.contains("a move Transform replaced"), "{e}");
}

/// Outrage came from Metronome, and a miss hides the lock: it is not one of the
/// mon's own moves, whatever the Disable says. Struggle never is.
#[test]
fn a_lock_does_not_reveal_a_called_move_or_struggle() {
    let called = [
        "|move|p1a: Rillaboom|Metronome|p1a: Rillaboom",
        "|move|p1a: Rillaboom|Outrage|p2b: Garchomp|[from] move: Metronome",
        "|-damage|p2b: Garchomp|60/100",
    ];
    let then = ["|move|p1a: Rillaboom|Outrage|p2b: Garchomp|[from] lockedmove|[miss]", "|-miss|p1a: Rillaboom|p2b: Garchomp", "|-start|p1a: Rillaboom|Disable|Outrage"];
    let e = refusal(&log(LEADS, &called, &then), 3);
    assert!(e.contains("not known to have"), "{e}");
    for start in ["Disable|Struggle", "ENCORE|Struggle"] {
        let start = format!("|-start|p1a: Rillaboom|{start}");
        assert!(refusal(&log(LEADS, &[MOVE, &start], &[]), 2).contains("not known to have"), "{start}");
    }
}

/// No fifth move: four are known and the named one is not among them.
#[test]
fn a_lock_on_a_fifth_move_is_refused() {
    let used: Vec<String> = ["Wood Hammer", "Fake Out", "Grassy Glide", "U-turn"].iter().map(|m| format!("|move|p1a: Rillaboom|{m}|p2b: Garchomp")).collect();
    let mut t: Vec<&str> = used.iter().map(String::as_str).collect();
    t.push("|-start|p1a: Rillaboom|Disable|High Horsepower");
    assert!(refusal(&log(LEADS, &t, &[]), 2).contains("not known to have"));
}

#[test]
fn encore_ends_by_its_end_line_and_by_leaving() {
    let start = [MOVE, "|-start|p1a: Rillaboom|Encore"];
    let baton = ["|move|p1a: Rillaboom|Baton Pass|p1a: Rillaboom", "|switch|p1a: Incineroar|Incineroar, L50|100/100|[from] Baton Pass"];
    for t2 in [&[MOVE, "|-end|p1a: Rillaboom|Encore"][..], &["|switch|p1a: Incineroar|Incineroar, L50|100/100"], &baton] {
        assert!(!p1a(&rec(&log(LEADS, &start, t2), 3)).volatiles.has(VolatileKind::Encore), "{t2:?}");
    }
}

#[test]
fn three_slots_a_side_are_refused() {
    for l in ["|gametype|triples", "|switch|p1c: Rillaboom|Rillaboom, L50|100/100"] {
        let mut lines = log(LEADS, &[MOVE], &[]);
        let at = lines.iter().position(|x| x == "|start").unwrap() + 1;
        lines.insert(at, l.into());
        assert!(refusal(&lines, 2).contains("unsupported: gametype"), "{l}");
    }
}

/// data/moves.ts counter targets `scripted`: Pressure sees its target.
#[test]
fn counter_into_pressure_costs_two_pp() {
    let t = ["|-ability|p2b: Garchomp|Pressure", "|move|p1a: Rillaboom|Counter|p2b: Garchomp"];
    let used = |t: &[&str]| {
        let r = rec(&log(LEADS, t, &[]), 2);
        let m = p1a(&r);
        let k = m.moves.iter().position(|&x| x != u16::MAX && vgc_engine_core::data::MOVES[x as usize].name == "Counter").unwrap();
        m.pp[k]
    };
    assert_eq!(used(&t[1..]) - used(&t), 1);
}
