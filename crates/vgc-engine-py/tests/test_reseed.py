"""Battle.reseed / clone(seed=...): a clone copies the PRNG, a reseeded one
rolls its own dice (docs/protocol.md, "Snapshots, clones and RNG").

Build/install the extension first (`maturin develop --features ps-rng`), then
run `python -m pytest crates/vgc-engine-py/tests/`.
"""

import json
import random
import re

import pytest
import vgc_engine

import test_session
from test_position import drive, norm, session

P1 = json.dumps([{"species": "garchomp", "level": 50, "moves": ["dragonclaw"]}] * 2)
P2 = json.dumps([{"species": "blissey", "level": 50, "moves": ["splash"]}] * 2)


def battle(**kw):
    return vgc_engine.Battle.from_teams(P1, P2, format="doubles", seed=1, **kw)


def hp_after_hit(b):
    """Both Blisseys' HP after one Dragon Claw each: damage rolls and crits."""
    p1 = [next(c for c in b.legal_choices(0, s) if c[3] == 1 and c[4] == s) for s in (0, 1)]
    p2 = [b.legal_choices(1, s)[0] for s in (0, 1)]
    b.step_move(p1, p2)
    return b.active_hp(1, 0), b.active_hp(1, 1)


def test_plain_clone_repeats_the_real_roll():
    b = battle()
    real = hp_after_hit(b.clone())
    assert all(hp_after_hit(b.clone()) == real for _ in range(8))


def test_reseeded_clones_roll_their_own():
    b = battle()
    seen = {hp_after_hit(b.clone(seed=s)) for s in range(32)}
    assert len(seen) >= 4, seen


def test_same_seed_reproduces_and_matches_reseed():
    b = battle()
    for s in (0, 7, 2**64 - 1):
        c = b.clone()
        c.reseed(s)
        assert hp_after_hit(c) == hp_after_hit(b.clone(seed=s))
    assert c.seed == 1  # the construction seed stays
    assert b.clone(seed=None).to_json() == b.to_json()


def test_reseed_rejects_negative_and_oversized():
    b = battle()
    for bad in (-1, 2**64):
        with pytest.raises(OverflowError):
            b.reseed(bad)


def ps_battle():
    try:
        return battle(ps_seed="sodium,00000000000000000000000000000001")
    except ValueError:
        pytest.skip("built without ps-rng")


def test_ps_seed_battle_stays_on_ps():
    b = ps_battle()
    b.reseed(0xABCD)
    assert b.ps_seed.startswith("sodium,0000000000000000000000000000abcd")
    # A battle that started from another PS seed and got the same reseed
    # rolls the same: the old stream is gone.
    other = battle(ps_seed="sodium,00000000000000000000000000000002")
    other.reseed(0xABCD)
    assert hp_after_hit(b) == hp_after_hit(other)

    g = battle(ps_seed="1,2,3,4")
    g.reseed(0x0005_0006_0007_0008)
    assert g.ps_seed == "5,6,7,8"


def test_ps_session_reseed_drives_the_session():
    ps_battle()  # skip without ps-rng
    outs = []
    for s in (None, 5, 5, 6):
        b = session()
        # Past team preview, at turn 1's move request.
        drive(b, random.Random(3), rounds=1)
        if s is not None:
            b.reseed(s)
            assert b.ps_seed.startswith(f"sodium,{s:032x}")
        drive(b, random.Random(4), rounds=4)
        outs.append(norm(b.player_stream("omniscient")))
    assert outs[1] == outs[2]
    assert len({tuple(o) for o in outs}) == 3


RESET = "|message|The battle's RNG was reset."
UTURN = (("p1", "team 3412"), ("p2", "team 1234"), ("p1", "move 3 1, move 3"),
         ("p2", "move 2 2, move 1 2"))


def play(b, choices):
    for side, c in choices:
        assert b.choose(side, c) is None, (side, c)


def hp_lines(lines, mon="p2a: Tyranitar"):
    """`mon`'s exact HP after each change (the secret half of a split)."""
    out = []
    for l in lines:
        m = re.match(r"\|(?:-damage|-heal|switch)\|" + re.escape(mon) + r"\|(?:[^|]*\|)?(\d+)/(\d+)", l)
        if m and m.group(2) != "100":
            out.append(m.group(1) + "/" + m.group(2))
    return out


def test_ps_session_reseed_at_team_preview_reaches_the_battle():
    ps_battle()  # skip without ps-rng
    b = session()
    b.reseed(5)
    assert b.ps_seed.startswith(f"sodium,{5:032x}")
    # PS sends the reset message to every stream at once, as its own update.
    for view in ("p1", "p2", "spectator", "omniscient"):
        assert b.player_chunks(view)[-1] == RESET
    runs = []
    for s in (None, 5, 5):
        c = session()
        if s is not None:
            c.reseed(s)
        drive(c, random.Random(3), rounds=5)
        runs.append([l for l in norm(c.player_stream("omniscient")) if l != RESET])
    assert runs[1] == runs[2]
    assert runs[0] != runs[1]


def test_ps_session_reseed_at_a_mid_turn_stop_keeps_what_was_shown():
    """Rillaboom U-turns into Tyranitar and the turn stops for p1's switch.
    The session replays the turn from its start; the reseed must not change
    the U-turn damage the streams already showed (review-5)."""
    b = test_session.session()
    play(b, UTURN)
    assert json.loads(b.request("p1"))["forceSwitch"] == [True, False]
    shown = norm(b.player_stream("omniscient"))
    assert hp_lines(shown), shown
    b.reseed(5)
    assert norm(b.player_stream("omniscient")) == shown + [RESET]
    play(b, [("p1", "switch 3")])
    after = norm(b.player_stream("omniscient"))
    assert after[:len(shown) + 1] == shown + [RESET]
    # The committed battle went through the same turn the stream shows.
    committed = norm(b.protocol_log("omniscient"))
    assert hp_lines(committed) == hp_lines(after)
    assert hp_lines(committed)[:len(hp_lines(shown))] == hp_lines(shown)
    # The draws after the stop come from the new stream (the rest of this
    # turn draws nothing, so play two more): the same reseed reproduces the
    # game, other seeds do not.
    def game(seed):
        c = test_session.session()
        play(c, UTURN)
        if seed is not None:
            c.reseed(seed)
        play(c, [("p1", "switch 3")])
        drive(c, random.Random(9), rounds=2)
        return [l for l in norm(c.player_stream("omniscient")) if l != RESET]
    mine = game(5)
    assert mine[:len(after) - 1] == [l for l in after if l != RESET]
    assert game(5) == mine
    assert any(game(s) != mine for s in (None, 6, 7))
