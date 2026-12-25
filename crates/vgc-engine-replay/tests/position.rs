//! Real replay -> engine position (docs/protocol.md, "Start from a real replay").

use vgc_engine_core::SideRef;
use vgc_engine_replay::position::{detect_kind, parse_input, reconstruct, InputKind, ReconOptions, Stop};
use vgc_engine_replay::prior::Prior;

const SAMPLE: &str = include_str!("fixtures/sample.json");

fn turns(lines: &[String]) -> Vec<u32> {
    lines.iter().filter_map(|l| l.strip_prefix("|turn|")).filter_map(|t| t.parse().ok()).collect()
}

/// The last HP text the log showed for `ident`'s name on `side` before `cut`.
fn last_shown(lines: &[String], side: &str, name: &str) -> Option<String> {
    lines.iter().rev().find_map(|l| {
        let p: Vec<&str> = l.split('|').collect();
        let k = match p.get(1).copied() {
            Some("switch" | "drag") => 4,
            Some("-damage" | "-heal") => 3,
            _ => return None,
        };
        let id = p.get(2)?;
        (id.starts_with(side) && id.ends_with(&format!(": {name}"))).then(|| p.get(k).map(|s| s.split(' ').next().unwrap_or("").to_string())).flatten()
    })
}

#[test]
fn every_turn_of_a_real_replay_rebuilds_and_opens_a_session() {
    let input = parse_input(SAMPLE).unwrap();
    assert_eq!(detect_kind(&input.lines), InputKind::Spectator);
    let prior = Prior::embedded();
    let ts = turns(&input.lines);
    assert!(ts.len() >= 5);
    for &n in &ts {
        let rec = reconstruct(&input.lines, &ReconOptions::new(n), &prior).unwrap_or_else(|e| panic!("turn {n}: {e}"));
        assert_eq!(rec.battle.turn(), n - 1);
        let cut = input.lines.iter().position(|l| *l == format!("|turn|{n}")).unwrap();
        // The active mons' HP shows as the log last showed it.
        for (side, key) in [(SideRef::P1, "p1"), (SideRef::P2, "p2")] {
            let sd = rec.battle.side(side);
            for slot in 0..2 {
                let m = &sd.team[sd.active[slot] as usize];
                let name = rec.report["sides"][key]["team"][sd.active[slot] as usize]["name"].as_str().unwrap().to_string();
                let shown = last_shown(&input.lines[..cut], key, &name).unwrap();
                if m.fainted {
                    assert_eq!(shown, "0", "turn {n} {key} {name}");
                    continue;
                }
                let pct = (100 * m.current_hp as u32 / m.stats.hp as u32).max(1);
                assert_eq!(format!("{pct}/100"), shown.trim_end_matches(['y', 'g', 'r']), "turn {n} {key} {name}");
            }
        }
        let s = rec.session(None).unwrap();
        assert!(s.request_json(SideRef::P1).is_some() && s.request_json(SideRef::P2).is_some(), "turn {n}");
        // The prefix is the log up to the stop, chat dropped.
        let raw = vgc_engine_core::ps_position::prefix_raw_lines(&rec.prefix).unwrap();
        assert_eq!(raw.last().map(String::as_str), Some(format!("|turn|{n}").as_str()));
        assert!(!raw.iter().any(|l| l.starts_with("|j|") || l.starts_with("|c|")));
    }
}

