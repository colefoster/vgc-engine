# Per-step speed after 0.7.0: profile, recovery, guard (2026-12-02)

0.7.0's parity rounds made the default build about 41% slower per step than
`36e9c43e` (0.6.x), and nobody measured speed while they landed. This note
records where the time went, what was recovered without changing any output,
what is left, and the CI guard that now catches this kind of drift.

## Results

`perf_bench --battles 5000`, unraid (i5-12600K), pinned to one P-core
(`taskset -c 4`; cores 12-15 are E-cores), 7 alternating runs, median.
Instructions per step are cachegrind counts for `perf_bench --battles 1000`,
which are deterministic.

| build | ns/step | vs `36e9c43e` | instructions/step | `PS_RNG=1` ns/step |
|---|---:|---:|---:|---:|
| `36e9c43e` (0.6.x) | 4,212 | | 40,539 | 12,886 |
| `main` (0.7.0, `12b51396`) | 5,824 | +38% | 56,728 | 20,180 |
| PR #2 (`85250620`) | 4,790 | +14% | 45,265 | 18,757 |
| derived-state caches (PR #7) | see second pass | | 40,566 | |

So PR #2 took 18% less time per step than `main` but was still 14% short
of `36e9c43e`; see "What is left" and "Second pass" below. The `PS_RNG=1`
build (`--features ps-rng`, Showdown's PRNG and draw order) gains 7%; it is
only used for conformance.

The default build's output is unchanged: `step_digest` (below) gives the same
digest as `main` for 3,000 battles in each of its workloads, and the `ps-rng`
build still replays the stored Showdown batches byte-identically (gates below).

## Where the time went

`perf record` and cachegrind on `36e9c43e` and `main` (default build, no
`ps-rng`, protocol log off):

- **None of it is Showdown draw-order work.** `Rng::is_ps()` is a constant
  `false` without the feature, and every `ps_events.rs` handler sort, tie
  shuffle and Speed cache sits behind it or behind `cfg(feature = "ps-rng")`.
  So the brief's tier 2 (let the default build's draw order diverge) has
  nothing to remove; it was not needed.
- **It is mechanics bookkeeping, spread thin.** Instructions per step went
  from 40.5k to 56.7k (+40%, against +39% in ns/step) and simulated branch
  mispredicts from 746 to 1,047 per step. No single function accounts for
  more than about a seventh of it. The largest pieces:
  - Speed sorts for PS's handler order: every `eachEvent('Update')`
    (`update_hp_berries`, 9 call sites) and every residual family
    (`res_order` / `res_group`, about 20 per end of turn) sorted the actives
    with four `effective_speed` calls each, even when no handler had work.
  - Full-team scans in per-action and per-residual hooks:
    `Side::is_defeated` (asked after nearly every residual handler),
    `faint_forme_cleanup`'s walk for a fainted Terastallized mon, both
    branching on `fainted` for each member and mispredicting.
  - Small helpers split out of the old giant functions (the
    `resolve_move_with_pending` split, the end-of-turn phases, the
    per-action hooks) that LLVM no longer inlines into their very large
    callers, so each call pays a prologue and epilogue.
  - New mechanics that run on every hit or turn: DamagingHit handler
    classes (`dh_run_classes` / `dh_flush`), Neutralizing Gas checks on
    faint and switch-in, per-turn resets in `turn_prologue`, after-move
    hooks.

## What changed (output-neutral)

Each commit's message has its measurement. In order:

| commit | change | effect |
|---|---|---|
| step_digest | identity harness (below) | |
| Update / Future Sight / Wish | skip the Speed sort when no active can act | -320 ns/step |
| residual groups | `res_group_few`: no sort when at most one handler can act | -230 ns/step |
| `ko_boost_triggers` | ability ids instead of slug compares | noise |
| `Side::is_defeated` + faint Tera walk | check actives first; gate the walk | -160 ns/step |
| `mega_base_species` | compile-time Mega-forme bitmask before the scan | -35 ns/step |
| `legal_choices_into` | one Imprison check per call, not per move | -1.2% instructions |
| per-turn volatiles, `update_idle` | presence-mask gates; one ability read | -0.7% instructions |
| hazards, Attract/Syrup Bomb, Neutralizing Gas | early returns / one scan | -1.6% instructions |
| `after_secondary_sort` | Speed only for targets with a handler | -0.2% instructions |
| `update_idle`, faint Tera check | union masks; predictable `any` | -0.7% instructions |
| per-action hooks | `inline(always)` early-out, `#[inline(never)]` body | -0.9% instructions |
| tiny accessors | `#[inline(always)]` on `VolatileSet` / `Pokemon` / `Side` getters | -1.8% instructions |

Tried and dropped (no measurable change): fat LTO, restructuring
`imprisoned`, and replacing the `mem::replace(&mut self.rng, ..)` / restore
pattern to skip `Rng`'s drop glue.

## What is left

The branch is about 580 ns (14%) per step slower than `36e9c43e`
(instructions/step +11.7%). What remains is mechanics the parity rounds added and every build
needs (self-play on wrong mechanics is useless): the larger move-resolution
path (`resolve_move_inner` and its helpers, about +1.1k instructions/step),
DamagingHit handler classes (about +0.9k), the extra per-turn resets and
action bookkeeping in `turn_prologue`, and more handlers per hit. Getting
that back needs structural work rather than early-outs, for example caching
per-mon derived state (effective ability, item, Speed) with invalidation at
the mutation sites, or grouping per-turn fields so the reset is one store.
Each of those touches dozens of mutation sites and wants its own PR.

## How output identity was checked

`crates/vgc-engine-golden/examples/step_digest.rs` plays seeded battles and
prints one digest per battle of the serialized `Battle` and the `StepResult`
after every `step()`, plus the protocol log for logged games. Workloads:
`perf_bench`'s teams, random legal Reg M-B teams in doubles and singles,
full-dex random teams, and logged doubles. Every commit above was checked
against `main` with 3,000 battles per workload (12,750 battles):

```sh
cargo run --release -p vgc-engine-golden --example step_digest -- --battles 3000 > head.txt
# same on main, then: diff main.txt head.txt
```

The `ps-rng` gates on the final commit (unraid `vgc-parity`):

| gate | result |
|---|---|
| `regress r10a` (15,000 stored games) | 15,000 identical, BROKEN 0 |
| `regress r9a` (15,000) | 15,000 identical, BROKEN 0 |
| `regress r11a` (15,000) | 14,959 identical (unchanged), BROKEN 0, MOVED 0 |
| `regress r8s`, `r7s` (3,000 each) | 3,000 / 3,000 identical |
| Tera batches `tera1`, `tera2` | 3,000 / 3,000 each |
| `ps_suite` (1,200 scenarios), `save_load` | pass |
| build without `ps-rng` (`nofeat`) | builds |
| real replays (`acc psrng F`) | 1,300 / 1,300, BROKEN 0 |
| `cargo test --workspace --exclude vgc-engine-py` | pass |

## Second pass: derived-state caches (2026-12-02)

PR #7 follows the suggestion above: cache each mon's effective ability and
item, invalidated where they change, plus a few smaller cuts. Output is
unchanged.

| build | ns/step | vs `36e9c43e` | instructions/step | simulated L1i misses/step | `PS_RNG=1` ns/step |
|---|---:|---:|---:|---:|---:|
| `36e9c43e` (0.6.x) | 4,120 | | 40,539 | 2,598 | 12,898 |
| `main` (`85250620`, PR #2) | 4,758 | +15% | 45,265 | 3,376 | 18,734 |
| PR #7 (`839dfc27`) | 4,320 | +5% | 40,566 | 2,960 | 18,201 |

ns/step: `perf_bench --battles 5000` pinned to P-core 4 (sibling idle),
median of 7 alternating runs per pair, two pairs per build averaged. The box
was shared with other jobs (load average about 7); a later three-way run under
heavier load was about 2x slower for every build but kept the ratios (+4% and
+14% against `36e9c43e`). Instructions are cachegrind counts for
`perf_bench --battles 1000`; L1i misses are cachegrind's simulation of a
32 KB 8-way L1i for `--battles 500`. Both are deterministic.

So PR #7 takes 9% less time per step than `main` and is about 5% above
`36e9c43e`. Instructions per step are back to 0.6.x; what remains is
instruction-cache misses (+14%, see below) and branch mispredicts.

| commit | change | instructions/step |
|---|---|---:|
| DamagingHit dispatch | skip `on_damaging_hit_parts` (and the PRNG lend) when neither the target's nor the attacker's ability has a DamagingHit handler | 45,265 -> 44,358 |
| `lend_rng` / `restore_rng` | forget the `Splitmix(0)` placeholder instead of calling `Rng`'s drop glue | -> 44,041 |
| effective ability cache | `Pokemon::eff_ability`, refreshed by `sync_ability()` after every write to `ability_id`, `ability_override`, `ability_suppressed`, `transform_base` | -> 41,427 |
| `is_alive`, foe-boost check | non-short-circuit `&`; compare the pending stage array with zero | -> 41,240 |
| Neutralizing Gas recompute | write the suppression flag (and refresh the cache) only when it changes | -> 41,138 |
| sound flag | test `MoveDef::is_sound` before the hand-kept sound-move slug list | -> 41,022 |
| effective item cache | `Pokemon::eff_item`, refreshed by `sync_item()` and `sync_ability()` (Klutz) | -> 40,865 |
| boxed oracle states | `Rng` shrinks from ~88 to 24 bytes, so each PRNG lend moves less | -> 40,566 |

The caches are `#[serde(skip)]`, so the wire format is unchanged.
`Pokemon`'s `Deserialize` wraps the derived one (`#[serde(remote = "Self")]`)
and recomputes them, so every load path gets correct values without calling
`rehydrate_caches` (which refreshes them too). Debug builds assert both caches
against the fields on every read, so the test suite catches a missed
`sync_ability` / `sync_item`; code outside the crate that writes those fields
must call them.

The sound-flag change keeps the old answers exactly: every move on the
`is_sound_move` list carries the dex flag in both move tables, which
`is_sound_move_def_matches_the_list` checks. The Champions table also flags
Dragon Cheer, which the list leaves out, so Dragon Cheer in Champions is still
treated as not a sound move for Substitute, Throat Spray and Punk Rock. That
may be a mechanics gap; it is out of scope here.

Checked at every commit with `step_digest` (12,750 battles, identical to
`main`), and on the final commit with the same gates as PR #2: r10a and r9a
15,000 / 15,000 identical, r11a 14,959 (unchanged, BROKEN 0, MOVED 0), r8s and
r7s 3,000 / 3,000, `tera1` and `tera2` 3,000 / 3,000, `ps_suite` and
`save_load` pass, the build without `ps-rng` builds, real replays
(`acc psrng F`) 1,300 / 1,300 with BROKEN 0, and
`cargo test --workspace --exclude vgc-engine-py` passes.

Tried and dropped: marking the rare-move blocks of `apply_self_effects` with a
`#[cold]` call to move them off the hot path (no change in simulated L1i
misses).

### What is left after the second pass

Simulated L1i misses per step: 0.6.x 2,598, PR #7 2,960, `main` 3,376. The
extra misses are spread over the large functions that gained mechanics
(`resolve_move_inner` +85, `resolve_end_of_turn` +69, `apply_self_effects`
+53, `turn_prologue` +44, `step_one` +42, `faint_forme_cleanup` +31): each
step now runs more distinct code, so it touches more cache lines, though not
more instructions. Closing that needs layout work (profile-guided
optimization in the build that ships, or splitting hot checks from cold
bodies across those functions) rather than fewer instructions.

## The CI guard

`.github/workflows/ci.yml` job `perf-guard` builds `perf_bench` at the head
and at the base commit (the PR base, or the previous `main` on a push), runs
both under cachegrind with fixed seeds, and fails if instructions per step
grow more than 5% (`tools/perf/ci_guard.sh`). It also prints simulated branch
mispredicts and a wall-clock A/B, for information only. The
`perf-regression-ok` label turns a failure into a warning, for a PR that adds
cost on purpose.

Why instructions rather than time: shared GitHub runners swing 10-20% in wall
time between runs, so a 5-10% time threshold would be flaky, while the
instruction count of a fixed-seed run is exact. On this engine it tracks
ns/step closely: the 0.7.0 regression was +40% instructions and +39% time.
It does miss pure cache or branch effects (the `is_defeated` and faint-walk
fix saved 160 ns/step for 0.3% of instructions), which is why the job prints
mispredicts and timing next to it.

To run it locally on two builds:

```sh
tools/perf/ci_guard.sh path/to/base/perf_bench path/to/head/perf_bench
```

## After 0.9.0

The 96 commits between `250c98d2` and 0.9.0 added 5.8% instructions per step, over the guard's 5% limit. Per-action passes had been added for rare mechanics and ran whether or not anything
needed them. "Skip per-action work that has nothing to do" makes each return early, and makes `Pokemon` a plain copy.

| build | instructions/step |
|---|---:|
| `250c98d2`, before the 96 commits | 40,210 |
| 0.9.0 | 42,541 |
| after that commit | 36,844 |
| after the rare cases of 2026-12-24 | @@FINAL@@ |

`perf_bench --battles 1000` under cachegrind, as in CI. That commit gives the same `step_digest` as 0.9.0 for all
4,050 seeded battles. The rare-case commits change results on purpose
([2026-12-24-rare-cases.md](../accuracy/2026-12-24-rare-cases.md)).

## Speed against Pokémon Showdown

Same machine, Showdown `16db150a` (`node tools/perf/ps_bench.js`,
`gen9randomdoublesbattle`, random player AI), engine from this branch.
`tools/perf/perf_matrix.sh 2000 30000 60 40`:

| measure | vgc-engine | Showdown | ratio |
|---|---:|---:|---:|
| one thread, fresh random teams per battle | 7,892 ns/step (PR #2); 7,083 (PR #7) | 2,386,057 ns/turn | **302x; 337x** |
| one thread, `perf_bench` fixed teams | 4,790 ns/step (PR #2); 4,320 (PR #7) | 2,200,000-2,250,000 ns/turn | about 460x; about 515x |
| 16 threads vs 16 processes, steps/turns per second | 1,075,911 | 1,461 | 560-740x |

The 16-core row varies with other load on the shared box: two runs gave 559x
and 736x.

The PR #7 engine figures are the `random` row of `perf_matrix --st-battles
2000` (mean ns/step, median of 3 runs pinned to P-core 4) and the
`perf_bench` median above, against the Showdown figures measured for PR #2.
Showdown was rerun alongside on the PR #7 day, but the box was busy with other
jobs and it came out 39% slower (3.31 ms/turn), which would overstate the
ratio. The 16-core row was not rerun.

The random-team row includes generating and checking two legal teams per
battle on the engine side, as Showdown's random format does. Showdown also
formats every protocol line and runs the random AI's request parsing; the
engine keeps no log. In June the same scripts gave about 450-1,000x; the
parity work since then (0.6.0 and 0.7.0) costs part of that.
