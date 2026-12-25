//! Which moves have no implementation. The engine lets a mon use one, but the
//! move does nothing, so a caller that cares should look before it plays.
//!
//! This covers status moves, whose fallback in `Battle::resolve_status_move`
//! can be told apart from a real one: a debug build panics when a move reaches
//! it without being listed here, and `unimplemented_moves_are_exactly_the_listed_ones`
//! plays every status move to keep the lists honest. A damaging move always deals
//! its damage; one whose extra effect is missing or differs is listed in
//! `tools/protocol/ps-moves/known-failures.json` instead.

use vgc_engine_data as data;

use crate::battle::Battle;
use crate::side::SideRef;

/// Status moves with no effect in either ruleset. No legal set has one: all are `Past`
/// in standard gen 9.
const UNIMPLEMENTED: &[&str] = &[
    "assist", "camouflage", "captivate", "embargo", "extremeevoboost", "flowershield", "foresight",
    "gearup", "geomancy", "grasswhistle", "grudge", "hail", "healblock", "healorder", "iondeluge",
    "laserfocus", "lovelykiss", "luckychant", "magiccoat", "maxguard", "mefirst", "mindreader",
    "miracleeye", "mirrormove", "mudsport", "naturepower", "odorsleuth", "powder",
    "psychoshift", "purify", "refresh", "rototiller", "snatch", "spiderweb", "spotlight",
    "telekinesis", "venomdrench", "watersport",
];

/// Status moves with an effect in standard gen 9 but none under Champions rules. All are
/// `Past` there, so they come up in custom games alone.
const UNIMPLEMENTED_CHAMPIONS: &[&str] = &[
    "celebrate", "darkvoid", "defendorder", "floralhealing", "honeclaws", "lunardance", "metronome",
    "mimic", "poisongas", "sketch", "supersonic", "takeheart", "tarshot",
];

fn listed(slug: &str, champions: bool) -> bool {
    UNIMPLEMENTED.contains(&slug) || (champions && UNIMPLEMENTED_CHAMPIONS.contains(&slug))
}

/// Whether the move with this id (`data::MOVES` index) does anything.
pub fn move_is_implemented(move_id: u16, champions: bool) -> bool {
    data::MOVES.get(move_id as usize).is_none_or(|m| !listed(m.slug, champions))
}

/// PS ids of the moves that do nothing under these rules, in alphabetical order.
pub fn unimplemented_moves(champions: bool) -> Vec<&'static str> {
    data::MOVES.iter().map(|m| m.slug).filter(|slug| listed(slug, champions)).collect()
}

impl Battle {
    /// The moves on either team that do nothing: side, team index, move id.
    pub fn unimplemented_moves(&self) -> Vec<(SideRef, u8, u16)> {
        let mut out = Vec::new();
        for side in [SideRef::P1, SideRef::P2] {
            for (i, mon) in self.side(side).team.iter().enumerate() {
                let missing = mon.moves.iter().filter(|&&id| id != u16::MAX && !move_is_implemented(id, self.champions));
                out.extend(missing.map(|&id| (side, i as u8, id)));
            }
        }
        out
    }
}

#[cfg(test)]
thread_local! {
    static REACHED: std::cell::RefCell<std::collections::BTreeSet<String>> = const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

/// A status move fell through every implementation.
#[cfg(debug_assertions)]
pub(crate) fn reached_fallback(slug: &str, champions: bool) {
    #[cfg(test)]
    REACHED.with(|r| r.borrow_mut().insert(slug.to_string()));
    #[cfg(not(test))]
    assert!(listed(slug, champions), "{slug} has no implementation and isn't listed in coverage.rs");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BattleConfig, Choice, Format, Target, TeamBuilder};

    /// Every status move that reaches the fallback when used on a foe and on the partner.
    fn silent_moves(champions: bool) -> Vec<String> {
        REACHED.with(|r| r.borrow_mut().clear());
        for m in data::MOVES.iter().filter(|m| m.category == 2) {
            for (seed, side) in [(1, SideRef::P2), (2, SideRef::P2), (3, SideRef::P1)] {
                let p1 = format!(r#"[{{"species":"mew","moves":["{}"]}},{{"species":"snorlax","moves":["tackle"]}},{{"species":"blissey","moves":["tackle"]}}]"#, m.slug);
                let p2 = r#"[{"species":"umbreon","moves":["tackle"]},{"species":"milotic","moves":["tackle"]},{"species":"blissey","moves":["tackle"]}]"#;
                let Ok(p1) = TeamBuilder::from_json_in(&p1, champions) else { continue };
                let p2 = TeamBuilder::from_json_in(p2, champions).unwrap();
                let mut b = Battle::new(BattleConfig { format: Format::Doubles, seed }, p1, p2);
                b.champions = champions;
                let pass = |s| Choice::Pass { actor_slot: s };
                let used = Choice::Move { actor_slot: 0, move_slot: 0, target: Some(Target { side, slot: 1 }) };
                let _ = b.step(&[used, pass(1)], &[pass(0), pass(1)]);
            }
        }
        REACHED.with(|r| r.borrow().iter().cloned().collect())
    }

    /// (`reached_fallback` is only called in a debug build.)
    #[test]
    #[cfg_attr(not(debug_assertions), ignore)]
    fn unimplemented_moves_are_exactly_the_listed_ones() {
        for champions in [false, true] {
            assert_eq!(silent_moves(champions), unimplemented_moves(champions), "champions: {champions}");
        }
    }
}
