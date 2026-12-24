# Prototype: a second core with Showdown's structure (option C)

2026-12-24, branch `allgens/proto-event`, Showdown `fffbaec2`. Started 11:29:39 EST.
Crate `crates/vgc-engine-event`; `vgc sim` picks it by format id (gens 4 and 5 are loaded). Prototype quality: see "Not ported".

## Result

The shared 20-species, 50-move, 15-item pool. A game counts only if the whole log, requests, errors and
result match; only `|t:|` times are blanked, and the end record is compared without its `inputLog`.

| Unseen batch, played once | Engine at | Identical |
|---|---|---|
| Gen 4 singles, 9900000-9900499 | 6a1bb3c0 | **489/500 (97.8%)** |
| Gen 4 singles, 9900500-9900999, comparison tool fixed, same engine | 6a1bb3c0 | 500/500 |
| Gen 4 singles, 9901000-9901499 | last engine commit, 2874b8c2 | 500/500 |
| Gen 4 doubles, 9911000-9911499 | 2874b8c2 | 500/500 |
| Gen 5 singles, 9910000-9910499 | 2874b8c2 | 500/500 |
| Gen 5 doubles, 9912000-9912499 | 2874b8c2 | 500/500 |

The first row is the score the task defined. The 11 misses were not read. All 18 misses of the development
batch before it were the comparison tool's: it split `vgc sim` output at blank lines, and a private hint has
an empty public half. I expect the 11 to be the same, but did not check them.

## Time against score

Development seeds; new seeds unless marked. `tools/event-core/fuzz.cjs --vgc target/debug/vgc --seed S --games N --jobs 8 --format F`

| Clock | Since start | Batch | Identical |
|---|---|---|---|
| 11:54:14 | 0:25 | first run, 12 games | 0 (panic: one id not lower-cased) |
| 11:54:21 | 0:25 | **first games to run**, 1000000, 24 | 24/24 |
| 11:54:44 | 0:25 | 1001000, 1,000 | **982 (98.2%), stop rule met** |
| 11:54:48 | 0:25 | control: Life Orb 1.3 to 1.29, 100 | 63 |
| 11:55:50 | 0:26 | 1001000 again, tool fixed | 1000/1000 |
| 11:56:48 | 0:27 | 1002000, 5,000 | 5000/5000 |
| 12:02:16 | 0:33 | Gen 4 doubles, no code change, 1020000, 1,000 | 1000/1000 |
| 12:06 | 0:36 | Gen 5 port begins | |
| 12:08:13 | 0:39 | Gen 5 singles, 1100000, 200 | 0 (Team Preview hides the item) |
| 12:08:22 | 0:39 | same seeds | 200/200 |
| 12:09:10 | 0:40 | Gen 5 singles, 1110000, 3,000 | 3000/3000 |
| 12:09:21 | 0:40 | Gen 5 doubles, 1120000, 1,000 | 260 (one handler left unported) |
| 12:09:41 | 0:40 | control: Gen 5 paralysis 1/4 to 1/5, 200 | 169 |
| 12:10:39 | 0:41 | Gen 5 doubles, 1140000, 2,000 | 2000/2000 |

There was no real fix loop: the port was written in one pass from Showdown's source, then ran.
That says the method works on common mechanics. It does not measure rare ones.

## Coverage

- All 50 moves ran in 400 Gen 4 games. Of the 176 handler hashes then registered, 12 never ran and this
  pool cannot reach them (Attract, Stall/Lagging Tail, thawing moves, recharge, Sunny Day, Hail's length,
  trapping, Freeze Clause). Not repeated for Gen 5.
- 100% on this pool is not 100% on a generation: it holds 184 of Gen 4's 947 handler functions.

## Speed, allocations, size

unraid i5-12600K, release build. Instructions: cachegrind. Event core: difference between 1,000 and 200
games, so loading the dex is excluded. Time: `taskset -c 4`, 5,000 games (3,000 for `PS_RNG`), median of 7, other jobs running.
A step is a full turn. Commands: `perf_bench --battles N --format F`, `bench --battles N --format F [--sodium]`.

| | Instructions a step | ns a step |
|---|---|---|
| Current engine, singles, own PRNG | 17,565 | 1,789 |
| Current engine, singles, Showdown's PRNG | 18,530 | 1,921 |
| Current engine, doubles, own PRNG | 38,525 | 4,332 |
| Current engine, doubles, Showdown's PRNG | 40,672 | 4,579 |
| **Event core, Gen 4 singles, Gen 5 LCG** | **49,702** | **4,058** |
| Event core, Gen 4 singles, Showdown's PRNG | 53,500 | 4,298 |
| Event core, Gen 5 singles, Showdown's PRNG | 51,120 | 4,149 |

- **Singles against singles on Showdown's PRNG: 2.9 times the instructions, 2.2 times the time.** The teams
  differ (`perf_bench` has two fixed Gen 9 teams), so this is a rough ratio. Event-core doubles speed was not measured.
- One 20-line change (a mask for each Pokemon) took 4%. Profile before it: finding handlers about a fifth, `run_event` 8%,
  memcpy 8% (states and the handler list), `refresh_mask` 4%.
- Allocations in `commit_choices`: 0 in 5,000 games. Choosing allocates only when a choice is refused, for its message.
- `size_of::<Battle>()`: 11,232 bytes.

## Current formats

