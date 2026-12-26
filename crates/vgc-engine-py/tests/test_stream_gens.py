"""Gens 1 to 8 and Champions National Dex through vgc_engine.BattleStream.

Two kinds of recordings of Pokémon Showdown, both replayed write by write:

- fixtures/stream_gens.json.gz (record_stream_gens.cjs): one game per row with everything Showdown wrote, compared
  line by line.
- crates/vgc-engine-event/tests/gate/*.txt (tools/event-core/gate.cjs): more games, with a hash per answer.
"""

import gzip
import json
import multiprocessing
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
    MON = '[{"species": "Snorlax", "moves": ["Body Slam"]}]'
    vgc_engine.Battle.from_teams(MON, MON, ps_seed="1,2,3,4")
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


def new_seed(_=None):
    stream = vgc_engine.BattleStream()
    stream.write('>start {"formatid":"gen1ou"}')
    return json.loads(stream.input_log[0][len(">start "):])["seed"]


@pytest.mark.skipif("fork" not in multiprocessing.get_all_start_methods(), reason="no fork")
def test_forked_workers_draw_different_seeds():
    new_seed()  # the parent's thread has its hash keys before it forks
    with multiprocessing.get_context("fork").Pool(4, maxtasksperchild=1) as pool:
        assert len(set(pool.map(new_seed, range(12), chunksize=1))) == 12


@pytest.mark.parametrize("views", [False, True])
def test_input_log_after_a_write_that_raised(views):
    """The lines before the one that raises were played. Their messages come with the next call, whichever it is."""
    def play(look):
        stream = start()
        streams = stream.player_streams() if views else None
        read = (lambda: [streams.p1.read_all(), streams.p2.read_all()]) if views else stream.read_all
        read()
        with pytest.raises(ValueError):
            stream.write(">p1 move 1\n>p2 move 1\n>tiebreak")
        if look:
            assert [line[:3] for line in stream.input_log] == [">st", ">pl", ">pl", ">p1", ">p2"]
        stream.write(">chat hello")
        got = read()
        stream.write(">p1 move 1\n>p2 move 1")
        return json.dumps([got, read()])
    looked, plain = play(True), play(False)
    assert looked.count("|request|") == plain.count("|request|") == 4
    assert looked.count("|move|") == plain.count("|move|")
    assert "requesteddata" not in looked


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


def test_forcelose_needs_a_side():
    for line in (">forcelose", ">forcelose p3"):
        with pytest.raises(ValueError, match="who loses"):
            start().write(line)
    stream = start()
    stream.write(">forcelose p1")
    assert json.loads(stream.read_all()[-1][4:])["winner"] == "B"


@pytest.mark.parametrize("format, mon, missing", [
    ("gen1ou", {"moves": ["Protect"]}, "move Protect"),
    ("gen1ou", {"item": "Leftovers"}, "item Leftovers"),
    ("gen3ou", {"moves": ["Body Slam", "Close Combat"]}, "move Close Combat"),
    ("gen3ou", {"item": "Life Orb"}, "item Life Orb"),
    ("gen3ou", {"ability": "Protosynthesis"}, "ability Protosynthesis"),
    ("gen8ou", {"moves": ["Tera Blast"]}, "move Tera Blast"),
    ("gen3ou", {"moves": ["Rest"] * 5}, "more than four moves"),
])
def test_sets_of_another_generation_raise(format, mon, missing):
    team = [{"species": "Snorlax", "moves": ["Body Slam"], **mon}]
    for given in (team, json.dumps(team)):
        with pytest.raises(ValueError, match=missing):
            stream = vgc_engine.BattleStream()
            stream.write(">start " + json.dumps({"formatid": format, "seed": SEED}))
            stream.write(">player p1 " + json.dumps({"name": "A", "team": given}))
    with pytest.raises(ValueError, match=missing):
        vgc_engine.BattleStream().write(">start " + json.dumps({"formatid": format, "p1": {"team": team}}))


