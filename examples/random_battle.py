"""Play one battle with random legal choices and print how it went.

    python examples/random_battle.py [SEED]
"""

import collections
import random
import sys

import vgc_engine
from teams import FORMAT, SAND, SUN


def play(seed=0, log=False):
    rng = random.Random(seed)
    # decision_phases=True: you choose who comes in after a faint or a U-turn. Without it the engine chooses.
    battle = vgc_engine.Battle.from_teams(SUN, SAND, format=FORMAT, seed=seed, decision_phases=True, protocol="ps" if log else None)
    result = "continue"
    while result == "continue":
        # A joint action has one choice for each active slot.
        p1 = rng.choice(vgc_engine.joint_actions(battle, "p1"))
        p2 = rng.choice(vgc_engine.joint_actions(battle, "p2"))
        result = battle.step_move(p1, p2)
    return battle, result


def play_many(seeds):
    """Results of the battles with these seeds, counted."""
    total = collections.Counter()
    for seed in seeds:
        battle, result = play(seed)
        total[result] += 1
        total["turns"] += battle.turn
    return total


if __name__ == "__main__":
    battle, result = play(int(sys.argv[1]) if len(sys.argv) > 1 else 0, log=True)
    print("\n".join(battle.protocol_log("spectator")))  # Pokémon Showdown's own log format
    print(f"{result} after {battle.turn} turns")
