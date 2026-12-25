#!/usr/bin/env python3
"""Compare vgc-engine's speed with Pokémon Showdown's on the same battles. Method and limits: benchmarks/README.md.

    python benchmarks/compare.py --showdown ../pokemon-showdown [--rust] [--games 200] [--repeat 5] [--json out.json]

The games are played once, untimed, with random choices, and their input is kept. Then each engine replays the same
input on one thread. A checksum of every line each side prints shows whether the battles really were the same.
"""

import argparse
import hashlib
import json
import os
import platform
import random
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import vgc_engine

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "examples"))
from teams import FORMAT, SAND, SUN  # noqa: E402


def showdown_team(team):
    """The set list Showdown reads. In Champions formats it takes Stat Points where our JSON has EVs (252 EVs are 32)."""
    sets = json.loads(team)
    for mon in sets:
        mon["evs"] = {stat: (ev + 4) // 8 for stat, ev in mon["evs"].items()}
    return sets


def random_choice(request, rng):
    """A random answer to a Showdown request. Showdown's rules may refuse it; then the caller sends "default"."""
    team = request["side"]["pokemon"]
    if request.get("teamPreview"):
        return "team " + ", ".join(map(str, rng.sample(range(1, len(team) + 1), len(team))))
    if request.get("forceSwitch"):
        return "default"
    bench = [i for i, mon in enumerate(team, 1) if i > 2 and not mon["condition"].endswith(" fnt")]
    words = []
    for slot, active in enumerate(request["active"]):
        if active is None or team[slot]["condition"].endswith(" fnt"):
            words.append("pass")
        elif bench and not active.get("trapped") and rng.random() < 0.15:
            words.append(f"switch {bench.pop(rng.randrange(len(bench)))}")
        else:
            n, move = rng.choice([(i, m) for i, m in enumerate(active["moves"], 1) if not m.get("disabled")])
            target = f" {rng.choice((1, 2))}" if move.get("target") in ("normal", "any", "adjacentFoe") else ""
            mega = " mega" if active.get("canMegaEvo") and rng.random() < 0.5 else ""
            words.append(f"move {n}{target}{mega}")
    return ", ".join(words)


def record(seed):
    """Play one game with random choices and return its input lines."""
    rng = random.Random(seed)
    stream = vgc_engine.BattleStream()
    lines = [">start " + json.dumps({"formatid": FORMAT, "seed": f"sodium,{seed + 1:032x}"})]
    for i, team in ((1, SUN), (2, SAND)):
        lines.append(f">player p{i} " + json.dumps({"name": f"Bot {i}", "team": showdown_team(team)}))
    for line in lines:
        stream.write(line)
    requests = {}

    def read():
        """Keep the newest request of each side; True if a choice was refused."""
        refused = False
        for message in stream.read_all():
            kind, _, rest = message.partition("\n")
            side, _, data = rest.partition("\n")
            if kind == "sideupdate" and data.startswith("|request|"):
                requests[side] = json.loads(data[len("|request|"):])
            refused |= kind == "sideupdate" and data.startswith("|error|")
        return refused

    read()
    while not stream.ended:
        side = next(s for s, r in sorted(requests.items()) if not r.get("wait"))
        request = requests.pop(side)
        for choice in (random_choice(request, rng), "default"):
            stream.write(f">{side} {choice}")
            if not read():
                lines.append(f">{side} {choice}")
                break
            requests.pop(side, None)
    return lines


def checksum(messages):
    """Of all the output. Only the clock (`|t:|`) is left out."""
    text = "\n".join(messages)
    return hashlib.sha256(re.sub(r"\|t:\|\d+", "|t:|", text).encode()).hexdigest()


def replay(lines):
    stream = vgc_engine.BattleStream()
    messages = []
    for line in lines:
        stream.write(line)
        messages += stream.read_all()
    return messages


def turns_of(messages):
    return sum(m.count("\n|turn|") for m in messages if m.startswith("update\n"))


def time_replays(games):
    start = time.perf_counter()
    for lines in games:
        replay(lines)
    return time.perf_counter() - start


def time_own_api(seeds):
    """Random battles through Battle.step_move, with no log: (seconds, turns). The engine sends replacements in."""
    turns = 0
    start = time.perf_counter()
    for seed in seeds:
        choose = random.Random(seed).choice
        battle = vgc_engine.Battle.from_teams(SUN, SAND, format=FORMAT, seed=seed)
        result = "continue"
        while result == "continue":
            result = battle.step_move([choose(battle.legal_choices(0, 0)), choose(battle.legal_choices(0, 1))],
                                      [choose(battle.legal_choices(1, 0)), choose(battle.legal_choices(1, 1))])
        turns += battle.turn
    return time.perf_counter() - start, turns


def rust_core(battles):
    """One run of perf_bench, the Rust benchmark: (seconds, turns). It plays two teams of its own at random, no log."""
    out = subprocess.run(["cargo", "run", "--release", "-q", "-p", "vgc-engine-golden", "--example", "perf_bench", "--",
                          "--battles", str(battles), "--json"], cwd=ROOT, stdout=subprocess.PIPE, check=True, text=True).stdout
    r = json.loads(out.split("VGCBENCH_JSON ", 1)[1])
    return r["elapsed_s"], r["total_steps"]


def showdown(path, games, repeat):
    with tempfile.TemporaryDirectory() as tmp:
        file = Path(tmp) / "games.json"
        file.write_text(json.dumps(games))
        out = subprocess.run(["node", str(ROOT / "benchmarks" / "showdown.js"), str(path), str(file), str(repeat)],
                             stdout=subprocess.PIPE, check=True, text=True).stdout
    return json.loads(out)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--showdown", type=Path, help="a built Pokémon Showdown checkout; without it only vgc-engine is timed")
    p.add_argument("--rust", action="store_true", help="also build and time the Rust core on its own (needs cargo)")
    p.add_argument("--games", type=int, default=200)
    p.add_argument("--repeat", type=int, default=5, help="timed passes over the games; the median counts")
    p.add_argument("--json", type=Path, help="also write the result here")
    args = p.parse_args()

    games = [record(seed) for seed in range(args.games)]
    outputs = [replay(g) for g in games]
    turns = sum(map(turns_of, outputs))
    rows = []

    def row(name, seconds, n_turns):
        per_turn = sorted(1e6 * s / n_turns for s in seconds)
        rows.append({"name": name, "us_per_turn": statistics.median(per_turn), "fastest": per_turn[0],
                     "slowest": per_turn[-1], "turns": n_turns})

    row("vgc-engine, BattleStream", [time_replays(games) for _ in range(args.repeat)], turns)
    identical = commit = None
    if args.showdown:
        ps = showdown(args.showdown, games, args.repeat)
        commit = ps["commit"]
        identical = sum(a == checksum(b) for a, b in zip(ps["checksums"], outputs))
        row("Showdown, BattleStream", ps["stream_seconds"], turns)
        row("Showdown, Battle object", ps["battle_seconds"], turns)
    own = [time_own_api(range(args.games)) for _ in range(args.repeat)]
    row("vgc-engine, step_move from Python *", [s for s, _ in own], own[0][1])
    if args.rust:
        rust = [rust_core(10 * args.games) for _ in range(args.repeat)]
        row("vgc-engine, step from Rust *", [s for s, _ in rust], rust[0][1])

    result = {
        "vgc_engine": vgc_engine.__version__, "commit": vgc_engine.__commit__, "showdown_commit": commit,
        "format": FORMAT, "games": args.games, "identical_games": identical, "repeat": args.repeat, "rows": rows,
        "machine": f"{platform.system()} {platform.machine()}", "python": platform.python_version(),
        "load_before_cores": [os.getloadavg()[0] if hasattr(os, "getloadavg") else None, os.cpu_count()],
    }
    print(f"{args.games} {FORMAT} games, {turns} turns, one thread, median of {args.repeat} passes\n")
    print(f"{'':38}{'µs per turn':>12}{'fastest':>10}{'slowest':>10}")
    for r in rows:
        print(f"{r['name']:38}{r['us_per_turn']:12.1f}{r['fastest']:10.1f}{r['slowest']:10.1f}")
    if args.showdown:
        ratio = rows[1]["us_per_turn"] / rows[0]["us_per_turn"]
        print(f"\nSame battles, same output, BattleStream against BattleStream: {ratio:.0f} times Showdown's speed.")
        print(f"{identical} of {args.games} games printed the same lines on both engines.")
        if identical != args.games:
            print("The engines disagree on the rest: is the checkout at the Showdown commit README.md names?")
    print("* Random battles of its own, with no log and no requests: less work than the rows above.")
    if hasattr(os, "getloadavg") and os.getloadavg()[0] > 2:
        print(f"Load average {os.getloadavg()[0]:.1f}: other programs were running, so do not quote these times.")
    if args.json:
        args.json.write_text(json.dumps(result, indent=1) + "\n")


if __name__ == "__main__":
    main()
