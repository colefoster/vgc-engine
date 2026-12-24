# Accuracy in every generation

Written by `node tools/allgens/allgens.js scoreboard` from the seeds ledger. Do not edit by hand.

Random legal games played on the pinned Pokemon Showdown and replayed on the engine. A game counts only if every message matches, in order, with the input log. Every game asked for is in the score: crashes, timeouts, refused games and failures of the tool or of Showdown itself count as misses.

A row has two scores, and passes only if both do:

- **Uniform:** species, ability, moves and item are each uniform over what is legal for the Pokemon, and choices are uniform over everything Showdown accepts.
- **Mechanics:** teams lean on items that go with the species, and players use Megas, Z-Moves, Dynamax and so on at set rates, because uniform games rarely get to them.

Each needs a final: 20,000 games on seeds nobody has used or read, with at most 12 misses. There is one final for each part and engine commit. After one that didn't pass, the next needs a newer engine commit and a development batch as large and as good. The row also needs, on the same engine commit and with today's tool, pool and Showdown:

- a passing scenario for every legal move and ability, in which it had its effect (`SCENARIOS.md`). Names proven to have none in the row, in `tools/allgens/listed.json`, need a matching game with them in play, and are counted apart as "listed"
- the full test suite, with the Python wheel's

A `dev` score comes from a smaller batch whose misses may be read, and never passes. A row that passed turns to `regressed` when a later development batch, on an engine that includes the one that passed, has too many misses.

| Row | Uniform | Mechanics | Games | Showdown | Engine | Scenarios | Passes | Date | What is missing |
|---|---:|---:|---|---|---|---:|---|---|---|
| Gen 1 singles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 164/164 `8a333eb6` | no | 2026-12-24 | no uniform final; no mechanics final |
| Gen 2 singles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 250/250 `8a333eb6` | no | 2026-12-24 | no uniform final; no mechanics final |
| Gen 3 singles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 425/429 `8a333eb6`, 3 of them listed | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 425/429 |
| Gen 4 singles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 582/589 `8a333eb6`, 4 of them listed | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 582/589 |
| Gen 5 singles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 712/722 `8a333eb6`, 3 of them listed | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 712/722 |
| Gen 6 singles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 798/808 `8a333eb6`, 3 of them listed | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 798/808 |
| Gen 7 singles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 926/941 `8a333eb6`, 3 of them listed | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 926/941 |
| Gen 8 singles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 923/938 `8a333eb6`, 4 of them listed | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 923/938 |
| Gen 9 singles | 100.00% dev | 99.80% dev | 1000 | `fffbaec2` | `041da0b2` | 0/957 (not run), 0 of them listed | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/957 |
| Gen 3 doubles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 429/429 `8a333eb6`, 3 of them listed | no | 2026-12-24 | no uniform final; no mechanics final |
| Gen 4 doubles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 589/589 `8a333eb6`, 4 of them listed | no | 2026-12-24 | no uniform final; no mechanics final |
| Gen 5 doubles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 722/722 `8a333eb6`, 3 of them listed | no | 2026-12-24 | no uniform final; no mechanics final |
| Gen 6 doubles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 808/808 `8a333eb6`, 3 of them listed | no | 2026-12-24 | no uniform final; no mechanics final |
| Gen 7 doubles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 941/941 `8a333eb6`, 3 of them listed | no | 2026-12-24 | no uniform final; no mechanics final |
| Gen 8 doubles | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `8a333eb6` | 938/938 `8a333eb6`, 4 of them listed | no | 2026-12-24 | no uniform final; no mechanics final |
| Gen 9 doubles | 99.70% dev | 99.95% dev | 2000 | `fffbaec2` | `3120899a` | 0/957 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/957 |
| Champions Reg M-B VGC | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 695/695 `638db243` | no | 2026-12-24 | no uniform final; no mechanics final |
| Champions Reg M-C VGC | 99.80% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 0/725 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/725 |
| Champions Reg M-D VGC | 99.80% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 0/748 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/748 |
| Champions Reg M-C BSS | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 0/725 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/725 |
| Champions Reg M-D BSS | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 0/748 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/748 |
| Champions OU | 99.70% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 0/724 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/724 |
| Champions UU | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 0/664 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/664 |
| Champions Draft | 99.80% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 0/739 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/739 |
| Champions National Dex | 0.00% dev | 0.25% dev | 400 | `fffbaec2` | `b7d9c679` | 0/1102 (not run), 0 of them listed | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/1102 |
| Champions NatDex Draft | 5.25% dev | 0.00% dev | 400 | `fffbaec2` | `b7d9c679` | 0/1137 (not run), 0 of them listed | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/1137 |
| Champions Doubles OU | 99.85% dev | 99.95% dev | 2000 | `fffbaec2` | `3120899a` | 0/736 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/736 |
| Champions 4v4 Doubles Draft | 99.90% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 0/748 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/748 |
| Champions 4v4 Doubles UU | 100.00% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 668/668 `638db243` | no | 2026-12-24 | no uniform final; no mechanics final |

