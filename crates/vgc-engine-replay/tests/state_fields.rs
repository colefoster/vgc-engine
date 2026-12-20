//! State a log shows but that is easy to read wrongly: each test is a short
//! Showdown-style log and the state Showdown has at its end. Showdown lines
//! are cited at fffbaec2.

use vgc_engine_core::data;
use vgc_engine_core::{Pokemon, SideRef, VolatileKind};
use vgc_engine_replay::position::{reconstruct, ReconOptions, Reconstruction, Stop};
use vgc_engine_replay::prior::Prior;

const P1: [&str; 4] = ["Rillaboom", "Whimsicott", "Incineroar", "Kingambit"];
const P2: [&str; 4] = ["Sableye", "Garchomp", "Rotom-Wash", "Primarina"];

/// A doubles game with the leads out: `turns[n]` is turn n+1 before its
/// upkeep, and the log ends at the decision of the turn after the last.
fn game(p1: [&str; 4], p2: [&str; 4], turns: &[&[&str]]) -> Vec<String> {
    let mut l: Vec<String> = ["|gametype|doubles", "|player|p1|A", "|player|p2|B", "|gen|9", "|tier|[Gen 9 Champions] VGC 2026 Reg M-D", "|clearpoke"].map(String::from).to_vec();
    for (s, team) in [("p1", p1), ("p2", p2)] {
        l.extend(team.iter().map(|m| format!("|poke|{s}|{m}, L50|")));
    }
    l.extend(["|teampreview|4", "|teamsize|p1|4", "|teamsize|p2|4", "|start"].map(String::from));
    for (s, team) in [("p1", p1), ("p2", p2)] {
        for (slot, m) in ["a", "b"].iter().zip(team) {
            l.push(format!("|switch|{s}{slot}: {m}|{m}, L50|100/100"));
        }
    }
    l.push("|turn|1".into());
    for (n, lines) in turns.iter().enumerate() {
        l.extend(lines.iter().map(|x| x.to_string()));
        if !lines.contains(&"|upkeep") {
            l.extend(["|".to_string(), "|upkeep".to_string()]);
        }
        l.push(format!("|turn|{}", n + 2));
    }
    l
}

fn at(lines: &[String], turn: u32) -> Reconstruction {
    reconstruct(lines, &ReconOptions::new(turn), &Prior::embedded()).unwrap_or_else(|e| panic!("turn {turn}: {e}"))
}

/// The position after every turn of `turns`.
fn after(p1: [&str; 4], turns: &[&[&str]]) -> Reconstruction {
    at(&game(p1, P2, turns), turns.len() as u32 + 1)
}

/// The mon of side `s` whose species is `name` or a forme of it.
fn mon<'a>(r: &'a Reconstruction, s: SideRef, name: &str) -> &'a Pokemon {
    r.battle.side(s).team.iter().find(|m| data::SPECIES[m.species_id as usize].name.starts_with(name)).unwrap_or_else(|| panic!("no {name}"))
}

fn species(m: &Pokemon) -> &'static str {
    data::SPECIES[m.species_id as usize].name
}

/// Battle Bond boosts once per battle (data/abilities.ts:364 `bondTriggered`).
#[test]
fn battle_bond_is_spent_for_the_battle() {
    let p1 = ["Greninja", "Whimsicott", "Incineroar", "Kingambit"];
    let t1: &[&str] = &["|move|p1a: Greninja|Surf|p2a: Sableye", "|-ability|p1a: Greninja|Battle Bond|boost", "|-boost|p1a: Greninja|atk|1", "|-activate|p1a: Greninja|ability: Battle Bond"];
    let back: &[&str] = &["|switch|p1a: Incineroar|Incineroar, L50|100/100"];
    assert_eq!(mon(&after(p1, &[t1, back]), SideRef::P1, "Greninja").once_boosts, 4);
    assert_eq!(mon(&after(p1, &[&[]]), SideRef::P1, "Greninja").once_boosts, 0);
}

// --- Species and forme -----------------------------------------------------

/// The details text hides it (sim/pokemon.ts:559), the ability names it: only
/// Greninja-Bond has Battle Bond (data/pokedex.ts:12176).
#[test]
fn a_greninja_with_battle_bond_is_greninja_bond() {
    let p1 = ["Greninja", "Whimsicott", "Incineroar", "Kingambit"];
    let shown = after(p1, &[&["|move|p1a: Greninja|Surf|p2a: Sableye", "|-activate|p1a: Greninja|ability: Battle Bond"]]);
    assert_eq!(species(mon(&shown, SideRef::P1, "Greninja")), "Greninja-Bond");
    let other = after(p1, &[&["|-ability|p1a: Greninja|Torrent"]]);
    assert_eq!(species(mon(&other, SideRef::P1, "Greninja")), "Greninja");
}

/// `-formechange` is temporary: leaving the field sets the base species
/// again (clearVolatile, sim/pokemon.ts:1582 and
/// data/mods/champions/scripts.ts:349).
#[test]
fn a_temporary_forme_ends_on_switch_out() {
    let p1 = ["Aegislash", "Whimsicott", "Incineroar", "Kingambit"];
    let blade = "|-formechange|p1a: Aegislash|Aegislash-Blade||[from] ability: Stance Change";
    let t1: &[&str] = &[blade, "|move|p1a: Aegislash|Shadow Ball|p2a: Sableye"];
    assert_eq!(species(mon(&after(p1, &[t1]), SideRef::P1, "Aegislash")), "Aegislash-Blade");
    let out = after(p1, &[t1, &["|switch|p1a: Incineroar|Incineroar, L50|100/100"]]);
    let m = mon(&out, SideRef::P1, "Aegislash");
    assert_eq!(species(m), "Aegislash");
    assert!(m.stats.def > m.stats.atk, "the Shield forme's stats");
}

// --- Counters ----------------------------------------------------------------

/// Rage Fist's `timesAttacked` counts a move's hits once one lands on the
/// body: a hit a Substitute takes nulls the target (sim/battle-actions.ts:1057,
/// 1118; data/mods/champions/scripts.ts:738).
#[test]
fn hits_on_a_substitute_are_not_attacks_on_the_mon() {
    let sub = "|-start|p1a: Rillaboom|Substitute";
    let hit = "|-activate|p1a: Rillaboom|move: Substitute|[damage]";
    let mv = "|move|p2b: Garchomp|Scale Shot|p1a: Rillaboom";
    let count = |t: &[&str]| mon(&after(P1, &[&["|move|p1a: Rillaboom|Substitute|p1a: Rillaboom", sub, "|-damage|p1a: Rillaboom|75/100"], t]), SideRef::P1, "Rillaboom").times_attacked;
    assert_eq!(count(&[mv, hit]), 0);
    assert_eq!(count(&[mv, "|-end|p1a: Rillaboom|Substitute"]), 0);
    assert_eq!(count(&[mv, hit, "|-end|p1a: Rillaboom|Substitute", "|-damage|p1a: Rillaboom|60/100", "|-damage|p1a: Rillaboom|50/100", "|-hitcount|p1a: Rillaboom|4"]), 4);
    // A later move starts over.
    assert_eq!(count(&[mv, "|-end|p1a: Rillaboom|Substitute", "|move|p2a: Sableye|Foul Play|p1a: Rillaboom", "|-damage|p1a: Rillaboom|60/100"]), 1);
}

