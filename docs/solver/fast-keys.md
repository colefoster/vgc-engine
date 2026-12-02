# Fast position keys (2026-12-02)

Per-replay overhead in the outcome-frontier enumerator: hashing, the keyed-oracle
table, cloning. Engine `step()` is untouched.

## Profile before

`perf record` of `endgame_anytime_bench` (ps-rng build), 14 real endgame
fixtures from mimikyu's `fixtures_real150.dedup.jsonl` (lines 1-5, 7-15),
lossless plain solves at depth 1, one pinned core on unraid. Self time by
category:

| category | before | after |
|---|---|---|
| engine `step()` | 61.3% | 86.0% |
| `canonical_hash` | 25.0% | 3.8% |
| keyed-oracle table (`HashMap<RngKey, VecDeque>`, SipHash) and dedup maps | 5.8% | 1.6% |
| malloc / free / memcpy | 3.2% | 3.7% |
| enumeration bookkeeping (`vgc_solver`) | 2.1% | 1.6% |
| `Battle::clone` | 1.2% | 1.4% |
| RNG | 1.1% | 1.4% |
| LP / double oracle / `legal_choices` | <0.1% | <0.1% |

The old `canonical_hash` streamed the serde projection into a folded-multiply
hasher: about three dependent 64x64 multiplies per field (name, tag, value),
so it was latency-bound. Cloning, LP and action enumeration were too small to
be worth touching.

## What changed

1. `Battle::canonical_hash` is a hand-written walk over the same projection:
   each Pokémon, side header and battle header is written into a fixed-layout
   byte block (a tag before each `Option`, the bench length before the bench,
   presence flags for empty active slots), and the blocks are absorbed by four
   independent folded-multiply lanes. No allocation (the bench sort is a stable
   insertion sort on the stack, the same order `sort_by_key` gave). About 5x
   cheaper per call. The serde version stays as
   `Battle::canonical_hash_reference`, the definition the fast key must match.
2. `KeyedTable`: the keyed-oracle table uses a fold-multiply hasher instead of
   SipHash, and the solver builds it pre-sized with
   `Rng::oracle_keyed_table` (also `chance.rs`). `Rng::oracle_keyed` keeps its
   `std` `HashMap` signature and converts.

## Correctness: same equivalence classes

The new key gives different values but must separate exactly the states the
old one separated.

- `fast_key_agrees_with_reference_on_every_serialized_leaf` (core unit test):
  serialize a state to JSON, change every leaf in turn (numbers ±1 and 0, bools,
  enum variants), and require that the fast key changes iff the reference key
  changes. Covers every serialized field of `Battle`, `Side`, `Pokemon` and the
  nested types, so a field added to one walk and not the other fails it.
  Mutation-checked: dropping `moves_used` from the fast walk, or hashing exact
  HP instead of the HP bucket, both fail.
- `fast_key_matches_reference_classes_on_random_play` (unit test) and
  `canonical_key_equiv` (golden example): every state of seeded random battles
  plus variants the projection merges or splits (reseeded RNG, rotated bench,
  HP -1, Substitute HP +1, stale `last_damage_taken`). Fast and reference keys
  must be in one-to-one correspondence. 4,500 fuzz battles (Reg M-B doubles and
  singles, full-dex doubles): 1,936,463 states, 240,111 classes, same partition.
- `key-audit` feature (core; `vgc-solver/key-audit` forwards it): every
  `canonical_hash` call also computes the reference and checks the one-to-one
  correspondence over every state hashed in the process. All 387 real fixtures,
  served config (`--compress 0.02,64 --node-budget 300 --max-depth 6`):
  8,020,750 calls, 213,233 classes, same partition.
- The existing `canonical_hash_*` tests (canonical_hash.rs, battle.rs,
  tests/gulp_missile.rs) pass unchanged.

Solver values. Untruncated solves give the same frontiers, node, cell, outcome,
replay and TT counts and the same top action; values match up to float
summation order (outcomes are summed in hash order): lossless depth 1 on the 14
profile fixtures, max |Δv| 2.2e-16, and 9 exact solves in the served run, max
|Δv| 2.2e-16. The old key was not reproducible at that level itself: field names
hashed by address, so two runs of the same main binary differed by 2.2e-16 on
2 of 14 fixtures; the new key is a pure function of the state and repeats
exactly.

Solves cut short by `node_budget` can differ (87 of 387 in the served run):
children are visited in hash order, so a different order leaf-evaluates
different nodes once the budget runs out. That already happened on main between
builds: the same main source built with `--features instrumentation` changes 24
of those 87 results, because the old key's values move with the binary layout.
With the new key a truncated solve is reproducible across builds and runs.

## Speed

unraid i5-12600K, one pinned P-core, box shared with other jobs; base and new
alternated twice. "main" is d1beb367 (with PR #7's derived-state caches, which
made `step()` cheaper and so the key a larger share); the first column pair is
against the earlier main 85250620, where the profile above was taken.

| workload | 85250620 | + this | d1beb367 | + this |
|---|---|---|---|---|
| lossless depth-1 solves, 14 fixtures: instructions | 370.3e9 | 311.5e9 (-15.9%) | 333.0e9 | 274.1e9 (-17.7%) |
| same: wall | 45.2-46.3 s | 30.6-31.6 s (1.47x) | 31.6-31.8 s | 19.2-19.4 s (1.64x) |
| served config, 1,000 ms deadline, 65 fixtures x 2: replays/s | 54,370 | 81,897 (1.51x) | 76,422 | 131,805 (1.72x) |
| same: mean completed depth | 1.99 | 2.16 | 2.16 | 2.45 |
| same: positions with no completed iteration | 28 / 130 | 20 / 130 | 18 / 130 | 6 / 130 |

Engine: `step_digest` (3,000 battles per workload, 12,751 digests) identical to
main (both mains above); `ci_guard.sh` on `perf_bench`: -0.2% and +0.0% instructions per step. The keyed
oracle's table type changed, so the real-replay keyed accuracy run (`accuracy
keyed`, samples E and F, 2,600 replays) was compared with main: every record
identical.

## Left

- Engine `step()` is now ~86% of solver time; further per-replay gains are
  there (vgc-perf-2's derived-state caching), not in the solver.
- Remaining non-step overhead is ~14%: per-replay allocation (`Battle::clone`'s
  two team `Vec`s, one `VecDeque` per oracle key) and the bookkeeping loop. A
  field-wise `Battle::clone_from` into a scratch battle would save part of the
  3.7% malloc/free, at the cost of a hand-maintained clone of `Battle`.
- `enumerate_defender_group` and `enumerate_one_actor` return buckets in
  `HashMap` iteration order (std `RandomState`, random per process); with tied
  bucket probabilities the representative can differ run to run.

## Reproduce

```sh
# fixtures: mimikyu data/audits/endgame_fast_20261020/fixtures_real150.dedup.jsonl
cargo build --release -p vgc-solver --example endgame_anytime_bench --features vgc-engine-core/ps-rng
endgame_anytime_bench fx.jsonl --budget-ms 0 --mode plain --max-depth 1           # lossless, deterministic work
endgame_anytime_bench fx.jsonl --compress 0.02,64 --budget-ms 1000                # served, deadline
# audit every key against the reference during real solves
cargo build --release -p vgc-solver --example endgame_anytime_bench --features vgc-engine-core/ps-rng,key-audit
# fuzz equivalence
cargo run --release -p vgc-engine-golden --example canonical_key_equiv -- --battles 1500
```
