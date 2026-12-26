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
$A scenarios gate gen9                     # run the recorded scenarios
$A scenario gen9singles ability:trace      # one scenario next to Showdown
$A clean                                   # shrink .cache/allgens; unread misses stay, and those first read in the last two days.
                                           # --all empties it, and needs --unread when such misses are waiting
```

Without `--engine`, everything that plays on an engine takes the build of this checkout's own engine commit, and stops when
there is none or when `crates/` has uncommitted changes. It never takes another one, and prints the commit it plays. `--where unraid` plays in a container.

`probe` is for finding bugs. It writes nothing to the ledger, so its games never become a score, and it is the only
command that takes `--want` (six team slots in ten hold a wanted mechanic, and its moves are picked nine times in ten)
or `--plain` (no shiny Pokemon or cosmetic formes). Look at its misses with `triage` and `show`, as for a batch.

`batch` and `probe` keep `.cache/allgens` under 300 MB. Saved misses of old batches go first, and `replay` makes any
game of a batch again.

With `--where unraid` the games are played in a container there. Every run has its own name and folder, and removes them.

`build` exports one commit with `git archive` into an empty folder and builds it in a target folder of its own, so an engine
is what its `engine.json` says. An engine is named after the last commit that changed what the build reads. Long jobs on
the Mac ask `harvest bot-check` and wait for `/tmp/sp_heavy.lock`.

## What counts as a pass

A row has two parts, and each needs a final of its own: 20,000 games on unread seeds with at most 12 misses.

- **uniform:** species, ability, moves and item are each uniform over what is legal for the Pokemon, and each slot's choice
  is uniform over everything Showdown accepts: every move with every target and mechanic, and every switch. These games
  end by themselves (medians of 15 to 80 turns), so nothing is capped.
- **mechanics:** teams lean on items that go with the species, and players use each mechanic at a set rate (`RATES`).
  Uniform games rarely get to a Mega or a Z-Move, because the stone or crystal has to be on the right Pokemon.

On the same engine commit the row also needs the full test suite (`tests`) and, for every legal move and ability, a passing
scenario in which it had its effect. The tool, the pool and Showdown's build have to be today's. Every game asked for
counts; one that crashed, timed out, was refused, or that the tool failed on is a miss. A later development batch below
the bar turns the row to `regressed`, if its engine includes the one that passed, until a clean one of 20,000 games.

### Finals

`lib/finals.js` has the rules. They are for the Oracle PM (`batch ROWS --space final --count 20000 --engine DIR`).

- There is one final for each row, part and engine commit. It can't be voided, and the scoreboard lists every one ever
  opened with its attempt number.
- After a final that failed, was read or never finished, the next needs a newer engine commit whose code differs
  (`lib/rust.js`: comments, tests and white space do not count), on which one of the games the last final missed now
  matches, and before it a development batch of 20,000 games on that engine with at most 12 misses.
- A final that broke or was cut off can be finished: `finish BATCH` plays the same games on the same engine.
- A final that passed can be played again on its engine once the tool, the pool or Showdown's build has changed. Then all
  finals on that engine have to pass.
- The engine has to come from a clean commit with the known dex data, and the tool has to be committed.
- The keys of its games hold a salt drawn when its range is taken, so nobody can play them before.
- Its causes and misses are sealed on disk. `triage`, `show` and `replay` open them and mark the batch `read`. They
  refuse a final that did not fail, unless `--give-up-final`.
- For that, scoring a final keeps up to 50 of its missed games, sealed, in `.git/allgens/finals/`, with their hashes in the
  ledger. `batch` replays them on the Mac, on the new engine and on the one that failed, which still has to miss the game
  as it did then: if it breaks down in another way, the game shows nothing. So it needs Mac builds of both commits. Timeouts and errors of the tool are played once more when the final is played,
  and are kept only if they miss again. If no kept game can be used any more, another final needs `reopen FINAL --why CAUSE --approved-by NAME`.
  The scoreboard shows it, with how many missed games were lost, altered, gone or never kept.
- A final that was cut off has to be finished before there is another, also when it was read.
- A bad development batch counts against a row that passed until a full clean one follows it, on an engine that has the bad
  one's changes. Voiding it does not help; the scoreboard lists it with the reason. For a branch that was given up there is
  `dismiss BATCH --why TEXT --approved-by NAME`, which is
  refused or ends while main or the row's newest engine has those changes, or once any engine with them is used again.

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

Every score, a probe's too, is against an untouched Showdown. The games are then played again with the handler recorder on,
only for coverage; `unrepeated.json` has the numbers of those that the recorder changed, if any.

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

`scenarios/<set>.jsonl.br` has short battles recorded from Showdown, at least one for each legal move and ability that can
be used, plus more for the handlers those did not show. Rows of one game type on one mod share a set (`scenarioSets` in
`rows.json`); singles and doubles never do. `scenarios mine` plays small random games around the target and
keeps the shortest of the first three in which `handlers.js` saw it take effect. Each scenario has the teams, the choices
and a hash of Showdown's answer to every write. How good it is (`p`):

- 3: the move worked and its own code had an effect, or the ability's code did
- 2: the move worked, but its own code had no effect that could be seen
- 1: the move was only seen to fail, or the ability was there and nothing came of it. This counts only for a name that
  `listed.json` has for the row.

`listed.json` has the names with no effect to show in a row: abilities that do nothing in battle (Run Away), and moves and
abilities for allies in a singles row. Each has its reason, and `lib/listed.js` proves it from Showdown's code: no handler,
no flag and no other code that names it, or the very line that makes it fail. The self-check runs that proof. The
scoreboard counts these names apart. `lib/scripted.js` has the few scenarios that random games can't get to.

Reading the code was not enough, so each name is also played against a blank stand-in (`lib/twin.js`): the same game twice,
3,000 with the name in play, and for an ability 3,000 more that tie on purpose. `allgens.js listed` plays them and keeps the
counts in `docs/accuracy/stand-ins.json`. A name counts on the scoreboard only while none of its games differs and they were
made with today's `twin.js` and entry. One that differs comes off the list; `scenarios mine SET --twins` records a game for it.

`impossible.json` has the abilities that a row allows by name and that no legal team can ever have in play. A row counts
an ability when a forme that only exists in battle has it and Showdown allows the forme. In the Champions mod nothing can
Terastallize, so Ogerpon's Tera formes (Embody Aspect) and Terapagos-Stellar (Teraform Zero) never come about. Such a name
needs no scenario, as long as `lib/impossible.js` proves it on the pinned Showdown. It does so whenever the scoreboard is
written: the validator is asked about every species and forme, every place in the code that gives a Pokemon an ability or a
forme has to be on the list with a reason, and 300 aimed games per row are watched. Its head says what that does not cover.
`allgens.js impossible champnd terashell` asks about any other name. Ogerpon-Hearthflame is banned from Champions National
Dex, so only the Draft row names its Embody Aspect.

In doubles, a move or ability that can touch an ally has to be seen doing it (`y`): a spread move hits its whole range, an
ally ability acts on the partner, a redirection turns a move away. `SCENARIOS.md` names those never seen to, mostly ones
whose code only mentions allies to leave them out.

`lib/gate.js` runs them on an engine without Showdown:

```sh
node tools/allgens/lib/gate.js --engine <vgc> --sets gen4 --match move:surf
```

It fails when a scenario changes from the newest record in `docs/accuracy/scenarios.json`, in either direction. `--update`
records the new state with the hash of the scenario file and the engine commit, taken from the `engine.json` next to the
binary; a record for another file counts for nothing. Each set has one record for each engine, and other engines' records
stay: a row counts on the record of its finals' engine, and is `regressed` when a scenario it needs fails on an engine
that has all of that one, until a clean engine that has all of the failing one passes, or fails in the newest record. A
failing record from an abandoned branch is removed by a commit that says why.
`--engine showdown` checks the recordings themselves. `docs/accuracy/SCENARIOS.md` lists, for each row, what passes, what
fails and what has no scenario. Mine again after moving the Showdown pin.

## Where random games are blind

`docs/accuracy/blind/<row>.txt` lists the lines of Showdown that no batch and no scenario of the row ever ran. The counts
come from V8's block coverage of Showdown's build (`lib/lines.js`), so half a condition that never held is on the list too.
Only code that the row's battles use is listed: the handlers of its legal moves, abilities and items, its conditions and
rules, and the simulator as its mod left it. Code behind a check for another generation is left out.

The order is by how likely the place can be reached: first what other rows of the same generation and game type did
run, then moves, abilities, items and conditions, then the simulator's own code that ran in other generations (often for
things this one does not have), then what nobody ran. Within each, the
places whose function ran most often come first. Being on the list means not reached so far. It does not mean that a place
can't be reached, however many games were aimed at it.

Scored batches add to the counts by themselves, in `.git/allgens/lines/`, which every worktree shares. A probe does not.
More games, on Showdown alone, and recorded ones:

```sh
$A lines gen2singles --count 5000 --scenarios --gate crates/vgc-engine-event/tests/gate/scripted.txt
$A lines gen2singles                       # only writes the list again
```
