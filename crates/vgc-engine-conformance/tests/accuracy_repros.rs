//! Goldens from the accuracy study's minimal repros
//! (`tools/accuracy/repros/`, docs/accuracy/2026-09-accuracy-proof.md).
//!
//! Each file in `tools/accuracy/repros/battles/` is a PS battle captured by
//! `tools/accuracy/ps-battle.js` from the matching `repros.jsonl` job (PS
//! `a5df8274`, Champions mod). The engine replays it with every PS random
//! outcome keyed in, so any end-of-turn state difference is a mechanics bug.
//! A repro gets a test here once its bug is fixed.

use std::path::PathBuf;

use vgc_engine_conformance::accuracy::{replay_keyed, AccBattle};

/// Pinned PS a5df8274 captures from `tools/accuracy/repros/keyed-quickclaw-jobs.jsonl`.
/// Quick Claw's queue-time roll belongs to its holder and item; ordinary
/// Encore's forced Tackle target pick belongs to the forced mover and move.
/// Both were previously recorded under stale/null context. The distinct
/// true/false Claw outcomes and random foe picks make these state checks
/// sensitive to the missing item/target keys, not only the draw count.
#[test]
fn quick_claw_and_encore_target_keys_replay_without_fallback() {
    for name in [
        "keyed-encore-control-same-both-02",
        "keyed-encore-control-standard-claw-02",
        "keyed-encore-control-standard-claw-03",
    ] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/accuracy/repros/battles")
            .join(format!("{name}.json"));
        let mut acc: AccBattle = serde_json::from_str(&std::fs::read_to_string(&path).expect(name)).expect(name);
        pre_1_3(&mut acc);
        let rep = replay_keyed(&acc);
        assert!(rep.engine_error.is_none(), "{name}: {:?}", rep.engine_error);
        assert_eq!(rep.matched_turns, 2, "{name}: {:?}", rep.divergence);
        assert_eq!(rep.turns_compared, 2, "{name}");
        assert!(rep.divergence.is_none(), "{name}: {:?}", rep.divergence);
        assert_eq!(rep.unmatched_total, 0, "{name}: {:?}", rep.miss_keys);
        assert_eq!(rep.leftover_upto, 0, "{name}: {:?}", rep.leftover_keys);
        assert_eq!(rep.repaired, 0, "{name}: no repair aliases");
    }
}

/// The captures predate Champions 1.3.0 (Showdown d5a4a8f1e, 2026-12-02), so
/// they replay on the rules Showdown keeps for Reg M-B: the pre-1.3.0 ones
/// (Rock Slide 90% / 30% flinch ...; `Battle::champions_mb`).
fn pre_1_3(acc: &mut AccBattle) {
    if acc.format.contains("champions") {
        acc.format = "gen9championsvgc2026regmb".into();
    }
}

