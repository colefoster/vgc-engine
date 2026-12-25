# Speed against Pokémon Showdown

`compare.py` measures it on your machine. This page states no numbers, because they depend on the machine and the teams.

```sh
git clone https://github.com/smogon/pokemon-showdown
npm --prefix pokemon-showdown install
node pokemon-showdown/build
python benchmarks/compare.py --showdown pokemon-showdown --rust
```

You need `vgc_engine` installed, Node 22 or newer for Showdown, and Rust for `--rust`. Close other programs first. The script warns when the machine is busy.

## What it does

1. It plays 200 random Champions doubles games between two fixed teams and keeps each game's input: seed, teams and every choice.
2. Both engines replay that input on one thread, five times. Showdown first gets an untimed pass, so that its code is compiled.
3. It compares every line and request both engines printed, apart from the clock. The games are the same battles only if all of them match, and the script says how many do. If some differ, check out the Showdown commit that the README's Status section names.

## What the rows mean

| Row | Work done |
|---|---|
| vgc-engine, `BattleStream` | Text in, Showdown's log and requests out, called from Python |
| Showdown, `BattleStream` | The same work: **this is the fair pair** |
| Showdown, `Battle` object | Showdown as a library, its messages thrown away. It still writes its log |
| vgc-engine, `step_move` from Python | Random battles with the same teams, no log and no requests: what search and self-play use |
| vgc-engine, `step` from Rust | The same kind of battle from Rust, with two other teams and standard Gen 9 rules |

The last two rows do less work and play other battles. They tell you what your program could reach, not how much faster the engine is at the same job.

All rows are the Gen 9 and Champions core.

## Engines it leaves out

| Engine | Why it isn't timed here |
|---|---|
| [pkmn/engine](https://github.com/pkmn/engine) | Its first generations are in progress and it has no Gen 9, so there is no battle both can play |
| [poke-engine](https://github.com/pmariglia/poke-engine) | Singles only, and made to list a turn's outcomes for search, not to play Showdown's battles |
| [pikapro](https://github.com/spedr/pikapro-engine), [Ninjask](https://github.com/dcabatin/Ninjask) | They do play Champions doubles. We haven't run them. Each publishes how it measures itself; those numbers come from other machines, teams and ways of choosing, so don't set them beside yours |
