# Use it with poke-env

[poke-env](https://github.com/hsahovic/poke-env) players need a Pokémon Showdown server to battle on. With `vgc_engine.poke_env` they battle each other in your Python process instead: no Node, no server, no websocket. Your players, `battle_against`, `cross_evaluate` and the Gymnasium environments stay as they are.

You need Python 3.10 or newer, [`vgc_engine`](python.md#install) and poke-env 0.13 or newer (tested up to 0.17.0):

```sh
pip install poke-env
```

## Two players

Two changes: `start_listening=False` on each player, and one call to `connect`.

```python
import asyncio
from poke_env.player import RandomPlayer, SimpleHeuristicsPlayer
from vgc_engine.poke_env import connect

TEAM = """
Garchomp @ Life Orb
Ability: Rough Skin
Tera Type: Ground
EVs: 252 Atk / 4 SpD / 252 Spe
Jolly Nature
- Earthquake
- Dragon Claw
- Swords Dance

Rillaboom @ Assault Vest
Ability: Grassy Surge
Tera Type: Grass
EVs: 252 HP / 252 Atk / 4 SpD
Adamant Nature
- Wood Hammer
- U-turn
- Knock Off
"""

p1 = RandomPlayer(battle_format="gen9ou", team=TEAM, start_listening=False)
p2 = SimpleHeuristicsPlayer(battle_format="gen9ou", team=TEAM, start_listening=False)
connect(p1, p2, seed=7)

asyncio.run(p1.battle_against(p2, n_battles=20))
print(p2.n_won_battles, "of", p2.n_finished_battles)
```

- Connect everyone who should meet in one call: `connect(p1, p2, p3)`.
- `seed` fixes the dice of every battle. poke-env's players choose with Python's `random`, so call `random.seed` too if a run must repeat, and leave `max_concurrent_battles` at 1.
- Doubles work the same way: give a doubles format, such as `gen9vgc2025regi`. So do older generations: `gen1ou`, `gen4doublesou`.
- In Champions formats, a team's EVs are Stat Points (0 to 32), as on Showdown.

[`poke_env_battles.py`](../examples/poke_env_battles.py) is a whole program.

## Training environments

Pass the environment to `connect`, or the `SingleAgentWrapper` around it. Each environment gets a call of its own.

```python
import numpy as np
from gymnasium.spaces import Box
from poke_env.environment import SingleAgentWrapper, SinglesEnv

class MyEnv(SinglesEnv):
    def __init__(self, **options):
        super().__init__(**options)
        self.observation_spaces = {agent: Box(0, 1, shape=(2,), dtype=np.float32) for agent in self.possible_agents}

    def embed_battle(self, battle):
        mine, theirs = battle.active_pokemon, battle.opponent_active_pokemon
        return np.array([mine.current_hp_fraction if mine else 0, theirs.current_hp_fraction if theirs else 0], dtype=np.float32)

    def calc_reward(self, battle):
        return self.reward_computing_helper(battle, victory_value=1.0)

env = MyEnv(battle_format="gen9ou", team=TEAM, start_listening=False, choose_on_teampreview=False)
opponent = SimpleHeuristicsPlayer(battle_format="gen9ou", start_listening=False)
env = SingleAgentWrapper(env, opponent)
connect(env, seed=7)

obs, info = env.reset()
done = False
while not done:
    action = np.random.choice(np.flatnonzero(obs["action_mask"]))
    obs, reward, terminated, truncated, info = env.step(action)
    done = terminated or truncated
env.close()
```

For several environments in processes of their own (Stable-Baselines3's `SubprocVecEnv`), call `connect` inside the function that builds each one.

## What differs from a server

- **Formats.** Gen 9, Champions and Gens 1 to 8, singles and doubles, with teams you bring. [Older generations](python.md#older-generations) names a few ids and what the older teams need; an id the engine doesn't have is refused. poke-env's default, `gen9randombattle`, needs Showdown's team generator, so `connect` refuses it. Best-of-three series are refused too.
- **Teams aren't checked for legality.** A server turns an illegal team away; here it plays. A move, item or Pokémon that an older generation doesn't have raises `ValueError`, and so does an ability from Gen 3 on.
- **Only connected players.** There is no ladder of other people. `ladder()` pairs the players you connected.
- **No timer.** Nobody loses for being slow.
- **Some mistakes raise `ValueError`** where a server would leave you waiting: a missing team, an unknown Pokémon, two players with different formats. Build new players after one.
- **Other mistakes still wait forever, as on a server.** Look at the log: poke-env only logs an exception in your `choose_move`, or a misspelled move or Tera type in a team. An opponent you didn't pass to `connect` never answers either.
- **Open team sheets** are in Gen 9 and Champions formats only. A player who asks for them in an older one is told they were rejected, and plays without.
- **Locked moves in doubles.** poke-env sends a move it is locked into, such as Outrage, without the target that Showdown asks for, so Showdown and vgc-engine both refuse it. A player gets past it after many tries. A training environment can spend thousands of steps on it, so limit the steps of an episode.
- **`default` in doubles.** When a player sends `/choose default` for a move that needs a target, Showdown and vgc-engine can pick different targets from the same seed. `SimpleHeuristicsPlayer` and `MaxBasePowerPlayer` sometimes send it for one Pokémon, and poke-env sends it after many refused choices. Such a battle is not the same one as on a server.

[`compare_states.py`](../tools/poke-env/compare_states.py) plays the same battles on a local Showdown and here, and compares poke-env's whole `Battle` object at every decision. Of 920 battles in six formats, 888 were the same from start to end (24 December 2026). Of the other 32, 24 followed a `default`, six had a different move name in one Zacian set's request, one had an extra `-hint` line, and one had different damage two turns after a Relic Song (286 HP left instead of 283). In a small sample of Gens 1 to 8, 10 battles in each of 15 formats, all 150 were the same.

## Speed

You gain most when battles run one at a time, as they do in an environment. With many battles at once a server nearly keeps up, because it plays them in a process of its own while yours reads the messages. [`poke_env_speed.py`](../benchmarks/poke_env_speed.py) measures both on your machine and shows where the time goes. If poke-env itself becomes the slow part, use the [`Battle` class](python.md#play-a-battle) directly.
