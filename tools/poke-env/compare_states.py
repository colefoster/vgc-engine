#!/usr/bin/env python3
"""Play the same poke-env battles on a local Showdown server and on vgc-engine, and compare what poke-env knows.

    python tools/poke-env/compare_states.py --showdown ../pokemon-showdown --teams teams.txt \
        --format gen9customgame --battles 100 --players random,heuristics [--json out.json]

`teams.txt` has one packed team a line. Each battle is played on the server first. Its dice come from the server's
battle log, so the checkout's config/config.js needs `exports.logchallenges = true`. Then the same players, with the
same teams, play it through vgc_engine.poke_env.

At every decision and at the end of the battle, everything reachable from the poke-env `Battle` object is compared:
each Pokémon, move, boost, effect, field and request, for both players. At the end, every message too. Left out: battle tags, avatars, loggers,
the clock, who joined or left, and `|debug|` lines, which only custom games on Showdown have.

A player's choice depends on its battle and on Python's `random`, which is set to the same state before each choice on
both sides. So the two games go on alike until something differs. Only the first difference of a battle is listed.
"""

import argparse
import asyncio
import collections
import enum
import json
import logging
import random
import re
import sys
from pathlib import Path

from poke_env import AccountConfiguration, ServerConfiguration
from poke_env.player import MaxBasePowerPlayer, RandomPlayer, SimpleHeuristicsPlayer
from showdown_server import showdown_server

from vgc_engine import poke_env as bridge

PLAYERS = {"random": RandomPlayer, "power": MaxBasePowerPlayer, "heuristics": SimpleHeuristicsPlayer}
LEFT_OUT = {"logger", "_logger", "_battle_tag", "_data", "_replay_data",
            "_anybody_inactive", "_reconnected", "_timestamp", "rqid"}
EVENTS_LEFT_OUT = {"t:", "j", "l", "J", "L", "debug", "inactive", "inactiveoff", "title", "init", "deinit", "raw"}


def plain(x, seen=()):
    """Any poke-env object as dicts, lists and strings."""
    if x is None or isinstance(x, (bool, int, float, str)):
        return x
    if isinstance(x, enum.Enum):
        return str(x)
    if isinstance(x, dict):
        return {str(plain(k, seen)): plain(v, seen) for k, v in x.items() if k not in LEFT_OUT}
    if isinstance(x, (list, tuple, collections.deque)):
        return [plain(v, seen) for v in x if not is_noise(v)]
    if isinstance(x, (set, frozenset)):
        return sorted(str(plain(v, seen)) for v in x)
    if id(x) in seen:
        return "(above)"
    seen = (*seen, id(x))
    names = list(getattr(x, "__dict__", ()))
    for cls in type(x).__mro__:
        slots = getattr(cls, "__slots__", ())
        names += [slots] if isinstance(slots, str) else slots
    out = {n: plain(getattr(x, n), seen) for n in names if n not in LEFT_OUT and n != "__weakref__" and hasattr(x, n)}
    return {"class": type(x).__name__, **out}


def is_noise(event):
    return isinstance(event, list) and len(event) > 1 and event[1] in EVENTS_LEFT_OUT


def state(battle, ended=False):
    out = plain(battle)
    if ended:  # every message poke-env read; each contains the ones before, so once is enough
        out["messages"] = plain(battle._replay_data)

    def avatars(x):
        if isinstance(x, dict):
            for k in [k for k in x if k == "avatar"]:
                del x[k]
            for v in x.values():
                avatars(v)
        elif isinstance(x, list):
            if len(x) > 4 and x[:2] == ["", "player"]:
                x[4] = ""
            for v in x:
                avatars(v)

    avatars(out)
    return out


def first_difference(a, b, path=""):
    if type(a) is not type(b):
        return path, a, b
    if isinstance(a, dict):
        for k in [*a, *(k for k in b if k not in a)]:
            if k not in a or k not in b:
                return f"{path}.{k}", a.get(k, "(missing)"), b.get(k, "(missing)")
            if found := first_difference(a[k], b[k], f"{path}.{k}"):
                return found
        return None if list(a) == list(b) else (path + " (order)", list(a), list(b))
    if isinstance(a, list):
        for i, (x, y) in enumerate(zip(a, b)):
            if found := first_difference(x, y, f"{path}[{i}]"):
                return found
        return None if len(a) == len(b) else (f"{path} (length)", a[len(b):] or len(a), b[len(a):] or len(b))
    return None if a == b else (path, a, b)


def recorded(cls):
    """The player, unchanged but for notes on what it saw."""

    class Recorded(cls):
        def __init__(self, *args, **kw):
            super().__init__(*args, **kw)
            self.choose_default_move = self.note_default

        def note_default(self):
            self.states.append(("default", self.states[-1][1], None))
            return cls.choose_default_move()

        def note(self, battle, what):
            self.states.append((what, battle.turn, state(battle)))
            random.seed(f"{self.game} {self.username} {len(self.states)}")

        async def _handle_battle_request(self, battle, maybe_default_order=False):
            # After a refused choice poke-env sends "default" once in 1000 times, by `random` too.
            self.refused += maybe_default_order
            random.seed(f"{self.game} {self.username} {len(self.states)} default")
            await super()._handle_battle_request(battle, maybe_default_order)

        def choose_move(self, battle):
            self.note(battle, "move")
            order = super().choose_move(battle)
            self.states.append(("order", battle.turn, order.message))
            return order

        def teampreview(self, battle):
            self.note(battle, "preview")
            order = super().teampreview(battle)
            self.states.append(("order", battle.turn, order))
            return order

        def _battle_finished_callback(self, battle):
            self.states.append(("end", battle.turn, state(battle, ended=True)))
            super()._battle_finished_callback(battle)

    return Recorded