## Finals

Every final ever opened, whatever became of it.
None yet.

## Voided batches

Development batches that were voided. A bad one still counts against a row that passed.

| Batch | Engine | Misses | Voided | Why |
|---|---|---:|---|---|
| regmd-dev-0 | `2c00b598` | 8 of 400 | 2026-12-24 | diagnostic: played without shiny Pokemon and cosmetic formes |
| regi-dev-0 | `2c00b598` | 11 of 400 | 2026-12-24 | diagnostic: played without shiny Pokemon and cosmetic formes |
| gen9singles-dev-0 | `2c00b598` | 8 of 400 | 2026-12-24 | diagnostic: played without shiny Pokemon and cosmetic formes |
| bssmd-dev-0 | `2c00b598` | 1 of 400 | 2026-12-24 | diagnostic: played without shiny Pokemon and cosmetic formes |
| gen1singles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen2singles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen3singles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen4singles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen5singles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen6singles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen7singles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen8singles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen9singles-dev-400 | `2c00b598` | 144 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen3doubles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen4doubles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen5doubles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen6doubles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen7doubles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen8doubles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen9doubles-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| regmb-dev-0 | `2c00b598` | 150 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| regmc-dev-0 | `2c00b598` | 141 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| regmd-dev-400 | `2c00b598` | 148 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| bssmc-dev-0 | `2c00b598` | 133 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| bssmd-dev-400 | `2c00b598` | 143 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen9singles-dev-800 | `2c00b598` | 52 of 2000 | 2026-12-24 | diagnostic: played without shiny Pokemon and cosmetic formes |
| gen9du-dev-0 | `2c00b598` | 111 of 2000 | 2026-12-24 | diagnostic: played without shiny Pokemon and cosmetic formes |
| regmd-dev-800 | `2c00b598` | 37 of 2000 | 2026-12-24 | diagnostic: played without shiny Pokemon and cosmetic formes |
| bssmd-dev-800 | `2c00b598` | 5 of 2000 | 2026-12-24 | diagnostic: played without shiny Pokemon and cosmetic formes |
| gen1singles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen2singles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen3singles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen4singles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen5singles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen6singles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen7singles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen8singles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen9singles-dev-2800 | `2c00b598` | 128 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen3doubles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen4doubles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen5doubles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen6doubles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen7doubles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen8doubles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen9doubles-dev-400 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| regmb-dev-400 | `2c00b598` | 137 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| regmc-dev-400 | `2c00b598` | 140 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| regmd-dev-2800 | `2c00b598` | 134 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| bssmc-dev-400 | `2c00b598` | 128 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| bssmd-dev-2800 | `2c00b598` | 131 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen1singles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen2singles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen3singles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen4singles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen5singles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen6singles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen7singles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen8singles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen9singles-dev-3200 | `2c00b598` | 121 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen3doubles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen4doubles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen5doubles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen6doubles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen7doubles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen8doubles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen9doubles-dev-800 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| regmb-dev-800 | `2c00b598` | 144 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| regmc-dev-800 | `2c00b598` | 130 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| regmd-dev-3200 | `2c00b598` | 134 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| bssmc-dev-800 | `2c00b598` | 124 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| bssmd-dev-3200 | `2c00b598` | 129 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| champou-dev-0 | `2c00b598` | 0 of 60 | 2026-12-24 | diagnostic: played without shiny Pokemon and cosmetic formes |
| champnd-dev-0 | `2c00b598` | 60 of 60 | 2026-12-24 | diagnostic: played without shiny Pokemon and cosmetic formes |
| champdou-dev-0 | `2c00b598` | 5 of 60 | 2026-12-24 | diagnostic: played without shiny Pokemon and cosmetic formes |
| regmdbo3-dev-0 | `2c00b598` | 60 of 60 | 2026-12-24 | diagnostic: played without shiny Pokemon and cosmetic formes |
| champou-dev-60 | `2c00b598` | 135 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| champuu-dev-0 | `2c00b598` | 124 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| champdraft-dev-0 | `2c00b598` | 149 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| champnd-dev-60 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| champnddraft-dev-0 | `2c00b598` | 400 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| champdou-dev-60 | `2c00b598` | 158 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| champ4v4draft-dev-0 | `2c00b598` | 149 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| champ4v4uu-dev-0 | `2c00b598` | 128 of 400 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| gen9singles-dev-3600 | `2c00b598` | 74 of 200 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |
| regmd-dev-3600 | `2c00b598` | 82 of 200 | 2026-12-24 | made with the old comparer, which left out the input log and message order; games had no parts |

