# Chance outcomes by verified class (2026-12-02)

The lossless solver path now enumerates each damaging hit by **outcome class**
instead of by raw roll, and checks every class against the engine instead of
trusting a precomputed partition. Code: `crates/vgc-solver/src/classes.rs`.
Measurement tools: `examples/chance_census.rs` (per cell) and
`examples/chance_solve_ab.rs` (per solve).

## What was wrong before

The lossless enumerator replayed the cross product of every draw site, with
two collapses on top:

- **Engine damage segments** (`DamageSegments`): for a simple single-target
  hit the engine grouped the 16 rolls by the defender's post-hit HP bucket and
  the solver replayed one roll per group.
- **Mutual-focus tensor**: two hits on one defender, collapsed per defender.

The segments are computed from one HP snapshot at the draw site. Whenever the
defender's HP moves again before the turn ends (Leftovers, sand or burn chip,
its own Life Orb recoil, Grassy Terrain), two rolls of one segment can end the
turn in different buckets. The "lossless" frontier then drops states or puts
mass on the wrong one. The census found this on:

| set | cells compared with the full cross product | frontier differs |
|---|---|---|
| generated 2v2 (`solver_harness gen 30 --seed 7`, 16 cells each) | 232 | 20 (8.6%) |
| real positions (every 8th of the 1,082 SP + kcheck-mt endgames, 12 cells each) | 1,320 | 92 (7.0%) |

The worst cell was 0.29 away in L1 distance (0.14 of probability mass on the wrong states). On the
`exact_hp_matches_lossless_reference` fixture the fast path was 0.36 away from
the exact value; the test attributed that to HP bucketing, but it was this.

Everything else that blew a 2v2 cell up was never segmented at all: spread
moves into a focus target, multi-hit, Sash / Sturdy / Endure, Life Orb and
Friend Guard attackers, drain and Shell Bell. Those replayed 16 rolls per hit
(and 2 crits and 2 accuracy outcomes per hit), which is how a cell reached
10^5 to 10^11 replays while deduping to a handful of states.

## What the census measured first

Per site, "classes with others pinned" is the number of distinct end states
when only that site varies and every other site keeps its recorded value: the
most a per-site class split can save.

| site (real positions) | sites | log2 outcomes replayed | log2 classes with others pinned |
|---|---|---|---|
| unsegmented damage roll | 1,344 | 5,376 | 297 |
| segmented damage roll | 853 | 268 | 173 |
| crit | 2,182 | 2,182 | 844 |
| accuracy / secondary (thresholded percent) | 2,815 | 1,066 | 1,011 |
| `UniformRange(n)` (durations, picks) | 216 | 413 | 164 |
| speed tie | 58 | 58 | 8 |

Unsegmented rolls were 57% of the replayed product (in log terms) and almost all of it was
waste: an average unsegmented roll had 1.2 distinct outcomes, not 16.

## How the classed enumerator works

1. **Hit chains.** Each damage roll is grouped with the same hit's crit and
   accuracy draws (same turn, actor, target and move; k-th of each in draw
   order). The chain's values are ordered by damage dealt: miss, the 16
   non-crit rolls, the 16 crit rolls. Every other site (secondaries, ranges,
   ties) keeps its raw outcomes.
2. **Contexts.** Every combination of the other sites' outcomes is a
   context; chains are refined separately in each, so a cut one context needs
   (a KO threshold that exists only when a tie goes one way) does not
   multiply the others' grids. Replays are memoized across contexts.
