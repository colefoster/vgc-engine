//! Positions saved by an older build must still load: every field a serialized struct gains
//! needs a `#[serde(default)]` or a `#[serde(skip)]`. The fixtures are four battles after five
//! steps each, written by f0101f1b with `serde_json::to_string(&battle)`, by a default build and
//! by a `ps-rng` one. (bincode carries no field names, so it only loads what the same build wrote.)

use serde_json::Value;
use vgc_engine_core::{Battle, Choice, SideRef};

const DEFAULT_BUILD: &str = include_str!("fixtures/battles-f0101f1b.jsonl");
#[cfg(feature = "ps-rng")]
const PS_BUILD: &str = include_str!("fixtures/battles-f0101f1b-ps.jsonl");

/// Every field of the old save that the new one still has kept its value.
fn assert_kept(old: &Value, new: &Value, at: &str) {
    match (old, new) {
        (Value::Object(o), Value::Object(n)) => {
            for (k, v) in o {
                if let Some(w) = n.get(k) {
                    assert_kept(v, w, &format!("{at}.{k}"));
                }
            }
        }
        (Value::Array(o), Value::Array(n)) if o.len() == n.len() => {
            for (i, (v, w)) in o.iter().zip(n).enumerate() {
                assert_kept(v, w, &format!("{at}[{i}]"));
            }
        }
        _ => assert_eq!(old, new, "{at}"),
    }
}

fn load_and_finish(saves: &str) {
    assert_eq!(saves.lines().count(), 4);
    for (i, line) in saves.lines().enumerate() {
        let mut b: Battle = serde_json::from_str(line).unwrap_or_else(|e| panic!("save {i}: {e}"));
        b.rehydrate_caches();
        assert_kept(&serde_json::from_str(line).unwrap(), &serde_json::to_value(&b).unwrap(), &format!("save {i}"));
        let active = b.format().active_count() as u8;
        for _ in 0..1000 {
            if b.winner().is_some() {
                break;
            }
            let pick = |side: SideRef| {
                let mut out: Vec<Choice> = Vec::new();
                for slot in 0..active {
                    let free = b.legal_choices(side, slot).into_iter().find(|c| {
                        !matches!(c, Choice::Switch { team_index, .. }
                            if out.iter().any(|o| matches!(o, Choice::Switch { team_index: t, .. } if t == team_index)))
                    });
                    out.push(free.unwrap_or(Choice::Pass { actor_slot: slot }));
                }
                out
            };
            let (p1, p2) = (pick(SideRef::P1), pick(SideRef::P2));
            b.step(&p1, &p2);
        }
        assert!(b.winner().is_some(), "save {i} never ends");
    }
}

#[test]
fn a_position_saved_before_these_fields_loads() {
    load_and_finish(DEFAULT_BUILD);
}

#[cfg(feature = "ps-rng")]
#[test]
fn a_ps_rng_position_saved_before_these_fields_loads() {
    load_and_finish(PS_BUILD);
}
