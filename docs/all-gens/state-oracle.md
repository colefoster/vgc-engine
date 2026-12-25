# Oracle: state and how to go on

Updated 2026-12-25 01:15. The ledger, `/Users/cole/Dev/vgc-engine/.git/allgens/seeds.jsonl`, is always right about scores; this note may be older.

## Finals

- **Gens 1-8:** all 14 rows passed on engine `8a333eb6`, 3 misses in 560,000 games. A recheck on `3fe8aaac` (2,000 new uniform and 2,000 mechanics games a row, development batches) had 56,000 of 56,000 identical, and the scenario gate passes.
- **National Dex:** both rows are within the limit on engine `3fe8aaac`, 1 miss in 80,000 games. They stay "no" until Cole has decided on Embody Aspect (4 names) and Teraform Zero.
- **Gen 9 and Champions:** no final yet. The coordinator names the engine commit when it is frozen. It should be a commit that has the reviewed tools too, so main once both are merged. 13 rows: gen9singles, gen9doubles and 11 Champions rows. The scoreboard has 29 rows in all.
  - `bash /Users/cole/Dev/vgc-engine/.git/allgens/gen9-prepare.sh COMMIT` makes the detached worktree `allgens-gen9-run` and does everything there, with that commit's own tools: both builds, `tests`, the scenario gate with `--update`, the generator check on the same 1,000 games a row and part, and a development batch. It opens no final. It stops at a failure and goes on from there when started again. `RECHECK=1` adds the 16 finished rows, the generator check included (a difference there blocks no final, but tell the coordinator at once); it is remembered, and is on by itself when any engine file differs from `3fe8aaac`. COMMIT is the tip of the checkout; both scripts read the engine commit from it (`engineCommit` in `lib/build.js`), print it, and want the builds, `tests`, gate, generator check, development batches and finals to be of that one.
  - On the coordinator's go: `gen9-finals.sh COMMIT` in the same folder, three rows at a time. How to start it is in its head. It reads the results itself and opens nothing unless, for exactly this engine commit, all three builds are clean, `tests` passed, every scenario of the five sets passes (extra ones too), and no development batch has a crash, refusal, timeout, tool error or more than 2 misses in 2,000. A bad batch counts even when a good one follows or it is voided. Differences in the generator are listed and block nothing. `CHECK=1` only says what it finds.
  - Logs, claims and the STOP file are in `gen9-finals/<engine commit>/`, those of the preparation in a folder per tip under it; each claim holds tip and engine commit. At the end it names every row it skipped or did not open.
  - After the finals, copy their folders in `allgens-gen9-run/.cache/allgens/batches/` to `.git/allgens/finals-results/`; until then the cache keeps them. Then copy `docs/accuracy/never/` of the 13 rows and `docs/accuracy/scenarios.json` from `allgens-gen9-run` to allgens/oracle, rewrite the scoreboard, and commit.
- Finals are only played on the coordinator's go, from a worktree of their own that nobody touches. The per-game results of the finals so far, sealed, are in `.git/allgens/finals-results/`; the worktrees they were played from are removed, and `refs/allgens/natdex-run` keeps the National Dex one's commit. If one dies, `finish` the open batch from the same worktree; it plays the same games again and opens nothing new.

`toolVersion` has to stay `a2153132afbb`, or passed finals stop counting. It covers batch, compare, engine, play, pool, ps, rng, rows, seal, team and worker `.js`.

## Checks beside the scores

- **Listed names:** 229 runs, 689,442 games against a stand-in, none different (`docs/accuracy/stand-ins.json`). A change to `lib/twin.js`, a file it requires, `paths`, `isConstant`, `isEmpty` or `isHandler`, the row or the entry takes names off the scoreboard until `node tools/allgens/allgens.js listed --jobs 5` ran again. It takes bot-check and the lock itself; with other jobs on the Mac it needed an hour.
- **Coverage passes that did not repeat:** 6 games in 640,000, all by one fault of the handler recorder, which made a flung berry count as eaten. Fixed in `cf80b624`. It never touched a score. Probes and development batches are now scored without the recorder too, and recorded scenarios are replayed without it.
- **Random generator:** `seeds ROWS --engine DIR` compares the generator's state after every input, on games of its own. `seeds --build` makes the program for it, from `tools/allgens/seeds`; nothing under `crates/` changes. The older core (Gen 9 and most Champions rows) cannot tell its state at team preview and at a switch request within a turn, because it plays the turn again from its start. Those inputs are counted, not compared.
  Result on `3fe8aaac`, 1,000 games a row and part:
  - Event core (Gens 1-8 and both National Dex rows): 32,000 games, no difference after any input.
  - Older core (13 rows): 334 of 26,000 games differ. In 322 it is only for a while, as far as looked at because it makes the draws for `DisableMove` ties before the next turn instead of at the end of the turn (`battle.rs`, `ps_disable_move_ties`). In 12 it lasts to the end; 9 of those also differ in the log. The other 3 have an identical log and one draw too many in the last turn, after the knockout that wins: champ4v4draft mechanics 899, champou uniform 370, regmc mechanics 491. Show one with `seeds ROW --from N --count 1`. Full lists of new runs are kept in `.git/allgens/generator/<engine>/`.

## Next

1. The preparation and finals of Gen 9 and Champions, as above, once the engine is frozen. Every scenario has to pass first: `rare` is done for the 13 rows (497 new scenarios), and on `c4cee449` two still fail: gen9singles `line:data/conditions.ts:305:6` and champ4v4draft `line:sim/side.ts:468:27`.