## Top causes

First differences in the newest development batches. The causes of a final are not listed: reading them would spend its seeds.

| Row | Uniform | Mechanics |
|---|---|---|
| Gen 1 singles |  |  |
| Gen 2 singles |  |  |
| Gen 3 singles |  |  |
| Gen 4 singles |  |  |
| Gen 5 singles |  |  |
| Gen 6 singles |  |  |
| Gen 7 singles |  |  |
| Gen 8 singles |  |  |
| Gen 9 singles |  | log: \|split\| vs \|-activate\| (ability: Hydration): 1; log: \|\| vs \|-activate\| (ability: Dancer): 1 |
| Gen 3 doubles |  |  |
| Gen 4 doubles |  |  |
| Gen 5 doubles |  |  |
| Gen 6 doubles |  |  |
| Gen 7 doubles |  |  |
| Gen 8 doubles |  |  |
| Gen 9 doubles | log: \|-hitcount\| vs \|move\| (Fly): 1; log: \|-ability\| vs \|-enditem\| (Rattled): 1; log: \|faint\| vs \|split\|: 1 | log: \|-item\| vs \|turn\| (Air Balloon): 1 |
| Champions Reg M-B VGC |  |  |
| Champions Reg M-C VGC | log: \|-block\| vs \|cant\| (recharge): 1; log: \|move\| differs (Trick): 1 | log: \|-damage\| differs: 1 |
| Champions Reg M-D VGC | log: \|-damage\| differs: 2 | log: \|move\| differs (Fire Fang): 1 |
| Champions Reg M-C BSS |  |  |
| Champions Reg M-D BSS |  |  |
| Champions OU | log: \|\| vs \|turn\|: 1; log: \|-ability\| vs \|split\| (Unnerve): 1; request: active[].moves[].disabled: 1 |  |
| Champions UU |  |  |
| Champions Draft | log: \|\| vs \|turn\|: 1; log: \|-fieldend\| differs (move: Magic Room): 1 |  |
| Champions National Dex | request: side.pokemon[].condition: 277; log: \|poke\| differs: 123 | request: side.pokemon[].condition: 266; log: \|poke\| differs: 130; request: side.pokemon[].moves[]: 2 |
| Champions NatDex Draft | log: \|poke\| differs: 120; request: side.pokemon[].moves[]: 58; log: \|-damage\| differs: 16 | request: active[].canZMove: 196; log: \|poke\| differs: 106; request: side.pokemon[].moves[]: 67 |
| Champions Doubles OU | log: \|-unboost\| differs (spe): 1; log: \|faint\| vs \|split\|: 1; log: \|-unboost\| vs \|-enditem\| (atk): 1 | log: \|-hitcount\| vs \|-activate\| (confusion): 1 |
| Champions 4v4 Doubles Draft | log: \|-immune\| vs \|-fail\| (ability: Insomnia): 1 | log: \|move\| vs \|-ability\| (Psyshock): 1 |
| Champions 4v4 Doubles UU |  | log: \|cant\| vs \|move\| (move: Throat Chop): 1 |