fn assert_matches_ps(name: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/accuracy/repros/battles")
        .join(format!("{name}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut acc: AccBattle = serde_json::from_str(&text).expect("battle json");
    pre_1_3(&mut acc);
    // `ps-battle.js --max-turns` ends the battle with a forced `|tie` before
    // the last recorded turn is played; the engine would still play it.
    if acc.meta.log.trim_end().ends_with("|tie") {
        acc.turns.pop();
    }
    let rep = replay_keyed(&acc);
    assert!(rep.engine_error.is_none(), "{name}: engine error {:?}", rep.engine_error);
    assert!(rep.turns_compared > 0, "{name}: no turns compared");
    assert!(rep.divergence.is_none(), "{name}: diverges from PS: {:?}", rep.divergence);
}

/// Flare Blitz KOs a 202-HP Amoonguss: recoil is a third of the 202 HP it
/// actually lost, not of the uncapped damage roll.
#[test]
fn recoil_uses_damage_actually_dealt_on_ko() {
    assert_matches_ps("recoil-uncapped-on-ko");
}

/// Grounded Rillaboom's Grassy Glide into airborne Pelipper gets the Grassy
/// Terrain ×1.3: the boost checks the attacker's grounding.
#[test]
fn terrain_boost_checks_attacker_grounding() {
    assert_matches_ps("terrain-boost-gated-on-defender");
}

/// Grounded Indeedee's Expanding Force in Psychic Terrain hits both foes.
#[test]
fn expanding_force_spreads_in_psychic_terrain() {
    assert_matches_ps("expanding-force-no-spread");
}

/// Rillaboom enters via Parting Shot mid-turn and Fake Outs the next turn:
/// its first move action since switching in, so Corviknight flinches.
#[test]
fn fake_out_works_after_a_mid_turn_switch_in() {
    assert_matches_ps("fake-out-after-pivot-switch-in");
}

/// Study battle 0d752208ee (real Reg M-C log): Incineroar's Flare Blitz
/// recoil takes it below half and it eats its Sitrus Berry that action
/// (PS turn 3: 69 -> 119 -> 131 after Grassy Terrain).
#[test]
fn sitrus_berry_eaten_after_recoil() {
    assert_matches_ps("study-0d752208ee-sitrus-after-recoil");
}

/// Study battle 220a63b680: Archaludon's Electro Shot in Rain fires on
/// turn 1 and hits with the +1 SpA it just gained (PS 88, engine was 134).
#[test]
fn electro_shot_in_rain_uses_its_spa_boost() {
    assert_matches_ps("study-220a63b680-electro-shot-rain");
}

/// Study battle 576126830e: both sides replace a fainted mon at the end of
/// turn 1; both replacements are in before Intimidate fires, so the foe's
/// replacement is intimidated too.
#[test]
fn simultaneous_replacements_enter_before_abilities() {
    assert_matches_ps("study-576126830e-replacement-intimidate");
}

/// Study battle d2fe06dc11: Rillaboom's Grassy Surge replaces Psychic
/// Terrain before the other replacement's Psychic Seed is checked (seeds run
/// at SwitchIn priority -1, after every ability).
#[test]
fn replacement_seed_checked_after_all_abilities() {
    assert_matches_ps("study-d2fe06dc11-replacement-seed-after-surge");
}

/// Study battle af4174f41f: Tyranitar's Sandstorm runs out at the end of
/// turn 5; PS ends it before chipping, so Sneasler stays at 166.
#[test]
fn weather_ends_before_chip_on_its_last_turn() {
    assert_matches_ps("study-af4174f41f-sand-ends-no-chip");
}

/// Study battle 75999c4aaa: Whimsicott Charms its own Staraptor (turn 3);
/// the engine used to send it to the first foe.
#[test]
fn status_move_aimed_at_ally_hits_the_ally() {
    assert_matches_ps("study-75999c4aaa-charm-on-ally");
}

/// Study battle 8760be9ed8 (real Reg M-C log): an Eject Button holder is
/// replaced by the player's pick (PS `switchFlag` -> switch request), not the
/// first bench mon, and its own queued move is forfeited.
#[test]
fn eject_button_replacement_is_the_players_pick() {
    assert_matches_ps("study-8760be9ed8-eject-button-pick");
}

/// Study battle 270f1619dc (real Reg M-C log): a mon that switched in this
/// turn is hit and ejected by its Eject Button; the second Switch for its
/// slot is the mid-turn pick, not a second turn-start switch.
#[test]
fn eject_button_pick_after_a_turn_start_switch_in() {
    assert_matches_ps("study-270f1619dc-eject-after-switch-in");
}

/// Study battle 59ccb3d636 (real Reg M-C log): a hit drops Golisopod from
/// above half to below it and Emergency Exit switches it out to the
/// player's pick.
#[test]
fn emergency_exit_switches_out_below_half() {
    assert_matches_ps("study-59ccb3d636-emergency-exit");
}

/// Study battle dc6522e008 (real Reg M-C log): both sides switch under Trick
/// Room and the slower leaving mon's switch resolves first, so the order of
/// switch-in Intimidates matches PS.
#[test]
fn pre_turn_switches_are_slowest_first_under_trick_room() {
    assert_matches_ps("study-dc6522e008-trick-room-switch-order");
}

/// Study battle 9d848b7db0 (real Reg M-C log): Life Orb and a Chople Berry
/// on one hit are one chained ModifyDamage modifier with a single rounding.
#[test]
fn life_orb_and_resist_berry_chain_into_one_rounding() {
    assert_matches_ps("study-9d848b7db0-lifeorb-chople-chain");
}

/// Study battle fb56fc4f9c (real Reg M-C log): Life Orb into Aurora Veil,
/// chained into one rounding.
#[test]
fn life_orb_and_aurora_veil_chain_into_one_rounding() {
    assert_matches_ps("study-fb56fc4f9c-lifeorb-veil-chain");
}

/// Study battle 8fba727aef (real Reg M-C log): Steel Roller needs a terrain
/// to work and clears it when it hits.
#[test]
fn steel_roller_needs_and_clears_terrain() {
    assert_matches_ps("study-8fba727aef-steel-roller");
}

/// Study battle 3d3fc88bdf (real Reg M-C log): Drum Beating lowers the
/// target's Speed.
#[test]
fn drum_beating_lowers_speed() {
    assert_matches_ps("study-3d3fc88bdf-drum-beating");
}

/// Study battle 1f62339620 (real Reg M-C log): Champions makes Shadow Claw a
/// slicing move, so Sharpness boosts it (data/mods/champions/moves.ts).
#[test]
fn champions_shadow_claw_is_slicing() {
    assert_matches_ps("study-1f62339620-shadow-claw-slicing");
}

/// Study battle 11f8f58c63 (real Reg M-C log): the battle ends at the last
/// faint; no end-of-turn residual runs on the winner.
#[test]
fn battle_ends_at_the_last_faint() {
    assert_matches_ps("study-11f8f58c63-win-ends-turn");
}

/// Study battle a6a15861c8 (real Reg M-C log): Champions sleep lasts
/// `sample([2, 3, 3])` turns (data/mods/champions/conditions.ts).
#[test]
fn champions_sleep_duration() {
    assert_matches_ps("study-a6a15861c8-champions-sleep");
}

/// Garchomp's Stomping Tantrum is immune into Corviknight on turn 1, so the
/// next turn's Stomping Tantrum has 150 BP (data/moves.ts:18050,
/// `moveLastTurnResult === false`): Rillaboom 182 -> 70.
#[test]
fn stomping_tantrum_doubles_after_a_failed_move() {
    assert_matches_ps("stomping-tantrum-after-a-miss");
}

/// Study battle 5a4e6093bf: Mega Metagross flinches to Fake Out on turn 5,
/// so its turn-6 Stomping Tantrum has 150 BP (Rillaboom 177 -> 49).
#[test]
fn stomping_tantrum_doubles_after_a_flinch() {
    assert_matches_ps("study-5a4e6093bf-stomping-tantrum-after-flinch");
}

/// Study battle b8f3217152: Kangaskhan switched in on turn 4 and hasn't used
/// its other moves, so its turn-5 Last Resort fails (data/moves.ts:10075).
#[test]
fn last_resort_fails_before_the_other_moves_are_used() {
    assert_matches_ps("study-b8f3217152-last-resort-fails");
}

/// Sneasler's Upper Hand hits Dragonite, which queued Extreme Speed (+2),
/// and flinches it; next turn Dragonite queues Dragon Claw (priority 0) and
/// Upper Hand fails (data/moves.ts:20196).
#[test]
fn upper_hand_needs_a_queued_priority_attack() {
    assert_matches_ps("upper-hand-flinches-extreme-speed");
}

/// Study battle 00a2a3d4e1: the foe's Imprison stops a Trick Room queued the
/// same turn (data/moves.ts:9512 imprison onFoeBeforeMove).
#[test]
fn imprison_stops_a_shared_move() {
    assert_matches_ps("study-00a2a3d4e1-imprison-trick-room");
}

/// Study battle 799492fe70: Emboar's Heat Crash can't miss Overqwil at +4
/// evasion after two Minimizes and deals double damage (170 -> 18;
/// data/moves.ts:11930 minimize condition).
#[test]
fn heat_crash_hits_a_minimized_target_for_double() {
    assert_matches_ps("study-799492fe70-heat-crash-minimize");
}

/// Study battle eaedb64b2a: Shed Tail pays half the user's HP and its
/// replacement comes in behind the Substitute (data/moves.ts:16161).
#[test]
fn shed_tail_passes_its_substitute() {
    assert_matches_ps("study-eaedb64b2a-shed-tail");
}

/// Study battle d2cd6086c6: Scizor's Bug Bite takes and eats Milotic's
/// Sitrus Berry (data/moves.ts bugbite onHit, `[from] stealeat`).
#[test]
fn bug_bite_eats_the_targets_berry() {
    assert_matches_ps("study-d2cd6086c6-bug-bite-sitrus");
}

/// Study battle 7dd9b58cae: Ampharos's Charge raises its Sp. Def and
/// starts the charge volatile (data/moves.ts charge).
#[test]
fn charge_raises_special_defense() {
    assert_matches_ps("study-7dd9b58cae-charge");
}

/// Study battle 45afe9c9b0: Staraptor's Double-Edge uses its Normal Gem
/// (data/items.ts:4324; x5325/4096 BP, data/conditions.ts:463).
#[test]
fn normal_gem_is_used_by_a_normal_move() {
    assert_matches_ps("study-45afe9c9b0-normal-gem");
}

/// Garchomp's Dragon Claw hits Toucannon while it charges Beak Blast and is
/// burned (data/moves.ts:1119 beakblast, priorityChargeCallback + onHit).
#[test]
fn beak_blast_burns_a_contact_attacker() {
    assert_matches_ps("beak-blast-burns-contact");
}

/// Study battle 574176a1f8: Grapploct's Payback hits Gengar after Gengar
/// moved, so it has 100 BP (data/moves.ts:13190; 157 -> 35 HP).
#[test]
fn payback_doubles_after_the_target_moved() {
    assert_matches_ps("study-574176a1f8-payback");
}

/// Study battle c46a2e1300: Roost heals Math.round(maxhp / 2) (odd max HP;
/// sim/battle-actions.ts:1209), one more than a floored half.
#[test]
fn roost_heals_half_rounded() {
    assert_matches_ps("study-c46a2e1300-roost-rounds-half");
}

/// Study battle aedae40015: Archaludon's Stamina was replaced by Simple Beam,
/// so Body Press raises nothing (onDamagingHit reads the current ability).
#[test]
fn a_replaced_stamina_does_not_trigger() {
    assert_matches_ps("study-aedae40015-simple-beam-stamina");
}

/// Study battle e57f4e89e3: Moody's two `sample()` picks at the residual are
/// keyed by holder and ability like any ability roll, so the keyed replay
/// raises and lowers the same stats as PS.
#[test]
fn moody_picks_are_keyed_to_the_holder() {
    assert_matches_ps("study-e57f4e89e3-moody");
}

/// Study battles 62f650b2e3 / 18fca8e4e3 (held-out sample B): Acupressure on
/// an ally and on the user samples one non-maxed stat (PS `this.sample`,
/// keyed as the move's Range draw) and raises it by 2.
#[test]
fn acupressure_boosts_a_sampled_stat() {
    assert_matches_ps("study-62f650b2e3-acupressure-ally");
    assert_matches_ps("study-18fca8e4e3-acupressure-self");
}

/// Study battle 047cc41478: the leads' Drizzle and Sand Stream fire in Speed
/// order at battle start (runSwitch's speed-sorted SwitchIn), so the slower
/// setter's weather is the one on the field.
#[test]
fn lead_weather_setters_fire_in_speed_order() {
    assert_matches_ps("study-047cc41478-lead-weather-speed-order");
}

/// Study battle 0355ae7c44: Kingambit's Sucker Punch aimed at a fainted foe
/// retargets to Gholdengo and checks that mon's queued move (it was
/// attacking), so Sucker Punch hits.
#[test]
fn sucker_punch_checks_the_retargeted_foe() {
    assert_matches_ps("study-0355ae7c44-sucker-punch-retarget");
}

/// Study battle e5bcb1085f: Sucker Punch redirected by Rage Powder checks
/// the Rage Powder user's queued move, not the chosen target's.
#[test]
fn sucker_punch_checks_the_redirected_target() {
    assert_matches_ps("study-e5bcb1085f-sucker-punch-rage-powder");
}

/// Study battle acb2e577ac: Toxic deals floor(maxhp / 16) * stage, flooring
/// before the multiply (data/conditions.ts:159).
#[test]
fn toxic_floors_the_sixteenth_before_the_stage() {
    assert_matches_ps("study-acb2e577ac-toxic-rounding");
}

/// Study battle 43b96379ab: Trace's `sample()` of an adjacent foe is keyed by
/// holder and ability, so the keyed replay traces the same foe as PS.
#[test]
fn trace_pick_is_keyed_to_the_holder() {
    assert_matches_ps("study-43b96379ab-trace-pick");
}

/// Study battle 7e8cd717ef: a Psychic Surge gained by Skill Swap runs its
/// onStart and sets Psychic Terrain (sim/battle.ts:1311 skillSwap).
#[test]
fn skill_swapped_surge_runs_its_on_start() {
    assert_matches_ps("study-7e8cd717ef-skill-swap-surge");
}

/// Study battle 3517310941: a traced ability is lost when the Tracer switches
/// out (setAbility changes `ability`, not `baseAbility`).
#[test]
fn a_traced_ability_reverts_on_switch_out() {
    assert_matches_ps("study-3517310941-trace-reverts-on-switch");
}

/// Study battle 7e05dfe023: Mega Alakazam's Trace on Mega Evolution, then
/// Gardevoir's traced Inner Focus blocks Incineroar's Intimidate.
#[test]
fn a_traced_inner_focus_blocks_intimidate() {
    assert_matches_ps("study-7e05dfe023-traced-inner-focus");
}

/// Study battle 5111885ee2: a Water Bubble gained by Entrainment halves the
/// Fire attack and doubles the holder's Water attacks (the damage calc reads
/// the current ability).
#[test]
fn an_entrained_water_bubble_applies_in_the_damage_calc() {
    assert_matches_ps("study-5111885ee2-entrained-water-bubble");
}

/// Study battle 53a95d56c8: Follow Me redirects Parting Shot.
#[test]
fn follow_me_redirects_parting_shot() {
    assert_matches_ps("study-53a95d56c8-follow-me-parting-shot");
}

/// Study battle bc20b85092: Hypnosis aimed at the foe beside a Magic Bounce
/// holder is not reflected.
#[test]
fn magic_bounce_ignores_a_move_aimed_at_its_partner() {
    assert_matches_ps("study-bc20b85092-magic-bounce-chosen-target");
}

/// Study battle 4800ac3963: Explosion faints its user before the hit, so a
/// replacement comes in at the end of the turn.
#[test]
fn explosion_faints_its_user() {
    assert_matches_ps("study-4800ac3963-explosion-faints-user");
}

/// Study battle 97bfceddd1: Parting Shot into a protecting Magic Bounce
/// Hatterene is blocked by Protect, not reflected.
#[test]
fn protect_blocks_before_magic_bounce() {
    assert_matches_ps("study-97bfceddd1-protect-before-magic-bounce");
}

/// Study battle e81e74426e: Infestation stops chipping once its user faints.
#[test]
fn partial_trap_ends_with_its_source() {
    assert_matches_ps("study-e81e74426e-infestation-source-fainted");
}

/// Study battle 2a77dad1ee: Leech Seed drains nothing while the seeder's
/// slot holds a fainted mon.
#[test]
fn leech_seed_needs_a_live_seeder_slot() {
    assert_matches_ps("study-2a77dad1ee-leech-seed-seeder-fainted");
}

/// Study battle c1480b7942: a Sneasler mirror speed tie. PS shuffles the tie
/// again in the gen-8+ re-sort before the first move (sim/battle.ts runAction
/// queue.sort), and the keyed replay applies PS's recorded shuffle there too.
#[test]
fn keyed_speed_ties_follow_the_mid_turn_resort() {
    assert_matches_ps("study-c1480b7942-speed-tie-resort");
}

/// Study battle 2aac00140c: PS's commitChoices sort runs on pre-Mega Speed
/// and its tie offsets index PS's own queue (the Mega action included).
#[test]
fn keyed_commit_sort_runs_before_mega_evolution() {
    assert_matches_ps("study-2aac00140c-commit-sort-before-mega");
}

/// Study battle 4338912265: a commit-time speed tie, then the re-sort before
/// the first move; both shuffles index PS's queue.
#[test]
fn keyed_commit_sort_follows_ps_queue_order() {
    assert_matches_ps("study-4338912265-commit-sort-order");
}

/// Study battle 4731c6ae5a: Knock Off into a Rocky Helmet holder; the helmet
/// damages the attacker (DamagingHit) before Knock Off removes it (AfterHit).
#[test]
fn rocky_helmet_fires_before_knock_off_removes_it() {
    assert_matches_ps("study-4731c6ae5a-knock-off-rocky-helmet");
}

/// Study battle 12ea08df40: PS's `random(2, 6)` confusion length is keyed as
/// the offset from 2, the engine's `2 + range(4)`.
#[test]
fn two_argument_random_draws_key_as_offsets() {
    assert_matches_ps("study-12ea08df40-confusion-duration-key");
}

/// Study battle fb2bf66e3b: a paralyzed Dire Claw user's full-paralysis
/// check (a bool PS records under the move's range key) must not take Dire
/// Claw's status pick from the same key.
#[test]
fn full_paralysis_gate_does_not_take_dire_claws_pick() {
    assert_matches_ps("study-fb2bf66e3b-paralysis-gate-key");
}

/// Study battle 907733b22f: the infatuation check (a bool PS keys under the
/// attracted mon's move) pairs with PS's outcome, not a stale context.
#[test]
fn attract_gate_is_keyed_to_the_infatuated_mon() {
    assert_matches_ps("study-907733b22f-attract-gate-key");
}

/// Study battle 1b664d1de5: Triple Axel's later hits read the attacker's
/// live state (Flame Body's burn from an earlier hit), so the Shell Bell
/// heal matches PS.
#[test]
fn multi_hit_reads_live_stats_each_hit() {
    assert_matches_ps("study-1b664d1de5-multihit-live-stats");
}

/// Study battle 622d179172: Dual Wingbeat stops once Rough Skin knocks its
/// user out (data/mods/champions/scripts.ts hitStepMoveHitLoop).
#[test]
fn multi_hit_stops_when_its_user_faints() {
    assert_matches_ps("study-622d179172-multihit-stops-on-user-faint");
}

/// Study battle 59e92f3ccd: Swagger's confusion is cured at once by the
/// target's Lum Berry.
#[test]
fn lum_berry_cures_swagger_confusion() {
    assert_matches_ps("study-59e92f3ccd-lum-berry-confusion");
}

/// Development case a043d9085e0108a2 (Reg M-B, PS a5df8274, manager
/// capture; turns 2-9 dropped, every other field as captured). Bulldoze
/// lowers Armarouge's Spe, then its Weak Armor gives -1 Def / +2 Spe; White
/// Herb runs once the move is over (data/items.ts:7699-7701 onAnyAfterMove,
/// no onUpdate) and restores only the Def. Low Kick then deals 35 (151 ->
/// 116), and its own Weak Armor leaves Def -1 / Spe +3. Eating the herb on
/// the Spe drop left Def -1 for Low Kick: 52 damage, 99 HP.
#[test]
fn white_herb_restores_after_the_whole_move() {
    assert_matches_ps("study-a043d9085e-white-herb-after-move");
}

fn cosmetic_fixture() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/accuracy/repros/battles/cosmetic-florges-doubles-v2-01.json");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Florges-Orange / Florges-White are PS cosmetic formes
/// (data/pokedex.ts:12619): built as copies of Florges
/// (sim/dex-species.ts:452-481), while PS state keeps their own ids
/// (`florgesorange`). The engine loads them as Florges and the species check
/// accepts exactly that pair. Both scripted turns are compared in full
/// (`lastTurn` 3 is the `--max-turns 2` marker after turn 2).
#[test]
fn cosmetic_formes_load_as_their_base_and_match_ps() {
    let acc: AccBattle = serde_json::from_str(&cosmetic_fixture()).expect("battle json");
    let rep = replay_keyed(&acc);
    assert!(rep.engine_error.is_none(), "engine error {:?}", rep.engine_error);
    assert!(rep.divergence.is_none(), "diverges from PS: {:?}", rep.divergence);
    assert_eq!((rep.turns_compared, rep.matched_turns), (2, 2));
}

/// The cosmetic species check is exact for everything else: another
/// family's cosmetic forme, a functional forme or an unknown id still diverges.
#[test]
fn species_check_stays_exact_outside_the_loaded_base() {
    let text = cosmetic_fixture();
    for wrong in ["floetteorange", "florgesmega", "florgespurple"] {
        let mut v: serde_json::Value = serde_json::from_str(&text).expect("battle json");
        v["turns"][0]["state"]["p1a"]["species"] = wrong.into();
        let acc: AccBattle = serde_json::from_value(v).expect("AccBattle");
        let d = replay_keyed(&acc).divergence.unwrap_or_else(|| panic!("{wrong} accepted as Florges"));
        assert_eq!((d.turn, d.slot.as_str(), d.field.as_str(), d.ps.as_str()), (1, "p1a", "species", wrong));
    }
}

/// Pinned PS a5df8274 captures from `tools/accuracy/repros/keyed-trace-replacement-jobs.jsonl`.
/// Whimsicott's Memento faints it; Gardevoir (Trace) replaces it and samples
/// Garchomp / Arcanine. PS draws that sample in turn 1 (the replacement runs
/// before `|turn|2`), while the engine keys it `turn() + 1` = 2 because its
/// turn counter already advanced. The harness has to hand turn 1's
/// recovered Trace sample to the engine's turn-2 Ability draw; before, it
/// fell back and seeds 2-4 copied the wrong foe.
#[test]
fn trace_sample_on_a_faint_replacement_is_keyed() {
    for name in ["keyed-trace-on-faint-replacement-1", "keyed-trace-on-faint-replacement-2"] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/accuracy/repros/battles")
            .join(format!("{name}.json"));
        let mut acc: AccBattle = serde_json::from_str(&std::fs::read_to_string(&path).expect(name)).expect(name);
        pre_1_3(&mut acc);
        let rep = replay_keyed(&acc);
        assert!(rep.engine_error.is_none(), "{name}: {:?}", rep.engine_error);
        assert!(rep.turns_compared > 0, "{name}");
        assert!(rep.divergence.is_none(), "{name}: {:?}", rep.divergence);
        assert_eq!(rep.unmatched_total, 0, "{name}: {:?}", rep.miss_keys);
    }
}

/// Pinned PS a5df8274 captures from `tools/accuracy/repros/keyed-freeze-thaw-jobs.jsonl`.
/// Blizzard freezes a foe; next turn the frozen mon picks a spread move,
/// whose getTarget draws PS records under the same (turn, actor, move)
/// `range` key as Champions' thaw `randomChance(1, 4)`
/// (data/mods/champions/conditions.ts frz onBeforeMove). The thaw gate
/// must pair with the parked pass/fail bool, not pop a getTarget pick.
#[test]
fn freeze_thaw_roll_is_keyed_apart_from_the_moves_target_picks() {
    for name in ["keyed-freeze-thaw-spread-14", "keyed-freeze-thaw-spread-27", "keyed-freeze-thaw-spread-101"] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/accuracy/repros/battles")
            .join(format!("{name}.json"));
        let mut acc: AccBattle = serde_json::from_str(&std::fs::read_to_string(&path).expect(name)).expect(name);
        pre_1_3(&mut acc);
        let rep = replay_keyed(&acc);
        assert!(rep.engine_error.is_none(), "{name}: {:?}", rep.engine_error);
        assert!(rep.turns_compared > 0, "{name}");
        assert!(rep.divergence.is_none(), "{name}: {:?}", rep.divergence);
        assert_eq!(rep.unmatched_total, 0, "{name}: {:?}", rep.miss_keys);
    }
}