/// `lastItem` stays when the mon leaves the field (only gen 4 and earlier pass
/// it on, sim/battle-actions.ts:146), is not set by a popped Air Balloon
/// (data/items.ts:197), and Recycle takes it (data/moves.ts:14838).
#[test]
fn the_last_used_item_outlasts_the_stint() {
    let name = |r: &Reconstruction| match mon(r, SideRef::P1, "Rillaboom").consumed_item {
        u16::MAX => "",
        x => data::ITEMS[x as usize].name,
    };
    let eat: &[&str] = &["|-enditem|p1a: Rillaboom|Sitrus Berry|[eat]", "|-heal|p1a: Rillaboom|70/100|[from] item: Sitrus Berry"];
    let out: &[&str] = &["|switch|p1a: Incineroar|Incineroar, L50|100/100"];
    let back: &[&str] = &["|switch|p1a: Rillaboom|Rillaboom, L50|70/100"];
    assert_eq!(name(&after(P1, &[eat, out])), "Sitrus Berry");
    assert_eq!(name(&after(P1, &[eat, out, back])), "Sitrus Berry");
    let recycle: &[&str] = &["|move|p1a: Rillaboom|Recycle|p1a: Rillaboom", "|-item|p1a: Rillaboom|Sitrus Berry|[from] move: Recycle"];
    assert_eq!(name(&after(P1, &[eat, recycle])), "");
    assert_eq!(name(&after(P1, &[&["|-enditem|p1a: Rillaboom|Air Balloon"]])), "");
    assert_eq!(name(&after(P1, &[&["|-enditem|p1a: Rillaboom|Iron Ball|[from] move: Fling"]])), "Iron Ball");
    // Pickup takes the berry a foe ate this turn (data/abilities.ts:3268).
    let pickup = [eat[0], "|-item|p2a: Sableye|Sitrus Berry|[from] ability: Pickup"];
    assert_eq!(name(&after(P1, &[&pickup])), "");
}

/// `activeMoveActions` counts every runMove (sim/battle-actions.ts:274): a
/// confused mon's hit on itself has no `|move|` line, Dancer's copy is one,
/// and an ability holder's `cant` (data/abilities.ts:225, 815) is none.
#[test]
fn move_actions_are_the_moves_it_tried() {
    let of = |t: &[&str]| mon(&after(P1, &[t]), SideRef::P1, "Rillaboom").move_actions;
    assert_eq!(of(&["|-activate|p1a: Rillaboom|confusion", "|-damage|p1a: Rillaboom|80/100|[from] confusion"]), 1);
    assert_eq!(of(&["|-activate|p1a: Rillaboom|ability: Dancer", "|move|p1a: Rillaboom|Quiver Dance|p1a: Rillaboom|[from] ability: Dancer"]), 1);
    assert_eq!(of(&["|move|p2a: Sableye|Fake Out|p1a: Rillaboom", "|cant|p1a: Rillaboom|ability: Queenly Majesty|Fake Out|[of] p2a: Sableye"]), 0);
    // Sleep Talk: `cant|slp`, then the move (data/conditions.ts:76).
    assert_eq!(of(&["|cant|p1a: Rillaboom|slp", "|move|p1a: Rillaboom|Sleep Talk|p1a: Rillaboom", "|move|p1a: Rillaboom|Wood Hammer|p2a: Sableye|[from] move: Sleep Talk"]), 1);
    assert_eq!(of(&["|cant|p1a: Rillaboom|par"]), 1);
}

/// A charged move is lost when its user cannot move (`onMoveAborted`,
/// data/conditions.ts:320).
#[test]
fn a_mon_that_could_not_move_is_not_charging() {
    let charge: &[&str] = &["|move|p1a: Rillaboom|Solar Beam||[still]", "|-prepare|p1a: Rillaboom|Solar Beam"];
    let charging = |t: &[&[&str]]| mon(&after(P1, t), SideRef::P1, "Rillaboom").charging_turns;
    assert_eq!(charging(&[charge]), 1);
    assert_eq!(charging(&[charge, &["|cant|p1a: Rillaboom|par"]]), 0);
    assert_eq!(charging(&[charge, &["|-activate|p1a: Rillaboom|confusion", "|-damage|p1a: Rillaboom|80/100|[from] confusion"]]), 0);
}

/// Round and the Pledges pull the ally's own action forward: its line says
/// `[from] move: Round`, but it is its move and costs PP (prioritizeAction,
/// data/moves.ts:15522, 5410).
#[test]
fn an_ally_s_pulled_round_is_its_own_move() {
    let r = after(P1, &[&["|move|p1b: Whimsicott|Round|p2a: Sableye", "|move|p1a: Rillaboom|Round|p2a: Sableye|[from] move: Round"]]);
    let m = mon(&r, SideRef::P1, "Rillaboom");
    assert_eq!(m.move_actions, 1);
    let k = m.last_used_move_slot as usize;
    assert_eq!(data::MOVES[m.moves[k] as usize].name, "Round");
    assert_eq!(m.pp[k], m.max_pp(k) - 1);
    // Called by another move it is not.
    let r = after(P1, &[&["|move|p1a: Rillaboom|Metronome|p1a: Rillaboom", "|move|p1a: Rillaboom|Round|p2a: Sableye|[from] move: Metronome"]]);
    assert_eq!(mon(&r, SideRef::P1, "Rillaboom").last_used_move_slot, 0);
}

fn left(m: &Pokemon, kind: VolatileKind) -> u8 {
    m.volatiles.get(kind).map_or(0, |v| v.turns_remaining)
}

/// Psychic Noise's Heal Block lasts 2 turns (data/moves.ts:8293), Heal Block's 5.
#[test]
fn psychic_noise_blocks_healing_for_two_turns() {
    let of = |mv: &str| left(mon(&after(P1, &[&[&format!("|move|p2a: Sableye|{mv}|p1a: Rillaboom"), "|-start|p1a: Rillaboom|move: Heal Block"]]), SideRef::P1, "Rillaboom"), VolatileKind::HealBlock);
    assert_eq!(of("Psychic Noise"), 1);
    assert_eq!(of("Heal Block"), 4);
}

/// A replacement stop is past the turn's residual, which counted the volatile
/// down; Taunt lasts a turn longer on a mon that has had its action, even one
/// that could not move or, as a lead, on turn 1 (data/moves.ts:18994).
#[test]
fn volatile_counters_at_a_replacement_and_after_an_action() {
    let taunt = ["|move|p2a: Sableye|Taunt|p1a: Rillaboom", "|-start|p1a: Rillaboom|move: Taunt"];
    let die = ["|-damage|p1b: Whimsicott|0 fnt", "|faint|p1b: Whimsicott", "|", "|upkeep", "|switch|p1b: Incineroar|Incineroar, L50|100/100"];
    let t1: Vec<&str> = taunt.iter().chain(&die).copied().collect();
    let l = game(P1, P2, &[&t1]);
    let mut o = ReconOptions::new(2);
    o.stop = Stop::Replace;
    let r = reconstruct(&l, &o, &Prior::embedded()).unwrap();
    assert_eq!(left(mon(&r, SideRef::P1, "Rillaboom"), VolatileKind::Taunt), 2);
    let t = |before: &[&str]| {
        let t1: Vec<&str> = before.iter().chain(&taunt).copied().collect();
        left(mon(&after(P1, &[&t1]), SideRef::P1, "Rillaboom"), VolatileKind::Taunt)
    };
    assert_eq!(t(&[]), 2);
    assert_eq!(t(&["|move|p1a: Rillaboom|Wood Hammer|p2a: Sableye"]), 3);
    assert_eq!(t(&["|cant|p1a: Rillaboom|par"]), 3);
}

fn payload(m: &Pokemon, kind: VolatileKind) -> Option<u32> {
    m.volatiles.get(kind).map(|v| v.payload)
}

/// Spit Up and Swallow take back only the boosts Stockpile gave: none past +6
/// (data/moves.ts:17986).
#[test]
fn stockpile_remembers_the_boosts_it_gave() {
    let one: &[&str] = &["|move|p1a: Rillaboom|Stockpile|p1a: Rillaboom", "|-start|p1a: Rillaboom|stockpile1", "|-boost|p1a: Rillaboom|def|1", "|-boost|p1a: Rillaboom|spd|1"];
    let two: &[&str] = &["|move|p1a: Rillaboom|Stockpile|p1a: Rillaboom", "|-start|p1a: Rillaboom|stockpile2", "|-boost|p1a: Rillaboom|def|0", "|-boost|p1a: Rillaboom|spd|1"];
    let of = |t: &[&[&str]]| payload(mon(&after(P1, t), SideRef::P1, "Rillaboom"), VolatileKind::Stockpile);
    assert_eq!(of(&[one]), Some(1 | 1 << 2 | 1 << 4));
    assert_eq!(of(&[one, two]), Some(2 | 1 << 2 | 2 << 4));
}

