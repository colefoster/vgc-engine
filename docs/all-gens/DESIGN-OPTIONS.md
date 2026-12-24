# How generations fit in the core: options

Status 2026-12-24: four options compared, A and C being prototyped on Gen 4 singles.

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