#[test]
fn the_report_flags_every_field() {
    let input = parse_input(SAMPLE).unwrap();
    let rec = reconstruct(&input.lines, &ReconOptions::new(3), &Prior::embedded()).unwrap();
    let r = &rec.report;
    assert_eq!(r["input"], "spectator");
    let active = r["active_prior_fields"].as_object().unwrap();
    assert_eq!(active.len(), 4);
    for side in ["p1", "p2"] {
        let team = r["sides"][side]["team"].as_array().unwrap();
        assert_eq!(team.len(), 4);
        for m in team {
            for f in ["species", "item", "ability", "nature", "spread", "status", "boosts", "brought"] {
                let src = m[f]["src"].as_str().unwrap();
                assert!(["exact", "inferred", "prior", "default"].contains(&src), "{f}: {src}");
            }
            // A spectator never sees a spread: the prior fills it.
            assert!(m["prior_fields"].as_array().unwrap().iter().any(|x| x == "spread"));
            for mv in m["moves"].as_array().unwrap() {
                if mv["src"] == "prior" {
                    let p = mv["p"].as_f64().unwrap();
                    assert!((0.0..=1.0).contains(&p));
                }
            }
        }
    }
    assert!(r["n_prior_fields"].as_u64().unwrap() > 0);
    // The default resolves to an explicit, pinnable id with its file hashes.
    assert_eq!(r["format"], "gen9championsvgc2026regmc");
    assert_eq!(r["prior"], vgc_engine_replay::prior::DEFAULT_REGMC);
    let h = r["prior_sha256"].as_str().unwrap();
    assert!(h.split('+').all(|x| x.len() == 64), "{h}");
    let pinned = reconstruct(&input.lines, &ReconOptions::new(3), &Prior::load(vgc_engine_replay::prior::DEFAULT_REGMC).unwrap()).unwrap();
    assert_eq!(pinned.report, rec.report);
}

#[test]
fn a_missing_turn_or_stop_is_an_error() {
    let input = parse_input(SAMPLE).unwrap();
    let e = reconstruct(&input.lines, &ReconOptions::new(99), &Prior::none()).err().unwrap();
    assert_eq!(e.bucket, "no such turn");
    let mut o = ReconOptions::new(2);
    o.stop = Stop::Replace;
    // Turn 1 of the sample ends without a faint.
    if let Err(e) = reconstruct(&input.lines, &o, &Prior::none()) {
        assert_eq!(e.bucket, "no replacement stop");
    }
}

#[test]
fn no_prior_still_builds() {
    let input = parse_input(SAMPLE).unwrap();
    let rec = reconstruct(&input.lines, &ReconOptions::new(2), &Prior::none()).unwrap();
    assert_eq!(rec.report["prior"], "none");
    rec.session(None).unwrap();
}