/// Badly poisoned, a mon that comes in starts at stage 0, which each residual
/// raises, Poison Heal's too (data/conditions.ts:151-158).
#[test]
fn the_toxic_stage_starts_over_on_a_switch_in() {
    let stage = |t: &[&[&str]]| mon(&after(P1, t), SideRef::P1, "Rillaboom").toxic_counter();
    let tox: &[&str] = &["|move|p2a: Sableye|Toxic|p1a: Rillaboom", "|-status|p1a: Rillaboom|tox", "|-damage|p1a: Rillaboom|94/100 tox|[from] psn"];
    let out: &[&str] = &["|switch|p1a: Incineroar|Incineroar, L50|100/100"];
    let back = "|switch|p1a: Rillaboom|Rillaboom, L50|94/100 tox";
    let tick = "|-damage|p1a: Rillaboom|88/100 tox|[from] psn";
    let heal = "|-heal|p1a: Rillaboom|100/100 tox|[from] ability: Poison Heal";
    assert_eq!(stage(&[tox]), 2);
    assert_eq!(stage(&[tox, out, &["|", "|upkeep", back]]), 0);
    assert_eq!(stage(&[tox, out, &[back, tick]]), 2);
    assert_eq!(stage(&[tox, &[heal]]), 3);
}

/// Champions' Flash Fire boost has no End (data/mods/champions/abilities.ts:140).
#[test]
fn flash_fire_s_boost_is_permanent_in_champions() {
    let p1 = ["Houndoom", "Whimsicott", "Incineroar", "Kingambit"];
    let r = after(p1, &[&["|move|p2b: Garchomp|Fire Blast|p1a: Houndoom", "|-start|p1a: Houndoom|ability: Flash Fire"]]);
    assert_eq!(payload(mon(&r, SideRef::P1, "Houndoom"), VolatileKind::FlashFire), Some(1));
}

/// Reg M-B has rules of its own: Flash Fire's boost ends with the ability, and
/// Wish has 12 PP (data/mods/championsregmb).
#[test]
fn reg_m_b_keeps_its_own_rules() {
    let p1 = ["Houndoom", "Whimsicott", "Incineroar", "Kingambit"];
    let wish = "|move|p1b: Whimsicott|Wish|p1b: Whimsicott";
    let l: Vec<String> = game(p1, P2, &[&["|move|p2b: Garchomp|Fire Blast|p1a: Houndoom", "|-start|p1a: Houndoom|ability: Flash Fire", wish]]).iter().map(|x| x.replace("Reg M-D", "Reg M-B")).collect();
    let r = at(&l, 2);
    assert!(r.battle.champions_mb);
    assert_eq!(payload(mon(&r, SideRef::P1, "Houndoom"), VolatileKind::FlashFire), Some(0));
    let w = mon(&r, SideRef::P1, "Whimsicott");
    let j = w.moves.iter().position(|&m| m != u16::MAX && data::MOVES[m as usize].slug == "wish").unwrap();
    assert_eq!((w.pp[j], w.max_pp(j)), (11, 12));
}

// --- Abilities -------------------------------------------------------------

fn ability(m: &Pokemon) -> &'static str {
    data::ABILITIES.get(m.effective_ability_id() as usize).map_or("", |a| a.slug)
}

/// Skill Swap (and Wandering Spirit) name both new abilities, or none between
/// allies (sim/battle.ts:1349); Mummy and Lingering Aroma name their new holder
/// (sim/pokemon.ts:1954).
#[test]
fn abilities_that_changed_hands() {
    let r = after(P1, &[&["|move|p2a: Sableye|Skill Swap|p1a: Rillaboom", "|-activate|p2a: Sableye|Skill Swap|Grassy Surge|Prankster|[of] p1a: Rillaboom"]]);
    assert_eq!(ability(mon(&r, SideRef::P2, "Sableye")), "grassysurge");
    assert_eq!(ability(mon(&r, SideRef::P1, "Rillaboom")), "prankster");
    let r = after(P1, &[&["|-ability|p2a: Sableye|Prankster", "|move|p2a: Sableye|Skill Swap|p2b: Garchomp", "|-activate|p2a: Sableye|Skill Swap|||[of] p2b: Garchomp"]]);
    assert_eq!(ability(mon(&r, SideRef::P2, "Garchomp")), "prankster");
    assert_ne!(ability(mon(&r, SideRef::P2, "Sableye")), "prankster");
    let p1 = ["Cofagrigus", "Whimsicott", "Incineroar", "Kingambit"];
    let r = after(p1, &[&["|move|p2a: Sableye|Knock Off|p1a: Cofagrigus", "|-activate|p1a: Cofagrigus|ability: Mummy|p2a: Sableye|[ability] Prankster"]]);
    assert_eq!(ability(mon(&r, SideRef::P2, "Sableye")), "mummy");
}

/// Mega Evolution sets the Mega's ability over a swapped one
/// (sim/pokemon.ts:1502).
#[test]
fn mega_evolution_replaces_a_swapped_ability() {
    let p1 = ["Lopunny", "Whimsicott", "Incineroar", "Kingambit"];
    let r = after(p1, &[&["|-ability|p1a: Lopunny|Adaptability|Klutz|[from] move: Doodle"], &["|detailschange|p1a: Lopunny|Lopunny-Mega, L50", "|-mega|p1a: Lopunny|Lopunny|Lopunnite"]]);
    assert_eq!(ability(mon(&r, SideRef::P1, "Lopunny")), "scrappy");
}

/// Gastro Acid suppresses the ability until the mon leaves (data/moves.ts:6452).
#[test]
fn gastro_acid_suppresses_the_ability() {
    let t1: &[&str] = &["|move|p2a: Sableye|Gastro Acid|p1a: Rillaboom", "|-endability|p1a: Rillaboom"];
    let r = after(P1, &[t1]);
    let m = mon(&r, SideRef::P1, "Rillaboom");
    assert!(m.ability_suppressed && m.volatiles.has(VolatileKind::GastroAcid) && ability(m).is_empty());
    let r = after(P1, &[t1, &["|switch|p1a: Incineroar|Incineroar, L50|100/100"]]);
    assert!(!mon(&r, SideRef::P1, "Rillaboom").ability_suppressed);
}

// --- Types -----------------------------------------------------------------

fn types(m: &Pokemon) -> Vec<&'static str> {
    let (t, n) = m.effective_types();
    t[..n as usize].iter().map(|&x| data::TYPE_NAMES[x as usize]).collect()
}

/// Reflect Type's line names the mon copied, not its types
/// (data/moves.ts:14909); Burn Up leaves a pure Fire mon `???` (2114); Mega
/// Evolution sets the Mega's types (sim/pokemon.ts:1414).
#[test]
fn changed_types() {
    let reflect = "|-start|p1a: Rillaboom|typechange|[from] move: Reflect Type|[of] p2b: Garchomp";
    let r = after(P1, &[&["|move|p1a: Rillaboom|Reflect Type|p2b: Garchomp", reflect]]);
    assert_eq!(types(mon(&r, SideRef::P1, "Rillaboom")), ["Dragon", "Ground"]);
    let soaked = "|-start|p2b: Garchomp|typechange|Water";
    let r = after(P1, &[&[soaked, reflect]]);
    assert_eq!(types(mon(&r, SideRef::P1, "Rillaboom")), ["Water"]);
    let p1 = ["Typhlosion", "Whimsicott", "Lopunny", "Kingambit"];
    let r = after(p1, &[&["|-start|p1a: Typhlosion|typechange|???|[from] move: Burn Up"]]);
    assert!(types(mon(&r, SideRef::P1, "Typhlosion")).is_empty());
    let p1 = ["Lopunny", "Whimsicott", "Incineroar", "Kingambit"];
    let r = after(p1, &[&["|-start|p1a: Lopunny|typechange|Water"], &["|detailschange|p1a: Lopunny|Lopunny-Mega, L50", "|-mega|p1a: Lopunny|Lopunny|Lopunnite"]]);
    assert_eq!(types(mon(&r, SideRef::P1, "Lopunny")), ["Normal", "Fighting"]);
}

