# State: Gen 9 and Champions rows

Branch `allgens/gen9`, Showdown `fffbaec2`. Updated 2026-12-24, 20:05 EST.

- **Tip**: the commit that holds this file. Engine code is `3ca9c851`: sixteen speed commits on top of the recorded games (`362b1948`).
- **Review**: not started for anything after `3885a96f`. Speed is now within the limit.

## Speed

Limit: +3% instructions per step against `f0101f1b` (CI fails at +5%). `perf_bench` on the Mac, retired instructions
(`/usr/bin/time -l`, 6,000 battles less 500, best of two), not valgrind.

| Commit | Instructions per step | Against main |
|---|---|---|
| `f0101f1b` main | 38,251 | - |
| `362b1948` before the speed work | 41,074 | +7.4% |
| `90ad15c1` | 39,701 | +3.8% |
| `3ca9c851` | 39,011 | **+2.0%** |

Each speed commit gives the same `step_digest --battles 1500` as the one before. `step()` allocations: 0 on
`3ca9c851`. All 2,272 recorded games pass on `3ca9c851`; they were not run on each speed commit in between.

## Misses in the last batch

2,000 uniform and 2,000 mechanics games per row, development seeds, on the Mac. 6 misses in 52,000.

| Row | Uniform | Mechanics |
|---|---|---|
| gen9doubles (from 18400) | 1 | 1 |
| regmb (15400) | 1 | 0 |
| regmd (20400) | 0 | 1 |
| champdraft (20400) | 2 | 0 |
| gen9singles (16400), champdou (17400), regmc, champ4v4draft, champ4v4uu (15400), champou, champuu, bssmc, bssmd (20400) | 0 | 0 |

At this size no row is shown to pass: that takes 20,000 games per part on unused seeds.

## Open misses

Their input logs are in [gen9-open-games.jsonl](gen9-open-games.jsonl). Causes are not worked out yet.

| Batch | Game | First difference |
|---|---|---|
| gen9doubles-dev-uniform-18400 | 19946 | Engine prints Anger Shell's boost after an endured hit that confused; Showdown does not at that point |
| gen9doubles-dev-mechanics-18400 | 20020 | Encored Baby-Doll Eyes: engine blocks it by Psychic Terrain, Showdown lowers Attack |
| regmb-dev-uniform-15400 | 16702 | Dragon Darts after a foe's Ally Switch: Showdown names the user as target, engine `null` and `[notarget]` |
| regmd-dev-mechanics-20400 | 20828 | Hypnosis into Protect: engine adds `[miss]` |
| champdraft-dev-uniform-20400 | 20491 | Sucker Punch damage: 0 against 3 HP left |
| champdraft-dev-uniform-20400 | 21074 | See the game |

## For anyone bisecting

`28068cb0` up to, not including, `421e0c61` does not build without the `ps-rng` feature. Build those with `--features ps-rng`.

## Checked on `3ca9c851`

Recorded games 2,272 of 2,272. Core library tests with and without `ps-rng`. `save_load` tests. Residual audit clean. Reload gate: no
game plays differently after a reload; it counts two games as failed that Showdown and the engine both refuse at the start
(one Pokemon in a doubles team), so there is nothing to reload.

## Not run on the current tip

- Solver tests, position test, Python wheel tests, `allgens.js tests`: not run since `3885a96f` or earlier.
- valgrind's instruction count: needs Linux; unraid is taken by the Gens 1-8 finals.

## Next

1. The six open misses, each fix with its game in the same commit.
2. `tools/protocol/ps-suite/scenarios.jsonl` (58 MB): store it compressed and drop games that catch nothing the others don't. Report
   the size and what the branch adds to the pack.
3. A game, or the reason none can exist, for `df1aef10`, `ee202b87`, `f7abebdb`, `21626a66` and `3120899a`.
4. The checks not run yet. The review can start now that speed is within the limit.
5. 20,000 games per part for every row.

From now on every commit is built both with and without `ps-rng`.
