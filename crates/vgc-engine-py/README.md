# vgc-engine

A fast Pokémon battle simulator for bots, search and reinforcement learning. It plays Gen 9 and Pokémon Champions, singles and doubles, and Gens 1 to 8 through Showdown's text protocol. It follows Pokémon Showdown. It is written in Rust and needs no server.

```python
import json, random, vgc_engine

team = json.dumps([{"species": "Garchomp", "ability": "Rough Skin", "moves": ["Earthquake", "Protect"]},
                   {"species": "Whimsicott", "ability": "Prankster", "moves": ["Tailwind", "Moonblast"]}])
battle = vgc_engine.Battle.from_teams(team, team, format="gen9championsvgc2026regmd", seed=1, decision_phases=True)
result = "continue"
while result == "continue":
    result = battle.step_move(random.choice(vgc_engine.joint_actions(battle, "p1")),
                              random.choice(vgc_engine.joint_actions(battle, "p2")))
print(result, battle.turn)
```

- Copy a battle in a call, give each copy its own dice, save and load it.
- Start from a position you describe or from a Showdown replay.
- Solve endgames for both sides' best mixed strategy inside a time limit.
- Use Showdown's own requests, choice strings, log and random numbers.
- Run [poke-env](https://github.com/colefoster/vgc-engine/blob/main/docs/poke-env.md) players without a Showdown server.
- Look up damage rolls and knockout chances.

[Guide and reference](https://github.com/colefoster/vgc-engine/blob/main/docs/python.md) · [Examples](https://github.com/colefoster/vgc-engine/blob/main/examples/README.md) · [How accurate it is](https://github.com/colefoster/vgc-engine/blob/main/docs/accuracy/ALL-GENS.md) · [Speed test](https://github.com/colefoster/vgc-engine/blob/main/benchmarks/README.md)

Version 0.x: the API may change between minor versions.

MIT or Apache-2.0. Contains data from Pokémon Showdown and `@pkmn/dex` (MIT), and usage statistics from Smogon and Bring Four; see `NOTICE`. Pokémon is a trademark of Nintendo, Creatures and GAME FREAK. This is an independent project.
