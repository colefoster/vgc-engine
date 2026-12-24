# The all-generations check

Plays random legal games on the pinned Pokemon Showdown, replays each on the engine, and compares everything both wrote.
It keeps the seeds ledger (`docs/accuracy/seeds.jsonl`) and writes the scoreboard (`docs/accuracy/ALL-GENS.md`).

It needs Node 22 or later and the built Showdown checkout at the pin in `lib/ps.js`: `../ps-pin` next to this worktree, or
`PS_DIR`. The engine is reached only through `vgc sim`, so any program that speaks `simulate-battle` can be scored.

## Use

```sh
A="node tools/allgens/allgens.js"
$A build --where mac                       # or unraid; --src for another worktree
$A batch gen9singles --count 2000          # takes fresh dev seeds, plays, scores, updates the scoreboard
$A triage gen9singles-dev-400              # misses by first difference, biggest group first
$A show gen9singles-dev-400 512 --full     # one miss
$A replay 'gen9singles|dev|512' --engine <name>   # the same game on another build
$A coverage gen9singles-dev-400
$A selfcheck                               # prove the comparer
```

`batch` picks the newest engine for the machine unless `--engine` names one. `--where unraid` plays in a container.

Final batches (`--space final`) are for the Oracle PM. The tool refuses a seed range that was ever taken, an engine built
from uncommitted code, and an uncommitted tool. A final batch's causes are not printed. Opening them with `triage`,
`show` or `replay` marks the batch `read`, and the row then needs new seeds.

## Rows

`rows.json` lists them. Gens 1 and 2 have no doubles format in Showdown. Triples, rotation, Let's Go, BDSP, Stadium and
other side mods are not rows. Reg M-B BSS is in the engine's format table, but Showdown has dropped it.

Every generation row has the rules of Showdown's Anything Goes: obtainable sets, Team Preview from gen 5, HP Percentage
Mod, Cancel Mod and Endless Battle Clause (and Desync Clause Mod in gen 1). Where a generation has no such format, custom
rules after `@@@` turn another one into it. Showdown logs them in a `|raw|` line, and the engine has to as well.
`formats.json` holds how each row's battle starts.

- Custom Game is not used. It is a debug format: it adds `|debug|` lines, shows exact HP and accepts illegal sets.
- Sleep, Freeze, Species, OHKO, Evasion and Dynamax clauses are off. OHKO and Evasion ban moves and items outright; the
  others keep legal situations from coming up. So these rows never test the Sleep, Freeze and Switch Priority Clause
  mods themselves. That is a gap.

## Games

A game depends only on its key, `<row>|<space>|<number>`, the pool and this code.

- **Pool** (`lib/pool.js`): Showdown's validator decides every species with each move and ability, and every item. Moves that
  only an event Pokemon can have are kept with that event's fixed nature, IVs and so on.
- **Teams** (`lib/team.js`): species uniform over formes; one anchor move uniform over the species' legal moves, then three
  more; ability uniform; 4% no item, about 40% an item made for the species or its moves when there is one, otherwise
  uniform. In gen 7, a quarter of the species with a signature Z-Move are built around it. Levels are 100 (three in four), 50 or random. EVs, IVs, natures, gender, shininess, happiness, Tera type,
  Dynamax level and Gigantamax are random.
- **Players** (`lib/play.js`): moves and targets are uniform, allies are targeted about one time in eight, and `RATES` holds
  how often a side switches and uses each mechanic. A third of the games name moves by id instead of by slot.
- Showdown's own crashes are counted and saved apart, never dropped. A batch with tool errors is not a score.

## Comparison

`lib/compare.js` compares the log, each side's requests, the errors and the end record as text. The value in `|t:|` is the
only thing normalized. The end record's `inputLog` is left out: it repeats the writes. How lines are split into messages
is not compared. An engine has 20 seconds for each write and 180 for a game.

`fight` test choices (`testfight`), `undo`, forfeits and timers are never sent, so they are not covered.
