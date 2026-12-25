"""A Gymnasium environment for Champions doubles, with an action mask.

    pip install gymnasium
    python examples/rl_env.py

You play p1; `opponent` plays p2. The reward is 1 for a win, -1 for a loss, 0 otherwise. This is a starting point to
copy and change: it shows both teams in full (Open Team Sheets and exact HP), and the observation is small.
"""

import random

import gymnasium
import numpy as np
import vgc_engine
from teams import FORMAT, SAND, SUN

# One slot's action: 4 moves x 4 targets x (plain, Mega or Tera), 6 switches, pass, and a forced move (recharge, Struggle).
PASS, FORCED, PER_SLOT = 38, 39, 40
TARGETS = {(-1, -1): 0, (1, 0): 1, (1, 1): 2, (0, 0): 3, (0, 1): 3}
WEATHER = ["none", "rain", "sun", "sand", "snow", "deltastream"]
STATUS = ["none", "sleep", "freeze", "paralysis", "burn", "poison", "toxic"]
BOOSTS = ["atk", "def", "spa", "spd", "spe", "acc", "eva"]
PER_ACTIVE = 1 + len(BOOSTS) + len(STATUS) + 4
N_OBS = len(WEATHER) + 2 + 2 * (1 + 2 * PER_ACTIVE + 6)


def random_opponent(battle, rng):
    return rng.choice(vgc_engine.joint_actions(battle, "p2"))


def slot_code(choice):
    kind, _, index, target_side, target_slot = choice
    if kind == "switch":
        return 32 + index
    if kind == "pass":
        return PASS
    if kind == "recharge" or index > 3:
        return FORCED
    return (16 if kind in ("mega", "tera") else 0) + index * 4 + TARGETS[target_side, target_slot]


def joint_code(joint):
    """Slot 0's code * 40 + slot 1's. 

    A third or fourth entry is who comes in after a U-turn. It isn't part of the code, so the first legal one comes in.
    """
    return slot_code(joint[0]) * PER_SLOT + slot_code(joint[1])


def features(battle):
    state = battle.observe()
    x = [float(state["weather"]["kind"] == w) for w in WEATHER]
    x += [state["field"]["trick_room"] / 5, state["turn"] / 50]
    for side in state["sides"]:
        x.append(side["conditions"]["tailwind"] / 4)
        active = {mon["slot"]: mon for mon in side["active"]}
        for slot in (0, 1):
            mon = active.get(slot)
            if mon is None:
                x += [0.0] * PER_ACTIVE
                continue
            x.append(mon["hp"] / mon["max_hp"])
            x += [mon["boosts"][b] / 6 for b in BOOSTS]
            x += [float(mon["status"] == s) for s in STATUS]
            pp = [m["pp"] / m["max_pp"] for m in mon["moves"]]
            x += pp + [0.0] * (4 - len(pp))
        bench = [mon["hp"] / mon["max_hp"] for mon in side["bench"]]
        x += bench + [0.0] * (6 - len(bench))
    return np.array(x, dtype=np.float32)


class DoublesEnv(gymnasium.Env):
    metadata = {"render_modes": []}

    def __init__(self, team=SUN, opponent_team=SAND, format=FORMAT, opponent=random_opponent, max_turns=100):
        self.teams, self.format, self.opponent, self.max_turns = (team, opponent_team), format, opponent, max_turns
        self.action_space = gymnasium.spaces.Discrete(PER_SLOT * PER_SLOT)
        self.observation_space = gymnasium.spaces.Box(-1.0, 2.0, (N_OBS,), np.float32)

    def _view(self):
        # When only the opponent replaces a fainted Pokémon, your one legal action is to pass in both slots.
        self.legal = {}
        for joint in vgc_engine.joint_actions(self.battle, "p1"):
            self.legal.setdefault(joint_code(joint), joint)
        mask = np.zeros(PER_SLOT * PER_SLOT, dtype=np.int8)
        mask[list(self.legal)] = 1
        return features(self.battle), {"action_mask": mask}  # env.action_space.sample(info["action_mask"])

    def reset(self, *, seed=None, options=None):
        super().reset(seed=seed)
        battle_seed = int(self.np_random.integers(2**63))
        self.rng = random.Random(battle_seed)
        self.battle = vgc_engine.Battle.from_teams(*self.teams, format=self.format, seed=battle_seed, decision_phases=True)
        return self._view()

    def step(self, action):
        if int(action) not in self.legal:
            raise ValueError(f"action {action} is not legal here; use info['action_mask']")
        result = self.battle.step_move(self.legal[int(action)], self.opponent(self.battle, self.rng))
        reward = {"p1_win": 1.0, "p2_win": -1.0}.get(result, 0.0)
        observation, info = self._view()
        ended = result != "continue"
        return observation, reward, ended, not ended and self.battle.turn >= self.max_turns, info


if __name__ == "__main__":
    env = DoublesEnv()
    total = 0.0
    for episode in range(200):
        observation, info = env.reset(seed=episode)
        ended = truncated = False
        while not (ended or truncated):
            action = env.action_space.sample(info["action_mask"])
            observation, reward, ended, truncated, info = env.step(action)
            total += reward
    print(f"200 episodes against a random opponent, mean reward {total / 200:+.2f}")