`git diff b7d9c679 -- crates/vgc-engine-core` is one file: `ps_rng.rs`, +7/-1, a `pub` and an accessor.
- `cargo test --workspace --exclude vgc-engine-py` on unraid: 2007 passed, 0 failed, 32 ignored. It ran at 15bffb45, before the mask change and Gen 5, which
  touch only the new crate. `cargo test -p vgc-engine-event -p vgc-engine-cli` at the end passed too; the new crate has no tests of its own.
- `perf_bench --battles 1000` under cachegrind, base b7d9c679 against this branch: singles 1,042,575,856 and 1,042,568,221 instructions;
  doubles 743,006,007 and 743,001,092. No change.
- Not tested: the Python crate, and a replay of Gen 9 `vgc sim` games before and after.

## Lines (`wc -l`)

| Kind | Lines |
|---|---|
| Core (`src/*.rs` without `ids.rs`, and `gens/`) | 7,576 |
| Handlers (247 hashes) | 2,084 |
| Generated: `ids.rs` 3,658; `gen4.json` 1,587 (238 KB); `gen5.json` 1,943 (300 KB) | 7,188 |
| Tools and benchmark | 576 |

## Handlers left, by unique source hash

`gen-data.cjs --count`, `--sources`. Functions with the same source count once, so moving to a generation costs only what is new.

| Gen | All | Ported | Left | Not in any later gen |
|---|---|---|---|---|
| 9 | 1,592 | 183 | 1,409 | 1,592 |
| 8 | 1,423 | 184 | 1,239 | 19 |
| 7 | 1,258 | 184 | 1,074 | 32 |
| 6 | 1,152 | 190 | 962 | 30 |
| 5 | 1,072 | 198 | 874 | 48 |
| 4 | 947 | 184 | 763 | 164 |
| 3 | 781 | 138 | 643 | 79 |
| 2 | 598 | 86 | 512 | 91 |
| 1 | 483 | 62 | 421 | 62 |
| **All** | **2,117** | **247** | **1,870** | |

Not in the count: engine overrides in `data/mods/genN/scripts.ts` (gen 1 1,032 lines, gen 2 717, gen 3 502, gen 4 196; gens 5-8 3 or 4 each).

## Where the design helped

1. **Pursuit on a switch, Custap Berry, Focus Punch**: ordinary handlers and queue actions. No special case in the turn loop.
2. **Order and random draws**: Speed ties, residual order and shuffles come from one `speed_sort`. No draw was ever chased.
3. **The next generation**: 118 of the 192 Gen 5 functions this pool needs were already there by hash. 71 of the other 74 (the rest cannot run
   from this pool), Team Preview and the doubles case took five minutes. A function that is not ported at all is named in the error.
   Correction (review of 513d0adf): branches left out *inside* a ported function were not reported and could be silently wrong. Since stage 1 each
   is ported or stops the game. The handler files named here have moved: see [HANDLERS.md](HANDLERS.md).

## Where it fought

1. **Showdown's `undefined`, `null`, `false`, `0`, `''` and NOT_FAIL** differ in meaning at each call. `Val` carries them, and every handler author must know them.
2. **Object identity**: `effectState`, the active move shared by `runMove` and `useMove`, and `this.effect` are JavaScript references. Here
   they are handles into fixed arrays with serial numbers and a ring of moves. This was the hardest part, and too deep a move chain is a risk.
3. **Differences outside handlers**: `if (this.gen <= 4)` in `sim/*.ts` and `scripts.ts` have no hash, so nothing reports a missed one. The hash
   also covers the function only: a helper it calls can differ between generations.

Speed is a fourth: generic dispatch costs what the table above shows.

## Not ported

Z-Moves, Dynamax, Mega Evolution, Terastallization, forme changes, Dancer, Dragon Darts' smart target, `cantusetwice`, Hidden Power and Return names
in requests, the berry part of Endless Battle Clause, Gluttony's Custap state, Wish past turn 255 in Gen 8, `>tiebreak`, `>reseed` and `>eval` in this core, the scripts of
gens 1-3, triples and free-for-all. Gen 5's handlers sit in one file; a real port files them by kind. The crate has no unit tests of its own.

## Cost judgment (estimates)

- **Rate measured**: 247 hashes and the whole core in about 42 minutes, one agent. The 71 Gen 5 handlers took about 4 minutes. These were common mechanics and
  the source was already read; long-tail ones will be slower. No fix rate exists, because almost nothing needed fixing.
- **Gens 5-8**: mostly handlers shared with Gen 9 (129 functions exist in 5-8 and nowhere later), plus Mega, Z-Moves and Dynamax in the core.
- **Gen 3**: 79 functions and its own `useMoveInner`, `tryMoveHit`, `modifyDamage`. **Gens 1-2**: 153 functions and about 1,750 lines of engine overrides. Treat as their own project.
- **Doubles**: already there for this pool. Triples and free-for-all are not.
- **Five PMs at once**: works if split by effect kind and letter, not by generation, because a handler serves several generations. Handler files conflict only
  in their tables. One owner is needed for `battle.rs`, `actions.rs`, `state.rs` and `val.rs`. `ids.rs` should be generated once for all generations, as it is now.
- **The real price is Gen 9**: two cores means two copies of Gen 9 mechanics until one is retired. 1,409 of its functions are not in this core.

## Recommendation

Use this core for gens 1-8. Keep the current core for Gen 9 and Champions until this one matches it there **and** its speed is acceptable to
the solver and mimikyu; 2.2 times slower is not today. Before mass porting: play the full Gen 4 pool, port Gen 3's scripts, and list every `this.gen` branch.
