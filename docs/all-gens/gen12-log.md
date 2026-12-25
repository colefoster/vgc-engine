# Gens 1-2: log

One line per round. Dates are EST. Scores are development batches unless a line says "probe", which is never a score.

| Round | Wall time | What was ported | gen1singles | gen2singles |
|---|---|---|---|---|
| 1 | 2026-12-24 13:31-13:54 | Engine functions of the gen 1, 2 and 3 scripts, the gen 1 choice and request rules, 275 handlers | probe 150/150 | probe 63/300 |
| 2 | 13:54-14:16 | Mimic's slot without a target (gens 2-4), Hidden Power's packed name (from proto-event), PP of gen 1 Mimic in a slot past the user's own moves; merge with proto-event | uniform 2,000/2,000, mechanics 2,000/2,000 (seeds from 400, engine 1372094eb149) | uniform 2,000/2,000, mechanics 2,000/2,000 (same) |
| 3 | 14:16-14:29 | Merge with proto-event (which had taken round 1); the turn limit's warning no longer allocates without a log. Biased probes: 6,000/6,000 in each row | uniform 2,000/2,000, mechanics 2,000/2,000 (seeds from 2400, engine d658ffd7fb16) | uniform 2,000/2,000, mechanics 2,000/2,000 (same) |
| 4 | 15:00-16:00 | Review fixes: every name of a move slot goes through one helper; Metronome's list is built with the dex. Recorded games for rare branches (below) | see the ledger | see the ledger |

Showdown handlers no game ran, in any batch or probe:

- Gen 1: `onPrepareHit` of Solar Beam, Dig, Skull Bash, Fly, Razor Wind and Sky Attack; Toxic's `onSourceInvulnerability` and
  `onSourceAccuracy`; Haze's `onHitField`.
- Gen 2: Hidden Power's `onModifyType`, Toxic's two, Beat Up's `onModifySpA` and `onFoeModifySpD`, Rapid Spin's
  `onAfterSubDamage`. Teleport ran but never worked.

## Recorded games for rare branches

`node tools/event-core/gate-rare.cjs` records Showdown alone, so no game is chosen because the engine agrees with it.

- `scripts`: 65 fixed games in `rare-games.cjs`, each with the lines it must reach. `mine GEN`: 3,000 games that lean on odd
  mechanics, of which 39 (gen 1) and 57 (gen 2) together run every block of `data/mods/genN` that any of them ran.
- `uncovered GEN`: blocks no recorded game runs. By reading, those left cannot be reached (throws, fields no move of the
  generation has, boost clamps the caller has already applied). Conversion 2's empty type list is covered: a
  typeless Curse as the last move (`['curse', '???']`) makes it fail. What never runs there is `setType` refusing a type, which
  only Arceus, Silvally and terastallized Pokemon can cause.
- 30 bugs were planted one at a time in rare branches. First 13: 8 caught; with games added for the other 5, all 13 are caught.
  Then 17 more, written before any game for them: 8 caught, 9 not. Five of the nine are caught by games added since (Substitute at
  a quarter, PP wrapping under Transform, Outrage behind Safeguard, Conversion 2 after Hidden Power, Bide on 1 damage).
  The other four change nothing that can be seen: Leech Seed on a Pokemon at 0 HP; a user asleep in the middle of a multi-hit
  move; confusion leaving a trapping lock (`sim/battle.ts:1678` drops it the same turn); Encore not adding Pursuit's effect
  (it lasts one turn, and the foe cannot switch in it).
