# How generations fit in the core: options

**Decided 2026-12-24: option C, a separate event core, for Gens 1 to 8.** Gen 9 and Champions stay on the current core.
The reasons and numbers are under [Decision](#decision).

## What the job is, measured at the pin (`fffbaec2`)

- Showdown's base data (gen 9) has about 1,830 event handlers: 844 for moves, 513 for abilities, 469 for items.
- The gen 1-8 mods override about 600 more: gen1 81, gen2 112, gen3 100, gen4 163, gen5 47, gen6 39, gen7 35, gen8 20.
- The engine scripts change in gens 1 to 4 only: gen 1 replaces `runMove`, `useMove`, `tryMoveHit`, `moveHit` and
  `getDamage`; gen 2 most of those; gen 3 `modifyDamage`, `useMoveInner` and `tryMoveHit`; gen 4 `modifyDamage` and two hit
  steps. Gens 5 to 8 change data and small `init` patches.
- `battle.rs` is 36,500 lines of code, 34,000 of them one `impl Battle`, and 26,500 lines of tests. Mechanics are written
  out at each call site and Showdown's order is reproduced by hand. Most of the last 190 fixes were order, ties or draws.

## Options

| | A. Rules value | B. Rules as a type parameter | C. Event core | D. Translate or embed Showdown's code |
|---|---|---|---|---|
| Idea | `battle.gen` read at each place that differs | `Battle<G: Rules>`, one compiled copy per generation | Showdown's own structure: effects with handlers, `runEvent` / `singleEvent` / `fieldEvent`, tables per generation that inherit from the next newer one | Machine-translate the TypeScript, or run it in a JS engine |
| Order, ties, draws | by hand, for every generation | by hand, for every generation | follow from the same algorithm Showdown uses | same as Showdown |
| Work per generation | find each of ~36,500 lines that differs | same | write the handlers whose source differs | small, after a translator exists |
| Risk to current formats | every edit is in their hot path | same, less at run time | none: a separate module | none |
| Speed | best | best, large binary | unknown: to measure | embedding is far too slow; translated code allocates |
| Merge conflicts between PMs | severe | severe | low: files per effect kind and generation | low |
| Cost | mechanics stay in one place | as A, plus compile time | mechanics exist twice (gen 9 engine and event core) | a translator to own |

C takes one idea from D: a tool reads Showdown's built `dist` and writes, per generation, the resolved data tables and the
list of handlers with their order, priority and a hash of their source. Inheritance is then resolved by Showdown itself, a
handler that two generations share is written once, and a hash without a Rust function is a gap that can be listed.

B differs from A only in how the branch is paid for, so A stands in for both in the prototypes.

## The prototype test

Same generation (Gen 4 singles), same pool, same Showdown batches. Measure:

1. games identical to Showdown on an unseen batch, and how that moved per hour of work;
2. instructions and time per step, and heap allocations per step (must be 0);
3. lines written, and lines that touch the current engine;
4. for A: instructions per step of the current formats before and after.

The pool is small for this comparison only. It never counts as a score.

## Decision

Both prototypes started at 11:29 EST and used the same pool of 20 species, 50 moves and 15 items. Each compared games with
its own tool, not yet with the oracle's.

| | A. Rules value | C. Event core |
|---|---|---|
| Unseen batch, Gen 4 singles, played once | 479/500 (95.8%) | 489/500 (97.8%); 500/500 on new seeds after a fix to its comparison tool |
| First 95% development batch | 30 min after the start | 25 min after the start |
| Gen 4 doubles | does not run: its turn driver is for one slot a side | 500/500 with no code change |
| A second generation | not tried | Gen 5 singles and doubles, 500/500 each, about 5 min of porting |
| All of Gen 4, outside the pool | 0/1,000 | not measured; an unported handler is named in the error |
| Current formats, instructions per step | +2.4% doubles, +2.6% singles | unchanged |
| Its own instructions and time per step | 19,190 and 1,936 ns | 49,702 and 4,058 ns |
| Allocations per step | 0 | 0 |

- A spends half of the 5% speed budget on one generation's small pool, and needed its own turn driver, so it was already
  growing into a second engine without the structure of one.
- C gets order, Speed ties and random draws from Showdown's own algorithm, and a function that several generations share is
  written once: 2,117 distinct functions cover all nine.
- C's price is about 2.2 times the time per step of the current engine in singles, and Gen 9 mechanics existing twice.
  Current formats therefore stay where they are. Moving them needs equal accuracy and acceptable speed, and is not part of
  this effort.

Known risks in C: `this.gen` branches in `sim/` and helpers a handler calls are not covered by the hashes, so they need an
audit of their own; fixed capacities must be proven large enough.
