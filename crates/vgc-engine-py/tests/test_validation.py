"""Bad input raises ValueError and leaves the battle as it was."""
import json
import random
import re

import pytest
import vgc_engine
from vgc_engine import Battle

CUSTOM = "gen9doublescustomgame"
P1 = [{"species": "garchomp", "moves": ["dragonclaw", "protect", "uturn"]}, {"species": "rillaboom", "moves": ["woodhammer", "protect"]},
      {"species": "incineroar", "moves": ["protect"]}, {"species": "amoonguss", "moves": ["protect"]}]
P2 = [{"species": "blissey", "moves": ["softboiled", "protect"]}, {"species": "snorlax", "moves": ["rest", "protect"]}]
PASS = [("pass", 0, 0, -1, -1), ("pass", 1, 0, -1, -1)]
A, B = ("move", 0, 0, 1, 0), ("move", 1, 0, 1, 0)


def battle(fmt=CUSTOM, **kw):
    return Battle.from_teams(json.dumps(P1), json.dumps(P2), format=fmt, seed=7, **kw)


@pytest.mark.parametrize("choices", [
    [A, A],
    [A] * 5,
    [A, B, B],
    [A, ("pass", 0, 0, -1, -1)],
    [("move", 0, 9, 1, 0), B],
    [("move", 1, 2, 1, 0)],  # Rillaboom has two moves
    [("move", 7, 0, 1, 0)],
    [("tera", 0, 5, 1, 0), B],
    [("move", 0, 0, 1, 9), B],
    [("move", 0, 0, 3, 0), B],
    [("switch", 0, 4, -1, -1), B],
    [A, B] + [("switch", 0, 2, -1, -1)] * 9,
])
@pytest.mark.parametrize("side", [0, 1])
def test_step_move_rejects_lists_that_cannot_be_a_turn(choices, side):
    b = battle()
    if side == 1:
        b = Battle.from_teams(json.dumps(P2), json.dumps(P1), format=CUSTOM, seed=7)
        choices = [(k, a, i, 0 if ts == 1 else ts, tl) for k, a, i, ts, tl in choices]
    before = b.to_json()
    with pytest.raises(ValueError, match="^(p[12]: |target_side)"):
        b.step_move(*((choices, PASS) if side == 0 else (PASS, choices)))
    assert b.to_json() == before


def test_step_move_still_takes_short_lists_picks_and_struggle():
    battle().step_move([], [])
    battle().step_move([B], [])
    battle().step_move([("move", 0, 4, 1, 0), B], PASS)  # Struggle's slot
    b = battle()
    uturn = ("move", 0, 2, 1, 0)
    pick = b.mid_turn_picks(0, uturn)[1]
    b.step_move([uturn, pick, B], PASS)  # the pick may sit between the two slots
    assert b.active_species(0, 0) == "amoonguss"


def test_every_legal_joint_choice_passes_both_checks():
    rng = random.Random(3)
    for seed in range(12):
        b = Battle.from_teams(json.dumps(P1), json.dumps(P1), format=("doubles", CUSTOM)[seed % 2], seed=seed,
                              decision_phases=seed % 3 == 0)
        for _ in range(40):
            sides = []
            for side in (0, 1):
                while True:
                    joint = [rng.choice(b.legal_choices(side, slot)) for slot in (0, 1)]
                    kinds = [c[0] for c in joint]
                    same = joint[0][0] == joint[1][0] == "switch" and joint[0][2] == joint[1][2]
                    if not same and kinds not in (["tera"] * 2, ["mega"] * 2):
                        break
                sides.append(joint)
            loose = b.clone()
            result = b.step_move(*sides, strict=True)
            assert loose.step_move(*sides) == result
            assert loose.to_json() == b.to_json()
            if result != "continue":
                break


@pytest.mark.parametrize("choices, message", [
    ([A, ("move", 1, 0, 0, 0)], "not a legal choice for slot 1"),
    ([("move", 0, 4, 1, 0), B], "not a legal choice for slot 0"),
    ([A], "no choice for slot 1"),
    ([("switch", 0, 2, -1, -1), ("switch", 1, 2, -1, -1)], "both slots switch to team member 2"),
    ([("tera", 0, 0, 1, 0), ("tera", 1, 0, 1, 0)], "both slots Terastallize"),
    ([A, ("switch", 0, 1, -1, -1), B], "can't come in"),
])
def test_strict_rejects_illegal_actions_the_default_plays(choices, message):
    b = battle()
    p2 = [b.legal_choices(1, slot)[0] for slot in (0, 1)]
    with pytest.raises(ValueError, match=re.escape(message)):
        b.step_move(choices, p2, strict=True)
    b.step_move(choices, p2)


