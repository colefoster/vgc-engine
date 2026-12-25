"""Gens 1 to 8 and Champions National Dex through vgc_engine.BattleStream.

Two kinds of recordings of Pokémon Showdown, both replayed write by write:

- fixtures/stream_gens.json.gz (record_stream_gens.cjs): one game per row with everything Showdown wrote, compared
  line by line.
- crates/vgc-engine-event/tests/gate/*.txt (tools/event-core/gate.cjs): more games, with a hash per answer.
"""

import gzip
import json
import re
from pathlib import Path

import pytest
import vgc_engine

HERE = Path(__file__).resolve().parent
GATE = HERE.parents[1] / "vgc-engine-event/tests/gate"
SEED = "sodium,00000000000000000000000000000001"
TEAM = "Snorlax|||NoAbility|BodySlam,Earthquake|||||||]Starmie|||NoAbility|Surf,Thunderbolt|||||||"

with gzip.open(HERE / "fixtures/stream_gens.json.gz", "rt", encoding="utf-8") as f:
    GAMES = {game["key"].split("|")[0]: game for game in json.load(f)}

try:
    vgc_engine.Battle.from_teams("[]", "[]", ps_seed="1,2,3,4")
except ValueError as e:
    if "built with the ps-rng feature" in str(e):
        pytest.skip("built without ps-rng", allow_module_level=True)


def start(format="gen1ou", stream=None, names=("A", "B"), **options):
    stream = stream or vgc_engine.BattleStream(timestamp=1)
    stream.write(">start " + json.dumps({"formatid": format, "seed": SEED, **options}))
    for side, name in zip(("p1", "p2"), names):
        stream.write(f">player {side} " + json.dumps({"name": name, "team": TEAM}))
    return stream


@pytest.mark.parametrize("row", GAMES)
def test_every_message_is_showdowns(row):
    game = GAMES[row]
    stream = vgc_engine.BattleStream(timestamp=1)
    for write, want in zip(game["writes"], game["answers"]):
        stream.write(write)
        got = stream.read_all()
        assert "\n\n".join(got).split("\n") == "\n\n".join(want).split("\n"), write
        assert got == want
    assert stream.ended
    assert got[-1].startswith("end\n")
    assert stream.input_log == json.loads(got[-1][4:])["inputLog"]


def fnv(text):
    h = 0x811C9DC5
    for b in text.encode():
        h = (h ^ b) * 0x01000193 & 0xFFFFFFFF
    return h


@pytest.mark.parametrize("name", [*(f"gen{g}singles" for g in range(1, 9)), *(f"gen{g}doubles" for g in range(3, 9)),
                                  "champnd", "champnddraft", "scripted-branches"])
def test_recorded_games(name):
    games = (GATE / f"{name}.txt").read_text(encoding="utf-8").split("# ")[1:]
    assert games
    for game in games:
        key, *lines = game.splitlines()
        stream = vgc_engine.BattleStream()
        for line in lines:
            want, write = line.split(" ", 1)
            stream.write(json.loads(write))
            text = re.sub(r"^\|t:\|.*$", "|t:|", "\n\n".join(stream.read_all()), flags=re.M).rstrip("\n")
            assert fnv(text) == int(want, 16), f"{key}: {write}\n{text}"


def test_player_streams_play_to_the_end():
    streams = start("gen3ou", vgc_engine.BattleStream()).player_streams()
    parent_log = []
    for _ in range(500):
        for side in (streams.p1, streams.p2):
            for chunk in side.read_all():
                if chunk.startswith("|request|"):
                    request = json.loads(chunk[9:])
                    if request and not request.get("wait"):
                        side.write("default")
        parent_log += streams.spectator.read_all()
        if "|win|" in parent_log[-1]:
            break
    log = "\n".join(parent_log)
    assert log.count("|win|") == 1 and "|gen|3\n" in log and "|split|" not in log


def test_replay_and_spectate():
    game = GAMES["gen1singles"]
    everything = [vgc_engine.BattleStream(timestamp=1, **option) for option in ({"replay": True}, {"spectate": True})]
    for stream in everything:
        for write in game["writes"]:
            stream.write(write)
    replay, spectate = ("\n".join(stream.read_all()) for stream in everything)
    assert re.findall(r"^\|t:\|(\d+)$", replay, re.M) == ["1"] * replay.count("|t:|")
    for log in (replay, spectate):
        assert log.startswith("|t:|1\n|gametype|singles\n|player|p1|")
        assert "|split|" not in log and "|request|" not in log and "\nend\n" not in log
    assert "/100" in spectate and replay != spectate


