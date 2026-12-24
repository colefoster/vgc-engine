# Standard gen 9 moves, 2026-12-23

Every legal standard gen 9 move, played on the engine and on Showdown. Until now the checks followed the
Champions regulations, so a move that is `Past` there was never compared with anything.

## The check

`tools/protocol/ps-moves.js` plays each of the 685 moves in two three-turn doubles battles, used by a Mew and by a
species that learns it, and a damaging move in a third against foes it knocks out. The log, every request and the
result must match. A missing effect shows up even when it would not have landed, because its roll is missing from the
PRNG stream and later numbers move.

```sh
PS_DIST=<pokemon-showdown>/dist/sim VGC_BIN=target/release/vgc node tools/protocol/ps-moves.js
```

It takes about 15 seconds. `ps-moves/known-failures.json` lists the moves that differ, with the reason; a new
difference fails the check, and so does a listed move that matches again. `--record` saves Showdown's side, which
`crates/vgc-engine-conformance/tests/ps_moves.rs` replays in CI without Showdown.

A few turns do not cover all a move can meet. 50 scenarios in `ps-suite/` add longer ones (Rollout's lock, Lunar
Dance's PP, Mimic after a switch), and `FUZZ_FORMAT=gen9vgc2025regi node tools/protocol/ps-fuzz.cjs` plays random games.

## Results

| | Before | After |
|---|---|---|
| Moves that match, of 685 | 632 | 684 |
| Random Reg I games identical, of 1,000 | 551 | 726 |
| Random Reg I games built around moves and species Reg M-D lacks, of 1,500 | 798 | 1,138 |
| Random Reg M-D games identical, of 1,000 (fresh seed) | 984 | 984 |

Showdown here is the local build `fa76963d`. Its `data/moves.ts`, `data/conditions.ts`, `data/items.ts`,
`data/scripts.ts` and `sim/battle-actions.ts` are the same files as in the pinned `fffbaec2`. What differs is newer
Champions ability code, which accounts for the Flash Fire lines among the Reg M-D misses.

3,000 random Reg M-B, M-C and M-D games gave the same log, requests and result before and after. Every move change is
limited to standard rules.

## What is left

Most of this was fixed the next day: see [2026-12-24-rare-cases.md](2026-12-24-rare-cases.md).

- **Matcha Gotcha** differs in one log line. The code is shared with Champions, so it was left.
- **Abilities and items outside Champions.** In the random games the largest groups are Shields Down's switch-in
  forme change, the Rowap, Jaboca, Micle, Starf and Kee Berries, the items that halve Speed (Power Anklet and the
  others), and turn order that follows from them.
- **Moves that are not legal in standard gen 9** (Assist, Nature Power, Mirror Move ...) can still do nothing.
  `vgc_engine.unimplemented_moves(format)` and `Battle.unimplemented_moves()` report them.
- **Not changed for Champions, which was out of scope:** Pollen Puff healing a partner skips two PRNG draws when Speeds
  tie, so later rolls and turn order differ from Showdown. Two more are fixed for standard rules only, and were not
  reproduced under Champions: a Sleep Talk with nothing to call can pass for a success after another called move, and a
  spread status move that Magic Bounce sends back can print an extra `[miss]`.