3. **Boxes and corners.** In a context each chain starts as one interval. A
   box is one interval per chain; the enumerator replays every box's corners
   (each interval's two ends). A box whose corners all reach the same
   canonical state becomes one frontier entry carrying the box's whole
   probability. A box whose corners disagree has an edge (two corners that
   differ at one chain) with different states; that interval is bisected in
   the edge's context and cut where the state changes. Repeat until every box
   is uniform. Worst case is the full cross product.
4. **Representative.** Each state keeps the same `Battle` the full enumerator
   would (its highest-prior combo, first in odometer order on ties), so the
   frontier matches in states, probabilities and representatives.

**Why corners suffice.** Damage is monotone in the chain order, and what it
feeds within a turn is monotone in damage: HP after later chip, heals and
hits; KOs; threshold triggers (berries, Emergency Exit, Berserk, Substitute
breaking), which change a hashed field (item consumed, boost, active mon,
fainted) so a box straddling one has disagreeing corners; drain and Counter
amounts. Each hashed field is then monotone in each coordinate of a box, so
its extremes are at corners and equal corners mean a constant box. This is an
argument about the engine, not a proof; the census and the tests check it
frontier for frontier.

The engine's segments are no longer used by the lossless path. With
`set_ko_split_disabled(true)` (the full-cross-product reference and
`exact_hp`) or `classes::set_outcome_classes_disabled(true)` the old paths
run unchanged. The compressed / outcome-class / sampled serving modes are
unchanged (they keep their own documented approximations).

## Speed ties of three or more

A k-way tie draws k−1 Fisher-Yates steps with spans k, k−1, …, 2. Each step
recorded `Tiebreak { speeds_tied: true }` and expanded to two values, so a
3-way tie never produced all 3! orders (and weighted the ones it did wrong).
The engine now records a span ≥ 3 step as `DrawSpace::TieShuffle { span }`
(`Rng::tiebreak_shuffle_span`; same draw, so `step()` output is unchanged),
and the enumerators expand it to its `span` residues.
`tests/outcome_classes.rs::three_way_speed_tie_enumerates_every_order`
checks that the first mover of a 3-way tie is each actor with probability
1/3.

## Pass / fail gates

Several draws are read only as `range(n) == 0`: Protect's stall gate
(`range(3^k)`), full paralysis, the sleep and freeze thaws, Ally Switch's
repeat gate, Focus Band. They recorded `UniformRange(n)` and replayed all `n`
values; a second Protect in a row cost 3 replays, a third 9. They now draw
through `Rng::range_is_zero` and record `DrawSpace::RangeGate`, which the
enumerators expand to pass and fail.

The same variant fixes a probability bug. Fickle Beam's `chance_keyed(3, 10)`
recorded `UniformRange(10)` while its replay reads `v != 0` as a pass, so the
enumerator doubled the move's power 9 times in 10 instead of 3 in 10. It now
records `RangeGate { pass: 1, num: 3, den: 10 }`.

Both draw exactly as before for every RNG variant; only the recorded
`DrawSpace` changes. The conformance harness maps `RangeGate` misses as it
mapped `UniformRange`.

## Engine change: skip segment work on a pinned replay

`roll_initial_damage` computed the damage range and the segments (up to 34
damage calcs) for every `OracleKeyed` damage draw, though both only matter
when the table has no roll for the draw. With the roll pinned it now draws
directly (`Rng::keyed_damage_pinned`). Splitmix, PS and Recording are
untouched.

## Results

### Frontiers (census)

Every census cell is enumerated three ways: `legacy` (segments + tensor, the
path before this change), `classes`, and `full` (every raw outcome). Cap
140,000 replays per cell.

| | real positions | generated 2v2 |
|---|---|---|
| cells (positions) | 1,531 (131) | 468 (30) |
| compared with full | 1,320 | 232 |
| classes ≠ full (states or mass) | **0** | **0** |
| classes representative battle ≠ full | 0 | 0 |
| legacy ≠ full | 92 | 20 |
| replays where all three finish: full / legacy / classes | 14.0M / 5.80M / **158k** | 3.00M / 1.59M / **29.4k** |
| replays where legacy and classes finish: legacy / classes | 8.95M / 621k | 3.95M / 86.5k |
| time there: legacy / classes | 119 s / 10.0 s | 41.3 s / 1.07 s |
| per-cell replays p50 / p90, legacy | 33 / 8,257 | 577 / 40,961 |
| per-cell replays p50 / p90, classes | 14 / 940 | 102 / 14,485 |
| cells over the cap: legacy / classes | 135 / 31 | 182 / 97 |
| distinct states per cell p50 / p90 / max | 2 / 15 / 250 | 4 / 62 / 238 |

Bisection probes are 3-6% of the classed replays. The cells still over the
cap are multi-hit (Population Bomb: ten hits with an accuracy, crit and roll
each) and turns with many independent secondaries: every percent site still
replays both outcomes, and every context is refined on its own.

The engine change (pinned rolls skip the segment work) cut a fixed census
workload from 14.24G to 12.34G instructions (cachegrind, −13%).

### Solves

`chance_solve_ab`: exact depth-1 solves (`hp_ratio_leaf`, TT on, no
auto-lossy) of the 131 real positions, each mode under a 2M-replay budget.
colepc WSL, shared with other jobs.

| | classes | legacy | full |
|---|---|---|---|
| solves finished | **106** | 82 | 73 |
| replays, the 73 all three finish | **147k** | 8.46M | 22.3M |
| time, the same 73 | **1.8 s** | 106 s | 283 s |
| value vs full on those 73, max abs difference | 5e-13 | 0.0043 (3 positions differ) | — |

Where classes and legacy both finish (81 positions): 12.4M → 218k replays,
160 s → 2.8 s, median 26× faster per position. One position finishes under
legacy and not under classes (its classed cells cost about the full grid;
the legacy frontier there has 15 states where the full one has 17).

The two `budget_repro_2v2` fixtures (30 × 30 roots) finish depth 1 in no
mode within 20M replays; classes completed 1,141 nodes in that budget against
25 for legacy and full.

The `exact_hp_matches_lossless_reference` fixture (Garchomp vs Snorlax,
depth 2): the default path now equals the exact value; legacy was 0.36 off.

## Gates

- `step_digest`, 12,750 battles: identical to `main`.
- `cargo test --workspace --exclude vgc-engine-py`: pass.
  `collapse_soundness -- --ignored` (legacy path): 27/27.
- `ps_suite`, `save_load`: pass; the build without `ps-rng` builds.
- `accuracy keyed` E and F (OracleKeyed replay of 2,600 real battles):
  byte-identical to the stored `main` results. `accuracy psrng` F: identical
  but for one `battle.rs` line number inside a trace string.
- `regress r8s`, `r7s` (3,000 stored games each): 3,000 / 3,000 identical,
  BROKEN 0. The 15,000-game batches were not rerun: every engine change is
  behind a Recording / OracleKeyed check or returns early under `ps-rng`.
- `perf-guard`: pass.

## Served path (compressed), 2026-12-02

`enumerate_outcomes_compressed` (the `chance_compression` path that
`solve_endgame_anytime` and `solve_belief` serve with) now runs
`classes::enumerate_compressed` instead of the engine segments plus the
3-roll collapse.

**How.** The same hit chains, but boxes are processed heaviest first under
the compression caps, and split only where needed:

- A box's non-chain sites (secondaries, ties, gates, ranges) are split into
  single values without replaying anything.
- A box of chain intervals is replayed at its corners (Gray-code order, so the
  first disagreement names the chain). Agreeing corners: the box is one exact
  outcome.
- Disagreeing: split the box at that chain's cuts already found in this cell
  if any fall inside it (independent hits share thresholds), else bisect the
  interval in the corner's context and split at the new cuts. Bisection
  pivots on the engine's segment starts and the miss / crit boundaries, so a
  right guess costs two replays.
- Stop at `1 - mass_eps` verified mass; or past `max_combos` replays once
  verified plus witnessed mass (pending boxes that contain a replayed combo)
  reaches `MIN_MASS`; or at `4 × max_combos` (legacy: 8×).
- A leftover box that contains a replayed combo keeps its mass on that
  combo's state; the rest is dropped and the frontier renormalized.

**Error.** The reported dropped mass is everything not verified. The frontier
is within that mass of the full one in total variation, so a cell's payoff
moves by at most twice the reported mass (leaf values in [−1, 1]). The 3-roll
collapse is gone from this path, not bounded: it had no bound, and the
segments it trusted are not exact either. The legacy path stays behind
`classes::set_outcome_classes_disabled(true)` (and `set_ko_split_disabled`),
and the opt-in `outcome_classes` mode still uses it. In `safe_ko`, the
`(1 - dropped) × value` lower bound holds when the reported mass is 0; a
leftover box kept on a witness's state is an approximation, as the 3-roll
representatives were.

### Per cell (`examples/compress_census.rs`)

48 of the 387 real fixtures, 10 root cells each (480), served caps
(`0.02, 64`); "full" is the lossless cross product where it fits in 100k
replays (375 cells).

| | legacy | classes |
|---|---|---|
| replays (all 480 cells) | 38,430 | **27,701** (−28%) |
| time | 236 ms | **183 ms** |
| TV distance to full, mean / max | 0.035 / 0.87 | **0.0048 / 0.10** |
| cells where TV > reported dropped mass | **69 / 375** | 0 / 375 |
| mean reported dropped mass | 0.039 | 0.078 |

Legacy under-reports: in 69 cells its frontier is further from the truth than
the mass it reports, up to 0.87 TV. Classes spend more replays than legacy on
small cells (4-30 legacy replays: +25-50%), where legacy's error is largest
(mean TV 0.05-0.07 there vs 0.001 or less), and far fewer on large ones
(100+ legacy replays: −40%).

### Solves at the served setting

colepc WSL, lanes pinned with `taskset` (cpus 4, 8, 12, 16); before =
`374da8c8` (main), after = this branch, both built with
`--features vgc-engine-core/ps-rng`. Load 1.6 at the start, about 4 during.
The 387-fixture runs alternated (cpu 4: before then after; cpu 8: after then
before); the two rounds agree to 0.03 depth.

`replays/s` is not comparable across the two builds: the classed path's
`raw_combos` counts every replay (record pass and lazy passes included), the
legacy one only its last pass. Matrix cells per second measure the work.

| anytime 1 s, `--compress 0.02,64` | 387 fixtures, before | after | 600 endgames (hp), before | after |
|---|---|---|---|---|
| matrix cells / s | 13.2 k | 13.1 k | 19.5 k | 18.9 k |
| mean completed depth | 2.51 | 2.51 | 3.01 | 2.99 |
| no depth completed | 1 | 1 | 6 | 2 |
| exact to end of game | 26 | 26 | 49 | 50 |
| mean reported dropped mass per cell | 0.032 | 0.047 | 0.030 | 0.042 |
| top action differs, before vs after | 59 / 385 | | | |

Root value against the winner, 583 endgames with a value in all four runs
(LL of `(value + 1) / 2`, clipped at 1e-4, P1's view, as `value-net.md`):

| leaf | before | after | after − before (95% paired bootstrap) |
|---|---|---|---|
| `hp_ratio` | 0.4680 | 0.4668 | −0.0012 [−0.0061, +0.0035] |
| value net `vn_octnov_d2` | 0.4119 | 0.4123 | +0.0004 [−0.0047, +0.0054] |

Log loss against the winner does not move: at depth 2.5-3 the chance error
is small next to the leaf's.

**Value error against a lossless solve.** Fixed-depth solves (no deadline,
30 s cap) of the 65-fixture `fx65` subset, served compression vs lossless
classes (`--lossless`: no auto-lossy collapse), on the fixtures all three
finish:

| | depth 1 (50 fixtures) before | after | depth 2 (39) before | after |
|---|---|---|---|---|
| mean abs value error | 0.0061 | **0.0012** | 0.0116 | **0.0009** |
| max | 0.207 | 0.023 | 0.248 | 0.012 |
| fixtures with error > 0.01 | 4 | 1 | 6 | 1 |
| top action differs from lossless | 4 | 2 | 3 | 1 |
| replays | 320 k | 227 k | 2.98 M | 2.36 M |
| time | 2.5 s | 1.6 s | 18.3 s | 14.2 s |

The 26 positions both builds solved to the end of the game in the 1 s
anytime run: a lossless solve to the end finished on 24. After matches it
(max abs difference 0.0006); before is off by up to 0.25 (mean 0.013).

## Population Bomb: always 10 hits, and group corners (2026-12-03)

Cole: "assume pop bomb hits 10 times since often it will run an accuracy
increasing item" (Wide Lens or similar). Solver only; `step()` is unchanged.

**The assumption** (`classes::PopBombTen`, per thread). In a cell where
Population Bomb is used, every accuracy check after the first one hits, and a
Loaded Dice hit count (`10 - range(7)`) is 10. The first check, and each
hit's crit and roll, are enumerated as usual (outcome classes). Skill Link
and Loaded Dice need nothing else: the engine already skips their later
checks.

- `Served` (default): the served compressed path only. The lossless path
  stays exact.
- `Always`: also the lossless path (explicit opt-in). `Never`: nowhere.
- Reporting: on the served path the probability that a pinned draw would
  have gone the other way (`1 - q`, the total-variation bound) is added to
  the cell's reported dropped mass, so `chance_mass_dropped_max` shows it.
  Every assumed cell is counted in `SolverStats::pop_bomb_ten_cells` (also
  in the Python stats dict), on either path.

**Group corners** (all paths). The assumption alone does not make Population
Bomb cells cheap: ten hit chains meant 2^10 corners per box. All hits of one
move use on one target now form one corner group: more damage on any of them
moves every hashed field the same way (HP down, KO earlier, fewer hits taken
after a KO, more Rocky Helmet recoil…), so a box's extremes over the group
are at its all-low and all-high corners. A group costs 2 corners, not
2^hits. On a disagreement the group's chains are flipped one at a time to
find the one to bisect. This changes the lossless path too; the census below
re-checks it against the full cross product.

**Measured** (colepc WSL, single-thread lanes pinned with `taskset`, other
agents' jobs light). There are no live Population Bomb users in the real
position sets (`real387`, `bench_fx600`, `real_s8`), so the set is 176
generated positions with one (`solver_harness gen 300` for seeds 11-13,
plus `gen30`): `examples/pop_bomb_census.rs` per cell and
`endgame_anytime_bench` per solve. Before = main `34ead30b`.

| per cell (1,038 cells using Population Bomb, cap 200k replays) | exact | assumed |
|---|---|---|
| lossless: finished | 466 | 476 |
| of the 572 the exact path does not finish | | 18 finish |
| both finish (458): replays / time | 4.17 M / 26.9 s | 1.96 M / 12.7 s |
| both finish: distinct states | 5,613 | 4,563 |
| served `0.02, 64`: mean reported dropped mass | 0.578 | 0.557 (assumption included) |

| per solve | before (main) | after, assumption off | after, assumption on |
|---|---|---|---|
| lossless depth 1, 10 s cap, 60 positions: finished | 6 | 6 | 7 |
| time on the 6 all finish | 8.2 s | 2.5 s (group corners) | 1.0 s |
| served anytime 1 s, 176 positions: mean depth | 1.51 | | 1.60 |
| same: exact to end of game | 4 | | 5 |
| same: mean reported dropped mass | 0.36 | | 0.31 |

The two lossless paths with the assumption off give the same values as main
on every position both finish. Re-run of the lossless census with group
corners: 0 of 1,552 compared cells (1,320 real, 232 generated) differ from
the full cross product in states, masses or representatives.

**Verdict.** Where a Population Bomb cell finishes, the assumption halves
its cost, and group corners cut it about 3× more. Most Population Bomb cells
still do not finish: the target can faint mid-volley, the hit it faints on
is in the state (`times_attacked`), and the KO boundary is a sum over the
rolls of up to ten hits, which interval boxes resolve only by splitting
along it. The served path stays capped, as before.

## Follow-ups

- Small cells on the served path still cost 30-50% more replays than the
  legacy collapse did (+25-50%); the lossless path's per-context refinement does not
  yet use the served path's hint pivots or shared cuts.
- Thresholded percent sites (accuracy, secondaries) and `UniformRange` picks
  are still enumerated raw. Several 8-way range draws in the real set never
  change the state; an engine annotation like `RangeGate` would remove them.
- Multi-hit moves that can KO mid-volley remain expensive even with group
  corners: the KO boundary is a sum over ten rolls, which boxes approximate
  poorly. A partial-sum (convolution) treatment of one move's hits would fix
  it.

## Reproduce

On unraid or colepc WSL (not the Mac):

```
solver_harness gen 30 --seed 7 > gen30.jsonl
awk 'NR%8==1' real_positions.jsonl > real_s8.jsonl     # /mnt/cache/champions/solver-harden/out
chance_census gen30.jsonl --cells 16 --cap 140000 > census_gen.jsonl
chance_census real_s8.jsonl --cells 12 --cap 140000 > census_real.jsonl
chance_solve_ab budget_repro_2v2.jsonl --depth 1 --budget 20000000
chance_solve_ab real_s8.jsonl --depth 1 --budget 2000000
cargo test --release -p vgc-solver --test outcome_classes
# served path (build with --features vgc-engine-core/ps-rng)
compress_census real387.jsonl --cells 10 --cap 100000          # per cell, legacy vs classes
endgame_anytime_bench real387.jsonl --compress 0.02,64 --budget-ms 1000
endgame_anytime_bench bench_fx600.jsonl --compress 0.02,64 --budget-ms 1000 [--leaf vn_octnov_d2.vnet]
endgame_anytime_bench fx65.jsonl --mode exact --max-depth D --budget-ms 30000 [--compress 0.02,64 | --lossless]
```

Each census line has `old` (segments + tensor), `cur` (classes) and `ref`
(full cross product) with replays, states and whether each frontier equals
the reference.