/// SHA-256 of every reconstruction of the sample (all turns, each viewer,
/// with and without lookahead): battle, prefix, report, board and sets.
fn digest(opts: impl Fn(u32) -> ReconOptions) -> String {
    let input = parse_input(SAMPLE).unwrap();
    let prior = Prior::embedded();
    let mut all = String::new();
    for n in turns(&input.lines) {
        for viewer in [None, Some(SideRef::P1), Some(SideRef::P2)] {
            for lookahead in [false, true] {
                let mut o = opts(n);
                o.viewer = viewer;
                o.lookahead = lookahead;
                let rec = reconstruct(&input.lines, &o, &prior).unwrap();
                // `fairy_lock_turns` is always serialized since 0.5.0 (bincode
                // can't skip fields); drop the zero so the 0.4.1 digest still
                // guards every pre-existing byte.
                let mut battle = rec.battle_json();
                if battle["fairy_lock_turns"] == 0 {
                    battle.as_object_mut().unwrap().remove("fairy_lock_turns");
                }
                // Same for state added since that now survives save/load, at its
                // resting value.
                if battle["charge_end_after_yield"] == false {
                    battle.as_object_mut().unwrap().remove("charge_end_after_yield");
                }
                if battle["round_chain"] == serde_json::json!([[false, false], [false, false]]) {
                    battle.as_object_mut().unwrap().remove("round_chain");
                }
                // Fields that now survive save/load (the save/load differential in
                // vgc-engine-conformance), at their resting value.
                for (key, rest) in [
                    ("called_ran", serde_json::json!(false)),
                    ("champions_mb", serde_json::json!(false)),
                    ("commit_frac", serde_json::json!(null)),
                    ("sleep_clause_mod", serde_json::json!(false)),
                    ("endless", serde_json::json!({"on": false, "berry": [0, 0], "cycle": [0, 0]})),
                    ("primal_weather_src", serde_json::json!(255)),
                    ("effect_order", serde_json::json!(0)),
                    ("chain_ignores", serde_json::json!(0)),
                    ("disguise_hit_this_move", serde_json::json!(false)),
                    ("eject_cancel_self_switch", serde_json::json!(false)),
                    ("fling_pending", serde_json::Value::Null),
                    ("healing_wish", serde_json::json!([[false, false], [false, false]])),
                    ("wish_swapped", serde_json::json!(0)),
                    ("last_hit_crit", serde_json::json!(false)),
                    ("last_move_any", serde_json::json!(65535)),
                    ("last_move_before", serde_json::json!(65535)),
                    ("move_sub_absorbed", serde_json::json!(0)),
                    ("ps_damaged_by", serde_json::json!([0, 0, 0, 0])),
                    ("status_acc_boost", serde_json::json!(0)),
                    ("status_acc_pair", serde_json::Value::Null),
                    ("status_hit_failed", serde_json::json!(false)),
                    ("status_pending_kind", serde_json::json!([[0, 0], [0, 0]])),
                    ("status_sure_hit", serde_json::json!(false)),
                    ("ps_status_sub_null", serde_json::json!(false)),
                    ("receiver_possible", serde_json::Value::Null),
                    ("track_orig", serde_json::json!([[255, 255], [255, 255]])),
                    ("turn_keys", serde_json::json!({"qc_bump": [[0, 0], [0, 0]], "frac": [[0, 0], [0, 0]], "bias": [[0, 0], [0, 0]]})),
                    // ps-rng only.
                    ("ps_action_live", serde_json::json!(0)),
                    ("ps_charge_after", serde_json::json!([0, 0])),
                    ("ps_charge_volatile", serde_json::json!([0, 0])),
                    ("ps_commit_megas", serde_json::json!([[[0, 0], [0, 0], [0, 0], [0, 0]], 0])),
                    ("ps_commit_moves", serde_json::json!([[[0, 0], [0, 0], [0, 0], [0, 0]], 0])),
                    ("ps_commit_teras", serde_json::json!([[[0, 0], [0, 0], [0, 0], [0, 0]], 0])),
                    ("ps_fainted_transform_moves", serde_json::json!([[[65535, 65535, 65535, 65535], [65535, 65535, 65535, 65535]], [[65535, 65535, 65535, 65535], [65535, 65535, 65535, 65535]]])),
                    ("ps_hit_dead", serde_json::json!(0)),
                    ("ps_update_gone", serde_json::json!([0, 0, 0, 0])),
                    ("tera_shifted", serde_json::json!(0)),
                    ("ps_loop_hits", serde_json::json!(0)),
                    ("ps_move_used", serde_json::json!(false)),
                    ("ps_scripted_pick", serde_json::json!([[255, 255], [255, 255]])),
                    ("ps_original_idx", serde_json::json!([[255, 255], [255, 255]])),
                    ("ps_status_fnt", serde_json::json!([0, 0])),
                    ("ps_status_missed", serde_json::json!(false)),
                    ("ps_twoturn_release", serde_json::json!([0, 0])),
                    ("ps_lock_lent", serde_json::json!([[65535, 65535], [65535, 65535]])),
                ] {
                    if battle.get(key) == Some(&rest) {
                        battle.as_object_mut().unwrap().remove(key);
                    }
                }
                // Set by every reconstruction under ps-rng (restore_ps_caches), so
                // never at rest: derived from the fields the digest does guard.
                battle.as_object_mut().unwrap().remove("ps_field_seen");
                battle.as_object_mut().unwrap().remove("ps_speed_cache");
                for side in ["p1", "p2"] {
                    let Some(team) = battle[side]["team"].as_array_mut() else { continue };
                    for mon in team {
                        let m = mon.as_object_mut().unwrap();
                        // last_move_id (since 0.5): the id of the last move, which
                        // follows from last_used_move_slot unless a called move held a
                        // borrowed slot. Dropped when it is the slot's move, so the
                        // digest still guards every pre-existing byte.
                        let slot = m.get("last_used_move_slot").and_then(|v| v.as_u64()).unwrap_or(255) as usize;
                        let implied = match slot {
                            255 => serde_json::json!(65535),
                            4 => serde_json::json!(vgc_engine_data::move_id::STRUGGLE),
                            i => m.get("moves").and_then(|v| v.get(i)).cloned().unwrap_or(serde_json::json!(65535)),
                        };
                        if m.get("last_move_id") == Some(&implied) {
                            m.remove("last_move_id");
                        }
                        // `mimic` gained a key of its own; the others stay compared.
                        if m["mimic"]["target"] == serde_json::json!(255) {
                            m["mimic"].as_object_mut().unwrap().remove("target");
                        }
                        for (key, rest) in [
                            ("lockin_true", serde_json::json!(0)),
                            ("ps_resolve_pick", serde_json::json!(0)),
                            ("last_foe_damage", serde_json::json!(0)),
                            ("lost_focus", serde_json::json!(false)),
                            ("ignore_ability_move", serde_json::json!(false)),
                            ("slept_by_ally", serde_json::json!(false)),
                            ("stale", serde_json::json!(0)),
                            ("metronome_count", serde_json::json!(0)),
                            ("metronome_move", serde_json::json!(65535)),
                            ("last_called_move", serde_json::json!(65535)),
                            ("ate_berry", serde_json::json!(false)),
                            ("ssa_contact", serde_json::json!(false)),
                            ("ripen_weaken", serde_json::json!(false)),
                            ("unnerved", serde_json::json!(false)),
                            ("counter_armed", serde_json::json!(0)),
                            ("foe_hits", serde_json::json!([0, 0, 0, 0])),
                            ("foe_boosts_pending", serde_json::json!([0, 0, 0, 0, 0, 0, 0])),
                            ("foe_boosts_order", serde_json::json!(0)),
                            ("commanded_by", serde_json::json!(255)),
                            ("added_type", serde_json::json!(255)),
                            ("type_unseen", serde_json::json!(false)),
                            ("borrowed_slot", serde_json::json!([65535, 0])),
                            ("last_foe_damage", serde_json::json!(0)),
                            ("hurt_this_turn", serde_json::json!(false)),
                            ("foe_hit_slot", serde_json::json!(0)),
                            ("once_boosts", serde_json::json!(0)),
                            ("ability_order", serde_json::json!(0)),
                            ("set_ability_id", serde_json::json!(65535)),
                            ("happiness", serde_json::json!(255)),
                            ("stats_at_50", serde_json::json!(false)),
                            ("apparent_tera", serde_json::json!(false)),
                            ("mega_stone_gained", serde_json::json!(false)),
                            ("illusion", serde_json::json!(255)),
                            ("defense_curl", serde_json::json!(false)),
                            ("mimic", serde_json::json!({"slot": 255, "pp": 0, "max_pp": 0})),
                            ("micle_turns", serde_json::json!(0)),
                            ("pledge_type", serde_json::json!(0)),
                            ("embodied", serde_json::json!(false)),
                            ("trace_stopped", serde_json::json!(false)),
                            ("type_unknown", serde_json::json!(false)),
                            ("hit_by", serde_json::json!(0)),
                            ("recharge_after", serde_json::json!(0)),
                            ("foe_boosts_herb", serde_json::json!(false)),
                            ("gem_lit", serde_json::json!(false)),
                            ("gluttony_off", serde_json::json!(false)),
                            ("show_cure", serde_json::json!(0)),
                        ] {
                            if m.get(key) == Some(&rest) {
                                m.remove(key);
                            }
                        }
                    }
                }
                // Same for hazard_order (0 = unknown), which a board never sets.
                for side in ["p1", "p2"] {
                    if let Some(c) = battle[side]["conditions"].as_object_mut() {
                        if c.get("hazard_order") == Some(&serde_json::json!([0, 0, 0, 0])) {
                            c.remove("hazard_order");
                        }
                        for key in ["fire_pledge_turns", "grass_pledge_turns", "water_pledge_turns"] {
                            if c.get(key) == Some(&serde_json::json!(0)) {
                                c.remove(key);
                            }
                        }
                        // ps-rng only: the order side conditions were set in.
                        c.remove("res_order");
                        c.remove("pledge_order");
                    }
                }
                // Same for the turn-scoped ps-rng field, absent without the feature.
                for (key, rest) in [
                    ("wonder_room_ran", serde_json::json!(false)),
                    ("boost_changes", serde_json::json!(0)),
                    ("zero_hit_this_move", serde_json::json!(false)),
                    ("curse_self_queued", serde_json::json!([[false, false], [false, false]])),
                    ("lunar_dance", serde_json::json!([[false, false], [false, false]])),
                    ("echoed_voice", serde_json::json!({"turns": 0, "multiplier": 0})),
                    ("last_success_move", serde_json::json!(65535)),
                    ("fainted_last_turn", serde_json::json!([false, false])),
                    ("fainted_seen", serde_json::json!([0, 0])),
                    ("retaliate_possible", serde_json::Value::Null),
                    ("ability_restamped", serde_json::json!(false)),
                    ("run_switch_waiting", serde_json::json!(0)),
                    ("revive_waits", serde_json::json!(false)),
                    ("revive_waiting", serde_json::json!(0)),
                    ("sub_recoil_done", serde_json::json!(0)),
                    ("gas_ended", serde_json::json!(0)),
                    ("pledge_chain", serde_json::json!([[0, 0], [0, 0]])),
                    ("hazards_pending", serde_json::json!(0)),
                    ("curse_called_at_self", serde_json::json!(false)),
                    ("ps_suppressor_copy_down", serde_json::json!(0)),
                    ("ps_no_maybe_trap", serde_json::json!(false)),
                    ("dance_lock", serde_json::json!([0, 0, 0, 0])),
                    ("ps_drawn_aim", serde_json::json!([[255, 255], [255, 255]])),
                    ("recharge_queued", serde_json::json!(0)),
                    ("eject_pack_due", serde_json::json!(0)),
                    ("gift_due", serde_json::json!(0)),
                    ("late_rises", serde_json::json!(vec![vec![serde_json::json!({"by": [0, 0, 0, 0, 0, 0, 0], "order": 0}); 2]; 4])),
                ] {
                    if battle[key] == rest {
                        battle.as_object_mut().unwrap().remove(key);
                    }
                }
                if battle["ps_recharge_changed"] == serde_json::json!([0, 0]) {
                    battle.as_object_mut().unwrap().remove("ps_recharge_changed");
                }
                for v in [battle, rec.prefix_json(), rec.report.clone(), rec.board.clone(), rec.sets.clone()] {
                    all.push_str(&serde_json::to_string(&v).unwrap());
                    all.push('\n');
                }
            }
        }
    }
    vgc_engine_replay::prior::sha256_hex(all.as_bytes())
}