/// Pinned PS a5df8274 captures from `tools/accuracy/repros/keyed-sleep-drops-charge-jobs.jsonl`.
/// Archaludon charges Electro Shot and is Spored. On the release turn it
/// can't move (slp); runMove's MoveAborted runs twoturnmove
/// `onMoveAborted`, which drops the charge (data/conditions.ts:320-322),
/// so once awake it uses the Protect it chose instead of firing the shot.
#[test]
fn a_move_aborted_on_its_release_turn_drops_the_two_turn_charge() {
    for name in ["keyed-sleep-drops-charge-1", "keyed-sleep-drops-charge-4"] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/accuracy/repros/battles")
            .join(format!("{name}.json"));
        let mut acc: AccBattle = serde_json::from_str(&std::fs::read_to_string(&path).expect(name)).expect(name);
        pre_1_3(&mut acc);
        let rep = replay_keyed(&acc);
        assert!(rep.engine_error.is_none(), "{name}: {:?}", rep.engine_error);
        assert!(rep.turns_compared >= 4, "{name}");
        assert!(rep.divergence.is_none(), "{name}: {:?}", rep.divergence);
        assert_eq!(rep.unmatched_total, 0, "{name}: {:?}", rep.miss_keys);
    }
}

/// Pinned PS a5df8274 captures from `tools/accuracy/repros/keyed-frozen-flinch-order-jobs.jsonl`.
/// Blizzard freezes a foe, then Garchomp's Rock Slide flinches it. PS runs
/// the BeforeMove handlers by priority (frz 10 before flinch 8,
/// data/conditions.ts), so the frozen mon still ticks its Champions freeze
/// counter and rolls its thaw before the flinch stops it; the engine
/// checked flinch first and skipped both.
#[test]
fn a_flinched_frozen_mon_still_rolls_its_thaw() {
    for name in ["keyed-frozen-flinch-order-3", "keyed-frozen-flinch-order-110", "keyed-frozen-flinch-order-125"] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/accuracy/repros/battles")
            .join(format!("{name}.json"));
        let mut acc: AccBattle = serde_json::from_str(&std::fs::read_to_string(&path).expect(name)).expect(name);
        pre_1_3(&mut acc);
        let rep = replay_keyed(&acc);
        assert!(rep.engine_error.is_none(), "{name}: {:?}", rep.engine_error);
        assert!(rep.turns_compared >= 3, "{name}");
        assert!(rep.divergence.is_none(), "{name}: {:?}", rep.divergence);
        assert_eq!(rep.unmatched_total, 0, "{name}: {:?}", rep.miss_keys);
    }
}