// --- Stored stats ----------------------------------------------------------

/// Power Split, Guard Split and Speed Swap work on the stats the two have at
/// that moment, keep them when the partner leaves, and end at the mon's own
/// switch or forme change (sim/pokemon.ts:1431); Power Trick's second use
/// swaps Attack and Defense back.
#[test]
fn stored_stats_changed_by_moves() {
    let plain = after(P1, &[&[]]);
    let (rilla, sab) = (mon(&plain, SideRef::P1, "Rillaboom").stats, mon(&plain, SideRef::P2, "Sableye").stats);
    let split: &[&str] = &["|move|p2a: Sableye|Power Split|p1a: Rillaboom", "|-activate|p2a: Sableye|move: Power Split|[of] p1a: Rillaboom"];
    let gone: &[&str] = &["|switch|p2a: Rotom|Rotom-Wash, L50|100/100"];
    let r = after(P1, &[split, gone]);
    assert_eq!(mon(&r, SideRef::P1, "Rillaboom").stats.atk, (rilla.atk + sab.atk) / 2);
    let r = after(P1, &[split, &["|switch|p1a: Incineroar|Incineroar, L50|100/100"]]);
    assert_eq!(mon(&r, SideRef::P1, "Rillaboom").stats.atk, rilla.atk);
    assert_eq!(mon(&r, SideRef::P2, "Sableye").stats.atk, (rilla.atk + sab.atk) / 2);
    let shift = after(P1, &[&["|-start|p1a: Rillaboom|Power Shift"]]);
    assert_eq!(mon(&shift, SideRef::P1, "Rillaboom").stats.atk, rilla.def);
    let (on, off) = ("|-start|p1a: Rillaboom|Power Trick", "|-end|p1a: Rillaboom|Power Trick");
    let r = after(P1, &[&[on]]);
    let m = mon(&r, SideRef::P1, "Rillaboom");
    assert!(m.stats.atk == rilla.def && m.stats.def == rilla.atk && m.volatiles.has(VolatileKind::PowerTrick));
    let r = after(P1, &[&[on], &[off]]);
    let m = mon(&r, SideRef::P1, "Rillaboom");
    assert!(m.stats.atk == rilla.atk && !m.volatiles.has(VolatileKind::PowerTrick));
}

// --- Baton Pass and Shed Tail ----------------------------------------------

/// Baton Pass hands on boosts, the doll and the volatiles without `noCopy`
/// (sim/pokemon.ts:1267); Shed Tail the doll alone, a quarter of its user's HP.
#[test]
fn baton_pass_and_shed_tail() {
    let before: &[&str] = &["|-boost|p1a: Rillaboom|atk|2", "|-start|p1a: Rillaboom|Substitute", "|-start|p1a: Rillaboom|move: Leech Seed|[of] p2a: Sableye", "|-start|p1a: Rillaboom|move: Yawn|[of] p2a: Sableye"];
    let pass: &[&str] = &["|move|p1a: Rillaboom|Baton Pass|p1a: Rillaboom", "|switch|p1a: Incineroar|Incineroar, L50|100/100|[from] Baton Pass"];
    let r = after(P1, &[before, pass]);
    let (m, from) = (mon(&r, SideRef::P1, "Incineroar"), mon(&r, SideRef::P1, "Rillaboom"));
    assert_eq!((m.boosts[0], from.boosts[0]), (2, 0));
    assert_eq!(m.substitute_hp(), from.stats.hp / 4);
    assert!(m.volatiles.has(VolatileKind::LeechSeed) && !m.volatiles.has(VolatileKind::Yawn));
    let shed: &[&str] = &["|-boost|p1a: Rillaboom|atk|2", "|move|p1a: Rillaboom|Shed Tail|p1a: Rillaboom", "|-start|p1a: Rillaboom|Substitute|[from] move: Shed Tail", "|switch|p1a: Incineroar|Incineroar, L50|100/100|[from] Shed Tail"];
    let r = after(P1, &[shed]);
    let m = mon(&r, SideRef::P1, "Incineroar");
    assert_eq!((m.boosts[0], m.substitute_hp()), (0, from.stats.hp / 4));
}

/// The Protect streak ends when one fails (data/conditions.ts:457) or Feint
/// breaks it (sim/battle-actions.ts:841).
#[test]
fn the_protect_streak_ends_on_a_failure_or_feint() {
    let ok: &[&str] = &["|move|p1a: Rillaboom|Protect|p1a: Rillaboom", "|-singleturn|p1a: Rillaboom|Protect"];
    let fail: &[&str] = &["|move|p1a: Rillaboom|Protect||[still]", "|-fail|p1a: Rillaboom"];
    let feint: &[&str] = &["|move|p1a: Rillaboom|Protect|p1a: Rillaboom", "|-singleturn|p1a: Rillaboom|Protect", "|move|p2b: Garchomp|Feint|p1a: Rillaboom", "|-activate|p1a: Rillaboom|move: Feint"];
    let stall = |t: &[&[&str]]| payload(mon(&after(P1, t), SideRef::P1, "Rillaboom"), VolatileKind::Stall);
    assert_eq!(stall(&[ok]), Some(1 << 8 | 1));
    assert_eq!(stall(&[ok, fail]), None);
    assert_eq!(stall(&[feint]), None);
    assert_eq!(stall(&[feint, ok]), Some(1 << 8 | 1));
}

/// A Choice item locks into the first move used while it works: one gained
/// later starts free (data/items.ts:977), and Magic Room turns it off.
#[test]
fn the_choice_lock_starts_with_the_item() {
    let locked = |t: &[&[&str]]| mon(&after(P1, t), SideRef::P1, "Rillaboom").locked_move_slot() != 255;
    let shown = "|-item|p1a: Rillaboom|Choice Band";
    let wood = "|move|p1a: Rillaboom|Wood Hammer|p2a: Sableye";
    assert!(locked(&[&[shown, wood]]));
    let trick: &[&str] = &[wood, "|move|p2a: Sableye|Trick|p1a: Rillaboom", "|-item|p1a: Rillaboom|Choice Band|[from] move: Trick"];
    assert!(!locked(&[trick]));
    assert!(locked(&[trick, &[wood]]));
    assert!(!locked(&[&[shown, "|-fieldstart|move: Magic Room|[of] p2a: Sableye", wood]]));
}

/// Glaive Rush's weakness needs a hit and lasts until the user's next action
/// (data/moves.ts:6677).
#[test]
fn glaive_rush_lasts_until_the_next_action() {
    let p1 = ["Baxcalibur", "Whimsicott", "Incineroar", "Kingambit"];
    let mv = "|move|p1a: Baxcalibur|Glaive Rush|p2a: Sableye";
    let hit: &[&str] = &[mv, "|-damage|p2a: Sableye|20/100", "|-singlemove|p1a: Baxcalibur|Glaive Rush|[silent]"];
    let weak = |t: &[&[&str]]| mon(&after(p1, t), SideRef::P1, "Baxcalibur").volatiles.has(VolatileKind::GlaiveRush);
    assert!(weak(&[hit]));
    assert!(!weak(&[&[mv, "|-miss|p1a: Baxcalibur|p2a: Sableye"]]));
    assert!(!weak(&[hit, &["|cant|p1a: Baxcalibur|par"]]));
}