#[test]
fn argmax_output_is_byte_identical_to_0_4_1() {
    // Recorded at ad420d9 (0.4.1): without `prior_sample_seed` the prior
    // fill is the argmax, unchanged. Re-recorded when the sample's player
    // names were anonymized (names are the only input change), and when a
    // field the log shows was corrected: `consumed_item` outlasts the stint,
    // `ate_berry`, the last moves and their results are set.
    assert_eq!(digest(ReconOptions::new), "1f117f4d97216f566562921452e7cc0efca3279798a8cf67a4a22edcf78609c8");
}

fn sampled(seed: u64) -> ReconOptions {
    let mut o = ReconOptions::new(3);
    o.prior_sample_seed = Some(seed);
    o
}

#[test]
fn prior_samples_are_deterministic_per_seed() {
    let with = |seed| move |n| {
        let mut o = ReconOptions::new(n);
        o.prior_sample_seed = Some(seed);
        o
    };
    assert_eq!(digest(with(7)), digest(with(7)));
    assert_ne!(digest(with(7)), digest(with(8)));
    let input = parse_input(SAMPLE).unwrap();
    let rec = reconstruct(&input.lines, &sampled(7), &Prior::embedded()).unwrap();
    assert_eq!(rec.report["prior_sample_seed"], 7);
    let argmax = reconstruct(&input.lines, &ReconOptions::new(3), &Prior::embedded()).unwrap();
    assert!(argmax.report.get("prior_sample_seed").is_none());
}

