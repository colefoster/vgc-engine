# Rare cases of Gens 3-8: how well the games would notice a bug

Measured on 2026-12-24 against Showdown fffbaec2. None of these games is a score: they are chosen, recorded or development games.

## Method

1. `tools/event-core/mutants.cjs` plants one small bug at a time in the engine's source: a changed number, a swapped operator, a dropped
   statement, a condition that is always true. There are about 24,700, all in one build behind a switch.
2. The runner plays the games without a bug first, so it knows which planted bugs each game **reaches** (the changed line runs). It then plays
   each bug until one answer differs from Showdown's: the bug is **noticed**. The comparison is every message of every write.
3. A bug that nothing notices can be **equivalent** (no battle could tell), **invisible in the log**, or a **real gap** in the games. Only
   reading tells them apart, so a random sample was read and its shares applied to the rest.

The rate is: noticed / (noticed + real gaps). Bugs in lines that no game reaches are counted apart and are not in it.

## The two rates

On 638db243, from 100 unnoticed bugs drawn at random out of 7,208 (32 equivalent, 4 invisible, 64 real gaps):

| Games | Real changes noticed | 95% range |
|---|---|---|
| Recorded games and scenarios (6,702) | about 74% | 72-77% |
| The same and 12,000 new random games | about 85% | 82-89% |

Limits:
- They speak of lines that the games reach. 4,238 of 24,712 planted bugs were in lines that no game reached.
- The range is the sampling error only. One person's agent sorted the sample by reading. The new games proved one label of 100 wrong, and it was
  moved from equivalent to gap; a few more could be.
- A planted bug is a small slip in code that exists. A mechanic that was never written, or that was misread as a whole, is not of this kind.
- The rate says how good the games are at finding bugs. It does not say how many bugs the engine has.

## After the new games

Engine: an engine commit of that branch, which joins allgens/handlers add7ec4f and allgens/limits eff2ae34. Functions of Gens 1-2 are left out, and the code and the recorded games
(7,595) are not those of the first table, so the two tables do not subtract.

| | Planted | Not reached | Noticed by recorded games | Not noticed |
|---|---|---|---|---|
| Handlers and generation files | 15,026 | 1,067 | 9,548 | 4,411 |
| Core | 8,125 | 619 | 5,198 | 2,308 |

- **Handlers and generation files:** the families below bring this to 10,014 noticed, 4,089 not noticed and 923 not reached. 323 of those not noticed
  are entries of the King's Rock and Razor Fang lists, which `tests/move_lists.rs` now checks. A fresh sample of 50 had 5 of Gens 1-2,
  25 equivalent and 20 real gaps: about 85% of real changes are noticed (81-89%).
- **Core:** the families noticed 31 of a random 400 that recorded games had missed. The core has no fresh sample, so it has no new rate.

## What was played

| Games | Count | Differences from Showdown |
|---|---|---|
| New random games: `mutants.cjs random OUT ROW 1000`, 12 rows, keys `mutants\|ROW\|0` to `999` | 12,000 | 0 (on 638db243) |
| Mined for lines of effects that no row had run: `tests/gate/mined.txt` | 90 | 1 on 638db243, already fixed by 4eca5612 and 77f6d7a6; 0 now |
| Written for the lines that mining missed, and for gaps in the samples: `rare-games-corners.cjs` | 207 | 0 |
| Family `failed`: every move succeeds and fails, then Stomping Tantrum or the Metronome item reads the result | 16,090 | 0 |
| Family `switch`: what every move and ability leaves behind when a Pokemon switches, is dragged out or uses Baton Pass | 17,800 | 0 |
| Family `called`: every move by Copycat, Sleep Talk, Encore, Snatch, Magic Coat, Instruct and Dancer, and into Red Card, Eject Button and Eject Pack | 32,155 | 0 |

- The 12,000 keys are the seed list: the command makes the same games again (the joined file has SHA-256 `bfac0498e5f3`...).
- `families.cjs OUT FAMILY ROW` makes the families. `tests/gate/families.txt` records the 460 that catch planted bugs nothing else caught.
- A first run of `failed` in Gen 3 doubles had 3 differences. The helper Pokemon had Magic Guard, which Gen 3 does not have; no legal team
  gets there, and the games were made again with an ability of Gen 3.

## Lines of effects that no game runs

Before this, no row had run 323 places in moves, abilities, items, conditions and rules. 291 were aimed at. 159 of them now have a game, and 132 do not:

| Places | Reason |
|---|---|
| 25 | Need something of Gen 9: Ability Shield, Terastallization, Good as Gold, Commander and others |
| 14 | Need the ability Persistent, which no official Pokemon has |
| 5 | Need triples, free-for-all or a rule that no row has |
| 77 | Another check always comes first, by reading. Not proved by a tool |
| 5 | Protect and its kind end a rampage that has two turns left. This needs a second rampaging move in the turn (Dancer); no game found |
| 2 | Moody with all seven stats at their lowest |
| 2 | Beat Up's line without the nickname rule, which the rows of Gens 3-4 have |
| 1 | Disable on a Pokemon with no last move: an earlier check fails first |
| 1 | The eighth Protect in a row in Gens 3-5: read, and the draw itself has a test |

The 32 that were not aimed at, and the 426 places in the simulator itself (749 less 323), were not worked through.