/// Pinned PS a5df8274 captures from `tools/accuracy/repros/keyed-yawn-sleep-sample-jobs.jsonl`.
/// Yawn puts Garchomp to sleep in turn 2's residual, after Sylveon's Hyper
/// Voice. Champions slp `onStart` draws `this.sample([2, 3, 3])`
/// (data/mods/champions/conditions.ts:44); the engine drew it under the
/// stale Hyper Voice context and popped one of that move's getTarget picks
/// instead of the recovered condition sample, so Garchomp woke a turn
/// early or late (seed 7: late, seed 11: early).
#[test]
fn champions_sleep_sample_is_keyed_apart_from_the_last_move() {
    for name in ["keyed-yawn-sleep-sample-7", "keyed-yawn-sleep-sample-11"] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/accuracy/repros/battles")
            .join(format!("{name}.json"));
        let mut acc: AccBattle = serde_json::from_str(&std::fs::read_to_string(&path).expect(name)).expect(name);
        pre_1_3(&mut acc);
        let rep = replay_keyed(&acc);
        assert!(rep.engine_error.is_none(), "{name}: {:?}", rep.engine_error);
        assert!(rep.turns_compared >= 5, "{name}");
        assert!(rep.divergence.is_none(), "{name}: {:?}", rep.divergence);
        assert_eq!(rep.unmatched_total, 0, "{name}: {:?}", rep.miss_keys);
    }
}

