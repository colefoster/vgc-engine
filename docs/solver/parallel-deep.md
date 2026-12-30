# Several cores on one position

`solve_endgame_anytime(threads=N)` and `solve_belief(threads=N)` search one position on N cores, at any depth.
A depth finished on N cores gives the same value and the same policies as on one core, bit for bit.
Code: `crates/vgc-solver/src/parallel.rs`. Default `threads=1` runs the old path.

## Where the work is

A two-turn solve of a real 2v2 is one root matrix game whose cells lead to positions that are each solved one
turn deep. Nearly all the time goes to those one-turn solves.

Double oracle reads cells lazily, but not one at a time. In each iteration it reads support x support, every row
against the column support, and every column against the row support. That set does not depend on the LP it is about to solve,
so it is known when the iteration starts. On the 22 boards of the first table, a depth-2 search is 11 or 12
batches (median) with 104 tasks each on average, so there is no shortage of parallel work and nothing to speculate on.

## Design

The split is at the node one ply above the depth limit (the root, at depth 2). For each iteration's cells:

1. enumerate the chance outcomes of every cell, one task per cell;
2. on the calling thread, walk the outcomes in single-thread order and make one task per child that the
   transposition table (TT) cannot answer, once per canonical hash;
3. solve those children one ply deep, one task each;
4. on the calling thread, walk the outcomes again in the same order, store results in the TT and sum the payoffs.

At the last ply a task is a whole cell (outcomes plus leaf). When fewer children than cores are left, they are
solved on the calling thread with their own cells as the tasks. Nodes further up stay on the calling thread and
reach the same split below them, so depth 3 and more use it too. The belief search does this world by world,
because each world has its own TT.

**Why the order matters.** The TT key puts HP in buckets. The first battle to reach a key is the one that gets
solved for it. If threads filled the table as they finished, values would depend on timing. One-ply solves
touch no TT entry but their own, so doing all table writes in steps 2 and 4 costs nothing and keeps the
single-thread contents.

**Thread-local state.** The solver's modes and budgets are thread-local, and a new thread starts with the defaults.
Every batch carries the five modes (outcome classes, Population Bomb assumption, damage segments, crit refinement,
joint tensor) and the deadline. A replay budget becomes one shared count, so a solve that fits it to the replay on
one core fits it on N. The workers' counters are added to the caller's. The older depth-1 path of
`solve_belief` did not carry the modes; now it does (Python does not expose them, so no served result was affected).

**Limits.** Workers check the deadline before each replay, as one thread does. They are joined before the call returns.
A panic in a worker is raised in the caller. If the node budget would run out inside a task, that task's result is
dropped and redone on the calling thread, so it cuts at the same node.

One case is not covered by "bit for bit": if the LP solver gives up on a matrix, one thread would not have read the
rest of that iteration's cells and the pool has. The node still gets its leaf value, but the TT holds extra entries.
No run here showed the difference this would make in the work counts.

## Rejected

- **A shared concurrent TT, children solved in any order.** Values would depend on timing (above), and there is no speed
  to win: the calling thread's own work between batches is a fraction of a percent of the time.
- **One TT per worker, root cells as tasks.** 32% of the TT lookups in these solves are hits, on positions reached from
  several cells. Workers with separate tables would solve many of those again. A root cell is also a coarse task: a few slow ones
  would leave cores idle at the end of a batch.
- **Filling more of the root matrix ahead of need.** Batches are already much larger than the core count.
- **Splitting inside every one-ply solve.** Works (it is the fallback for small batches), but the tasks are about a
  hundred times smaller.

## Measurements

Mac M4 Pro (10 performance + 4 efficiency cores), low priority (nice 15), 2026-12-30, with a live Switch session, video capture and
a stream using 2 to 4 cores the whole time. Real 2v2 boards from mimikyu's `fixtures_real150.dedup.jsonl`;
`compress`, `mass_eps=0.02`, `max_combos=64`. Times are from the start of the solve to the end of depth 2.

Value-net leaf (`vn_md1210`), 30 boards, one per game. The median is over all 30 (a board that did not finish in 60 s
counts as 60 s); speedup and work are over the 22 boards every row finished:

| threads | median time | speedup, median (range) | done in 3 s | 10 s | 30 s | 60 s | cells and replays vs 1 |
|---|---|---|---|---|---|---|---|
| 1 | 33.7 s | 1 | 2 | 8 | 14 | 22 | 1 |
| 2 | 17.5 s | 1.9x (1.6-1.9) | 5 | 10 | 21 | 25 | 1.000 |
| 4 | 9.0 s | 3.6x (3.1-3.9) | 8 | 17 | 24 | 28 | 1.000 |
| 8 | 5.3 s | 6.2x (3.7-6.6) | 11 | 20 | 28 | 29 | 1.000 |

All 135 2v2 boards, 8 threads, value net: **48 done in 3 s, 98 in 10 s, 124 in 30 s**.

`hp_ratio_leaf`, the same 30 boards: done in 3 / 10 / 30 s was 5 / 8 / 18 on one thread and 17 / 22 / 28 on eight; median
speedup 6.2x.

**Agreement.** On each of the 44 board-and-leaf pairs where every thread count finished depth 2, the value, both full policies and the
picked actions were identical in every bit, and so were the cell, replay and node counts. `threads=1` was also compared with `main`
at `9d5e2a90` on 8 boards: identical on the 5 that finished, the same depth-1 answer on the 3 that timed out.

**What limits it.** The calling thread's own work is 0.03% of the time, and at 8 threads the cores are busy 96% of it. The rest of the
gap to 8x is each core running slower: the same tasks take 1.37 times as much core time at 8 threads as at 1. This Mac was busy with
other programs and has 10 fast cores, so an idle machine should do better.

**Deadline.** With a real 3 s limit and 8 threads, the 30 solves returned after at most 3.003 s. 10 finished depth 2 and the other 20
returned depth 1.

**Belief search.** 4 worlds (copies of the position), our 8 best actions one turn deep, full-width opponent, value net, 10 boards,
90 s limit: depth 2 finished on 6 boards with one thread and 9 with eight. On the 6 it was 4.0 to 6.0 times faster, with identical results. With eight
threads 2 boards finished in 3 s, 5 in 10 s and 7 in 30 s.

**Depth 3** finished in 60 s on 8 threads on 1 of 10 boards.

## Next lever

The best-response pass of `double_oracle` also reads cells of support actions whose current probability is 0. The belief search already
skips them. Skipping them here cut replays by 17% over 7 boards that finished (up to 55% on one), with the same value and picks. It is not
in this change, because it alters what `threads=1` does.

## Tests

`cargo test --release -p vgc-solver --test parallel`: same bits and same work counters at 1, 2, 3 and 8 threads (two real
2v2s, depth 3, outcome classes, sampling, no TT); node budget; replay budget to the replay; deadline; worker panic; belief search
two and three plies deep. The thread-local test sets each mode alone and first checks that the board notices it; leaving
any one of the five out of the hand-over makes it fail (checked by removing each in turn).

## Reproduce

```
cargo run --release -p vgc-solver --example parallel_bench -- fixtures_real150.dedup.jsonl \
    --threads 1,2,4,8 --depth 2 --budget-ms 60000 --leaf vn_md1210.vnet
cargo run --release -p vgc-solver --example parallel_bench -- fixtures_real150.dedup.jsonl --belief 4 --threads 1,8
```
