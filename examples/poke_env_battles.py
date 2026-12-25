"""poke-env's own players against each other on vgc-engine, without a Showdown server. Guide: docs/poke-env.md.

    pip install poke-env
    python examples/poke_env_battles.py [battles]
"""

import asyncio
import sys
import time

from poke_env.player import RandomPlayer, SimpleHeuristicsPlayer
from vgc_engine.poke_env import connect

FORMAT = "gen9ou"
TEAM = """
Great Tusk @ Leftovers
Ability: Protosynthesis
Tera Type: Water
EVs: 252 HP / 4 Atk / 252 Def
Impish Nature
- Headlong Rush
- Rapid Spin
- Ice Spinner
- Knock Off

Kingambit @ Black Glasses
Ability: Supreme Overlord
Tera Type: Dark
EVs: 252 Atk / 4 SpD / 252 Spe
Adamant Nature
- Kowtow Cleave
- Sucker Punch
- Iron Head
- Swords Dance

Dragapult @ Choice Specs
Ability: Infiltrator
Tera Type: Ghost
EVs: 252 SpA / 4 SpD / 252 Spe
Timid Nature
- Shadow Ball
- Draco Meteor
- Flamethrower
- U-turn

Corviknight @ Rocky Helmet
Ability: Pressure
Tera Type: Dragon
EVs: 252 HP / 168 Def / 88 SpD
Impish Nature
- Brave Bird
- Body Press
- Roost
- U-turn

Slowking-Galar @ Heavy-Duty Boots
Ability: Regenerator
Tera Type: Water
EVs: 252 HP / 4 Def / 252 SpD
Calm Nature
- Sludge Bomb
- Future Sight
- Flamethrower
- Thunder Wave

Iron Valiant @ Booster Energy
Ability: Quark Drive
Tera Type: Fairy
EVs: 4 Atk / 252 SpA / 252 Spe
Naive Nature
- Moonblast
- Close Combat
- Knock Off
- Encore
"""


async def main(battles):
    random_player = RandomPlayer(battle_format=FORMAT, team=TEAM, start_listening=False)
    heuristics = SimpleHeuristicsPlayer(battle_format=FORMAT, team=TEAM, start_listening=False)
    connect(random_player, heuristics, seed=1)

    start = time.perf_counter()
    await heuristics.battle_against(random_player, n_battles=battles)
    seconds = time.perf_counter() - start
    print(f"SimpleHeuristicsPlayer won {heuristics.n_won_battles} of {battles} battles against RandomPlayer")
    print(f"{battles / seconds * 60:.0f} battles a minute")


if __name__ == "__main__":
    asyncio.run(main(int(sys.argv[1]) if len(sys.argv) > 1 else 100))