@pytest.mark.parametrize("format", ["gen3ou", "gen4ou"])
def test_a_blank_ability_is_not_todays(format):
    """Showdown reads a blank ability as the species' first of today: Gengar's Cursed Body is of Gen 5."""
    packed = "A]b|Gengar|||ShadowBall|||||||]Gengar|||0|ShadowBall|||||||"
    named = "Snorlax|||Immunity|BodySlam|||||||]Gengar|||CursedBody|ShadowBall|||||||"
    sets = [{"species": "Gengar", "moves": ["Shadow Ball"]}]
    for team in (packed, sets, json.dumps(sets)):
        first = vgc_engine.BattleStream(timestamp=1)
        first.write(">start " + json.dumps({"formatid": format, "seed": SEED, "p1": {"team": team}, "p2": {"team": team}}))
        first.write(">p1 move 1\n>p2 move 1")
        again = vgc_engine.BattleStream(timestamp=1)
        for line in first.input_log:
            again.write(line)
        assert "|turn|" in "".join(again.read_all())
    with pytest.raises(ValueError, match="Gengar has the ability Cursed Body"):
        vgc_engine.BattleStream().write(">start " + json.dumps({"formatid": format, "p1": {"team": named}}))


def test_one_start_in_a_write():
    stream = vgc_engine.BattleStream()
    line = ">start " + json.dumps({"formatid": "gen8ou"})
    with pytest.raises(ValueError, match="one >start"):
        stream.write(line + "\n" + line)


def test_a_refused_team_can_be_sent_again():
    stream = vgc_engine.BattleStream()
    stream.write('>start {"formatid":"gen1ou"}')
    for mon in ("Garchomp", "Snorlax"):
        lines = "\n".join(f">player {side} " + json.dumps({"team": f"{mon}|||NoAbility|BodySlam|||||||"}) for side in ("p1", "p2"))
        if mon == "Garchomp":
            with pytest.raises(ValueError, match="gen1ou does not have Garchomp"):
                stream.write(lines)
        else:
            stream.write(lines)
    assert "|turn|1" in "".join(stream.read_all())


def test_gens_1_and_2_play_without_abilities():
    team = [{"species": "Tauros", "ability": "Intimidate", "moves": ["Body Slam"]}]
    for format in ("gen1ou", "gen2ou"):
        stream = vgc_engine.BattleStream()
        stream.write(">start " + json.dumps({"formatid": format, "p1": {"team": team}, "p2": {"team": "Tauros||||BodySlam|||||||"}}))
        assert "ability" not in stream.read_all()[0]


def test_a_doubles_team_needs_two():
    stream = vgc_engine.BattleStream()
    stream.write(">start " + json.dumps({"formatid": "gen4doublesou", "seed": SEED}))
    with pytest.raises(ValueError, match="needs two"):
        stream.write(">player p1 " + json.dumps({"team": [{"species": "Snorlax", "moves": ["Rest"]}]}))


@pytest.mark.parametrize("in_start", [False, True])
def test_a_team_given_as_a_list_is_packed_in_the_input_log(in_start):
    """As on Showdown, and as Gen 9 does."""
    team = [{"name": 'S "x"', "species": "Snorlax", "moves": ["Body Slam", "Rest"], "evs": {"hp": 252}}, {"species": "Starmie", "moves": ["Surf"]}]
    logs = []
    for format in ("gen4ou", "gen9customgame"):
        stream = vgc_engine.BattleStream()
        players = {side: {"name": side, "team": team} for side in ("p1", "p2")}
        stream.write(">start " + json.dumps({"formatid": format, "seed": SEED, **(players if in_start else {})}))
        for side, player in players.items():
            if not in_start:
                stream.write(f">player {side} " + json.dumps(player))
        stream.write(">requestlog\n>forcetie")
        messages = stream.read_all()
        end = json.loads(messages[-1][4:])
        assert end["inputLog"] == stream.input_log
        asked = next(m for m in messages if m.startswith("requesteddata")).split("\n")[1:]
        assert asked == stream.input_log[:3]
        logs.append((stream.input_log[1:3], end["p1team"]))
    assert logs[0] == logs[1]


def test_positions_from_older_replays_raise():
    log = "|gametype|doubles\n|gen|3\n|tier|[Gen 3] Doubles OU\n|start\n|turn|1\n|turn|2"
    with pytest.raises(ValueError, match="gen 3 replay"):
        vgc_engine.position_from_replay(log, turn=2)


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


@pytest.mark.parametrize("seed", ["nonsense", "sodium,xyz", "1,2,3", "gen5,12", 5, {"a": 1}, []])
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
