//! The event machinery: sorting, ties, relay values, suppression, and what happens when something is missing.
//! The expected numbers were printed by Showdown fffbaec21 for the same calls and seed.

use vgc_engine_core::ps_json::Json;
use vgc_engine_event::battle::Battle;
use vgc_engine_event::dex::Dex;
use vgc_engine_event::ids::{cn, ev, mv};
use vgc_engine_event::prng::Prng;
use vgc_engine_event::state::EffectState;
use vgc_engine_event::val::*;

const SEED: &str = "sodium,00000000000000000000000000000007";

/// One Pokemon a side: species, ability, item.
fn fight(format: &str, a: [&str; 3], b: [&str; 3]) -> Battle {
    let (dex, f) = Dex::format(format).expect("a format");
    let team = |[s, a, i]: [&str; 3]| {
        let ivs = r#"{"hp":31,"atk":31,"def":31,"spa":31,"spd":31,"spe":31}"#;
        let set = format!(r#"{{"name":"{s}","species":"{s}","ability":"{a}","item":"{i}","moves":["tackle","ember"],"nature":"Hardy","gender":"M","level":100,"ivs":{ivs}}}"#);
        [Json::parse(&set).expect("a set")]
    };
    let mut b = vgc_engine_event::team::battle(dex, f, SEED, [&team(a), &team(b)], None).expect("a battle");
    b.start();
    if dex.gen_ >= 5 {
        for s in 0..2 {
            assert!(b.choose(s, "team 1").is_ok());
        }
        b.commit_choices().expect("all ported");
    }
    assert_eq!(b.stop, "");
    b
}
fn foe_pair(b: &Battle) -> (P, P) {
    (b.sides[0].active[0], b.sides[1].active[0])
}
/// Puts a volatile there without its `onStart`.
fn give(b: &mut Battle, p: P, id: u16) {
    let st: EffectState = b.init_state(id, p);
    b.put_vol(p, st);
}
fn event(b: &mut Battle, e: u8, target: P, source: P, id: u16, relay: Val) -> Val {
    let m = b.new_move(id);
    let fx = b.mfx(m);
    b.run_event(e, target, source, fx, relay)
}

/// `speedSort` on (id, order, priority, speed, subOrder, effectOrder).
#[test]
fn speed_sort_orders_and_shuffles_ties_with_showdowns_draws() {
    let mut b = fight("gen4ubers", ["Snorlax", "Guts", ""], ["Snorlax", "Guts", ""]);
    type K = (u8, f64, f64, f64, f64, f64);
    let cmp = |a: &K, b: &K| [a.1 - b.1, b.2 - a.2, b.3 - a.3, a.4 - b.4, a.5 - b.5].into_iter().find(|&d| d != 0.0).unwrap_or(0.0);
    let last = u32::MAX as f64;
    let mut l: [K; 10] = [
        (0, last, 0.0, 100.0, 0.0, 0.0),
        (1, last, 0.0, 100.0, 0.0, 0.0),
        (2, 5.0, 0.0, 10.0, 0.0, 0.0),
        (3, last, 1.0, 50.0, 0.0, 0.0),
        (4, last, 0.0, 100.0, 0.0, 0.0),
        (5, 5.0, 0.0, 20.0, 0.0, 0.0),
        (6, last, 0.0, 100.0, 2.0, 0.0),
        (7, last, 0.0, 100.0, 0.0, 3.0),
        (8, last, 0.0, 30.0, 0.0, 0.0),
        (9, last, 0.0, 30.0, 0.0, 0.0),
    ];
    b.prng = Prng::from_seed(SEED).unwrap();
    b.speed_sort(&mut l, cmp);
    assert_eq!(l.map(|x| x.0), [5, 2, 3, 1, 0, 4, 7, 6, 8, 9]);
    assert_eq!(b.prng.random(1000), 8, "a tie of three draws twice, a tie of two once");

    let mut l: [K; 3] = [(0, last, 0.0, 3.0, 0.0, 0.0), (1, last, 0.0, 2.0, 0.0, 0.0), (2, last, 0.0, 1.0, 0.0, 0.0)];
    b.prng = Prng::from_seed(SEED).unwrap();
    b.speed_sort(&mut l, cmp);
    assert_eq!(l.map(|x| x.0), [0, 1, 2]);
    assert_eq!(b.prng.random(1000), 242, "no tie, no draw");
}

#[test]
fn relay_values_pass_through_when_nobody_answers() {
    let mut b = fight("gen4ubers", ["Ursaring", "Guts", "Choice Band"], ["Snorlax", "Guts", ""]);
    let (p, t) = foe_pair(&b);
    let mut hit = |v| event(&mut b, ev::HIT, p, t, mv::TACKLE, v);
    assert_eq!(hit(Val::U), Val::T, "undefined comes back as true");
    assert_eq!(hit(Val::Null), Val::T, "null too");
    assert_eq!(hit(Val::N(7.0)), Val::N(7.0));
    assert_eq!(hit(Val::ZERO), Val::ZERO);
}

#[test]
fn modifiers_chain_and_apply_once() {
    let mut b = fight("gen4ubers", ["Ursaring", "Guts", "Choice Band"], ["Snorlax", "Guts", ""]);
    let (p, t) = foe_pair(&b);
    let outer = b.event.id;
    let atk = |b: &mut Battle, x: f64| event(b, ev::MODIFY_ATK, p, t, mv::TACKLE, Val::N(x));
    assert_eq!(atk(&mut b, 301.0), Val::N(451.0), "Choice Band");
    b.pm(p).status = cn::BRN;
    b.touch();
    assert_eq!(atk(&mut b, 301.0), Val::N(677.0), "Choice Band and Guts");
    give(&mut b, p, cn::GASTROACID);
    assert_eq!(atk(&mut b, 301.0), Val::N(451.0), "Gastro Acid stops Guts");
    give(&mut b, p, cn::EMBARGO);
    assert_eq!(atk(&mut b, 301.0), Val::N(301.0), "Embargo stops the Choice Band");
    assert_eq!(atk(&mut b, 301.5), Val::N(301.5), "only whole numbers are modified");
    assert_eq!(b.event.id, outer, "the outer event is back");
}

#[test]
fn a_falsy_answer_ends_the_event() {
    let mut b = fight("gen5ubers", ["Ursaring", "Guts", ""], ["Lapras", "Water Absorb", "Leftovers"]);
    let (p, t) = foe_pair(&b);
    assert_eq!(event(&mut b, ev::TRY_HIT, t, p, mv::SURF, Val::U), Val::Null, "Water Absorb returns null");
    give(&mut b, t, cn::GASTROACID);
    assert_eq!(event(&mut b, ev::TRY_HIT, t, p, mv::SURF, Val::U), Val::T);
}

#[test]
fn cloud_nine_suppresses_weather() {
    let mut b = fight("gen4ubers", ["Tyranitar", "Sand Stream", ""], ["Golduck", "Cloud Nine", ""]);
    let (p, t) = foe_pair(&b);
    let spd = |b: &mut Battle| (b.effective_weather(), event(b, ev::MODIFY_SP_D, p, t, mv::SURF, Val::N(301.0)));
    assert_eq!(b.field.weather, cn::SANDSTORM);
    assert_eq!(spd(&mut b), (0, Val::N(301.0)));
    give(&mut b, t, cn::GASTROACID);
    assert_eq!(spd(&mut b), (cn::SANDSTORM, Val::N(451.0)));
}

/// What does not fit ends the game and says what it was.
#[test]
fn overflows_are_errors_with_a_name() {
    let mut b = fight("gen4ubers", ["Snorlax", "Guts", ""], ["Snorlax", "Guts", ""]);
    let (p, t) = foe_pair(&b);
    for id in 1..=80 {
        give(&mut b, p, id);
        give(&mut b, t, id);
    }
    assert_eq!(b.stop, "");
    give(&mut b, t, 81);
    assert_eq!(b.stop, "overflow: volatiles");
    // The first reason stays.
    b.stop("another");
    assert_eq!(b.stop, "overflow: volatiles");
}

/// As many as one residual can have.
#[test]
fn speed_sort_takes_255() {
    let b = fight("gen4ubers", ["Snorlax", "Guts", ""], ["Snorlax", "Guts", ""]);
    for n in [16u32, 17, 255] {
        let mut l: Vec<u32> = (0..n).map(|i| i * 101 % 257).collect();
        let mut want = l.clone();
        want.sort_unstable();
        vgc_engine_event::battle::speed_sort(&mut b.prng.clone(), &mut l, |a, b| *a as f64 - *b as f64);
        assert_eq!(l, want);
    }
}

/// All Pokemon share one list of volatiles: each keeps its own, in the order they came.
#[test]
fn volatiles_of_different_pokemon_do_not_mix() {
    use vgc_engine_event::state::{EffectState, Vols};
    let mut vols = Vols::default();
    let mut want: [Vec<u16>; 12] = Default::default();
    let mut x = 1u32;
    for _ in 0..20_000 {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let (p, id, what) = ((x >> 8) as usize % 12, (x >> 12) as u16 % 13, (x >> 16) % 32);
        let own = &mut want[p];
        if what == 0 {
            assert_eq!(vols.clear(p as u8), !own.is_empty());
            own.clear();
        } else if what < 18 {
            assert!(vols.insert(p as u8, EffectState { id, serial: x, ..Default::default() }));
            if !own.contains(&id) {
                own.push(id);
            }
            assert_eq!(vols.get_mut(p as u8, id).map(|s| s.serial), Some(x));
        } else {
            assert_eq!(vols.remove(p as u8, id), own.contains(&id));
            own.retain(|&i| i != id);
        }
        for (q, l) in want.iter().enumerate() {
            assert!(vols.list(q as u8).iter().map(|s| s.id).eq(l.iter().copied()));
        }
    }
}

/// Moves in use are not overwritten by new ones.
#[test]
fn held_moves_survive() {
    let mut b = fight("gen4ubers", ["Snorlax", "Guts", ""], ["Snorlax", "Guts", ""]);
    let m = b.new_move(mv::TACKLE);
    let before = b.hold(m);
    assert_eq!(before, 0);
    for _ in 0..20 {
        assert_ne!(b.new_move(mv::EMBER), m);
    }
    assert_eq!(b.m(m).id, mv::TACKLE);
    assert_eq!(b.stop, "");
    b.held = 0xFF;
    b.new_move(mv::EMBER);
    assert_eq!(b.stop, "overflow: moves in use at once");
}

/// A move whose slot was used again can't be read by its old number, nor can "no move".
#[test]
fn stale_moves_are_caught() {
    let b = fight("gen4ubers", ["Snorlax", "Guts", ""], ["Snorlax", "Guts", ""]);
    let gone = |m: u8, uses: usize| {
        let mut b = b.clone();
        for _ in 0..uses {
            b.new_move(mv::EMBER);
        }
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| b.m(m).id)).is_err()
    };
    let mut c = b.clone();
    let m = c.new_move(mv::TACKLE);
    assert!(!gone(m, 1));
    assert!(gone(m, 9));
    assert!(gone(NOMV, 0));
}