/// Spite and Eerie Spell name the move and the PP taken (data/moves.ts:17660,
/// 4481), Grudge takes all of it (7913), a Leppa Berry gives 10 back
/// (data/items.ts:3390).
#[test]
fn pp_taken_and_given_back() {
    let wood = "|move|p1a: Rillaboom|Wood Hammer|p2a: Sableye";
    let pp = |more: &[&str]| {
        let t: Vec<&str> = [wood].iter().chain(more).copied().collect();
        let r = after(P1, &[&t]);
        let m = mon(&r, SideRef::P1, "Rillaboom");
        let j = m.moves.iter().position(|&x| x != u16::MAX && data::MOVES[x as usize].slug == "woodhammer").unwrap();
        (m.max_pp(j) - m.pp[j], m.pp[j])
    };
    assert_eq!(pp(&[]).0, 1);
    assert_eq!(pp(&["|-activate|p1a: Rillaboom|move: Spite|Wood Hammer|4"]).0, 5);
    assert_eq!(pp(&["|-activate|p1a: Rillaboom|move: Grudge|Wood Hammer"]).1, 0);
    assert_eq!(pp(&["|-enditem|p1a: Rillaboom|Leppa Berry|[eat]", "|-activate|p1a: Rillaboom|item: Leppa Berry|Wood Hammer|[consumed]"]).0, 0);
}

/// The toxic stage rises at every residual, also one that shows nothing
/// (Poison Heal at full HP, Magic Guard; data/conditions.ts:155), but not at
/// the one whose Toxic Orb set the status.
#[test]
fn the_toxic_stage_rises_unseen() {
    let stage = |t: &[&[&str]]| mon(&after(P1, t), SideRef::P1, "Rillaboom").toxic_counter();
    let orb: &[&str] = &["|-status|p1a: Rillaboom|tox|[from] item: Toxic Orb"];
    assert_eq!(stage(&[orb]), 1);
    assert_eq!(stage(&[orb, &[], &[]]), 3);
}

/// Pressure takes one more PP (sim/battle-actions.ts:543): not once its
/// holder Mega Evolved into another ability, always from Spikes
/// (`mustpressure`), from the caller of a called move, and for a charged move
/// when the release shows whom it aims at.
#[test]
fn pressure_s_extra_pp() {
    let p2 = ["Aerodactyl", "Garchomp", "Rotom-Wash", "Primarina"];
    let used = |t: &[&[&str]], mv: &str| {
        let t0: Vec<&str> = ["|-ability|p2a: Aerodactyl|Pressure"].iter().chain(t[0]).copied().collect();
        let t: Vec<&[&str]> = [&t0[..]].into_iter().chain(t[1..].iter().copied()).collect();
        let r = at(&game(P1, p2, &t), t.len() as u32 + 1);
        let m = mon(&r, SideRef::P1, "Rillaboom");
        let j = m.moves.iter().position(|&x| x != u16::MAX && data::MOVES[x as usize].slug == mv).unwrap();
        m.max_pp(j) - m.pp[j]
    };
    let mega: &[&str] = &["|detailschange|p2a: Aerodactyl|Aerodactyl-Mega, L50", "|-mega|p2a: Aerodactyl|Aerodactyl|Aerodactylite"];
    let wood: &[&str] = &["|move|p1a: Rillaboom|Wood Hammer|p2a: Aerodactyl"];
    assert_eq!(used(&[wood], "woodhammer"), 2);
    assert_eq!(used(&[mega, wood], "woodhammer"), 1);
    assert_eq!(used(&[&["|move|p1a: Rillaboom|Spikes|p2b: Garchomp"]], "spikes"), 2);
    assert_eq!(used(&[&["|move|p1a: Rillaboom|Sleep Talk|p1a: Rillaboom", "|move|p1a: Rillaboom|Wood Hammer|p2a: Aerodactyl|[from] move: Sleep Talk"]], "sleeptalk"), 2);
    let charge: &[&str] = &["|move|p1a: Rillaboom|Solar Beam||[still]", "|-prepare|p1a: Rillaboom|Solar Beam"];
    assert_eq!(used(&[charge], "solarbeam"), 1);
    assert_eq!(used(&[charge, &["|move|p1a: Rillaboom|Solar Beam|p2a: Aerodactyl|[from] lockedmove"]], "solarbeam"), 2);
    assert_eq!(used(&[charge, &["|move|p1a: Rillaboom|Solar Beam|p2b: Garchomp|[from] lockedmove"]], "solarbeam"), 1);
}

/// A Choice item flung away takes the lock with it (data/conditions.ts:333),
/// and one that Klutz turns off never locks, shown or not.
#[test]
fn no_choice_lock_without_a_working_item() {
    let fling: &[&str] = &["|move|p1a: Rillaboom|Fling|p2a: Sableye", "|-enditem|p1a: Rillaboom|Choice Specs|[from] move: Fling", "|move|p1a: Rillaboom|Wood Hammer|p2a: Sableye", "|-item|p1a: Rillaboom|Choice Band"];
    let r = after(P1, &[fling]);
    let m = mon(&r, SideRef::P1, "Rillaboom");
    assert_eq!(data::MOVES[m.moves[m.locked_move_slot() as usize] as usize].slug, "woodhammer");
    let p1 = ["Golurk", "Whimsicott", "Incineroar", "Kingambit"];
    let t: &[&str] = &["|-item|p1a: Golurk|Choice Band", "|-activate|p1a: Golurk|ability: Klutz", "|move|p1a: Golurk|Headlong Rush|p2a: Sableye"];
    assert_eq!(mon(&after(p1, &[t]), SideRef::P1, "Golurk").locked_move_slot(), 255);
}

/// Disable names its move (data/moves.ts disable `effectState.move`).
#[test]
fn disable_keeps_the_move() {
    let t: &[&str] = &["|move|p1a: Rillaboom|Wood Hammer|p2b: Garchomp", "|move|p2a: Sableye|Disable|p1a: Rillaboom", "|-start|p1a: Rillaboom|Disable|Wood Hammer"];
    let r = after(P1, &[t]);
    let m = mon(&r, SideRef::P1, "Rillaboom");
    let id = data::MOVES.iter().position(|d| d.slug == "woodhammer").unwrap() as u32;
    let slot = m.moves.iter().position(|&x| x as u32 == id).unwrap() as u32;
    assert_eq!(payload(m, VolatileKind::Disable), Some(slot | (id + 1) << 8));
}

/// A fainted mon has its own stats again (clearVolatile in sim/battle.ts
/// faintMessages); the partner keeps the split.
#[test]
fn fainting_ends_a_stat_split() {
    let plain = after(P1, &[&[]]);
    let rilla = mon(&plain, SideRef::P1, "Rillaboom").stats.atk;
    let die: &[&str] = &["|-activate|p2a: Sableye|move: Power Split|[of] p1a: Rillaboom", "|-damage|p1a: Rillaboom|0 fnt", "|faint|p1a: Rillaboom", "|", "|upkeep", "|switch|p1a: Incineroar|Incineroar, L50|100/100"];
    let mut o = ReconOptions::new(2);
    o.stop = Stop::Replace;
    let r = reconstruct(&game(P1, P2, &[die]), &o, &Prior::embedded()).unwrap();
    assert_eq!(mon(&r, SideRef::P1, "Rillaboom").stats.atk, rilla);
    assert_ne!(mon(&r, SideRef::P2, "Sableye").stats.atk, mon(&plain, SideRef::P2, "Sableye").stats.atk);
}

// --- Moves that lock the user in -------------------------------------------

/// Uproar lasts three turns and locks the user into it (data/moves.ts:20239,
/// 20259).
#[test]
fn uproar_is_carried() {
    let first: &[&str] = &["|move|p1a: Rillaboom|Uproar|p2a: Sableye", "|-damage|p2a: Sableye|60/100", "|-start|p1a: Rillaboom|Uproar", "|-start|p1a: Rillaboom|Uproar|[upkeep]"];
    let next: &[&str] = &["|move|p1a: Rillaboom|Uproar|p2a: Sableye|[from] lockedmove", "|-damage|p2a: Sableye|30/100", "|-start|p1a: Rillaboom|Uproar|[upkeep]"];
    for (t, left) in [(&[first][..], 2), (&[first, next][..], 1)] {
        let r = after(P1, t);
        let m = mon(&r, SideRef::P1, "Rillaboom");
        assert_eq!(payload(m, VolatileKind::Uproar), Some(left));
        assert!(m.lockin_turns == 1 && data::MOVES[m.moves[m.lockin_move_slot as usize] as usize].slug == "uproar");
    }
    let r = after(P1, &[first, next, &["|move|p1a: Rillaboom|Uproar|p2a: Sableye|[from] lockedmove", "|-end|p1a: Rillaboom|Uproar"]]);
    assert_eq!(mon(&r, SideRef::P1, "Rillaboom").lockin_turns, 0);
}

