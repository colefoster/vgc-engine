# Showdown sync to fffbaec2, 2026-12-20

The engine's reference moves from Showdown `4d52ec0f` (2026-12-03) to
`fffbaec21d70695badea6bdf6b6c2d2747c56954`.

## Results

Four batches of 9,000 random Regulation M-D games each. A game counts as identical when the engine's output
matches Showdown's line by line.

| Batch | Games | Before | After | Used to find fixes? |
|---|---|---|---|---|
| 4 | 9,000 | not measured | **8,987 (99.86%)** | only for one regression |
| 3 | 9,000 | 8,989 (99.88%) | not replayed in full | yes, for the last round |
| 1 | 9,000 | 8,955 (99.50%) | 8,996 (99.96%) | yes, for the last round |
| 2 | 9,000 | 8,981 (99.79%) | 8,997 (99.97%) | yes, for the last round |

Batch 4 is the fair figure: it was first played after the last round of fixes, and 13 of its 9,000 games differed
(0.14%). One of those was a bug that round had added, fixed since. Batch 3 gave 8,989 when it was unseen; 10 of its 11
misses match now, but the rate on new games has not moved. Batches 1 and 2 were not replayed after the last round. Batches 1 and 2 stood at 8,988 and 8,986
before their remaining differences were read and most of them fixed.

Real ladder replays were not measured again. The latest figures for those are in
[2026-12-01-parity-rounds.md](2026-12-01-parity-rounds.md), against Showdown `16db150a`.

## Scenario gate

`tools/protocol/ps-suite/scenarios.jsonl` was regenerated from Showdown's own test suite at the new pin, and
each fix below added scenarios. All of them pass and `known-gaps.jsonl` is empty. Count the current total with
`wc -l tools/protocol/ps-suite/scenarios.jsonl`.

## What changed

From Showdown:

- Parental Bond does not strike twice with a one-hit KO move (`4c213dbe1`).
- Illusion ends with every switch-out, and Neutralizing Gas stops a new one (`20923d437`).
- In Champions, no move targets a commanding Tatsugiri (`7aa073fb2`).

Found by playing random M-D games against Showdown:

- Hustle, sandstorm and snow round the stat itself, which can differ by a point next to Choice Band, Assault
  Vest or Eviolite.
- A Choice holder that used Struggle is no longer locked into it.
- The sort that closes a stat boost draws from the PRNG as Showdown's does.
- Every used item reaches the after-use handlers, so Weakness Policy or Power Herb can set off Unburden and
  Symbiosis. Power Herb skips the charge turn of any two-turn move.
- Trace copies from a replacement as it comes in, and two Traces copy in Speed order.
- Choice items stop the second turn of a two-turn move that Copycat called. Conversion 2 reads a called move that
  got as far as being used. A bounced move breaks the Metronome item's streak.
- A move left without foes can still be drawn to the user's own partner (Storm Drain). Base power that Misty Terrain
  rounds to 0 does no damage.
- Ability fixes for Storm Drain with Liquid Voice, Magic Bounce, Poison Heal with Toxic, Defiant and
  Competitive with Triple Arrows, Unaware against a Substitute, and two Queenly Majesty-type holders.

`position_from_replay` also reads volatile labels by id and rebuilds Slow Start. The commit messages cite the
Showdown source for each fix.

Same-seed results change. In every format, Dragon Darts aimed at an ally that cannot be hit now picks a foe.