#[test]
fn every_generation_loads() {
    for g in 1..=9 {
        assert_eq!(Dex::get(g).unwrap().gen_, g);
    }
    assert!(Dex::format("gen9ou").is_none(), "gen 9 belongs to the other core");
    let row = |id: &str| Dex::format(id).map(|(d, f)| (d.gen_, f.doubles));
    assert_eq!(row("gen6anythinggoes"), Some((6, false)));
    for id in ["gen9championsnationaldex", "gen9championsnatdexdraft"] {
        let (d, _) = Dex::format(id).expect(id);
        assert_eq!((d.gen_, d.champions), (9, true), "{id}");
    }
    // Data that only some generations have.
    let m = |g: u8, id: u16| &Dex::get(g).unwrap().moves[id as usize];
    assert_eq!((m(4, mv::TACKLE).bp, m(5, mv::TACKLE).bp, m(7, mv::TACKLE).bp), (35, 50, 40));
}

/// A move's boosts are applied, and shown, in the order Showdown's data has them.
#[test]
fn boosts_keep_their_order() {
    let b = fight("gen5ubers", ["Snorlax", "Guts", ""], ["Snorlax", "Guts", ""]);
    let order = |id: u16| b.dex.moves[id as usize].hit.boosts.iter().map(|x| x.0).collect::<Vec<_>>();
    assert_eq!(order(mv::SHELLSMASH), [1, 3, 0, 2, 4]);
    assert_eq!(order(mv::HONECLAWS), [0, 5]);
    assert_eq!(order(mv::SHIFTGEAR), [4, 0]);
}

