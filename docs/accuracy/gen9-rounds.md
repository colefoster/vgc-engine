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
