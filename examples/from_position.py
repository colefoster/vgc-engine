"""Set up a position, then try every action from it many times.

    python examples/from_position.py
"""

import random

import vgc_engine
from teams import FORMAT

# "hp" is a fraction. Everything left out gets a neutral default. All fields: docs/protocol.md, "Builder".
BOARD = {
    "own_active": [
        {"species": "Garchomp", "ability": "Rough Skin", "item": "Life Orb", "hp": 0.6,
         "moves": ["Earthquake", "Dragon Claw", "Rock Slide", "Protect"]},
        {"species": "Whimsicott", "ability": "Prankster", "item": "", "hp": 0.3,
         "moves": ["Tailwind", "Moonblast", "Encore", "Protect"]},
    ],
    "opp_active": [
        {"species": "Tyranitar", "ability": "Sand Stream", "item": "Leftovers", "hp": 0.9,
         "moves": ["Rock Slide", "Crunch", "Low Kick", "Protect"]},
        {"species": "Dragapult", "ability": "Clear Body", "item": "Choice Specs", "hp": 1.0,
         "moves": ["Shadow Ball", "Draco Meteor", "U-turn", "Flamethrower"]},
    ],
    "field": {"turn": 6, "weather": "Sandstorm", "weather_elapsed": 2},
}
SETS = {"own": {"Garchomp": {"nature": "Jolly", "evs": {"atk": 252, "spe": 252}}}}


def start():
    return vgc_engine.Battle.from_json(vgc_engine.position_from_board(BOARD, SETS, format=FORMAT))


def rollout(battle, action, rng):
    """Play `action`, then random moves to the end. 1 for a win of p1, 0.5 for a tie."""
    branch = battle.clone(seed=rng.getrandbits(64))  # a copy with dice of its own
    result = branch.step_move(action, rng.choice(vgc_engine.joint_actions(branch, "p2")))
    while result == "continue":
        result = branch.step_move(rng.choice(vgc_engine.joint_actions(branch, "p1")),
                                  rng.choice(vgc_engine.joint_actions(branch, "p2")))
    return {"p1_win": 1.0, "p2_win": 0.0}.get(result, 0.5)


def rank(battle, rollouts=50, seed=0):
    rng = random.Random(seed)
    scores = [(sum(rollout(battle, a, rng) for _ in range(rollouts)) / rollouts, a)
              for a in vgc_engine.joint_actions(battle, "p1")]
    return sorted(scores, reverse=True)


def describe(battle, action):
    side = battle.observe()["sides"][0]
    words = []
    for kind, slot, index, target_side, target_slot in action:
        if kind == "switch":
            words.append(f"switch to team member {index}")
            continue
        mon = side["active"][slot]
        words.append(f"{mon['species']} {mon['moves'][index]['id']}" +
                     (f" at {'own' if target_side == 0 else 'foe'} slot {target_slot}" if target_side >= 0 else ""))
    return ", ".join(words)


if __name__ == "__main__":
    battle = start()
    for score, action in rank(battle)[:5]:
        print(f"{score:.0%}  {describe(battle, action)}")
    # Against best play instead of random play: the bundled solver, with a time limit.
    solved = vgc_engine.solve_endgame_anytime(battle, time_budget_ms=1000)
    action, share = max(solved["row_joint_policy"], key=lambda entry: entry[1])
    print(f"solver: value {solved['value']:+.2f} at depth {solved['depth_completed']}, "
          f"plays '{describe(battle, action)}' {share:.0%} of the time")
