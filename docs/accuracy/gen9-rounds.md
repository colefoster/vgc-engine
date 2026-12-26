# Gen 9 and Champions rows: rounds

Development batches only. "Fixed" counts mechanics, not games. Rounds 1-3 used the first scorer, which left out the
input log and the order of messages, so their scores are not comparable with later ones.

| Round | Time (2026-12-24, EST) | Batches | gen9singles | gen9doubles | regmb | regmc | regmd | bssmc | bssmd | Fixed since the last |
|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 12:08 | first 400 games | 69.75 | 0 | 64.0 | 67.5 | 66.5 | 69.0 | 67.75 | - |
| 1 | 12:22 | *-dev-100000, 1,000 games | 97.4 | - | 98.0 | 98.0 | 97.7 | 99.9 | 99.7 | 2 (custom rules, shiny and cosmetic formes) |
| 2 | 12:52 | gen9*-dev-102000, others *-dev-101000, 1,000 games | 99.10 | 99.50 | 99.80 | 99.90 | 99.40 | 100 | 100 | 19 |
| 3 | 13:14 | gen9*-dev-103000, others *-dev-102000, 2,000 games | 99.75 | 99.55 | 99.95 | 99.80 | 99.85 | 100 | 99.85 | 28 |

## With the scorer of `a9d6da0a`

Each cell is uniform % / mechanics %. Every round plays seeds no earlier round used. Batch ids are
`<row>-dev-<part>-<from>`. Between rounds 6 and 7, gen9doubles 997/996 and gen9singles 999/998 of 1,000 games
matched on `5df8a339` (uniform/mechanics, from 4400).

| Row | Baseline `b7d9c679` | Round 4 `1d694380`, 2 x 1,000, from 400 | Round 5 `123dcbff`, 2 x 1,000, from 1400 | Round 6 `d29db176`, 2 x 2,000, from 2400 | Round 7 `041da0b2`, 2 x 1,000, from 4400 (gen9*: 5400) |
|---|---|---|---|---|---|
| gen9singles | 68.0/68.25 | 99.8/99.8 | 99.6/99.8 | 99.75/99.95 | 100/99.8 |
| gen9doubles | 0/0 | 98.8/99.3 | 99.5/99.5 | 99.55/99.6 | 99.6/99.6 |
| regmb | 17.75/19.75 | 99.7/99.8 | 99.7/99.9 | 100/99.85 | 100/100 |
| regmc | 18.5/20.25 | 99.2/99.8 | 99.9/99.9 | 99.85/99.9 | 99.8/99.9 |
| regmd | 19.0/18.25 | 99.0/100 | 100/100 | 100/100 | 99.8/99.9 |
| bssmc | 65.25/68.25 | 100/100 | 100/100 | 99.95/99.9 | 100/100 |
| bssmd | 65.25/60.75 | 100/99.9 | 100/100 | 100/100 | 100/100 |
| champou | 64/65.25 | 99.8/99.8 | 99.9/99.9 | 99.95/100 | 99.7/100 |
| champuu | 59.75/61.5 | 99.9/100 | 100/100 | 99.9/99.9 | 100/100 |
| champdraft | 68.75/65.75 | 97.3/98.1 | 99.9/99.9 | 99.9/100 | 99.8/100 |
| champdou | 8.5/11.75 | 98.7/100 | 99.8/99.9 | 99.9/99.9 | 99.8/99.9 |
| champ4v4draft | 17.75/21.5 | 99.3/99.9 | 99.7/99.9 | 99.95/99.85 | 99.9/99.9 |
| champ4v4uu | 16.5/21 | 98.9/100 | 100/99.8 | 99.9/99.95 | 100/99.9 |

## Rounds 8 to 12

