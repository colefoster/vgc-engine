# Gens 1-2: log

One line per round. Dates are EST. Scores are development batches unless a line says "probe", which is never a score.

| Round | Wall time | What was ported | gen1singles | gen2singles |
|---|---|---|---|---|
| 1 | 2026-12-24 13:31-13:54 | Engine functions of the gen 1, 2 and 3 scripts, the gen 1 choice and request rules, 275 handlers | probe 150/150 | probe 63/300 |
| 2 | 13:54-14:16 | Mimic's slot without a target (gens 2-4), Hidden Power's packed name (from proto-event), PP of gen 1 Mimic in a slot past the user's own moves; merge with proto-event | uniform 2,000/2,000, mechanics 2,000/2,000 (seeds from 400, engine 1372094eb149) | uniform 2,000/2,000, mechanics 2,000/2,000 (same) |
| 3 | 14:16-14:29 | Merge with proto-event (which had taken round 1); the turn limit's warning no longer allocates without a log. Biased probes: 6,000/6,000 in each row | uniform 2,000/2,000, mechanics 2,000/2,000 (seeds from 2400, engine d658ffd7fb16) | uniform 2,000/2,000, mechanics 2,000/2,000 (same) |

Showdown handlers no game ran, in any batch or probe:

- Gen 1: `onPrepareHit` of Solar Beam, Dig, Skull Bash, Fly, Razor Wind and Sky Attack; Toxic's `onSourceInvulnerability` and
  `onSourceAccuracy`; Haze's `onHitField`.
- Gen 2: Hidden Power's `onModifyType`, Toxic's two, Beat Up's `onModifySpA` and `onFoeModifySpD`, Rapid Spin's
  `onAfterSubDamage`. Teleport ran but never worked.
