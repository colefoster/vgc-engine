# Handlers log

Functions that Gens 3-8 use, ported by the Handlers PM's workers on 2026-12-24. The Core PM ported the rest. At the start 1,473
were missing; `gen-data.cjs --todo` listed none at 16:04, on 638db243.

| Round | Wall time | Ported | Games compared |
|---|---|---|---|
| 1 | 13:31-14:28 | about 340: abilities A to R, conditions, items A to D | probes of ported code only, up to the first stop |
| 2 | 14:28-15:11 | 430: abilities S to Z, moves A to D, items E to Z | gen3s 297, gen4s 292, gen5d 296, gen6s 300, gen7d 292, gen8s 297 of 300; every miss was a `not ported` stop |
| 3 | 15:11-16:04 | 368: moves E to S | development batch on 3c839cd4: 24,000 of 24,000, 12 rows, 1,000 a part |
| 4 | 16:04-17:15 | review by three readers who wrote none of it, and of the items by the PM: 10 bugs | themed games: 23,876, 10,800 and 12,000, all alike after the fixes |
| 5 | 17:15-17:55 | independent review and rare cases: 5 more bugs | probes 3,840 of 3,840 on 2a0d8713; scenarios 6,649 of 6,649 |

- Rate while porting: about 1,138 functions in 2 h 33 min, 445 an hour.
- Random games found none of the review's bugs before the review did: 12,000 were alike with three of them in the engine.
- Probes, themed games and scenarios are not scores.
- Handlers of Gens 3-8 with no game, and why no battle runs them: the head of `tools/event-core/rare-games-unrun.cjs`.
- Speed: 2c92903b takes the instructions of 2a0d8713 to within 0.01% (`bench --only event --battles 2000`, doubles and `--singles`).
- Branches that the review left without a game: 121 more games in `tools/event-core/rare-games-branches.cjs`, all alike. Its head names the branches that no battle runs. V8's coverage of Showdown showed that each of the others ran.