/// Syrup Bomb: 4 turns, from the user of the move before it
/// (data/moves.ts:18777).
#[test]
fn syrup_bomb_is_carried() {
    let p2 = ["Sableye", "Garchomp", "Rotom-Wash", "Primarina"];
    let t: &[&str] = &["|move|p2b: Garchomp|Syrup Bomb|p1a: Rillaboom", "|-damage|p1a: Rillaboom|70/100", "|-start|p1a: Rillaboom|Syrup Bomb", "|-unboost|p1a: Rillaboom|spe|1"];
    let r = at(&game(P1, p2, &[t, &["|-unboost|p1a: Rillaboom|spe|1"]]), 3);
    let m = mon(&r, SideRef::P1, "Rillaboom");
    assert_eq!((left(m, VolatileKind::SyrupBomb), payload(m, VolatileKind::SyrupBomb)), (2, Some(1 << 16 | 1 << 8 | 1)));
    assert_eq!(m.boosts[4], -2);
}

/// Perish Song's faints are shown after the turn's `|upkeep`: the replacement
/// stop comes after them.
#[test]
fn a_replacement_after_perish_song() {
    let t: &[&str] = &["|-start|p1a: Rillaboom|perish0", "|upkeep", "|faint|p1a: Rillaboom", "|", "|switch|p1a: Incineroar|Incineroar, L50|100/100"];
    let mut o = ReconOptions::new(2);
    o.stop = Stop::Replace;
    let r = reconstruct(&game(P1, P2, &[t]), &o, &Prior::embedded()).unwrap();
    assert!(mon(&r, SideRef::P1, "Rillaboom").fainted);
    assert_eq!(r.battle.p1.active[0], 0);
}

/// A Reg M-B request's 12 PP for Wish is not over the limit.
#[test]
fn a_reg_m_b_request_s_wish_pp() {
    let l: Vec<String> = game(P1, P2, &[&["|move|p1b: Whimsicott|Wish|p1b: Whimsicott"]]).iter().map(|x| x.replace("Reg M-D", "Reg M-B")).collect();
    let wish = |pp: u8| {
        let mut o = ReconOptions::new(2);
        let mons: Vec<_> = P1.iter().enumerate().map(|(i, m)| serde_json::json!({"ident": format!("p1: {m}"), "details": format!("{m}, L50"), "condition": "150/150", "active": i < 2})).collect();
        o.requests[0] = Some(serde_json::json!({"active": [{"moves": []}, {"moves": [{"move": "Wish", "id": "wish", "pp": pp, "maxpp": 12}]}], "side": {"id": "p1", "pokemon": mons}}));
        let r = reconstruct(&l, &o, &Prior::embedded()).unwrap();
        let w = mon(&r, SideRef::P1, "Whimsicott").clone();
        w.pp[w.moves.iter().position(|&m| m != u16::MAX && data::MOVES[m as usize].slug == "wish").unwrap()]
    };
    assert_eq!((wish(12), wish(11), wish(5)), (12, 11, 5));
}

/// Outrage and its kind lock the user in for two or three turns
/// (data/conditions.ts:253), if they hit.
#[test]
fn outrage_locks_the_user_in() {
    let p1 = ["Garchomp", "Whimsicott", "Incineroar", "Urshifu-Rapid-Strike"];
    let hit: &[&str] = &["|move|p1a: Garchomp|Outrage|p2a: Sableye", "|-damage|p2a: Sableye|60/100"];
    let again: &[&str] = &["|move|p1a: Garchomp|Outrage|p2a: Sableye|[from] lockedmove", "|-damage|p2a: Sableye|30/100"];
    let tired: &[&str] = &["|move|p1a: Garchomp|Outrage|p2a: Sableye|[from] lockedmove", "|-damage|p2a: Sableye|30/100", "|-start|p1a: Garchomp|confusion|[fatigue]"];
    let miss: &[&str] = &["|move|p1a: Garchomp|Outrage|p2a: Sableye|[miss]", "|-miss|p1a: Garchomp|p2a: Sableye"];
    let lock = |t: &[&[&str]]| {
        let r = after(p1, t);
        let m = mon(&r, SideRef::P1, "Garchomp");
        (m.lockin_turns, (m.lockin_move_slot != 255).then(|| data::MOVES[m.moves[m.lockin_move_slot as usize] as usize].slug))
    };
    assert_eq!(lock(&[hit]), (1, Some("outrage")));
    assert_eq!(lock(&[hit, again]), (1, Some("outrage")));
    assert_eq!(lock(&[hit, tired]), (0, None));
    assert_eq!(lock(&[miss]), (0, None));
    assert_eq!(lock(&[hit, &["|cant|p1a: Garchomp|flinch"]]), (0, None));
}

// --- Traps -----------------------------------------------------------------

/// A binding move (data/conditions.ts:222) and Mean Look's `trapped`
/// (data/conditions.ts:208) hold their target while their user is there.
#[test]
fn trapped_mons_stay_trapped() {
    let bind: &[&str] = &["|move|p2a: Sableye|Fire Spin|p1a: Rillaboom", "|-damage|p1a: Rillaboom|90/100", "|-activate|p1a: Rillaboom|move: Fire Spin|[of] p2a: Sableye"];
    let r = after(P1, &[bind]);
    assert_eq!(payload(mon(&r, SideRef::P1, "Rillaboom"), VolatileKind::PartialTrap), Some(4 | 1 << 8));
    let r = after(P1, &[bind, &["|-end|p1a: Rillaboom|Fire Spin|[partiallytrapped]"]]);
    assert_eq!(payload(mon(&r, SideRef::P1, "Rillaboom"), VolatileKind::PartialTrap), None);
    let look: &[&str] = &["|move|p2a: Sableye|Mean Look|p1a: Rillaboom", "|-activate|p1a: Rillaboom|trapped"];
    let r = after(P1, &[look]);
    assert_eq!(payload(mon(&r, SideRef::P1, "Rillaboom"), VolatileKind::Trapped), Some(1 << 16));
    let r = after(P1, &[look, &["|faint|p2a: Sableye"]]);
    assert_eq!(payload(mon(&r, SideRef::P1, "Rillaboom"), VolatileKind::Trapped), None);
}

/// Gravity grounds and Magic Room takes the item of every mon on the field.
#[test]
fn gravity_and_magic_room_reach_the_mons() {
    let r = after(P1, &[&["|-fieldstart|move: Gravity", "|-fieldstart|move: Magic Room|[of] p1a: Rillaboom"]]);
    for m in ["Rillaboom", "Whimsicott"] {
        let m = mon(&r, SideRef::P1, m);
        assert!(m.volatiles.has(VolatileKind::GravityGrounded) && m.item_suppressed);
    }
    assert!(!mon(&r, SideRef::P1, "Incineroar").item_suppressed);
}

/// A Wish lands at the end of the next turn; a Healing Wish waits for the
/// slot's next mon (data/moves.ts wish, healingwish).
#[test]
fn a_pending_wish_is_carried() {
    let state = |t: &[&[&str]]| serde_json::to_value(&after(P1, t).battle).unwrap();
    let wish: &[&str] = &["|move|p1b: Whimsicott|Wish|p1b: Whimsicott"];
    let v = state(&[wish]);
    assert_eq!(v["wish_pending"][0][1]["turns"], 1);
    assert!(v["wish_pending"][0][1]["heal"].as_u64().unwrap() > 60);
    assert!(state(&[wish, &[]])["wish_pending"][0][1].is_null());
    assert!(state(&[&["|move|p1b: Whimsicott|Wish|p1b: Whimsicott", "|-fail|p1b: Whimsicott"]])["wish_pending"][0][1].is_null());
    let hw: &[&str] = &["|move|p1b: Whimsicott|Healing Wish|p1b: Whimsicott", "|faint|p1b: Whimsicott", "|upkeep", "|", "|switch|p1b: Incineroar|Incineroar, L50|100/100"];
    let mut o = ReconOptions::new(2);
    o.stop = Stop::Replace;
    let r = reconstruct(&game(P1, P2, &[hw]), &o, &Prior::embedded()).unwrap();
    assert_eq!(serde_json::to_value(&r.battle).unwrap()["healing_wish"][0][1], true);
}

