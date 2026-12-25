#!/usr/bin/env python3
"""Battles per minute of poke-env's own players: on a local Showdown server, and on vgc-engine without one.

    python benchmarks/poke_env_speed.py --showdown ../pokemon-showdown [--battles 200] [--repeat 5] [--concurrent 1,10] [--json out.json]

Both sides run the same two players, format and teams, one Python process, and take turns: server, engine, server, ...
Dice and choices are random, so the battles are not the same ones; turns per second is given too. A server uses other
cores for its own processes, so its time here is a waiting time, not CPU time. Then vgc-engine runs once more with
clocks inside, to show where the time goes. Without --showdown only vgc-engine is timed.
"""

import argparse
import asyncio
import contextlib
import itertools
import json
import logging
import os
import platform
import statistics
import sys
import time
from importlib.metadata import version
from pathlib import Path

from poke_env import AccountConfiguration, ServerConfiguration
from poke_env.battle import Battle, DoubleBattle
from poke_env.player import RandomPlayer, SimpleHeuristicsPlayer

import vgc_engine
from vgc_engine import poke_env as bridge

ROOT = Path(__file__).resolve().parent.parent
sys.path[:0] = [str(ROOT / "examples"), str(ROOT / "tools" / "poke-env")]
from poke_env_battles import FORMAT, TEAM  # noqa: E402
from showdown_server import showdown_server  # noqa: E402

PLAYERS = {"RandomPlayer": RandomPlayer, "SimpleHeuristicsPlayer": SimpleHeuristicsPlayer}
_names = itertools.count(1)


def pair(cls, args, concurrent, address=None):
    where = {"server_configuration": ServerConfiguration(address, "")} if address else {"start_listening": False}
    players = [cls(AccountConfiguration(f"Bench {next(_names)}", None), battle_format=args.format, team=args.team,
                   max_concurrent_battles=concurrent, log_level=logging.CRITICAL, **where) for _ in range(2)]
    if not address:
        bridge.connect(*players)
    return players


async def timed(players, battles):
    await asyncio.wait_for(players[0].battle_against(players[1], n_battles=1), 60)  # logged in, tables loaded
    for p in players:
        p.reset_battles()
    start = time.perf_counter()
    await players[0].battle_against(players[1], n_battles=battles)
    seconds = time.perf_counter() - start
    turns = sum(b.turn for b in players[0].battles.values())
    for p in players:
        await p.ps_client.stop_listening()
    return seconds, turns


class Clock:
    """Adds up the time spent in some calls."""

    def __init__(self):
        self.seconds = 0.0

    def around(self, f):
        def call(*a, **k):
            start = time.perf_counter()
            try:
                return f(*a, **k)
            finally:
                self.seconds += time.perf_counter() - start

        return call


def shares(cls, args):
    """Where one battle at a time spends its time on vgc-engine: {part: share}."""
    engine, reading, choosing = Clock(), Clock(), Clock()

    class View:
        def __init__(self, view):
            self.read_all = engine.around(view.read_all)

    class Stream:
        def __init__(self):
            self.stream = engine.around(vgc_engine.BattleStream)()
            self.write = engine.around(self.stream.write)

        def player_streams(self):
            views = self.stream.player_streams()
            return type("Views", (), {"p1": View(views.p1), "p2": View(views.p2)})

    class Timed(cls):
        choose_move = choosing.around(cls.choose_move)
        teampreview = choosing.around(cls.teampreview)

    saved = {(c, name): getattr(c, name) for c in (Battle, DoubleBattle) for name in ("parse_message", "parse_request")}
    own = {key: key[1] in vars(key[0]) for key in saved}
    bridge.BattleStream = Stream
    for (c, name), f in saved.items():
        setattr(c, name, reading.around(f))
    try:
        players = pair(Timed, args, 1)
        # Only the timed battles count.
        asyncio.run(players[0].battle_against(players[1], n_battles=1))
        engine.seconds = reading.seconds = choosing.seconds = 0.0
        start = time.perf_counter()
        asyncio.run(players[0].battle_against(players[1], n_battles=args.battles))
        total = time.perf_counter() - start
    finally:
        bridge.BattleStream = vgc_engine.BattleStream
        for (c, name), f in saved.items():
            if own[c, name]:
                setattr(c, name, f)
            else:
                delattr(c, name)
    parts = {"vgc-engine: playing the turn, writing both players' messages": engine.seconds / total,
             "poke-env: reading messages into its Battle objects": reading.seconds / total,
             "poke-env: choosing": choosing.seconds / total}
    return {**parts, "the rest: asyncio, poke-env's message loop, the bridge": 1 - sum(parts.values())}


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--showdown", type=Path, help="a built Pokémon Showdown checkout")
    p.add_argument("--format", default=FORMAT)
    p.add_argument("--team", type=Path, help="a file with a team, for another --format")
    p.add_argument("--battles", type=int, default=200)
    p.add_argument("--repeat", type=int, default=5)
    p.add_argument("--concurrent", default="1,10", help="values of max_concurrent_battles to try")
    p.add_argument("--json", type=Path)
    args = p.parse_args()
    args.team = args.team.read_text(encoding="utf-8") if args.team else TEAM
    load = os.getloadavg()[0] if hasattr(os, "getloadavg") else None
    rows, parts = [], {}
    with showdown_server(args.showdown) if args.showdown else contextlib.nullcontext() as address:
        for name, cls in PLAYERS.items():
            for concurrent in map(int, args.concurrent.split(",")):
                runs = {"Showdown server": [], "vgc-engine": []}
                for _ in range(args.repeat):
                    if address:
                        runs["Showdown server"].append(asyncio.run(timed(pair(cls, args, concurrent, address), args.battles)))
                    runs["vgc-engine"].append(asyncio.run(timed(pair(cls, args, concurrent), args.battles)))
                for where, results in runs.items():
                    if results:
                        rate = sorted(60 * args.battles / s for s, _ in results)
                        rows.append({"players": name, "concurrent": concurrent, "where": where, "battles_per_minute": statistics.median(rate),
                                     "slowest": rate[0], "fastest": rate[-1], "turns_per_second": statistics.median(t / s for s, t in results)})
            parts[name] = shares(cls, args)

    print(f"{args.format}, median of {args.repeat} runs of {args.battles} battles, one Python process\n")
    print(f"{'':24}{'at once':>8}  {'':16}{'battles/min':>12}{'slowest':>9}{'fastest':>9}{'turns/s':>9}")
    for r in rows:
        print(f"{r['players']:24}{r['concurrent']:8}  {r['where']:16}{r['battles_per_minute']:12.0f}{r['slowest']:9.0f}{r['fastest']:9.0f}"
              f"{r['turns_per_second']:9.0f}")
    for name, share in parts.items():
        print(f"\nWhere the time goes on vgc-engine, {name}:")
        for part, x in share.items():
            print(f"  {100 * x:5.1f}%  {part}")
    if load is not None and load > 2:
        print(f"\nLoad average {load:.1f} at the start: other programs were running, so do not quote these times.")
    if args.json:
        args.json.write_text(json.dumps({
            "vgc_engine": vgc_engine.__version__, "commit": vgc_engine.__commit__, "poke_env": version("poke-env"), "format": args.format,
            "battles": args.battles, "repeat": args.repeat, "machine": f"{platform.system()} {platform.machine()}",
            "python": platform.python_version(), "load_before_cores": [load, os.cpu_count()], "rows": rows, "shares": parts}, indent=1) + "\n")


if __name__ == "__main__":
    main()