/// Ghost Curse aimed at the partner (an `ally_targets` choice; PS accepts
/// `move N -2`, sim/battle.ts:2399-2429): curse onModifyMove makes it
/// randomNormal and useMoveInner re-picks a random foe (data/moves.ts curse;
/// data/mods/champions/moves.ts curse; sim/battle-actions.ts:432-436). Seeds
/// 01-03 land on both foes. Captured from `tools/accuracy/repros/ally-target-jobs.jsonl`.
#[test]
fn ghost_curse_at_partner_curses_a_random_foe() {
    for fmt in ["gen9", "champions"] {
        for k in 1..=3 {
            let name = format!("ghost-curse-at-partner-{fmt}-{k:02}");
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/accuracy/repros/battles").join(format!("{name}.json"));
            let acc: AccBattle = serde_json::from_str(&std::fs::read_to_string(&path).expect(&name)).expect(&name);
            let rep = replay_keyed(&acc);
            assert!(rep.engine_error.is_none(), "{name}: {:?}", rep.engine_error);
            assert!(rep.turns_compared > 0, "{name}");
            assert!(rep.divergence.is_none(), "{name}: {:?}", rep.divergence);
            assert_eq!(rep.unmatched_total, 0, "{name}: {:?}", rep.miss_keys);
            assert_eq!(rep.repaired, 0, "{name}");
        }
    }
}