/// A Tatsugiri in a Dondozo's mouth does not act (data/abilities.ts commander).
#[test]
fn commander_is_carried() {
    let p1 = ["Dondozo", "Tatsugiri", "Incineroar", "Rillaboom"];
    let go: &[&str] = &["|-activate|p1b: Tatsugiri|ability: Commander|[of] p1a: Dondozo"];
    let r = after(p1, &[go]);
    assert!(mon(&r, SideRef::P1, "Tatsugiri").commanding);
    let d = mon(&r, SideRef::P1, "Dondozo");
    assert!(d.commanded && d.commanded_by == 1);
    let r = after(p1, &[go, &["|faint|p1a: Dondozo"]]);
    assert!(!mon(&r, SideRef::P1, "Tatsugiri").commanding);
}

/// Protean works once a stint (data/abilities.ts:3452), and Belch needs a
/// berry eaten at any time (sim/pokemon.ts:1827).
#[test]
fn protean_and_belch_remember() {
    let p1 = ["Meowscarada", "Whimsicott", "Incineroar", "Rillaboom"];
    let r = after(p1, &[&["|-start|p1a: Meowscarada|typechange|Grass|[from] ability: Protean", "|-enditem|p1b: Whimsicott|Sitrus Berry|[eat]"]]);
    assert!(mon(&r, SideRef::P1, "Meowscarada").protean_used);
    assert!(mon(&r, SideRef::P1, "Whimsicott").ate_berry);
    assert!(!mon(&r, SideRef::P1, "Meowscarada").ate_berry);
    let swap: &[&str] = &["|-start|p1a: Meowscarada|typechange|Grass|[from] ability: Protean", "|move|p1a: Meowscarada|Skill Swap|p2a: Sableye", "|-activate|p1a: Meowscarada|Skill Swap|Prankster|Protean|[of] p2a: Sableye", "|-start|p2a: Sableye|typechange|Ghost|[from] ability: Protean"];
    let r = after(p1, &[swap]);
    assert!(!mon(&r, SideRef::P1, "Meowscarada").protean_used && mon(&r, SideRef::P2, "Sableye").protean_used);
}

/// Leech Seed heals the seeder's slot (data/moves.ts leechseed), Attract ends
/// with its source: neither `-start` line names it.
#[test]
fn leech_seed_and_attract_know_their_source() {
    let p2 = ["Sableye", "Garchomp", "Rotom-Wash", "Primarina"];
    let t: &[&str] = &["|move|p2b: Garchomp|Leech Seed|p1a: Rillaboom", "|-start|p1a: Rillaboom|move: Leech Seed", "|move|p2b: Garchomp|Attract|p1a: Rillaboom", "|-start|p1a: Rillaboom|Attract"];
    let r = at(&game(P1, p2, &[t]), 2);
    let m = mon(&r, SideRef::P1, "Rillaboom");
    assert_eq!((payload(m, VolatileKind::LeechSeed), payload(m, VolatileKind::Attract)), (Some(1 << 8 | 1), Some(1 << 8 | 1)));
}

/// A Future Sight whose target fainted ends without an `-end` line
/// (data/conditions.ts futuremove onEnd).
#[test]
fn a_future_sight_is_over_after_three_turns() {
    let p2 = ["Sableye", "Garchomp", "Rotom-Wash", "Primarina"];
    let t: &[&str] = &["|move|p2b: Garchomp|Future Sight|p1a: Rillaboom", "|-start|p2b: Garchomp|move: Future Sight"];
    let state = |n: u32, t: &[&[&str]]| serde_json::to_value(&at(&game(P1, p2, t), n).battle).unwrap()["future_pending"][0][0].clone();
    assert_eq!(state(3, &[t, &[]])["turns"], 1);
    assert!(state(4, &[t, &[], &["|-hint|Future Sight did not hit because the target is fainted."]]).is_null());
}

// --- What the next turn depends on -----------------------------------------

/// Ally Switch again at once works one time in 3 (data/moves.ts allyswitch).
#[test]
fn ally_switch_in_a_row() {
    let swap: &[&str] = &["|move|p1b: Whimsicott|Ally Switch|p1b: Whimsicott", "|swap|p1b: Whimsicott|0|[from] move: Ally Switch"];
    let back: &[&str] = &["|move|p1a: Whimsicott|Ally Switch|p1a: Whimsicott", "|swap|p1a: Whimsicott|1|[from] move: Ally Switch"];
    let fail: &[&str] = &["|move|p1a: Whimsicott|Ally Switch||[still]", "|-fail|p1a: Whimsicott"];
    let chance = |t: &[&[&str]]| payload(mon(&after(P1, t), SideRef::P1, "Whimsicott"), VolatileKind::AllySwitch);
    assert_eq!(chance(&[swap]), Some(3));
    assert_eq!(chance(&[swap, back]), Some(9));
    assert_eq!(chance(&[swap, fail]), None);
    assert_eq!(chance(&[swap, &[]]), None);
}

/// Lock-On holds for the next turn, on one mon (data/moves.ts lockon).
#[test]
fn lock_on_is_carried() {
    let p2 = ["Sableye", "Garchomp", "Rotom-Wash", "Primarina"];
    let t: &[&str] = &["|move|p1a: Rillaboom|Lock-On|p2b: Garchomp", "|-activate|p1a: Rillaboom|move: Lock-On|[of] p2b: Garchomp"];
    let lock = |n: u32, t: &[&[&str]]| payload(mon(&at(&game(P1, p2, t), n), SideRef::P1, "Rillaboom"), VolatileKind::LockOn);
    assert_eq!(lock(2, &[t]), Some(1 << 1 | 1 | 1 << 8));
    assert_eq!(lock(3, &[t, &[]]), None);
}

/// Cud Chew eats the berry again a turn later (data/abilities.ts cudchew).
#[test]
fn cud_chew_waits_a_turn() {
    let p1 = ["Farigiraf", "Whimsicott", "Incineroar", "Rillaboom"];
    let eat: &[&str] = &["|-ability|p1a: Farigiraf|Cud Chew", "|-enditem|p1a: Farigiraf|Sitrus Berry|[eat]"];
    let chew: &[&str] = &["|-activate|p1a: Farigiraf|ability: Cud Chew", "|-enditem|p1a: Farigiraf|Sitrus Berry|[eat]"];
    let pending = |t: &[&[&str]]| {
        let r = after(p1, t);
        let m = mon(&r, SideRef::P1, "Farigiraf");
        (data::ITEMS.get(m.cud_chew_berry as usize).map(|i| i.slug), m.cud_chew_counter)
    };
    assert_eq!(pending(&[eat]), (Some("sitrusberry"), 1));
    assert_eq!(pending(&[eat, chew]), (None, 0));
}

/// Supersweet Syrup works once a battle (data/abilities.ts supersweetsyrup).
#[test]
fn supersweet_syrup_is_spent() {
    let p1 = ["Hydrapple", "Whimsicott", "Incineroar", "Rillaboom"];
    let r = after(p1, &[&["|-ability|p1a: Hydrapple|Supersweet Syrup"]]);
    assert!(mon(&r, SideRef::P1, "Hydrapple").syrup_triggered);
}

/// Copycat uses the last move of the turn before (sim/battle.ts:394).
#[test]
fn the_last_move_is_known() {
    let r = after(P1, &[&["|move|p1a: Rillaboom|Wood Hammer|p2a: Sableye", "|move|p2a: Sableye|Night Shade|p1a: Rillaboom"]]);
    let v = serde_json::to_value(&r.battle).unwrap();
    let name = |k: &str| data::MOVES[v[k].as_u64().unwrap() as usize].slug;
    assert_eq!((name("last_move_before"), name("last_move_any")), ("woodhammer", "nightshade"));
}