## Coverage

Out of what is legal in the row, how much the batch above exercised: species seen on the field, moves used, abilities and items whose code had an effect or that the log named. Then formes that exist only in battle, Z-Moves and Max Moves by name, and how often each mechanic was used.

| Row | Part | Species, moves, abilities, items | Mechanics |
|---|---|---|---|
| Gen 1 singles | uniform | 151/151, 164/164 |  |
| Gen 1 singles | mechanics | 151/151, 164/164 |  |
| Gen 2 singles | uniform | 251/251, 250/250, 42/62 |  |
| Gen 2 singles | mechanics | 251/251, 249/250, 45/62 |  |
| Gen 3 singles | uniform | 389/389, 351/353, 76/76, 90/106 | formes 3/3 |
| Gen 3 singles | mechanics | 389/389, 352/353, 72/76, 90/106 | formes 3/3 |
| Gen 4 singles | uniform | 526/526, 455/466, 121/123, 204/210 | formes 4/4 |
| Gen 4 singles | mechanics | 526/526, 457/466, 114/123, 204/210 | formes 3/4 |
| Gen 5 singles | uniform | 695/695, 543/558, 157/164, 232/239 | formes 5/6 |
| Gen 5 singles | mechanics | 695/695, 537/558, 145/164, 226/239 | formes 3/6 |
| Gen 6 singles | uniform | 801/801, 590/617, 176/186, 279/284 | formes 11/57, mega 5 |
| Gen 6 singles | mechanics | 801/801, 580/617, 167/186, 269/284 | formes 55/57, mega 193, primal 13 |
| Gen 7 singles | uniform | 950/950, 616/673, 207/227, 325/339 | formes 12/64, Z-Moves 17/35, zmove 75, mega 1 |
| Gen 7 singles | mechanics | 950/950, 628/673, 196/227, 273/339 | formes 43/64, Z-Moves 28/35, zmove 1495, mega 46, primal 4, ultraburst 3 |
| Gen 8 singles | uniform | 767/767, 594/643, 221/243, 335/354 | formes 37/47, Max Moves 28/52, dynamax 1932, gigantamax 59 |
| Gen 8 singles | mechanics | 767/767, 582/643, 218/243, 319/354 | formes 42/47, Max Moves 34/52, dynamax 1901, gigantamax 63 |
| Gen 9 singles | uniform | 895/895, 609/684, 235/267, 248/249 | formes 12/16, tera 2000 |
| Gen 9 singles | mechanics | 895/895, 615/684, 225/267, 243/249 | formes 13/16, tera 1962 |
| Gen 3 doubles | uniform | 389/389, 348/353, 72/76, 87/106 | formes 3/3 |
| Gen 3 doubles | mechanics | 389/389, 352/353, 71/76, 87/106 | formes 3/3 |
| Gen 4 doubles | uniform | 526/526, 452/466, 119/123, 203/210 | formes 4/4 |
| Gen 4 doubles | mechanics | 526/526, 459/466, 117/123, 205/210 | formes 4/4 |
| Gen 5 doubles | uniform | 695/695, 539/558, 160/164, 234/239 | formes 6/6, swap 10 |
| Gen 5 doubles | mechanics | 695/695, 541/558, 151/164, 235/239 | formes 5/6, swap 19 |
| Gen 6 doubles | uniform | 801/801, 580/617, 176/186, 279/284 | formes 6/57, swap 11 |
| Gen 6 doubles | mechanics | 801/801, 589/617, 174/186, 274/284 | formes 55/57, mega 212, swap 31, primal 10 |
| Gen 7 doubles | uniform | 950/950, 624/673, 211/227, 329/339 | formes 13/64, Z-Moves 16/35, swap 74, zmove 69, mega 1 |
| Gen 7 doubles | mechanics | 950/950, 638/673, 217/227, 281/339 | formes 42/64, Z-Moves 35/35, swap 212, zmove 1557, mega 48, ultraburst 3 |
| Gen 8 doubles | uniform | 767/767, 574/643, 227/243, 336/354 | formes 30/47, Max Moves 32/52, dynamax 1950, swap 93, gigantamax 48 |
| Gen 8 doubles | mechanics | 767/767, 590/643, 230/243, 335/354 | formes 35/47, Max Moves 31/52, dynamax 1921, swap 185, gigantamax 62 |
| Gen 9 doubles | uniform | 895/895, 643/684, 254/267, 249/249 | formes 13/16, tera 3999, swap 39 |
| Gen 9 doubles | mechanics | 895/895, 653/684, 250/267, 249/249 | formes 15/16, tera 3963, swap 62 |
| Champions Reg M-B VGC | uniform | 264/264, 471/495, 164/186, 148/148 | formes 19/83, swap 41, mega 12 |
| Champions Reg M-B VGC | mechanics | 264/264, 475/495, 171/186, 148/148 | formes 83/83, mega 653, swap 78 |
| Champions Reg M-C VGC | uniform | 293/293, 484/510, 180/202, 166/166 | formes 17/89, mega 10, swap 36 |
| Champions Reg M-C VGC | mechanics | 293/293, 484/510, 182/202, 166/166 | formes 89/89, mega 653, swap 87 |
| Champions Reg M-D VGC | uniform | 319/319, 492/520, 190/213, 177/178 | formes 16/95, swap 34, mega 9 |
| Champions Reg M-D VGC | mechanics | 319/319, 494/520, 192/213, 177/178 | formes 95/95, mega 663, swap 56 |
| Champions Reg M-C BSS | uniform | 293/293, 473/510, 164/202, 160/166 | formes 12/89, mega 5 |
| Champions Reg M-C BSS | mechanics | 293/293, 482/510, 160/202, 161/166 | formes 87/89, mega 526 |
| Champions Reg M-D BSS | uniform | 319/319, 488/520, 173/213, 173/178 | formes 16/95, mega 10 |
| Champions Reg M-D BSS | mechanics | 319/319, 482/520, 170/213, 169/178 | formes 94/95, mega 504 |
| Champions OU | uniform | 315/315, 491/502, 186/207, 173/173 | formes 21/93, mega 17 |
| Champions OU | mechanics | 315/315, 483/502, 183/207, 173/173 | formes 84/93, mega 835 |
| Champions UU | uniform | 258/258, 464/468, 168/182, 173/173 | formes 12/79, mega 7 |
| Champions UU | mechanics | 258/258, 461/468, 161/182, 172/173 | formes 59/79, mega 768 |
| Champions Draft | uniform | 319/319, 503/513, 188/211, 177/177 | formes 20/95, mega 15 |
| Champions Draft | mechanics | 319/319, 500/513, 193/211, 177/177 | formes 94/95, mega 843 |
| Champions National Dex | uniform | 1145/1172, 626/809, 204/276, 284/490 | formes 11/111 |
| Champions National Dex | mechanics | 1125/1172, 619/809, 197/276, 247/490 | formes 58/111, mega 83 |
| Champions NatDex Draft | uniform | 1210/1234, 637/821, 236/296, 350/528 | formes 11/121, zmove 20 |
| Champions NatDex Draft | mechanics | 1198/1234, 655/821, 227/296, 214/528 | formes 44/121, mega 39, zmove 651, primal 1 |
| Champions Doubles OU | uniform | 316/316, 510/511, 200/209, 178/178 | formes 37/95, mega 33, swap 103 |
| Champions Doubles OU | mechanics | 316/316, 506/511, 204/209, 178/178 | formes 95/95, mega 1853, swap 216 |
| Champions 4v4 Doubles Draft | uniform | 319/319, 493/520, 184/213, 177/178 | formes 15/95, mega 10, swap 25 |
| Champions 4v4 Doubles Draft | mechanics | 319/319, 482/520, 187/213, 175/178 | formes 93/95, mega 667, swap 71 |
| Champions 4v4 Doubles UU | uniform | 242/242, 466/478, 160/176, 144/144 | formes 23/78, swap 44, mega 18 |
| Champions 4v4 Doubles UU | mechanics | 242/242, 466/478, 161/176, 144/144 | formes 68/78, mega 648, swap 90 |