def test_strict_lets_a_slot_pass_when_the_other_takes_the_last_mon():
    team = [{"species": "voltorb", "moves": ["explosion"]}] * 2 + P1[2:3]
    b = Battle.from_teams(json.dumps(team), json.dumps(P2), format=CUSTOM, seed=1)
    b.step_move([("move", 0, 0, -1, -1), ("move", 1, 0, -1, -1)], PASS)
    last = ("switch", 0, 2, -1, -1)
    assert b.legal_choices(0, 0) == [last] and b.legal_choices(0, 1) == [("switch", 1, 2, -1, -1)]
    p2 = [b.legal_choices(1, slot)[0] for slot in (0, 1)]
    for p1 in ([last], [last, ("pass", 1, 0, -1, -1)]):
        b.clone().step_move(p1, p2, strict=True)


@pytest.mark.parametrize("args", [(0, 9, 1), (0, 0, 9), (1, 2, 0), (2, 0, 1)])
def test_step_switch_out_of_range(args):
    with pytest.raises(ValueError):
        battle().step_switch(*args)


def test_corrupted_bytes_raise_value_error():
    b = battle()
    b.step_move([A, B], [("move", 0, 1, -1, -1), ("move", 1, 1, -1, -1)])
    raw = b.to_bytes()
    assert Battle.from_bytes(raw).to_bytes() == raw
    rng = random.Random(1)
    rejected = 0
    for _ in range(4000):
        bad = bytearray(raw)
        for _ in range(rng.choice([1, 1, 4])):
            bad[rng.randrange(len(bad))] = rng.randrange(256)
        try:
            Battle.from_bytes(bytes(bad))
        except ValueError:
            rejected += 1
    assert rejected > 500
    for cut in range(0, len(raw), 97):
        with pytest.raises(ValueError):
            Battle.from_bytes(raw[:cut])


def test_corrupted_json_raises_value_error():
    d = json.loads(battle().to_json())
    d["p1"]["active"] = [77, 1]
    with pytest.raises(ValueError, match="active slot"):
        Battle.from_json(json.dumps(d))
    d = json.loads(battle().to_json())
    d["p1"]["team"][0]["species_id"] = 60000
    for load in (Battle.from_json, Battle.from_position):
        with pytest.raises(ValueError, match="species"):
            load(json.dumps(d))


@pytest.mark.parametrize("fmt", ["gen4ou", "gen8vgc2022", "gen1ou", "gen2ubers", "gen10ou"])
def test_other_generations_are_rejected(fmt):
    with pytest.raises(ValueError, match="gen 9 only"):
        battle(fmt)
    with pytest.raises(ValueError):
        vgc_engine.calc("garchomp", "rillaboom", "earthquake", format=fmt)
    with pytest.raises(ValueError, match="gen 9 only"):
        Battle.from_position(battle().to_json(), format=fmt)


@pytest.mark.parametrize("fmt, champions, kind", [
    ("doubles", True, "doubles"), ("singles", True, "singles"), ("regmc", True, "doubles"),
    ("gen9championsvgc2026regma", True, "doubles"), ("gen9championsbssregmc", True, "singles"),
    ("gen9vgc2025regi", False, "doubles"), ("gen9ou", False, "singles"), (CUSTOM, False, "doubles"),
])
def test_gen_9_formats_still_load(fmt, champions, kind):
    b = battle(fmt)
    assert (b.champions, b.format) == (champions, kind)


def test_unimplemented_moves_are_reported():
    standard = vgc_engine.unimplemented_moves("gen9vgc2025regi")
    assert "assist" in standard and "metronome" not in standard
    assert "metronome" in vgc_engine.unimplemented_moves("gen9championsvgc2026regmd")
    team = json.dumps([{"species": "garchomp", "moves": ["earthquake"]}, {"species": "mew", "moves": ["protect", "assist"]}])
    b = Battle.from_teams(json.dumps(P1), team, format=CUSTOM, seed=1)
    assert b.unimplemented_moves() == [(1, 1, "assist")]
    assert battle().unimplemented_moves() == []


def test_source_commit():
    assert re.fullmatch(r"[0-9a-f]{40}(-dirty)?|unknown", vgc_engine.__commit__)


@pytest.mark.parametrize("phases", [False, True])
def test_joint_actions_with_two_fainted_and_one_left(phases):
    team = [{"species": "voltorb", "moves": ["explosion"]}] * 2 + P1[2:3]
    b = Battle.from_teams(json.dumps(team), json.dumps(P2), format=CUSTOM, seed=1, decision_phases=phases)
    b.step_move([("move", 0, 0, -1, -1), ("move", 1, 0, -1, -1)], PASS)
    joints = vgc_engine.joint_actions(b, "p1")
    assert sorted(map(sorted, joints)) == [
        [("pass", 0, 0, -1, -1), ("switch", 1, 2, -1, -1)],
        [("pass", 1, 0, -1, -1), ("switch", 0, 2, -1, -1)],
    ]
