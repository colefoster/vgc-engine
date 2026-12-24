# The all-generations check

Plays random legal games on the pinned Pokemon Showdown, replays each on the engine, and compares everything both wrote.
It keeps the seeds ledger (one locked file for all worktrees, copied to `docs/accuracy/seeds.jsonl`) and writes the scoreboard (`docs/accuracy/ALL-GENS.md`).

It needs Node 22 or later and the built Showdown checkout at the pin in `lib/ps.js`: `../ps-pin` next to this worktree, or
`PS_DIR`. The engine is reached only through `vgc sim`, so any program that speaks `simulate-battle` can be scored.

## Use

```sh
A="node tools/allgens/allgens.js"
$A build --where mac                       # or unraid; --src for another worktree
$A batch gen9singles --count 2000          # fresh dev seeds, 2,000 games for each part; plays, scores, updates the scoreboard
$A triage gen9singles-dev-uniform-0              # misses by first difference, biggest group first
$A show gen9singles-dev-uniform-0 512 --full     # one miss
$A replay gen9singles-dev-uniform-0 512 --engine <name>   # the same game on another build
$A coverage gen9singles-dev-uniform-0
$A selfcheck                               # prove the comparer
$A probe gen9singles --count 500 --want ability:trace,move:surf   # games that lean on something; never a score
$A probe gen7singles --count 500 && $A handlers gen7singles-probe-mechanics-0   # Showdown code that never ran
$A scenarios gate gen9singles              # run the recorded scenarios
$A scenario gen9singles ability:trace      # one scenario next to Showdown
$A clean                                   # shrink .cache/allgens; --all empties it
```

`batch` picks the newest engine for the machine unless `--engine` names one. `--where unraid` plays in a container.

`probe` is for finding bugs. It writes nothing to the ledger, so its games never become a score, and it is the only
command that takes `--want` (six team slots in ten hold a wanted mechanic, and its moves are picked nine times in ten)
or `--plain` (no shiny Pokemon or cosmetic formes). Look at its misses with `triage` and `show`, as for a batch.

`batch` and `probe` keep `.cache/allgens` under 300 MB. Saved misses of old batches go first, and `replay` makes any
game of a batch again.

Final batches (`--space final`) are for the Oracle PM. The tool refuses a seed range that was ever taken, an engine built
from uncommitted code or other dex data, and an uncommitted tool. The keys of a final's games hold a salt drawn when its
range is taken, so nobody can play them before. Its causes are not printed. Opening them with `triage`, `show` or `replay`
marks the batch `read`, and the row then needs new seeds.

`build` exports one commit with `git archive` into an empty folder and builds it in a target folder of its own, so an engine
is what its `engine.json` says. An engine is named after the last commit that changed what the build reads. Long jobs on
the Mac ask `harvest bot-check` and wait for `/tmp/sp_heavy.lock`.

## What counts as a pass

A row has two parts. Each needs 20,000 games on unread seeds with at most 12 misses, and the row needs both:

- **uniform:** species, ability, moves and item are each uniform over what is legal for the Pokemon, and each slot's choice
  is uniform over everything Showdown accepts: every move with every target and mechanic, and every switch. These games
  end by themselves (medians of 15 to 80 turns), so nothing is capped.
- **mechanics:** teams lean on items that go with the species, and players use each mechanic at a set rate (`RATES`).
  Uniform games rarely get to a Mega or a Z-Move, because the stone or crystal has to be on the right Pokemon.

It also needs a passing scenario for every legal move and ability, and all of it on one engine commit. Every game asked for
counts; one that crashed, timed out, was refused, or that the tool failed on is a miss.

## Rows

`rows.json` lists them. Gens 1 and 2 have no doubles format in Showdown. Triples, rotation, Let's Go, BDSP, Stadium and
other side mods are not rows. Reg M-B BSS is in the engine's format table, but Showdown has dropped it.

Every generation row has the rules of Showdown's Anything Goes: obtainable sets, Team Preview from gen 5, HP Percentage
Mod, Cancel Mod and Endless Battle Clause (and Desync Clause Mod in gen 1). Where a generation has no such format, custom
rules after `@@@` turn another one into it. Showdown logs them in a `|raw|` line, and the engine has to as well.
`formats.json` holds how each row's battle starts.

- Custom Game is not used. It is a debug format: it adds `|debug|` lines, shows exact HP and accepts illegal sets.
- Sleep, Freeze, Species, OHKO, Evasion and Dynamax clauses are off. OHKO and Evasion ban moves and items outright; the
  others keep legal situations from coming up. The Sleep and Freeze Clause Mods have scenarios instead (rows
  `clauses*`). Switch Priority Clause Mod has no battle code in Showdown, only its `|rule|` line.

Champions rows are the formats that the engine's `ps_formats.json` and the pinned Showdown both have. The notes in
`rows.json` say which are left out and why.

## Games

A game depends only on its key, `<row>|<space>|<part>|<number>` (a final's has its salt before the number), the pool and
this code.

- **Pool** (`lib/pool.js`): Showdown's validator decides every species with each move and ability, and every item. Moves that
  only an event Pokemon can have are kept with that event's fixed nature, IVs and so on.
- **Teams** (`lib/team.js`): species uniform over formes; one anchor move uniform over the species' legal moves, then three
  more; ability uniform. The item is uniform over all legal ones and none, or in the mechanics part an item made for the
  species or its moves about 40% of the time. There, a quarter of the gen 7 species with a signature Z-Move are built
  around it. One team in ten is smaller than six where the format allows it, and one set in ten has a nickname. Levels are
  100 (three in four), 50 or random. EVs, IVs, natures, gender, shininess, happiness, Tera type, Dynamax level and
  Gigantamax are random.
- **Players** (`lib/play.js`): as above. A third of the games name moves by id instead of by slot.
- A game that Showdown or the tool fails on counts as a miss; none is dropped.

## Comparison

`lib/compare.js` compares the whole message stream: every update, request, error and end record, in order, each after the
write it answers. The value in `|t:|` is the only thing normalized. The end record counts whole, with its `inputLog`,
where each simulator writes the choices back in its own words. An engine has 20 seconds for each write and 180 for a game.

`fight` test choices (`testfight`), `undo`, forfeits and timers are never sent, so they are not covered.

## Handler coverage

Probes and development batches record which of Showdown's effect handlers ran, by wrapping them in memory
(`lib/handlers.js`). A final is scored against an untouched Showdown, then played again with the recorder, and has to come
out the same. `handlers BATCH` lists those that never ran; `--called` lists those that ran with no effect that the
recorder could see. It reads the main battle state, so a change to something it doesn't read is missed. Empty handlers
are left out.

The scoreboard's coverage counts an ability or item once its code had an effect or the log named it. Being on the field is
not enough.

## Scenarios

`scenarios/<row>.jsonl.gz` has short battles recorded from Showdown, at least one for each legal move and ability that can
be used, plus more for the handlers those did not show. `scenarios mine` finds them: it plays small random games around
the target and keeps the shortest of the first three in which `handlers.js` saw it take effect. Each stores the teams,
the choices and a hash of Showdown's answer to every write.

`lib/gate.js` runs them on an engine without Showdown. It fails when a scenario changes from what
`docs/accuracy/scenarios.json` records, in either direction; `--update` records the new state. `docs/accuracy/SCENARIOS.md`
lists, for each row, what passes, what fails and what has no scenario. Rows with the same mod and game type share a file
(`scenariosFrom`). Mine again after moving the Showdown pin.
