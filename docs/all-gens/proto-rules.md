# Prototype A: a rules value in the existing engine, on Gen 4 singles

Start: 2026-12-24 11:29:39 EST. Format `gen4ubers`, the shared pool of 20 species, 50 moves and 15 items,
random EVs and natures, a random player that switches about 10% of the time. Batches are played by
`node tools/gens/batch.cjs FIRST GAMES OUT`: identical means the whole log, both players' requests,
the error lines and the end record.

| Time | Seeds | Games | Identical | What had changed |
|---|---|---|---|---|
| 11:38 | 1000000 | 60 | 0 (0%) | data tables, formats, damage formula |
| 11:42 | 1000000 | 60 | 0 (0%) | a turn driver of its own (`gen4_turn.rs`) |
| 11:45 | 1000000 | 100 | 0 (0%) | labels, sleep, freeze, confusion, Focus Punch, Sleep Clause |
| 11:48 | 1000000 | 100 | 0 (0%; 14 logs identical) | accuracy before TryHit, Encore, Taunt, Rest, Protect odds |
| 11:51 | 1000000 | 100 | 44 (44%) | requests, Custap, Focus Sash, Life Orb, Struggle, heal rounding |
| 11:53 | 1000000 | 100 | 61 (61%) | confusion damage, Struggle, U-turn KOs, Effect Spore |
| 11:54 | 1000000 | 100 | 91 (91%) | Gen 4 base stats kept after a switch, faint-replacement order |
| 11:55 | 1000000 | 100 | 97 (97%) | resist Berries, Pursuit skipping status checks, tied screens |
| 11:56 | 1001000 | 500 | **483 (96.6%)** | fresh seeds, same build: past the 95% stop line, so the fix loop ended here |

The 17 games that differed on the fresh batch, not fixed: Sturdy announced with the wrong line order (5),
faint order when entry hazards and another KO land together (3), Knock Off against Effect Spore and Cute
Charm (2: the item goes before the contact ability in Gen 4), a missing `|faint|` when Pursuit catches a
U-turn (1), Focus Punch at an empty slot (1), hidden draw-order differences (4), one other faint (1).

## Results (last code commit: "Gen 4 state is written only in Gen 4")

| measure | result | command |
|---|---|---|
| fresh development batch | 483/500 (96.6%), 0 crashes | `node tools/gens/batch.cjs 1001000 500 OUT` |
| unseen batch, played once, totals only | **479/500 (95.8%)**, 0 crashes | `node tools/gens/batch.cjs 9900000 500 OUT --blind` (at `bf4f007b`; the later commit left the development batch at 483/500) |
| **all of Gen 4, outside the shared pool** | **0/1000**, 381 kinds of first difference, median first at turn 2 | seeds 1200000+, 294 species, 483 moves, 123 abilities, 210 items |
| Gen 4 singles speed | 19,190 instructions/step, 1,936 ns/step, 0 allocations/step | `perf_bench --gen4` |
| current doubles, before / after | 38,525 / 39,457 instructions (+2.4%); 4,269 / 4,383 ns (+2.7%) | `perf_bench`, base `b7d9c679` |
| current singles, before / after | 17,565 / 18,020 instructions (+2.6%); 1,803 / 1,829 ns (+1.4%) | `perf_bench --format singles` |
| allocations in `step()`, current formats | 0 before and after | `perf_bench` |
| `step_digest --battles 1000` | same on all 6,750 battles, `684e99d950235bfb` | base and head |
| gen 9 Showdown-mode games, before / after | same logs: 2,000 singles and 2,000 doubles | `batch.cjs 1500000 2000 --format gen9ubers`, `gen9doublesubers` |

Instructions are cachegrind counts over 1,000 battles divided by steps, so they include setup and the driver. Times are
medians of 5 runs of 5,000 battles on one unraid P-core. All of these builds are without `ps-rng`; allocations with it on
were not measured.

The gen 9 games caught a regression the digest missed: a Fake Out line gated on "singles" and not on the old turn flow
(2 of 1,000 games). Fixed in `262770a0`. The `save_load` gate caught a second: Gen 4 state written in gen 9 games and lost
on reload. Fixed in the last code commit.

## Limits

- The 95% is for 20 species and 50 moves. It says little about the rest of Gen 4 (0 of 1,000).
- The generation and the Gen 4 state are not serialized: a saved Gen 4 battle reloads as gen 9. Kept that way so the
  digests of current formats stay comparable.
- Doubles in Gen 4 does not run: `gen4_turn.rs` is written for one active slot a side.
- No scenario tests were written for the Gen 4 mechanics, and commits bundle several mechanics.

## Judgment (opinion, except where a number is given)

- One generation used 2.4 of the 5 points of speed that current formats may lose. Seven more would need the checks hoisted
  out of the hot path or compiled per generation (option B).
- The turn flow did not fit behind a value. It became its own driver, `gen4_turn.rs`: queue, switch-ins, residual list.
- Sharing `battle.rs` hides gaps: what nobody has ported plays by gen 9 rules without an error. Gen 4 base stats and Sleep
  Clause were found that way, and most of the full-pool differences look the same.
- 88 separate hunks in `battle.rs` for a 50-move pool. Five PMs would edit the same functions.