Each cell is games that differ, uniform/mechanics, of the games played in each part. Seeds start at 5400 (round 8), 10400
(9), 15400 (10 and 11) and 15400 to 20400 (12); gen9* start 1,000 later, except where a row had already used the range.
`*`: played, but not entered as scored in the seeds ledger. `-`: not played, or stopped before it had results.

| Row | Round 8 `f0101f1b` | Round 9 `2f1582e3` | Round 10 `3885a96f` | Round 11 `3120899a` | Round 12 `c4cee449` |
|---|---|---|---|---|---|
| gen9singles | 16/6 of 5000* | 6/4 of 5000* | - | - | 0/0 of 2000 |
| gen9doubles | 24/22 of 5000* | 10/9 of 5000* | - | 6/1 of 2000 | 1/1 of 2000 |
| regmb | 7/10 of 5000* | 3/4 of 5000* | - | - | 1/0 of 2000 |
| regmc | 2/4 of 5000* | 2/2 of 5000* | - | - | 0/0 of 2000 |
| regmd | 6/3 of 5000* | - | 2/1 of 5000* | - | 0/1 of 2000 |
| bssmc | 3/2 of 5000* | - | - | - | 0/0 of 2000 |
| bssmd | 0/2 of 5000* | - | - | - | 0/0 of 2000 |
| champou | 4/5 of 5000* | - | 2/1 of 5000* | - | 0/0 of 2000 |
| champuu | 2/1 of 5000* | - | - | - | 0/0 of 2000 |
| champdraft | 5/3 of 5000* | - | 2/0 of 5000* | - | 2/0 of 2000 |
| champdou | 5/8 of 5000* | 8/10 of 5000* | - | 3/1 of 2000 | 0/0 of 2000 |
| champ4v4draft | 5/5 of 5000* | 3/2 of 5000* | - | - | 0/0 of 2000 |
| champ4v4uu | 1/5 of 5000* | 0/2 of 5000* | - | - | 0/0 of 2000 |

## Rounds 13 to 16

Games that differ, uniform / mechanics. The 5,000-game batches of round 14 ran on `fd57a72c`, those of round 16 on
`3d5d8d7f`.

| Row | Round 14 `fd57a72c` | Round 16 `3d5d8d7f` |
|---|---|---|
| gen9singles | 1 of 5,000 / 1 of 5,000 | 1 of 5,000 / 1 of 5,000 |
| regmb | 3 of 5,000 / 1 of 5,000 | 0 of 5,000 / 0 of 5,000 |
| regmc | 1 of 5,000 / 1 of 5,000 | 1 of 5,000 / 0 of 5,000 |
| regmd | 4 of 5,000 / 1 of 5,000 | 2 of 5,000 / 0 of 5,000 |
| bssmc | 0 of 5,000 / 1 of 5,000 | - / - |
| bssmd | 0 of 5,000 / 0 of 5,000 | - / - |
| champou | 1 of 5,000 / 0 of 5,000 | - / - |
| champuu | 0 of 5,000 / 2 of 5,000 | - / - |
| champdraft | 2 of 5,000 / 0 of 5,000 | - / - |
| champdou | 6 of 5,000 / 4 of 5,000 | 2 of 5,000 / 3 of 5,000 |
| champ4v4draft | 2 of 5,000 / 4 of 5,000 | - / - |
| champ4v4uu | 2 of 5,000 / 0 of 5,000 | - / - |

gen9doubles and champdou played longer batches:

| Batch | Engine | Differ |
|---|---|---|
| gen9doubles-dev-uniform-25400 | `fd57a72c` | 8 of 5,000 |
| gen9doubles-dev-mechanics-25400 | `fd57a72c` | 5 of 5,000 |
| gen9doubles-dev-uniform-30400 | `fd57a72c` | 17 of 20,000 |
| gen9doubles-dev-uniform-50400 | `fd57a72c` | 7 of 20,000 |
| gen9doubles-dev-uniform-70400 | `fd57a72c` | 16 of 20,000 |
| gen9doubles-dev-uniform-90400 | `76874820` | 6 of 20,000 |
| gen9doubles-dev-uniform-110400 | `76874820` | 10 of 20,000 |
| gen9doubles-dev-mechanics-30400 | `76874820` | 4 of 10,000 |
| champdou-dev-uniform-24400 | `76874820` | 5 of 10,000 |
| champdou-dev-mechanics-24400 | `76874820` | 7 of 10,000 |
| gen9doubles-dev-uniform-130400 | `3d5d8d7f` | 1 of 20,000 |
| gen9doubles-dev-uniform-150400 | `661e9bbd` | 9 of 20,000 |
| gen9doubles-dev-mechanics-40400 | `661e9bbd` | 6 of 10,000 |
| champdou-dev-uniform-39400 | `661e9bbd` | 2 of 10,000 |
| champdou-dev-mechanics-39400 | `661e9bbd` | 3 of 10,000 |
| champdou-dev-uniform-49400 | `531da8f5` | 2 of 10,000 |
| champdou-dev-mechanics-49400 | `531da8f5` | 1 of 10,000 |
| gen9doubles-dev-uniform-170400 | `531da8f5` | 13 of 40,000 |
| gen9doubles-dev-mechanics-50400 | `531da8f5` | 4 of 20,000 |

No crash, refusal or timeout in any of them. The two gen9doubles batches from 90400 and 110400, and champdou's from 24400,
were first reported as `7b675b67`; the engine's build had failed and the tool fell back to `76874820`, so the scores are
that engine's.

`661e9bbd` was a candidate: its gen9doubles batches were over their limits of 6 and 3. All 20 games it got wrong differ on
`3d5d8d7f` and `7b675b67` too, so none of them is a regression. The same 20,000 probe games of gen9doubles (`probe`
seeds, no score) then went to `3d5d8d7f` and `af523c7a`: 8 and 7 differ, the 7 being among the 8.

`531da8f5` was the next candidate. gen9doubles uniform was over its limit of 10 (mechanics' was 5, champdou's 3 a part), so
it wasn't frozen either.

## `1b3c9476`

The candidate after `531da8f5`. champdou's limit was 3 a part, gen9doubles' 10 and 5, the other rows' 3 a part.

| Batch | Differ |
|---|---|
| champdou-dev-uniform-59400 | 1 of 10,000 |
| champdou-dev-mechanics-59400 | 6 of 10,000, over |
| gen9doubles-dev-uniform-210400 | 7 of 40,000 |
| gen9doubles-dev-mechanics-70400 | 7 of 20,000, over |
| gen9singles, from 28400, uniform / mechanics | 0 / 0 of 5,000 |
| champ4v4draft, from 22400 | 0 / 2 of 5,000 |
| champ4v4uu, from 22400 | 0 / 0 of 5,000 |
| champdraft, from 32400 | 0 / 0 of 5,000 |
| champou, from 27400 | 0 / 1 of 5,000 |
| champuu, from 27400 | 0 / 2 of 5,000 |
| bssmc, from 27400 | 0 / 1 of 5,000 |
| bssmd, from 27400 | 0 / 0 of 5,000 |

Two parts were over, so it wasn't frozen. No crash, refusal or timeout. regmb, regmc and regmd weren't played on it.

Probe games of champdou (no score) on the same engine: mechanics from 100000, 21 of 80,000 differ (5, 3, 7 and 6 a block
of 20,000); uniform from 100000, 7 of 40,000 (5 and 2).

## `7c8d7914`

The candidate after `1b3c9476`. The limits were 5 a part for champdou, 10 and 5 for gen9doubles, 3 a part for the rest.