/// `pokemon.details` is still the Pokemon's own after Transform.
#[test]
fn details_after_transform() {
    let mut b = fight("gen5ubers", ["Mew", "Synchronize", ""], ["Snorlax", "Guts", ""]);
    let (p, t) = foe_pair(&b);
    assert!(b.transform_into(p, t, Fx::NONE));
    assert_eq!(b.details(p), "Mew, M");
}

/// A set with too many Pokemon is refused.
#[test]
fn seven_pokemon_are_refused() {
    let (dex, f) = Dex::format("gen5ubers").expect("a format");
    let set = Json::parse(r#"{"species":"Mew","ability":"Synchronize","moves":["tackle"],"gender":"N"}"#).expect("a set");
    let team = vec![set; 7];
    assert!(vgc_engine_event::team::battle(dex, f, SEED, [&team, &team], None).is_err());
}

/// Trapping with a linked volatile ends when either side leaves.
#[test]
fn linked_volatiles_go_together() {
    let mut b = fight("gen5ubers", ["Snorlax", "Guts", ""], ["Snorlax", "Guts", ""]);
    let (p, t) = foe_pair(&b);
    b.add_linked_volatile(t, cn::TRAPPED, p, Fx::of(Eff::mv(mv::MEANLOOK)), cn::TRAPPER);
    assert!(b.has_vol(t, cn::TRAPPED) && b.has_vol(p, cn::TRAPPER));
    let mut c = b.clone();
    c.clear_volatile(p, true);
    assert!(!c.has_vol(t, cn::TRAPPED));
    b.remove_volatile(t, cn::TRAPPED);
    assert!(!b.has_vol(p, cn::TRAPPER));
}

/// Showdown takes two teams in one choice, and then has Pokemon twice. This core refuses the second and plays on.
#[test]
fn two_teams_in_one_choice_are_refused() {
    use vgc_engine_core::ps_stream::StreamOptions;
    use vgc_engine_event::stream::BattleStream;
    for bad in ["team,team", "default, team", "auto,team 21"] {
        let mut s = BattleStream::new(StreamOptions::default());
        s.write(">start {\"formatid\":\"gen8doublesubers\",\"seed\":\"sodium,00000000000000000000000000000001\"}").unwrap();
        for p in ["p1", "p2"] {
            s.write(&format!(">player {p} {{\"name\":\"{p}\",\"team\":\"Snorlax|||Immunity|BodySlam|||||||]Mew|||Synchronize|Tackle|||||||\"}}")).unwrap();
        }
        s.drain();
        s.write(&format!(">p1 {bad}")).unwrap();
        assert_eq!(s.drain(), ["sideupdate\np1\n|error|[Invalid choice] Can't choose for Team Preview: You already chose a team"], "{bad}");
        s.write(">p2 default").unwrap();
        assert!(s.drain().is_empty(), "{bad}: p1 has not chosen yet");
        s.write(">p1 team 21").unwrap();
        assert!(s.drain().concat().contains("|switch|p1a: Mew|"), "{bad}: the battle goes on");
    }
}
