# State of the core work

Written 2026-12-24, for whoever picks this up. Check a hash with `git log` before you rely on it.

## Branches

| Branch | Engine commit | State |
|---|---|---|
| `allgens/freeze` | `8a333eb6` | Gens 1-8, frozen for the finals. After it only scenario files, `listed.json` and docs |
| `allgens/natdex` | `3fe8aaac` | Champions National Dex on the same core, frozen for its finals. It contains `8a333eb6` |

The engine commit is the last one that touches `crates/`, `data/` or a Cargo file, tests included: a new test game moves it.
The finals of Gens 1-8 run from the detached worktree `allgens-freeze-run`. Change nothing there while they do.

## Results

- `8a333eb6`: `allgens.js tests` passes whole, with Python 3.9 and 3.13; 28,000 of 28,000 development games; `step_digest` and
  instructions per step the same as on `f0101f1b`. An independent review found nothing to fix.
- `3fe8aaac`: engine source is that of `87fdd001`, which a review found fit for its finals. Mechanics games: 9,998 of 10,000 on
  the older `cd4aaa1e`; both misses (Eelevate) are fixed and replayed. **The 10,000 uniform games were never played**, and
  `allgens.js tests` has not run on it.

## To do

1. National Dex on unraid, once the finals of Gens 1-8 are over: `allgens.js build --where unraid`, `tests`, then games or finals.
2. `embodyaspect*` and `teraformzero` have no scenario in the National Dex rows. They need entries in `listed.json` with a proof.
3. The merge into main (below).
4. Clean-up: `target` in both worktrees, and the worktree `allgens-freeze-run` when the finals are over.

## Follow-ups from the review of `allgens/calc-hp` (d9f1cc59), for the next version

- `battle.rs:25657`: `force_switch_auto` takes the mon that the partner's queued switch names. Skip queued targets.
- `calc.rs:1223`: Knock Off's later uses keep the removed item.
- `choice_check.rs:122`: default mode accepts `[pass, switch x]` with a living partner, and a replacement plus a free switch of the
  living partner. Showdown refuses both.
- `tools/perf/ci_guard.sh:34`: use `--legal-pairs` once base and head both have it.

## Good to know

- `allgens.js build`, big probes and batches take the Mac's heavy lock themselves. Putting `lockf` in front of them deadlocks.
- `allgens.js scenarios gate` takes a Mac engine only. For the Linux build run `lib/gate.js` in a container.
- Branches of the engine that no recorded game takes: build with `-C instrument-coverage`, run the gate test and the scenarios, and
  read the regions with count 0 (`llvm-cov export` of Homebrew's `llvm@23`; Apple's is too old for the profile format).
- Still without a game in National Dex: what needs a partner or Terastallization, Zygardite being taken, Salt Cure's end line, and
  Disable on Gigaton Hammer or Blood Moon.

## The merge into main, tried on 2026-12-24 and thrown away

`allgens/freeze` (b7215ee6), then `allgens/natdex` (37d02c28), then `allgens/rare` (fdd1ab3b), on main at f0101f1b. Then
`allgens/gen9` (d56df8a3) on top. Both states built (`--workspace --exclude vgc-engine-py`, debug) and passed the event-core tests
(20) and the library tests of `vgc-engine-core` (1,378, and 1,379 with Gen 9). Nothing else was run on them.

Conflicts, all outside the engine:

- `docs/accuracy/SCENARIOS.md` (natdex) and `docs/accuracy/ALL-GENS.md` (rare, gen9) are generated. Take either side, then run
  `allgens.js scenarios report` and `allgens.js scoreboard`.
- `tools/allgens/allgens.js` (rare), one line: the memory of a probe on unraid. Keep the side of `allgens/freeze`, which gives 3 GB.

`scenarios.json` merges without a conflict, but its records name the engines of the branches: run all sets again on the merged engine.
Without Gen 9, engine source and data after the merge are exactly those of `allgens/natdex`.
