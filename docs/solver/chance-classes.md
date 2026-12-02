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

## Follow-ups

- The served compressed path still collapses unsegmented rolls to 3 lossy
  representatives. Half the generated 2v2 cells are exact under classes in
  at most 512 replays; using classes there when they fit would make those
  cells exact at similar cost.
- Thresholded percent sites (accuracy, secondaries) and `UniformRange` picks
  are still enumerated raw. Several 8-way range draws in the real set never
  change the state; an engine annotation like `RangeGate` would remove them.
- Multi-hit moves with ten hits remain over any reasonable cap.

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
```

Each census line has `old` (segments + tensor), `cur` (classes) and `ref`
(full cross product) with replays, states and whether each frontier equals
the reference.
