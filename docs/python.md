# Python guide and reference

`vgc_engine` plays Gen 9 and Pokémon Champions, singles and doubles. [Gens 1 to 8](#older-generations) play through `BattleStream` only; the rest of this page raises `ValueError` for them.

Every Python block on this page runs in order in [`test_docs.py`](../crates/vgc-engine-py/tests/test_docs.py). Whole programs are in [`examples/`](../examples).

- [Install](#install)
- [Play a battle](#play-a-battle)
- [Choices](#choices)
- [Teams](#teams)
- [Formats](#formats)
- [Copy, save and set up positions](#copy-save-and-set-up-positions)
- [Look at a battle](#look-at-a-battle)
- [Play as Showdown does](#play-as-showdown-does)
- [Older generations](#older-generations)
- [Damage](#damage)
- [Solve an endgame](#solve-an-endgame)
- [Make it fast](#make-it-fast)
- [Reference](#reference)

## Install

You need Python 3.9 or newer, git, and a current stable [Rust](https://rustup.rs). The build takes a minute or two.

```sh
python3 -m venv .venv          # Windows: py -m venv .venv
source .venv/bin/activate      # Windows: .venv\Scripts\activate
pip install "git+https://github.com/colefoster/vgc-engine#subdirectory=crates/vgc-engine-py"
```

Free-threaded builds of Python (3.13t and later) and PyPy are not supported.

## Play a battle

```python
import json
import random
import vgc_engine

team1 = json.dumps([
    {"species": "Garchomp", "ability": "Rough Skin", "item": "Life Orb", "nature": "Jolly",
     "evs": {"atk": 252, "spe": 252}, "moves": ["Earthquake", "Dragon Claw", "Protect"]},
    {"species": "Whimsicott", "ability": "Prankster", "moves": ["Tailwind", "Moonblast", "Protect"]},
    {"species": "Incineroar", "ability": "Intimidate", "moves": ["Fake Out", "Flare Blitz", "U-turn"]},
])
team2 = json.dumps([
    {"species": "Tyranitar", "ability": "Sand Stream", "moves": ["Rock Slide", "Crunch", "Protect"]},
    {"species": "Rillaboom", "ability": "Grassy Surge", "moves": ["Wood Hammer", "Fake Out", "Protect"]},
])

battle = vgc_engine.Battle.from_teams(team1, team2, format="gen9championsvgc2026regmd", seed=7, decision_phases=True)
result = "continue"
while result == "continue":
    p1 = random.choice(vgc_engine.joint_actions(battle, "p1"))
    p2 = random.choice(vgc_engine.joint_actions(battle, "p2"))
    result = battle.step_move(p1, p2)
print(result, "after", battle.turn, "turns")   # "p1_win", "p2_win" or "tie"
```

The first two Pokémon of each list start on the field. There is no team preview here: pass the four you bring. ([Showdown sessions](#play-as-showdown-does) have one.)

Pass `decision_phases=True` when your code should choose who comes in. `step_move` then also stops after a faint, and one more call sends the replacements in. Without it the engine picks replacements, and the Pokémon that comes in after a U-turn, by itself.

## Choices

A choice is a tuple: `(kind, actor_slot, index, target_side, target_slot)`.

| Field | Meaning |
|---|---|
| `kind` | `"move"`, `"tera"` or `"mega"` (a move with that change), `"switch"`, `"pass"`, `"recharge"` |
| `actor_slot` | The active slot that acts: 0, or 1 in doubles |
| `index` | For a move, its place in the set, from 0. For a switch, the team member, from 0 |
| `target_side`, `target_slot` | Where a move aims: side 0 is p1. Both are -1 when there is nothing to aim |

Two functions list what is legal:

```python
battle = vgc_engine.Battle.from_teams(team1, team2, format="gen9championsvgc2026regmd", decision_phases=True)
battle.legal_choices(0, 1)                        # side p1, active slot 1: a list of choices
joint = vgc_engine.joint_actions(battle, "p1")    # both slots together: a list of lists of choices
battle.step_move(joint[0], [("move", 0, 0, -1, -1), ("move", 1, 0, 0, 1)])
```

- `joint_actions` leaves out pairs that can't go together, such as two switches to one Pokémon. For a U-turn it lists one action for each Pokémon that could come in. Without `decision_phases` the list is empty when both active Pokémon have fainted and one is left: send a switch and a `pass`.
- `step_move` raises `ValueError`, and changes nothing, for a list that makes no sense, such as two actions for one slot. It doesn't check that the actions are legal, alone or together. `strict=True` does.
- `battle.ally_targets = True` also offers your own partner as a target of ordinary moves.

## Teams

`from_teams` takes JSON text. Only `species` and `moves` matter for a start; names may be written as Showdown writes them or as ids (`"Rough Skin"` or `"roughskin"`).

| Key | Default |
|---|---|
| `species` | required |
| `moves` | none |
| `ability`, `item` | none |
| `nature` | Serious |
| `level` | 50 |
| `evs` | 0 for each of `hp atk def spa spd spe` |
| `ivs` | 31 for each. **If you give any, give all six:** the rest become 0 |
| `teratype` | the first type |
| `gender` | as the species has it. Where it can be either, `"M"`, or random with `ps_seed`. Give `"M"`, `"F"` or `"N"` to choose |
| `happiness` | 255 |

Three things to know:

- Unknown keys are ignored without an error. It is `teratype`, not `tera_type`.
- `evs` are EVs in Champions too. Turn `s` Stat Points into `8 * s - 4` EVs, and 0 into 0. (A Showdown session's `>player` line takes Stat Points, as Showdown does.)
- `from_teams` doesn't check that a set is legal. `parse_and_verify` does, for the Champions regulations, on a team in Showdown's export format:

```python
problems = vgc_engine.parse_and_verify("Garchomp @ Life Orb\nAbility: Rough Skin\n- Earthquake\n- Protect", format="regmd")
print(problems)   # one text for each problem; [] for a legal team
```

## Formats

| `format` | Plays |
|---|---|
| `gen9championsvgc2026regmd`, and other `gen9champions...` ids | Champions rules and move data |
| `gen9vgc2025regi`, `gen9ou`, `gen9doublescustomgame` and other `gen9...` ids | Standard Gen 9, with Terastallization |
| `doubles`, `singles` | Champions rules. Prefer an id |
| `gen1ou` and other `gen1...` to `gen8...` ids | Only in [`BattleStream`](#older-generations) |
| `gen9championsnationaldex`, `gen9championsnatdexdraft` | In `BattleStream`, by [the core of the older generations](#older-generations). `Battle` plays them with the Gen 9 core |

`vgc_engine.unimplemented_moves(format)` lists moves that do nothing in custom games of a format. How closely each format follows Pokémon Showdown is measured in [the accuracy table](accuracy/ALL-GENS.md). It differs a lot between formats, so look yours up.

## Copy, save and set up positions

```python
branch = battle.clone()           # independent, and it will roll the same dice
other = battle.clone(seed=1)      # independent, with dice of its own
again = vgc_engine.Battle.from_bytes(battle.to_bytes())   # small and fast; for the same build only
text = battle.to_json()           # the whole state, readable; Battle.from_json(text) loads it
```

For search, give every rollout its own seed. Two plain clones that play the same choices reach the same result.

A copy of a [Showdown session](#play-as-showdown-does) is a plain battle: `request` and `choose` don't work on it.

`position_from_board` builds a battle from a description:

```python
board = {
    "own_active": [{"species": "Garchomp", "ability": "Rough Skin", "hp": 0.6, "moves": ["Earthquake", "Protect"]},
                   {"species": "Whimsicott", "ability": "Prankster", "moves": ["Tailwind", "Moonblast"]}],
    "opp_active": [{"species": "Tyranitar", "ability": "Sand Stream", "hp": 0.4, "moves": ["Rock Slide", "Crunch"]},
                   {"species": "Rillaboom", "ability": "Grassy Surge", "moves": ["Wood Hammer", "Protect"]}],
    "field": {"turn": 6, "weather": "Sandstorm", "weather_elapsed": 2},
}
position = vgc_engine.Battle.from_json(vgc_engine.position_from_board(board, format="gen9championsvgc2026regmd"))
```

[All board fields](protocol.md#builder-position_from_board). `position_from_replay(log, turn)` does the same from a real Showdown replay, and fills in what the replay doesn't show from usage statistics: [how](protocol.md#start-from-a-real-replay).

## Look at a battle

```python
state = position.observe()
state["weather"]                             # {'kind': 'sand', 'turns': 4}
mon = state["sides"][0]["active"][0]
print(mon["species"], mon["hp"], mon["max_hp"], mon["boosts"]["atk"], mon["moves"][0]["id"])
position.active_species(1, 0), position.active_hp(1, 0)
```

`observe()` shows both sides, the opponent's moves, item and exact HP included. For Pokémon on the bench it gives only species, HP and status, and it never gives EVs, natures or an unused Tera type; `to_json()` has those. For what one player would see, use a Showdown session and `observe("p1")`. The keys are listed in `help(vgc_engine.Battle.observe)`.

With `protocol="ps"`, `from_teams` keeps Showdown's battle log for `protocol_log(view)`.

## Play as Showdown does

`ps_session=True` starts at team preview and speaks Showdown's requests and choice strings. `ps_seed` draws Showdown's random numbers in Showdown's order, so the same seed and choices are meant to give the same battle as there. [How often they do](accuracy/ALL-GENS.md) is measured.

```python
session = vgc_engine.Battle.from_teams(team1, team2, format="gen9doublescustomgame", ps_session=True, ps_seed="1,2,3,4")
request = json.loads(session.request("p1"))    # Showdown's |request|, or None when p1 has nothing to choose
session.choose("p1", "team 123")
session.choose("p2", "team 12")
error = session.choose("p1", "move 9")         # Showdown's |error| line, or None when the choice stands
session.choose("p1", "default")
session.choose("p2", "default")
seen = session.observe("p1")                   # only what p1 has seen
lines = session.player_stream("p1")
```

`BattleStream` is Showdown's class of that name. Code that writes `>start` and `>p1 move 1` to a `simulate-battle` process can write to it instead:

```python
stream = vgc_engine.BattleStream()
stream.write('>start {"formatid": "gen9doublescustomgame", "seed": "sodium,00000000000000000000000000000001"}')
stream.write('>player p1 {"name": "A", "team": ' + team1 + "}")
stream.write('>player p2 {"name": "B", "team": ' + team2 + "}")
stream.write(">p1 team 123\n>p2 team 12")
for message in stream.read_all():
    kind = message.split("\n", 1)[0]           # "update", "sideupdate" or "end"
```

More in [protocol.md](protocol.md). To run poke-env's players on it, see [poke-env.md](poke-env.md).

## Older generations

`BattleStream` also plays Gens 1 to 8. The format in `>start` is all that changes:

```python
stream = vgc_engine.BattleStream()
streams = stream.player_streams()
team = [{"species": "Tauros", "moves": ["Body Slam", "Hyper Beam"], "evs": {k: 252 for k in ["hp", "atk", "def", "spa", "spd", "spe"]}},
        {"species": "Starmie", "moves": ["Surf", "Recover"]}]
stream.write('>start {"formatid": "gen1ou", "seed": "sodium,00000000000000000000000000000001"}')
stream.write(">player p1 " + json.dumps({"name": "Red", "team": team}))
stream.write(">player p2 " + json.dumps({"name": "Blue", "team": team}))
request = json.loads(streams.p1.read_all()[-1][len("|request|"):])
[move["id"] for move in request["active"][0]["moves"]]    # ['bodyslam', 'hyperbeam']
streams.p1.write("move 1")
streams.p2.write("switch 2")
print(streams.p1.read_all()[0])                           # the turn, as p1 sees it
```

[`older_generations.py`](../examples/older_generations.py) plays whole battles in Gens 1 and 3 and picks from what each request allows. [poke-env's players](poke-env.md) play these generations too.

- **Format ids** are Showdown's: `gen1ou`, `gen3ou`, `gen4doublesou`, `gen7vgc2019`, `gen8customgame`. Most of Showdown's singles and doubles formats are there, but not all; an unknown id raises `ValueError`. There are no random battles: give both teams.
- **Teams** are Showdown's sets, as a list or in its packed form. They are not checked for legality, but a move, item, ability or Pokémon that the generation doesn't have raises `ValueError`. Gens 1 and 2 ignore abilities. Missing `evs` are 0, also in Gens 1 and 2, where players use 252 in every stat.
- **Accuracy** by generation is in [the table](accuracy/ALL-GENS.md).

What Gen 9 has in Python and the older generations don't:

| Missing | Instead |
|---|---|
| The `Battle` class, with lists of legal choices | Read the choices from the request |
| Copy, save and load | Keep what you wrote. The same lines, written to a new stream one by one, give the same battle if `>start` had a `seed`. Without one, take the seed from `input_log[0]` |
| Start from a position | None. A battle starts at turn 1 |
| `calc`, the solvers, `observe` | None |
| `rated` in `>start`, `>reseed`, `>tiebreak`, `>eval`, `>show-openteamsheets`, renaming a player, `protocol="compact"` | None |

What is missing raises `ValueError`. So does every older format in a wheel built without the `ps-rng` feature; `pip install` turns it on.

The two Champions National Dex formats run on the same core in `BattleStream`, so the last row of the table goes for them too.

## Damage

```python
r = vgc_engine.calc("Garchomp @ Life Orb / Jolly / 252 Atk", "Incineroar / 252 HP", "Earthquake", spread=True)
r["min"], r["max"], r["defender_max_hp"], r["rolls"]   # 16 rolls
r["multi_hit"]["label"]                                # such as "guaranteed 2HKO"
r["crit"]["max"]
```

A set is `Species @ Item / Nature / 252 Atk`; only the species is required. The defender is at full HP. Without `format`, Champions move data applies.

## Solve an endgame

The solvers find the best mixed strategy for both sides when both choose at once. They go through the outcomes of chance instead of sampling them.

```python
solved = vgc_engine.solve_endgame_anytime(position, time_budget_ms=500)
solved["value"]              # from -1 (p2 wins) to 1 (p1 wins)
solved["row_joint_policy"]   # p1's strategy: [(joint action, probability), ...]
solved["depth_completed"], solved["truncated"]
```

| Function | Use |
|---|---|
| `solve_endgame_anytime` | The deepest answer inside a time limit |
| `solve_endgame_exact` | A small position to the end, or a depth or node limit |
| `solve_endgame_worlds` | One action that is good over several guesses of the opponent's hidden sets |
| `solve_belief` | The same with the opponent answering in each guess, and room for your own value function |
| `solve_endgame` | One turn ahead, with your own Python value function |
| `solve_safe_ko` | An action that takes a knockout without losing a Pokémon |

`provenance` is `"exact"` or `"terminal"` when the search reached the end of the game on every line it followed. That is not the same as an exact value. To keep the tree small, `solve_endgame_exact` treats nearly equal HP as equal unless you pass `exact_hp=True`. `solve_endgame_anytime`, `solve_endgame_worlds` and `solve_belief` group damage rolls as well and drop some outcomes of chance: `chance_mass_dropped_max` says how much, and `compress=False` turns that off. `help()` on each function lists its result.

## Make it fast

- `step_move`, `clone` and `legal_choices` are cheap. `joint_actions` and `observe` build large Python objects and can take longer than the turn itself. For fast random rollouts, pick from `legal_choices` for each slot, and leave out the pairs that can't go together: two switches to one Pokémon, two Mega Evolutions, two Terastallizations. `pick` in [`compare.py`](../benchmarks/compare.py) handles the first; its teams can't do the others.
- Leave `protocol` and `ps_session` off unless you need the log.
- `step_move` holds the global interpreter lock: run battles in processes, as [`parallel_battles.py`](../examples/parallel_battles.py) does. Most solvers release it, so they also run in threads. `solve_endgame_anytime` and `solve_belief` can also spend several cores on one position: `threads=8` finishes each depth sooner, with the same result.
- [`benchmarks/`](../benchmarks/README.md) times the engine next to Pokémon Showdown on your machine.

## Reference

`side` is `0` or `1` in `legal_choices`, `mid_turn_picks`, `step_switch`, `active_hp` and `active_species`, and `"p1"` or `"p2"` in the functions. The session methods (`request`, `choose`, `observe`, `player_stream`, `player_chunks`) take both. Editors show the full types from the bundled stubs, and `help()` the long descriptions.

### Battle

| Member | Does |
|---|---|
| `Battle.from_teams(p1_team_json, p2_team_json, format="doubles", seed=0, ...)` | A new battle. Options: `decision_phases`, `ps_session`, `ps_seed`, `protocol`, `player_names`, `ally_targets`, `tera_allowed`, `champions`, `move_pp_json` |
| `Battle.from_position(battle_json, ...)` | A Showdown session from a mid-game position. [Options](protocol.md#start-from-a-mid-game-position) |
| `Battle.from_json(data)`, `Battle.from_bytes(data)`, `to_json()`, `to_bytes()` | Save and load |
| `clone(seed=None)`, `reseed(seed)` | Copy; new dice |
| `legal_choices(side, actor_slot)` | One slot's choices |
| `mid_turn_picks(side, choice)` | Who could come in after this choice (U-turn and the like). Add one to the turn's list |
| `needs_replacements()` | With `decision_phases`: the next call only sends replacements in |
| `step_move(p1_choices, p2_choices, strict=False)` | Play a turn: `"continue"`, `"p1_win"`, `"p2_win"` or `"tie"` |
| `step_switch(side, actor_slot, team_index)`, `step_pass()` | A turn with one switch, or with nothing |
| `observe(side=None)` | The state as a dict; with a side, only what it has seen (sessions) |
| `active_hp(side, slot)`, `active_species(side, slot)` | One value, or `None` for an empty slot |
| `turn`, `format`, `champions`, `seed`, `ps_seed`, `ended`, `ally_targets` | Properties |
| `unimplemented_moves()` | Moves on these teams that do nothing: `(side, team_index, move)` |
| `request(side)`, `choose(side, choice)` | Sessions: read a request, answer it |
| `player_stream(side, since=0)`, `player_chunks(side, since=0)` | Sessions: what a side was sent, as lines or messages |
| `protocol_log(view="omniscient")` | The Showdown log, if it was kept |
| `force_tie()` | Sessions: end in a tie |
| `reconstruction_report()` | After `position_from_replay`: where each value came from |

### Streams

| Member | Does |
|---|---|
| `BattleStream(protocol="ps", replay=False, spectate=False, keep_alive=False, timestamp=None)` | Showdown's `BattleStream`, for [every generation](#older-generations) |
| `write(chunk)`, `read()`, `read_all()`, `ended`, `input_log` | Send lines; next message; all messages; state |
| `player_streams()` | A `PlayerStreams` with `omniscient`, `spectator`, `p1` and `p2`, each a `PlayerStream` with `name`, `write`, `read` and `read_all` |

### Functions

| Function | Does |
|---|---|
| `joint_actions(battle, side="p1")` | Every legal action of a side, all slots together |
| `calc(attacker, defender, move_, ...)` | Damage. Options: `weather`, `terrain`, `spread`, `format`, `switch_in_effects`, `doubles`, `reflect`, `light_screen`, `aurora_veil`, `helping_hand`, `friend_guard`, `power_spot`, `battery`, `steely_spirit` |
| `parse_and_verify(team_text, format="regmb")` | Problems of a Champions team: `regmb`, `regmc` or `regmd` |
| `unimplemented_moves(format="doubles")` | Moves that do nothing in a format's custom games |
| `position_from_board(board, sets=None, ...)` | Battle JSON from a description |
| `position_from_replay(log, turn=None, ...)` | A battle from a replay. [Options](protocol.md#start-from-a-real-replay) |
| `solve_endgame_anytime`, `solve_endgame_exact`, `solve_endgame_worlds`, `solve_belief`, `solve_endgame`, `solve_safe_ko` | [Solvers](#solve-an-endgame) |
| `ValueNet(path)`, `value_net_spec()`, `value_net_encode(battles, cats, nums)` | A small value network for the solvers: [value-net.md](solver/value-net.md) |
