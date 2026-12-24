# All generations: handbook for PMs, workers and reviewers

Goal: match Pokemon Showdown in at least 99.9% of games in every generation, 1 to 9. The scoreboard is
`docs/accuracy/ALL-GENS.md`.

## A row passes when

1. 20,000 uniform random legal games on unused seeds, against the pinned Showdown, have at most 12 that differ anywhere in
   the full log. Crashes, timeouts, refused games and unsupported mechanics count as differing.
2. Games draw from every legal species, move, ability and item of the generation, with its own mechanics. Coverage is
   reported and what never came up is listed.
3. Every legal move and ability has at least one passing Showdown scenario.
4. The full test suite passes and no finished row has regressed.

Never shrink the pool, filter the log, special-case a seed or relax the comparison. A batch whose failures anyone has read
is a development batch: final scores need new seeds. If Showdown has a bug, match it and note it in the fix log.

## Rules

- Showdown pin: `fffbaec21d70695badea6bdf6b6c2d2747c56954`. Source and build, read-only:
  `/Users/cole/Dev/vgc-engine-worktrees/ps-pin` (`dist/sim` is built).
- Work only in your own worktree and branch. Never edit another worktree, the main checkout, mimikyu or bringfour. Never
  push, tag, release or spend money. Do not change the definition of a pass.
- One mechanic per commit; each commit compiles. Cite the Showdown file and line and the Bulbapedia link. No attribution
  lines. Stage only your own files.
- `step()` does not allocate on the heap. No `unsafe`.
- Current formats keep identical results and stay within 5% instructions per step.
  `step_digest` alone misses regressions: also run the `save_load` test and compare Gen 9 Showdown-mode games before and after.
- pkmn/engine is a read-only reference. Do not copy its code.
- Report failures, skipped checks and unverified claims plainly. Give the command behind every number.

## Machines

- Heavy builds and batches: `~/Dev/headquarters/bin/unraid-run` (read `--help`). Prefix names with `ag-`. Ask for the
  memory you need: 3 GB for game batches (they hold up to 1.8 GB, 2.1 GB with cache), 2 GB for scenarios, lines and test runs of built code, 4 GB for builds and full suites, always with `--wait 60`.
  Memory caps, not CPUs, are what makes others wait: run the slow vgc-solver tests as a job of their own at 2 GB.
  Use at most 4 CPUs a run, and at most one heavy job on the Mac. No containers outside it. Touch no container,
  folder or job you did not start. Remove your own with `--clean NAME --apply` when done.
- The dex JSON for `build.rs` is on unraid: `--mount /mnt/cache/share/vgc-parity/dex:/dex --env VGC_DEX_DIR=/dex/package/data`.
- On the Mac, light builds only (`cargo check`, one crate). Before anything heavy run
  `~/Dev/headquarters/operations/harvest/bin/harvest bot-check`, go on only if it exits 0, and wrap the job in
  `lockf /tmp/sp_heavy.lock`. The Mac has little free disk: keep your `target` small and delete it when you finish.

## Loop

Play a batch, group the mismatches by first difference, find the cause in Showdown's source, write a failing scenario, fix
it, rerun the affected tests, commit, repeat. Fix shared causes before single-generation ones, ranked by games recovered.
A reviewer who did not write the code checks each branch before the CTO merges it.
