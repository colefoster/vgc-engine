"""Play a Gen 1 and a Gen 3 battle with random choices, through Showdown's text protocol.

    python examples/older_generations.py [SEED]
"""

import json
import random
import sys

import vgc_engine

MAX = dict.fromkeys(["hp", "atk", "def", "spa", "spd", "spe"], 252)  # Gens 1 and 2 have no limit on the sum
GEN1 = [
    {"species": "Tauros", "evs": MAX, "moves": ["Body Slam", "Hyper Beam", "Blizzard", "Earthquake"]},
    {"species": "Snorlax", "evs": MAX, "moves": ["Body Slam", "Reflect", "Rest", "Ice Beam"]},
    {"species": "Alakazam", "evs": MAX, "moves": ["Psychic", "Thunder Wave", "Recover", "Seismic Toss"]},
]
GEN3 = [
    {"species": "Tyranitar", "ability": "Sand Stream", "item": "Leftovers", "nature": "Adamant",
     "evs": {"hp": 252, "atk": 252}, "moves": ["Rock Slide", "Earthquake", "Dragon Dance"]},
    {"species": "Swampert", "ability": "Torrent", "item": "Leftovers", "nature": "Relaxed",
     "evs": {"hp": 252, "def": 252}, "moves": ["Earthquake", "Ice Beam", "Protect"]},
    {"species": "Gengar", "ability": "Levitate", "item": "Leftovers", "nature": "Timid",
     "evs": {"spa": 252, "spe": 252}, "moves": ["Thunderbolt", "Ice Punch", "Will-O-Wisp"]},
]


def choices(request):
    """What a request lets you choose in a singles battle without Mega Evolution, Z-Moves or Dynamax."""
    bench = [f"switch {n}" for n, mon in enumerate(request["side"]["pokemon"], 1)
             if not mon["active"] and not mon["condition"].endswith(" fnt")]
    if request.get("forceSwitch"):
        return bench
    active = request["active"][0]
    moves = [f"move {n}" for n, move in enumerate(active["moves"], 1) if not move.get("disabled")]
    return moves if active.get("trapped") else moves + bench


def play(format, team, seed=0):
    """The battle's log, as a spectator sees it."""
    rng = random.Random(seed)
    stream = vgc_engine.BattleStream()
    streams = stream.player_streams()
    # Showdown's dice: the same seed and choices give the same battle.
    stream.write(">start " + json.dumps({"formatid": format, "seed": f"sodium,{seed:032x}"}))
    stream.write(">player p1 " + json.dumps({"name": "Red", "team": team}))
    stream.write(">player p2 " + json.dumps({"name": "Blue", "team": team}))
    while not stream.ended:
        for player in (streams.p1, streams.p2):
            request = None
            for chunk in player.read_all():
                if chunk.startswith("|request|"):
                    request = json.loads(chunk[len("|request|"):])
            if request and not request.get("wait"):
                player.write(rng.choice(choices(request)))
    return "\n".join(streams.spectator.read_all())


if __name__ == "__main__":
    seed = int(sys.argv[1]) if len(sys.argv) > 1 else 0
    print(play("gen1ou", GEN1, seed))
    print(play("gen3ou", GEN3, seed))