def test_keep_alive():
    stream = start(stream=vgc_engine.BattleStream(keep_alive=True))
    stream.write(">forcewin p1")
    assert stream.read_all()[-1].startswith("end\n")
    assert not stream.ended


def test_without_a_timestamp_the_clock_is_used():
    first = start(stream=vgc_engine.BattleStream()).read()
    assert int(re.search(r"\|t:\|(\d+)", first)[1]) > 1_700_000_000


def test_without_a_seed_every_battle_differs():
    seeds = set()
    for text in ('{"formatid":"gen1ou"}', '{"formatid":"gen1ou"}', '{"seed":"","formatid":"gen1ou"}', '{"formatid":"gen1ou","seed":null}'):
        stream = vgc_engine.BattleStream()
        stream.write(">start " + text)
        seeds.add(json.loads(stream.input_log[0][len(">start "):])["seed"])
    assert len(seeds) == 4 and all(re.fullmatch("sodium,[0-9a-f]{32}", seed) for seed in seeds)


def test_input_log_leaves_the_messages_alone():
    stream, other = start(), start()
    assert stream.input_log == stream.input_log
    assert [line.split(" ")[0] for line in stream.input_log] == [">start", ">player", ">player"]
    stream.write(">p1 move 1\n>p2 move 2")
    other.write(">p1 move 1\n>p2 move 2")
    assert stream.input_log[3:] == [">p1 move bodyslam", ">p2 move earthquake"]
    assert stream.read_all() == other.read_all()


@pytest.mark.parametrize("format", ["gen1notaformat", "gen4ou@@@Sleep Clause Mod,Inverse Mod", "gen10ou"])
def test_unknown_formats(format):
    stream = vgc_engine.BattleStream()
    with pytest.raises(ValueError, match="Unidentified format: " + format.split("@")[0]):
        start(format, stream)
    assert stream.read_all() == []
    assert start("gen9customgame", stream).read_all()  # the stream is still good


def test_what_older_generations_do_not_have_raises():
    with pytest.raises(ValueError, match='protocol="ps" only'):
        start(stream=vgc_engine.BattleStream(protocol="compact"))
    for option in ({"rated": True}, {"rated": "Finals"}, {"debug": True}, {"strictChoices": True},
                   {"p3": {"name": "C", "team": TEAM}}):
        with pytest.raises(ValueError, match=f"`{next(iter(option))}` in >start"):
            start(**option)
    start(rated=False)
    for command in ("reseed " + SEED, "tiebreak", "eval 1", "show-openteamsheets", "bogus"):
        with pytest.raises(ValueError, match="Unrecognized command"):
            start().write(">" + command)


@pytest.mark.parametrize("first, second", [("gen1ou", "gen9customgame"), ("gen9customgame", "gen1ou"), ("gen1ou", "gen4ou")])
def test_a_battle_keeps_its_stream(first, second):
    stream = start(first)
    before = stream.input_log
    with pytest.raises(ValueError, match="already has a battle"):
        stream.write(">start " + json.dumps({"formatid": second, "seed": SEED}))
    assert stream.input_log == before
    stream.write(">forcetie")
    assert stream.read_all()[-1].startswith("end\n")


def test_messages_from_before_the_start_are_kept():
    stream = vgc_engine.BattleStream(timestamp=1)
    stream.write(">requestlog")
    start("gen1ou", stream)
    assert [m.split("\n")[0] for m in stream.read_all()][:2] == ["requesteddata", "update"]


@pytest.mark.parametrize("seed", ["nonsense", "sodium,xyz", "1,2,3", "gen5,12"])
def test_bad_seeds_raise(seed):
    stream = vgc_engine.BattleStream()
    with pytest.raises(ValueError):
        stream.write(">start " + json.dumps({"formatid": "gen1ou", "seed": seed}))
        for side in ("p1", "p2"):
            stream.write(f">player {side} " + json.dumps({"team": TEAM}))


@pytest.mark.parametrize("team", ["", "not a team", "Notamon|||NoAbility|Tackle|||||||",
                                  "Snorlax|||NoAbility|Notamove|||||||", "Garchomp||||Earthquake|||||||"])
def test_bad_teams_raise(team):
    stream = vgc_engine.BattleStream()
    with pytest.raises(ValueError):
        stream.write(">start " + json.dumps({"formatid": "gen1ou", "seed": SEED}))
        for side in ("p1", "p2"):
            stream.write(f">player {side} " + json.dumps({"team": team}))