## Formats

The exact `formatid` of each row, with Showdown custom rules after `@@@`. `tools/allgens/README.md` says why each was chosen.

| Row | Format |
|---|---|
| Gen 1 singles | `gen1ubers@@@!Standard,Standard AG` |
| Gen 2 singles | `gen2ubers@@@!Standard,Standard AG` |
| Gen 3 singles | `gen3draft@@@!Standard Draft,Standard AG,+Assist` |
| Gen 4 singles | `gen4anythinggoes` |
| Gen 5 singles | `gen5ubers@@@!Standard,!Sleep Clause Mod,Standard AG` |
| Gen 6 singles | `gen6anythinggoes` |
| Gen 7 singles | `gen7anythinggoes` |
| Gen 8 singles | `gen8anythinggoes` |
| Gen 9 singles | `gen9anythinggoes` |
| Gen 3 doubles | `gen3doublesou@@@!Sleep Clause Mod,!Species Clause,!Nickname Clause,!OHKO Clause,!Evasion Items Clause,!Evasion Moves Clause,+Uber,+Quick Claw,+Soul Dew,+Explosion,+Self-Destruct,+Swagger` |
| Gen 4 doubles | `gen4vgc2010@@@!Flat Rules,Standard AG,+Soul Dew` |
| Gen 5 doubles | `gen5vgc2013@@@!Flat Rules,Standard AG,+Chatot,+Dark Void,+Sky Drop,+Soul Dew` |
| Gen 6 doubles | `gen6battlespotdoubles@@@!Flat Rules,!Min Source Gen,Standard AG,+Soul Dew` |
| Gen 7 doubles | `gen7battlespotdoubles@@@!Flat Rules,!Min Source Gen,Standard AG,+Battle Bond` |
| Gen 8 doubles | `gen8doublesubers@@@!Species Clause,!Nickname Clause,!OHKO Clause,!Evasion Moves Clause` |
| Gen 9 doubles | `gen9doublesubers@@@!Species Clause,!Nickname Clause,!OHKO Clause,!Evasion Moves Clause` |
| Champions Reg M-B VGC | `gen9championsvgc2026regmb` |
| Champions Reg M-C VGC | `gen9championsvgc2026regmc` |
| Champions Reg M-D VGC | `gen9championsvgc2026regmd` |
| Champions Reg M-C BSS | `gen9championsbssregmc` |
| Champions Reg M-D BSS | `gen9championsbssregmd` |
| Champions OU | `gen9championsou` |
| Champions UU | `gen9championsuu` |
| Champions Draft | `gen9championsdraft` |
| Champions National Dex | `gen9championsnationaldex` |
| Champions NatDex Draft | `gen9championsnatdexdraft` |
| Champions Doubles OU | `gen9championsdoublesou` |
| Champions 4v4 Doubles Draft | `gen9champions4v4doublesdraft` |
| Champions 4v4 Doubles UU | `gen9champions4v4doublesuu` |