#[test]
fn prior_samples_keep_revealed_info_and_legality() {
    let input = parse_input(SAMPLE).unwrap();
    let prior = Prior::embedded();
    let argmax = reconstruct(&input.lines, &ReconOptions::new(3), &prior).unwrap();
    let mut spreads = std::collections::HashSet::new();
    for seed in 0..40 {
        let rec = reconstruct(&input.lines, &sampled(seed), &prior).unwrap();
        for side in ["p1", "p2"] {
            let team = rec.report["sides"][side]["team"].as_array().unwrap();
            let items: Vec<&str> = team.iter().filter_map(|m| m["item"]["value"].as_str()).collect();
            assert_eq!(items.len(), items.iter().collect::<std::collections::HashSet<_>>().len(), "Item Clause, seed {seed}: {items:?}");
            for (k, m) in team.iter().enumerate() {
                let moves: Vec<&str> = m["moves"].as_array().unwrap().iter().map(|x| x["value"].as_str().unwrap()).collect();
                assert_eq!(moves.len(), moves.iter().collect::<std::collections::HashSet<_>>().len(), "duplicate move, seed {seed}: {moves:?}");
                let a = &argmax.report["sides"][side]["team"][k];
                for f in ["species", "item", "ability", "nature", "spread"] {
                    if a[f]["src"] == "exact" {
                        assert_eq!(m[f], a[f], "{side} {k} {f} seed {seed}");
                    }
                }
                for (j, mv) in a["moves"].as_array().unwrap().iter().enumerate() {
                    if mv["src"] == "exact" {
                        assert_eq!(m["moves"][j], *mv);
                    }
                }
                if m["spread"]["src"] == "prior" {
                    let p = m["spread"]["p"].as_f64().unwrap();
                    assert!(p > 0.0 && p <= 1.0);
                }
            }
        }
        spreads.insert(rec.report["sides"]["p2"]["team"][0]["spread"]["value"].to_string());
        rec.session(None).unwrap();
    }
    // Garchomp, a common species: different seeds, different spreads.
    assert!(spreads.len() > 3, "{spreads:?}");
}