/// Stomping Tantrum doubles after a move that failed (`moveLastTurnResult`,
/// data/moves.ts:18238), not after a blocked one; the Metronome item counts
/// uses that worked (data/items.ts metronome).
#[test]
fn how_the_last_move_went() {
    let wood = "|move|p1a: Rillaboom|Wood Hammer|p2a: Sableye";
    let hit: &[&str] = &[wood, "|-damage|p2a: Sableye|60/100"];
    for (turn, want) in [
        (hit, "Succeeded"),
        (&[wood, "|-miss|p1a: Rillaboom|p2a: Sableye"][..], "Failed"),
        (&[wood, "|-immune|p2a: Sableye"][..], "Failed"),
        (&["|cant|p1a: Rillaboom|flinch"][..], "Failed"),
        (&[wood, "|-activate|p2a: Sableye|move: Protect"][..], "Skipped"),
        (&["|move|p1a: Rillaboom|Swords Dance|p1a: Rillaboom", "|-boost|p1a: Rillaboom|atk|0"][..], "Failed"),
        (&[][..], "None"),
    ] {
        assert_eq!(format!("{:?}", mon(&after(P1, &[turn]), SideRef::P1, "Rillaboom").move_last_turn_result), want, "{turn:?}");
    }
    let item = "|-item|p1a: Rillaboom|Metronome|[from] ability: Frisk|[of] p2a: Sableye";
    let r = after(P1, &[&[item, wood, "|-damage|p2a: Sableye|80/100"], hit, hit]);
    assert_eq!(mon(&r, SideRef::P1, "Rillaboom").metronome_count, 2);
}

/// In Champions the third try to move thaws a frozen mon
/// (data/mods/champions/conditions.ts:43).
#[test]
fn a_freeze_counts_down() {
    let frz: &[&str] = &["|move|p2a: Sableye|Ice Punch|p1a: Rillaboom", "|-damage|p1a: Rillaboom|60/100", "|-status|p1a: Rillaboom|frz"];
    let cant: &[&str] = &["|cant|p1a: Rillaboom|frz"];
    let left = |t: &[&[&str]]| mon(&after(P1, t), SideRef::P1, "Rillaboom").sleep_turns();
    assert_eq!((left(&[frz]), left(&[frz, cant]), left(&[frz, cant, cant])), (0, 2, 1));
}

/// Trick-or-Treat adds a type (data/moves.ts trickortreat), which a type
/// change removes (sim/pokemon.ts setType).
#[test]
fn an_added_type_is_carried() {
    let add = "|-start|p1a: Rillaboom|typeadd|Ghost|[from] move: Trick-or-Treat";
    let r = after(P1, &[&[add]]);
    assert_eq!(data::TYPE_NAMES[mon(&r, SideRef::P1, "Rillaboom").added_type as usize], "Ghost");
    let r = after(P1, &[&[add, "|-start|p1a: Rillaboom|typechange|Water"]]);
    assert_eq!(mon(&r, SideRef::P1, "Rillaboom").added_type, 255);
}

/// Gravity brings a flying mon down (data/moves.ts gravity onFieldStart).
#[test]
fn gravity_ends_a_fly() {
    let t: &[&str] = &["|move|p1a: Rillaboom|Fly||[still]", "|-prepare|p1a: Rillaboom|Fly"];
    assert_eq!(mon(&after(P1, &[t]), SideRef::P1, "Rillaboom").charging_turns, 1);
    let g: &[&str] = &["|move|p1a: Rillaboom|Fly||[still]", "|-prepare|p1a: Rillaboom|Fly", "|-fieldstart|move: Gravity", "|-activate|p1a: Rillaboom|move: Gravity"];
    assert_eq!(mon(&after(P1, &[g]), SideRef::P1, "Rillaboom").charging_turns, 0);
}

/// Destiny Bond lasts until the user's next action (data/moves.ts:3498).
#[test]
fn destiny_bond_is_carried() {
    let t: &[&str] = &["|move|p1b: Whimsicott|Destiny Bond|p1b: Whimsicott", "|-singlemove|p1b: Whimsicott|Destiny Bond"];
    let has = |t: &[&[&str]]| mon(&after(P1, t), SideRef::P1, "Whimsicott").volatiles.has(VolatileKind::DestinyBond);
    assert!(has(&[t]) && !has(&[t, &["|cant|p1b: Whimsicott|flinch"]]));
}

/// Side conditions act in the order they went up (sim/battle.ts effectOrder).
#[test]
fn side_conditions_keep_their_order() {
    let r = after(P1, &[&["|move|p1a: Rillaboom|Spikes|p2a: Sableye", "|-sidestart|p2: B|Spikes", "|-sidestart|p2: B|move: Stealth Rock", "|-sidestart|p2: B|Spikes"]]);
    assert_eq!(r.battle.p2.conditions.hazard_order, [2, 1, 0, 0]);
}

/// So is a berry eaten in the turn's last Update (sim/battle.ts runAction).
#[test]
fn a_replacement_after_a_late_berry() {
    let t: &[&str] = &["|faint|p1a: Rillaboom", "|", "|upkeep", "|-enditem|p1b: Whimsicott|Sitrus Berry|[eat]", "|", "|switch|p1a: Incineroar|Incineroar, L50|100/100"];
    let mut o = ReconOptions::new(2);
    o.stop = Stop::Replace;
    let r = reconstruct(&game(P1, P2, &[t]), &o, &Prior::embedded()).unwrap();
    let m = mon(&r, SideRef::P1, "Whimsicott");
    assert_eq!(data::ITEMS[m.consumed_item as usize].slug, "sitrusberry");
}

/// Locked into a move Copycat called: not in the set, so no position can hold
/// it. It is refused, and the move does not join the set.
#[test]
fn a_called_lock_is_refused() {
    let call = |mv: &str| ["|move|p1a: Rillaboom|Copycat|p1a: Rillaboom".to_string(), format!("|move|p1a: Rillaboom|{mv}|p2a: Sableye|[from] move: Copycat")];
    let (sky, rage) = (call("Sky Attack"), call("Outrage"));
    let charge: &[&str] = &[&sky[0], &sky[1], "|-prepare|p1a: Rillaboom|Sky Attack"];
    let outrage: &[&str] = &[&rage[0], &rage[1], "|-damage|p2a: Sableye|60/100"];
    for (t, want) in [(charge, "twoturnmove"), (outrage, "lockedmove")] {
        let e = reconstruct(&game(P1, P2, &[t]), &ReconOptions::new(2), &Prior::embedded()).err().expect("refused").to_string();
        assert!(e.contains("unsupported") && e.contains(want), "{e}");
    }
    let release: &[&str] = &["|move|p1a: Rillaboom|Sky Attack|p2a: Sableye|[from] lockedmove", "|-damage|p2a: Sableye|60/100"];
    let r = after(P1, &[charge, release]);
    assert!(!mon(&r, SideRef::P1, "Rillaboom").moves.iter().any(|&m| m != u16::MAX && data::MOVES[m as usize].slug == "skyattack"));
}

/// States the engine has no rules for are refused, not dropped, and only
/// while they last.
#[test]
fn states_without_rules_are_refused() {
    for v in ["Laser Focus", "Embargo", "Telekinesis", "Autotomize"] {
        let start = format!("|-start|p1a: Rillaboom|{v}");
        let t: &[&str] = &[&start];
        let e = reconstruct(&game(P1, P2, &[t]), &ReconOptions::new(2), &Prior::embedded()).err().expect("refused").to_string();
        assert!(e.contains("unsupported: volatile"), "{e}");
        let back: &[&str] = &["|switch|p1a: Incineroar|Incineroar, L50|100/100"];
        let again: &[&str] = &["|switch|p1a: Rillaboom|Rillaboom, L50|100/100"];
        assert!(!mon(&after(P1, &[t, back, again]), SideRef::P1, "Rillaboom").fainted);
    }
}