| Batch | Differ |
|---|---|
| champdou-dev-uniform-69400 | 4 of 20,000 |
| champdou-dev-mechanics-69400 | 6 of 20,000, over |
| gen9doubles-dev-uniform-250400 | 0 of 20,000 |
| gen9doubles-dev-mechanics-90400 | 3 of 20,000 |
| regmb, from 32400, uniform / mechanics | 1 / 0 of 5,000 |
| regmc, from 27400 | 0 / 0 of 5,000 |
| regmd, from 37400 | 1 / 0 of 5,000 |

No crash, refusal or timeout. It is the frozen engine of every row but champdou, whose final waits for the next version.
gen9singles, champou, champuu, champdraft, champ4v4draft, champ4v4uu, bssmc and bssmd had their batches on `1b3c9476`.
The 13 games champdou and gen9doubles missed differ on `1b3c9476` too, so none is a regression.

## `794de2b2`

The candidate for champdou's final. Scenario gate 21,563 of 21,563; reload gate no lost field.

Probe games of champdou (no score): mechanics from 500000, 10 of 60,000 differ (1, 3 and 6 a block of 20,000); uniform from
500000, 3 of 40,000 (1 and 2). No crash, refusal or timeout. Causes seen twice: a 0 PP Burn Up (mechanics 551773, uniform 517928),
Magic Room's setter fallen to Perish Song (mechanics 527358, 536986), Ally Switch handed on by Baton Pass (mechanics 548299, 552470).

Deciding batches of champdou, at most 5 a part:

| Batch | Differ |
|---|---|
| champdou-dev-uniform-89400 | 4 of 20,000 |
| champdou-dev-mechanics-89400 | 1 of 20,000 |

No crash, refusal or timeout.

Paired games against `7c8d7914` from 400000 (5,000 uniform, 5,000 mechanics and 4,000 tie games a row), misses on `794de2b2`:
regmd none; champ4v4uu 1 tie game; gen9singles 1 mechanics; champou 1 tie game; champuu 1 mechanics and 1 tie game; champdraft 1 tie game;
bssmc and bssmd none. The older engine misses each of them too.

## `4794ff5e`

The version after `794de2b2`: `allgens/gen9-after-c` with main and `allgens/gen9-three` merged in. The review found three rare
regressions in it (Trace with Truant, Trace beside Gulp Missile, Castform's name), so another commit replaces it. Paired games
against `794de2b2` from 600000 (5,000 uniform, 5,000 mechanics and 4,000 tie games a row) had nothing new in nine rows:

| Row | Uniform | Mechanics | Tie games (`794de2b2`) |
|---|---|---|---|
| gen9doubles | 0 | 0 | 1 (1) |
| champdou | 0 | 2 | 2 (3) |
| regmb | 0 | 0 | 0 (1) |
| champ4v4draft | 0 | 0 | 1 (2) |
| regmc | 1 | 0 | 2 (2) |
| regmd | 0 | 0 | 2 (2) |
| champ4v4uu | 1 | 0 | 0 (1) |
| gen9singles | 0 | 0 | 0 (0) |
| champou | 0 | 0 | 0 (1) |

No refusal, crash or timeout. champuu, champdraft, bssmc and bssmd weren't played.

## `9c9141c9`

`4794ff5e` with the review's three fixes. The reviewer's 42 cases: 29 match, the other 13 (Gulp Missile) differ on `794de2b2` too.
Paired games against `794de2b2` from 700000, as before, had nothing new:

| Row | Uniform | Mechanics | Tie games (`794de2b2`) |
|---|---|---|---|
| gen9doubles | 0 | 1 | 1 (2) |
| champdou | 0 | 1 | 2 (2) |
| champ4v4draft | 1 | 0 | 1 (1) |
| gen9singles | 0 | 1 | 0 (0) |
| champdraft | 0 | 0 | 0 (1) |

No refusal, crash or timeout. The other eight rows weren't played on it.

It is merged with main as `604abf02` on `allgens/final-trial`; the recheck of all 29 rows had 1 miss in 116,000 games (regmb mechanics 42489: Mirror Armor against a source at 0 HP), and it is now on main.
