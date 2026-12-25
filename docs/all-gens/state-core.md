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

## Good to know

- `allgens.js build`, big probes and batches take the Mac's heavy lock themselves. Putting `lockf` in front of them deadlocks.
- `allgens.js scenarios gate` takes a Mac engine only. For the Linux build run `lib/gate.js` in a container.
- Branches of the engine that no recorded game takes: build with `-C instrument-coverage`, run the gate test and the scenarios, and
  read the regions with count 0 (`llvm-cov export` of Homebrew's `llvm@23`; Apple's is too old for the profile format).
- Still without a game in National Dex: what needs a partner or Terastallization, Zygardite being taken, Salt Cure's end line, and
  Disable on Gigaton Hammer or Blood Moon.