async def play(pair, teams, game):
    for player, team in zip(pair, teams):
        player.reset_battles()
        player.update_team(team)
        player.states, player.game, player.refused = [], game, 0
    await asyncio.wait_for(pair[0].battle_against(pair[1], n_battles=1), 60)
    return [p.states for p in pair], next(iter(pair[0].battles.values()))


async def server_log(checkout, tag):
    """The input log of a finished battle."""
    for _ in range(200):
        for file in (checkout / "logs").glob(f"*/*/*/{tag.partition('-')[2]}.log.json"):
            try:
                return json.loads(file.read_text(encoding="utf-8"))["inputLog"]
            except ValueError:  # half written
                pass
        await asyncio.sleep(0.02)
    raise SystemExit(f"no log of {tag}. Set `exports.logchallenges = true` in the checkout's config/config.js")


def spelling(team):
    """A packed team without what two spellings of the same one differ in: names or ids, and no nature or Serious."""
    sets = [[re.sub(r"[^a-z0-9,-]", "", field.lower()) for field in mon.split("|")] for mon in team.split("]")]
    for mon in sets:
        mon[5] = mon[5] or "serious"
    return sets


def new_pair(names, classes, battle_format, **kw):
    return [recorded(PLAYERS[c])(AccountConfiguration(n, None), battle_format=battle_format, log_level=logging.CRITICAL, **kw)
            for n, c in zip(names, classes)]


async def compare(args, address):
    classes = args.players.split(",")
    names = ("Parity A", "Parity B")
    there = new_pair(names, classes, args.format, server_configuration=ServerConfiguration(address, ""),
                     accept_open_team_sheet=args.open_team_sheets)
    here = new_pair(names, classes, args.format, start_listening=False, accept_open_team_sheet=args.open_team_sheets)
    server = bridge._Server()
    server.connect(here)
    teams = [t for t in args.teams.read_text(encoding="utf-8").splitlines() if t]
    decisions = turns = same = refused = 0
    teams_changed = []
    differences = []
    for game in range(args.first, args.first + args.battles):
        n = 2 * game
        pair = teams[n % len(teams)], teams[(n + 1 + 2 * (n // len(teams))) % len(teams)]
        expected, battle = await play(there, pair, game)
        log = await server_log(args.showdown, battle.battle_tag)
        seed = json.loads(log[1 if log[0].startswith(">version") else 0].split(" ", 1)[1])["seed"]
        server.next_seed = lambda seed=seed: seed
        got, _ = await play(here, pair, game)
        turns += battle.turn
        decisions += sum(what in ("move", "preview") for states in expected for what, _, _ in states)
        sent = [json.loads(line.split(" ", 2)[2]).get("team") for line in log if line.startswith(">player ")]
        refused += sum(p.refused for p in there)
        for p, t in zip(there, sent):
            if spelling(p.next_team) != spelling(t):
                teams_changed.append({"game": game, "sent": p.next_team, "played": t})
        found = None
        for who, a, b in zip(names, expected, got):
            for (what, turn, x), (what2, _, y) in zip(a, b):
                if diff := (("kind of request", what, what2) if what != what2 else first_difference(x, y)):
                    if found is None or turn < found["turn"]:
                        found = {"game": game, "seed": seed, "player": who, "turn": turn, "at": what, "path": diff[0],
                                 "showdown": diff[1], "vgc_engine": diff[2], "teams": pair, "input_log": log}
                    break
            else:
                if len(a) != len(b) and found is None:
                    found = {"game": game, "seed": seed, "player": who, "turn": a[-1][1], "at": "end", "path": "number of decisions",
                             "showdown": len(a), "vgc_engine": len(b), "teams": pair, "input_log": log}
        if found:
            found["default_sent"] = any(t <= found["turn"] and (w == "default" or w == "order" and "default" in x)
                                        for states in expected + got for w, t, x in states)
            differences.append(found)
            print(f"game {game}, turn {found['turn']}, {found['player']}, {found['at']}: {found['path']}"
                  f"{', after a `default`' if found['default_sent'] else ''}\n"
                  f"    Showdown    {str(found['showdown'])[:300]}\n    vgc-engine  {str(found['vgc_engine'])[:300]}", flush=True)
        else:
            same += 1
    print(f"{args.format}, {args.players}{', open team sheets' if args.open_team_sheets else ''}: "
          f"{same} of {args.battles} battles the same, {turns} turns, {decisions} decisions "
          f"({refused} after a refused choice). The server's team check changed {len(teams_changed)} teams.")
    return {"format": args.format, "players": args.players, "open_team_sheets": args.open_team_sheets, "battles": args.battles,
            "same": same, "turns": turns, "decisions": decisions, "refused": refused, "teams_changed": teams_changed, "differences": differences}


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--showdown", type=Path, required=True, help="a built Pokémon Showdown checkout")
    p.add_argument("--teams", type=Path, required=True)
    p.add_argument("--format", required=True)
    p.add_argument("--battles", type=int, default=100)
    p.add_argument("--first", type=int, default=0, help="number of the first battle, to repeat one")
    p.add_argument("--players", default="random,heuristics", help="two of: " + ", ".join(PLAYERS))
    p.add_argument("--open-team-sheets", action="store_true")
    p.add_argument("--json", type=Path)
    args = p.parse_args()
    with showdown_server(args.showdown) as address:
        result = asyncio.run(compare(args, address))
    if args.json:
        args.json.write_text(json.dumps(result, indent=1) + "\n", encoding="utf-8")
    return result["same"] != result["battles"]


if __name__ == "__main__":
    sys.exit(main())
