# Speed against Pokémon Showdown

`compare.py` measures it on your machine. This page states no numbers, because they depend on the machine and the teams.

```sh
git clone https://github.com/colefoster/vgc-engine
git clone https://github.com/smogon/pokemon-showdown
git -C pokemon-showdown checkout fffbaec21d70695badea6bdf6b6c2d2747c56954
npm --prefix pokemon-showdown install
node pokemon-showdown/build
python vgc-engine/benchmarks/compare.py --showdown pokemon-showdown
```

You need [`vgc_engine` installed](../docs/python.md#install) and Node 22 or newer. Close other programs first. The script warns when the machine is busy.

The commit is the Showdown version this engine follows. A newer Showdown may play some battles differently.

## What it does

1. It plays 200 random Champions doubles games between two fixed teams and keeps each game's input: seed, teams and every choice.
2. Both engines replay that input on one thread, five times. Showdown first gets an untimed pass, so that its code is compiled.
3. It compares every line and request both engines printed, apart from the clock. If any game differs, the script says so, gives no ratio and fails.

## What the rows mean

| Row | Work done |
|---|---|
| vgc-engine, `BattleStream` | Text in, Showdown's log and requests out, called from Python |
| Showdown, `BattleStream` | The same work, so compare these two |
| Showdown, `Battle` object | Showdown as a library, its messages thrown away. It still writes its log |
| vgc-engine, `step_move` from Python | Random battles with the same teams, no log and no requests: what search and self-play use |

The last row does less work and plays other battles, so don't divide Showdown's time by it.

All vgc-engine rows are the Gen 9 and Champions core.

## poke-env players

`poke_env_speed.py` measures another thing: battles per minute of [poke-env](https://github.com/hsahovic/poke-env)'s own players on a local Showdown server and [without one](../docs/poke-env.md), and where that time goes.

```sh
pip install poke-env
python vgc-engine/benchmarks/poke_env_speed.py --showdown pokemon-showdown
```

## Engines it leaves out

| Engine | Why it isn't timed here |
|---|---|
| [pkmn/engine](https://github.com/pkmn/engine) | Its first generations are in progress and it has no Gen 9, so there is no battle both can play |
| [poke-engine](https://github.com/pmariglia/poke-engine) | Singles only, and made to list a turn's outcomes for search, not to play Showdown's battles |
| [pikapro](https://github.com/spedr/pikapro-engine), [Ninjask](https://github.com/dcabatin/Ninjask) | They do play Champions doubles. We haven't run them. Each publishes how it measures itself; those numbers come from other machines, teams and ways of choosing, so don't set them beside yours |