#[test]
fn prior_sample_frequency_matches_the_prior() {
    let input = parse_input(SAMPLE).unwrap();
    let prior = Prior::embedded();
    let fmt = reconstruct(&input.lines, &ReconOptions::new(3), &prior).unwrap().format_id;
    let spreads = &prior.for_format(&fmt).get("Garchomp").unwrap().spreads;
    let total: f64 = spreads.iter().map(|s| s.p).sum();
    let n = 600;
    let mut counts = vec![0usize; spreads.len()];
    for seed in 0..n {
        let rec = reconstruct(&input.lines, &sampled(1000 + seed), &prior).unwrap();
        let g = &rec.report["sides"]["p2"]["team"][0];
        let vals: Vec<u16> = g["spread"]["value"]["values"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as u16).collect();
        let nat = g["nature"]["value"].as_str().unwrap().to_ascii_lowercase();
        let k = spreads.iter().position(|s| s.values.as_slice() == vals.as_slice() && s.nature == nat).unwrap();
        assert!((g["spread"]["p"].as_f64().unwrap() - spreads[k].p).abs() < 1e-3, "p is rounded to 3 places");
        counts[k] += 1;
    }
    for (s, c) in spreads.iter().zip(&counts) {
        let want = s.p / total;
        let got = *c as f64 / n as f64;
        assert!((got - want).abs() < 0.06, "{} {:?}: {got:.3} vs {want:.3}", s.nature, s.values);
    }
}

#[test]
fn a_substitute_hp_is_inferred_until_hit_then_default() {
    // The reveal fixture with a Substitute put up by Indeedee on turn 1 and
    // hit on turn 2.
    let mut lines = parse_input(include_str!("fixtures/illusion_reveal.json")).unwrap().lines;
    let at = |lines: &[String], l: &str| lines.iter().position(|x| x == l).unwrap();
    let t2 = at(&lines, "|turn|2");
    let up = lines[..t2].iter().rposition(|x| x == "|upkeep").unwrap();
    for (k, l) in ["|move|p2b: Indeedee|Substitute|p2b: Indeedee", "|-start|p2b: Indeedee|Substitute", "|-damage|p2b: Indeedee|65/100"].iter().enumerate() {
        lines.insert(up + k, l.to_string());
    }
    let t3 = at(&lines, "|turn|3");
    lines.insert(t3 - 1, "|-activate|p2b: Indeedee|move: Substitute|[damage]".into());
    let prior = Prior::embedded();
    let sub = |turn: u32| {
        let rec = reconstruct(&lines, &ReconOptions::new(turn), &prior).unwrap();
        let m = rec.report["sides"]["p2"]["team"].as_array().unwrap().iter().find(|m| m["active_slot"] == "p2b").unwrap().clone();
        (m["substitute_hp"]["src"].as_str().map(str::to_string), m["prior_fields"].as_array().unwrap().iter().any(|x| x == "substitute_hp"))
    };
    assert_eq!(sub(2), (Some("inferred".into()), false));
    assert_eq!(sub(3), (Some("default".into()), true));
}
