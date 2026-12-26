# Accuracy in every generation

Written by `node tools/allgens/allgens.js scoreboard` from the seeds ledger. Do not edit by hand.

Random legal games played on the pinned Pokemon Showdown and replayed on the engine. A game counts only if every message matches, in order, with the input log. Every game asked for is in the score: crashes, timeouts, refused games and failures of the tool or of Showdown itself count as misses.

A row has two scores, and passes only if both do:

- **Uniform:** species, ability, moves and item are each uniform over what is legal for the Pokemon, and choices are uniform over everything Showdown accepts.
- **Mechanics:** teams lean on items that go with the species, and players use Megas, Z-Moves, Dynamax and so on at set rates, because uniform games rarely get to them.

Each needs a final: 20,000 games on seeds nobody has used or read, with at most 12 misses. There is one final for each part and engine commit. After one that didn't pass, the next needs a newer engine commit and a development batch as large and as good. The row also needs, on the same engine commit and with today's tool, pool and Showdown:

- a passing scenario for every legal move and ability, in which it had its effect (`SCENARIOS.md`). Names proven to have none in the row, in `tools/allgens/listed.json`, need a matching game with them in play, and are counted apart as "listed". A name that Showdown allows but no legal team can have needs none, and is named under "Names no legal team can have"
- the full test suite, with the Python wheel's

**Other scenarios** are the extra ones, for effect handlers and for rare lines of Showdown's code, that pass on the engine named under Scenarios. A row does not need them to pass, so look here too when it says "yes"; `SCENARIOS.md` has the names of those that fail.

A `dev` score comes from a smaller batch whose misses may be read, and never passes. A row that passed turns to `regressed` when a later development batch, on an engine that includes the one that passed, has too many misses, or when a scenario it needs fails on an engine that includes it, until one that includes the failing engine passes, or in the newest run of all.

| Row | Uniform | Mechanics | Games | Showdown | Engine | Scenarios | Other scenarios | Passes | Date | What is missing |
|---|---:|---:|---|---|---|---:|---:|---|---|---|
| Gen 1 singles | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `8a333eb6` | 164/164 `8a333eb6` | 14/14 | **yes** | 2026-12-25 |  |
| Gen 2 singles | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `8a333eb6` | 250/250 `8a333eb6` | 93/93 | **yes** | 2026-12-25 |  |
| Gen 3 singles | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `8a333eb6` | 429/429 `8a333eb6`, 4 of them listed | 158/158 | **yes** | 2026-12-25 |  |
| Gen 4 singles | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `8a333eb6` | 589/589 `8a333eb6`, 8 of them listed | 270/270 | **yes** | 2026-12-25 |  |
| Gen 5 singles | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `8a333eb6` | 722/722 `8a333eb6`, 5 of them listed | 349/349 | **yes** | 2026-12-25 |  |
| Gen 6 singles | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `8a333eb6` | 808/808 `8a333eb6`, 7 of them listed | 418/418 | **yes** | 2026-12-25 |  |
| Gen 7 singles | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `8a333eb6` | 941/941 `8a333eb6`, 5 of them listed | 489/489 | **yes** | 2026-12-25 |  |
| Gen 8 singles | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `8a333eb6` | 938/938 `8a333eb6`, 7 of them listed | 390/390 | **yes** | 2026-12-25 |  |
| Gen 9 singles | 99.98% final | 99.99% final | 20000 | `fffbaec2` | `9d9728a8` | 957/957 `9d9728a8`, 11 of them listed | 469/469 | **yes** | 2026-12-26 |  |
| Gen 3 doubles | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `8a333eb6` | 429/429 `8a333eb6`, 3 of them listed | 144/144 | **yes** | 2026-12-25 |  |
| Gen 4 doubles | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `8a333eb6` | 589/589 `8a333eb6`, 4 of them listed | 249/249 | **yes** | 2026-12-25 |  |
| Gen 5 doubles | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `8a333eb6` | 722/722 `8a333eb6`, 3 of them listed | 301/301 | **yes** | 2026-12-25 |  |
| Gen 6 doubles | 100.00% final | 99.99% final | 20000 | `fffbaec2` | `8a333eb6` | 808/808 `8a333eb6`, 3 of them listed | 381/381 | **yes** | 2026-12-25 |  |
| Gen 7 doubles | 100.00% final | 99.99% final | 20000 | `fffbaec2` | `8a333eb6` | 941/941 `8a333eb6`, 3 of them listed | 477/477 | **yes** | 2026-12-25 |  |
| Gen 8 doubles | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `8a333eb6` | 938/938 `8a333eb6`, 4 of them listed | 359/359 | **yes** | 2026-12-25 |  |
| Gen 9 doubles | 99.99% final | 99.98% final | 20000 | `fffbaec2` | `9d9728a8` | 957/957 `9d9728a8`, 2 of them listed | 434/434 | **yes** | 2026-12-26 |  |
| Champions Reg M-B VGC | 99.99% final | 99.99% final | 20000 | `fffbaec2` | `9d9728a8` | 695/695 `9d9728a8` | 318/318 | **yes** | 2026-12-26 |  |
| Champions Reg M-C VGC | 99.99% final | 100.00% final | 20000 | `fffbaec2` | `9d9728a8` | 725/725 `9d9728a8` | 372/372 | **yes** | 2026-12-26 |  |
| Champions Reg M-D VGC | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `9d9728a8` | 748/748 `9d9728a8` | 372/372 | **yes** | 2026-12-26 |  |
| Champions Reg M-C BSS | 100.00% final | 99.99% final | 20000 | `fffbaec2` | `9d9728a8` | 725/725 `9d9728a8`, 8 of them listed | 390/390 | **yes** | 2026-12-26 |  |
| Champions Reg M-D BSS | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `9d9728a8` | 748/748 `9d9728a8`, 9 of them listed | 407/407 | **yes** | 2026-12-26 |  |
| Champions OU | 99.99% final | 100.00% final | 20000 | `fffbaec2` | `9d9728a8` | 724/724 `9d9728a8`, 9 of them listed | 376/376 | **yes** | 2026-12-26 |  |
| Champions UU | 99.98% final | 100.00% final | 20000 | `fffbaec2` | `9d9728a8` | 664/664 `9d9728a8`, 7 of them listed | 378/378 | **yes** | 2026-12-26 |  |
| Champions Draft | 99.99% final | 100.00% final | 20000 | `fffbaec2` | `9d9728a8` | 739/739 `9d9728a8`, 9 of them listed | 392/392 | **yes** | 2026-12-26 |  |
| Champions National Dex | 100.00% final | 100.00% final | 20000 | `fffbaec2` | `3fe8aaac` | 1098/1098 `3fe8aaac`, 11 of them listed; 4 names not needed | 675/675 | **yes** | 2026-12-25 |  |
| Champions NatDex Draft | 100.00% final | 99.99% final | 20000 | `fffbaec2` | `3fe8aaac` | 1132/1132 `3fe8aaac`, 9 of them listed; 5 names not needed | 675/675 | **yes** | 2026-12-25 |  |
| Champions Doubles OU | 99.98% final | 99.97% final | 20000 | `fffbaec2` | `53b94b86` | 736/736 `53b94b86` | 357/357 | **yes** | 2026-12-26 |  |
| Champions 4v4 Doubles Draft | 100.00% final | 99.99% final | 20000 | `fffbaec2` | `9d9728a8` | 748/748 `9d9728a8` | 382/382 | **yes** | 2026-12-26 |  |
| Champions 4v4 Doubles UU | 99.99% final | 100.00% final | 20000 | `fffbaec2` | `9d9728a8` | 668/668 `9d9728a8` | 312/312 | **yes** | 2026-12-26 |  |

## Names no legal team can have

Showdown allows these names in the row, but no legal team can ever have them in play, so the row needs no scenario for them and they are not in its numbers. `tools/allgens/lib/impossible.js` checks that on the pinned Showdown each time this file is written: its validator refuses the ability on every species and forme, nothing in the code of a battle can hand it out, and it never turns up in aimed games. If the check fails, the names count as missing again.

| Row | Name | | Why |
|---|---|---|---|
| Champions National Dex | `embodyaspectteal` | Showdown allows the name, no legal team can have it | Only Ogerpon-Teal-Tera has it, a forme that Ogerpon takes when it Terastallizes, and nothing can Terastallize in the Champions mod. |
| Champions National Dex | `embodyaspectwellspring` | Showdown allows the name, no legal team can have it | Only Ogerpon-Wellspring-Tera has it, a forme that Ogerpon takes when it Terastallizes, and nothing can Terastallize in the Champions mod. |
| Champions National Dex | `embodyaspectcornerstone` | Showdown allows the name, no legal team can have it | Only Ogerpon-Cornerstone-Tera has it, a forme that Ogerpon takes when it Terastallizes, and nothing can Terastallize in the Champions mod. |
| Champions National Dex | `teraformzero` | Showdown allows the name, no legal team can have it | Only Terapagos-Stellar has it, a forme that Terapagos takes when it Terastallizes, and nothing can Terastallize in the Champions mod. |
| Champions NatDex Draft | `embodyaspectteal` | Showdown allows the name, no legal team can have it | Only Ogerpon-Teal-Tera has it, a forme that Ogerpon takes when it Terastallizes, and nothing can Terastallize in the Champions mod. |
| Champions NatDex Draft | `embodyaspectwellspring` | Showdown allows the name, no legal team can have it | Only Ogerpon-Wellspring-Tera has it, a forme that Ogerpon takes when it Terastallizes, and nothing can Terastallize in the Champions mod. |
| Champions NatDex Draft | `embodyaspecthearthflame` | Showdown allows the name, no legal team can have it | Only Ogerpon-Hearthflame-Tera has it, a forme that Ogerpon takes when it Terastallizes, and nothing can Terastallize in the Champions mod. |
| Champions NatDex Draft | `embodyaspectcornerstone` | Showdown allows the name, no legal team can have it | Only Ogerpon-Cornerstone-Tera has it, a forme that Ogerpon takes when it Terastallizes, and nothing can Terastallize in the Champions mod. |
| Champions NatDex Draft | `teraformzero` | Showdown allows the name, no legal team can have it | Only Terapagos-Stellar has it, a forme that Terapagos takes when it Terastallizes, and nothing can Terastallize in the Champions mod. |

## Finals

Every final ever opened, whatever became of it.

| Row | Part | Attempt | Engine | Opened | Result | Misses | Fixed before it |
|---|---|---:|---|---|---|---:|---|
| Gen 1 singles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 1 singles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 2 singles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 2 singles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 3 singles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 3 singles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 4 singles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 4 singles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 5 singles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 5 singles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 6 singles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 6 singles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 7 singles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 7 singles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 8 singles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 8 singles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 9 singles | uniform | 1 | `9d9728a8` | 2026-12-26 | passed | 3 of 20000 |  |
| Gen 9 singles | mechanics | 1 | `9d9728a8` | 2026-12-26 | passed | 2 of 20000 |  |
| Gen 3 doubles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 3 doubles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 4 doubles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 4 doubles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 5 doubles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 5 doubles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 6 doubles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 6 doubles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 2 of 20000 |  |
| Gen 7 doubles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 7 doubles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 1 of 20000 |  |
| Gen 8 doubles | uniform | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 8 doubles | mechanics | 1 | `8a333eb6` | 2026-12-25 | passed | 0 of 20000 |  |
| Gen 9 doubles | uniform | 1 | `9d9728a8` | 2026-12-26 | passed | 2 of 20000 |  |
| Gen 9 doubles | mechanics | 1 | `9d9728a8` | 2026-12-26 | passed | 4 of 20000 |  |
| Champions Reg M-B VGC | uniform | 1 | `9d9728a8` | 2026-12-26 | passed | 1 of 20000 |  |
| Champions Reg M-B VGC | mechanics | 1 | `9d9728a8` | 2026-12-26 | passed | 1 of 20000 |  |
| Champions Reg M-C VGC | uniform | 1 | `9d9728a8` | 2026-12-26 | passed | 1 of 20000 |  |
| Champions Reg M-C VGC | mechanics | 1 | `9d9728a8` | 2026-12-26 | passed | 0 of 20000 |  |
| Champions Reg M-D VGC | uniform | 1 | `9d9728a8` | 2026-12-26 | passed | 0 of 20000 |  |
| Champions Reg M-D VGC | mechanics | 1 | `9d9728a8` | 2026-12-26 | passed | 0 of 20000 |  |
| Champions Reg M-C BSS | uniform | 1 | `9d9728a8` | 2026-12-26 | passed | 0 of 20000 |  |
| Champions Reg M-C BSS | mechanics | 1 | `9d9728a8` | 2026-12-26 | passed | 1 of 20000 |  |
| Champions Reg M-D BSS | uniform | 1 | `9d9728a8` | 2026-12-26 | passed | 0 of 20000 |  |
| Champions Reg M-D BSS | mechanics | 1 | `9d9728a8` | 2026-12-26 | passed | 0 of 20000 |  |
| Champions OU | uniform | 1 | `9d9728a8` | 2026-12-26 | passed | 2 of 20000 |  |
| Champions OU | mechanics | 1 | `9d9728a8` | 2026-12-26 | passed | 0 of 20000 |  |
| Champions UU | uniform | 1 | `9d9728a8` | 2026-12-26 | passed | 3 of 20000 |  |
| Champions UU | mechanics | 1 | `9d9728a8` | 2026-12-26 | passed | 0 of 20000 |  |
| Champions Draft | uniform | 1 | `9d9728a8` | 2026-12-26 | passed | 1 of 20000 |  |
| Champions Draft | mechanics | 1 | `9d9728a8` | 2026-12-26 | passed | 0 of 20000 |  |
| Champions National Dex | uniform | 1 | `3fe8aaac` | 2026-12-25 | passed | 0 of 20000 |  |
| Champions National Dex | mechanics | 1 | `3fe8aaac` | 2026-12-25 | passed | 0 of 20000 |  |
| Champions NatDex Draft | uniform | 1 | `3fe8aaac` | 2026-12-25 | passed | 0 of 20000 |  |
| Champions NatDex Draft | mechanics | 1 | `3fe8aaac` | 2026-12-25 | passed | 1 of 20000 |  |
| Champions Doubles OU | uniform | 1 | `53b94b86` | 2026-12-26 | passed | 4 of 20000 |  |
| Champions Doubles OU | mechanics | 1 | `53b94b86` | 2026-12-26 | passed | 5 of 20000 |  |
| Champions 4v4 Doubles Draft | uniform | 1 | `9d9728a8` | 2026-12-26 | passed | 0 of 20000 |  |
| Champions 4v4 Doubles Draft | mechanics | 1 | `9d9728a8` | 2026-12-26 | passed | 1 of 20000 |  |
| Champions 4v4 Doubles UU | uniform | 1 | `9d9728a8` | 2026-12-26 | passed | 1 of 20000 |  |
| Champions 4v4 Doubles UU | mechanics | 1 | `9d9728a8` | 2026-12-26 | passed | 0 of 20000 |  |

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
| Gen 9 singles |  |  |
| Gen 3 doubles |  |  |
| Gen 4 doubles |  |  |
| Gen 5 doubles |  |  |
| Gen 6 doubles |  |  |
| Gen 7 doubles |  |  |
| Gen 8 doubles |  |  |
| Gen 9 doubles | log: \|-damage\| differs: 1 |  |
| Champions Reg M-B VGC |  |  |
| Champions Reg M-C VGC |  |  |
| Champions Reg M-D VGC |  | log: \|-damage\| differs: 1 |
| Champions Reg M-C BSS |  |  |
| Champions Reg M-D BSS |  |  |
| Champions OU |  |  |
| Champions UU |  |  |
| Champions Draft |  |  |
| Champions National Dex |  |  |
| Champions NatDex Draft |  |  |
| Champions Doubles OU |  |  |
| Champions 4v4 Doubles Draft |  |  |
| Champions 4v4 Doubles UU |  |  |

## Coverage

Out of what is legal in the row, how much the batch above exercised: species seen on the field, moves used, abilities and items whose code had an effect or that the log named. Then formes that exist only in battle, Z-Moves and Max Moves by name, and how often each mechanic was used.

| Row | Part | Species, moves, abilities, items | Mechanics |
|---|---|---|---|
| Gen 1 singles | uniform | 151/151, 164/164 |  |
| Gen 1 singles | mechanics | 151/151, 164/164 |  |
| Gen 2 singles | uniform | 251/251, 250/250, 62/62 |  |
| Gen 2 singles | mechanics | 251/251, 250/250, 62/62 |  |
| Gen 3 singles | uniform | 389/389, 353/353, 76/76, 106/106 | formes 3/3 |
| Gen 3 singles | mechanics | 389/389, 353/353, 76/76, 106/106 | formes 3/3 |
| Gen 4 singles | uniform | 526/526, 466/466, 123/123, 210/210 | formes 4/4 |
| Gen 4 singles | mechanics | 526/526, 466/466, 122/123, 210/210 | formes 4/4 |
| Gen 5 singles | uniform | 695/695, 558/558, 164/164, 239/239 | formes 6/6 |
| Gen 5 singles | mechanics | 695/695, 558/558, 164/164, 239/239 | formes 6/6 |
| Gen 6 singles | uniform | 801/801, 616/617, 186/186, 284/284 | formes 34/57, mega 44, primal 3 |
| Gen 6 singles | mechanics | 801/801, 617/617, 185/186, 284/284 | formes 57/57, mega 3790, primal 207 |
| Gen 7 singles | uniform | 950/950, 672/673, 225/227, 339/339 | formes 39/64, Z-Moves 19/35, zmove 1425, mega 36, ultraburst 1, primal 2 |
| Gen 7 singles | mechanics | 950/950, 672/673, 225/227, 339/339 | formes 64/64, Z-Moves 35/35, zmove 30410, mega 914, primal 41, ultraburst 52 |
| Gen 8 singles | uniform | 767/767, 643/643, 240/243, 354/354 | formes 46/47, Max Moves 52/52, dynamax 38841, gigantamax 1077 |
| Gen 8 singles | mechanics | 767/767, 643/643, 239/243, 354/354 | formes 47/47, Max Moves 52/52, dynamax 37981, gigantamax 1318 |
| Gen 9 singles | uniform | 895/895, 682/684, 261/267, 249/249 | formes 16/16, tera 39909 |
| Gen 9 singles | mechanics | 895/895, 684/684, 262/267, 249/249 | formes 16/16, tera 39285 |
| Gen 3 doubles | uniform | 389/389, 353/353, 76/76, 106/106 | formes 3/3 |
| Gen 3 doubles | mechanics | 389/389, 353/353, 76/76, 106/106 | formes 3/3 |
| Gen 4 doubles | uniform | 526/526, 466/466, 123/123, 210/210 | formes 4/4 |
| Gen 4 doubles | mechanics | 526/526, 466/466, 123/123, 210/210 | formes 4/4 |
| Gen 5 doubles | uniform | 695/695, 558/558, 164/164, 239/239 | formes 6/6, swap 168 |
| Gen 5 doubles | mechanics | 695/695, 558/558, 163/164, 239/239 | formes 6/6, swap 406 |
| Gen 6 doubles | uniform | 801/801, 617/617, 186/186, 284/284 | formes 38/57, mega 58, swap 236 |
| Gen 6 doubles | mechanics | 801/801, 617/617, 186/186, 284/284 | formes 57/57, mega 4103, primal 240, swap 627 |
| Gen 7 doubles | uniform | 950/950, 672/673, 227/227, 339/339 | formes 39/64, Z-Moves 18/35, zmove 1482, swap 1662, mega 44, ultraburst 1 |
| Gen 7 doubles | mechanics | 950/950, 673/673, 227/227, 339/339 | formes 64/64, Z-Moves 35/35, zmove 31227, swap 3436, mega 942, ultraburst 45, primal 50 |
| Gen 8 doubles | uniform | 767/767, 643/643, 243/243, 354/354 | formes 47/47, Max Moves 52/52, dynamax 38905, gigantamax 1064, swap 1908 |
| Gen 8 doubles | mechanics | 767/767, 643/643, 242/243, 354/354 | formes 47/47, Max Moves 52/52, dynamax 38313, swap 4215, gigantamax 1325 |
| Gen 9 doubles | uniform | 895/895, 683/684, 267/267, 249/249 | formes 14/16, tera 39989, swap 359 |
| Gen 9 doubles | mechanics | 895/895, 684/684, 266/267, 249/249 | formes 16/16, tera 39575, swap 655 |
| Champions Reg M-B VGC | uniform | 264/264, 495/495, 186/186, 148/148 | formes 82/83, swap 775, mega 283 |
| Champions Reg M-B VGC | mechanics | 264/264, 495/495, 186/186, 148/148 | formes 83/83, mega 13965, swap 1650 |
| Champions Reg M-C VGC | uniform | 293/293, 510/510, 202/202, 166/166 | formes 87/89, mega 266, swap 736 |
| Champions Reg M-C VGC | mechanics | 293/293, 510/510, 202/202, 166/166 | formes 89/89, mega 12894, swap 1437 |
| Champions Reg M-D VGC | uniform | 319/319, 520/520, 213/213, 178/178 | formes 94/95, swap 680, mega 256 |
| Champions Reg M-D VGC | mechanics | 319/319, 520/520, 213/213, 178/178 | formes 95/95, mega 13036, swap 1363 |
| Champions Reg M-C BSS | uniform | 293/293, 510/510, 200/202, 166/166 | formes 79/89, mega 187 |
| Champions Reg M-C BSS | mechanics | 293/293, 510/510, 200/202, 166/166 | formes 89/89, mega 9880 |
| Champions Reg M-D BSS | uniform | 319/319, 520/520, 209/213, 178/178 | formes 75/95, mega 164 |
| Champions Reg M-D BSS | mechanics | 319/319, 520/520, 209/213, 178/178 | formes 95/95, mega 9723 |
| Champions OU | uniform | 315/315, 502/502, 205/207, 173/173 | formes 83/93, mega 302 |
| Champions OU | mechanics | 315/315, 502/502, 204/207, 173/173 | formes 84/93, mega 16336 |
| Champions UU | uniform | 258/258, 468/468, 181/182, 173/173 | formes 59/79, mega 283 |
| Champions UU | mechanics | 258/258, 468/468, 181/182, 173/173 | formes 59/79, mega 14721 |
| Champions Draft | uniform | 319/319, 513/513, 208/211, 177/177 | formes 95/95, mega 367 |
| Champions Draft | mechanics | 319/319, 513/513, 209/211, 177/177 | formes 95/95, mega 17766 |
| Champions National Dex | uniform | 1172/1172, 796/809, 273/276, 490/490 | formes 34/111, mega 26 |
| Champions National Dex | mechanics | 1172/1172, 790/809, 270/276, 490/490 | formes 96/111, mega 4517 |
| Champions NatDex Draft | uniform | 1234/1234, 819/821, 291/296, 528/528 | formes 45/121, zmove 1063, mega 34, ultraburst 2, primal 1 |
| Champions NatDex Draft | mechanics | 1234/1234, 818/821, 292/296, 528/528 | formes 115/121, zmove 32654, mega 1564, primal 42, ultraburst 3 |
| Champions Doubles OU | uniform | 316/316, 511/511, 209/209, 178/178 | formes 94/95, swap 1132, mega 352 |
| Champions Doubles OU | mechanics | 316/316, 511/511, 209/209, 178/178 | formes 95/95, mega 17972, swap 2176 |
| Champions 4v4 Doubles Draft | uniform | 319/319, 520/520, 213/213, 178/178 | formes 91/95, swap 769, mega 239 |
| Champions 4v4 Doubles Draft | mechanics | 319/319, 520/520, 213/213, 178/178 | formes 95/95, mega 13042, swap 1320 |
| Champions 4v4 Doubles UU | uniform | 242/242, 478/478, 176/176, 144/144 | formes 65/78, swap 852, mega 246 |
| Champions 4v4 Doubles UU | mechanics | 242/242, 478/478, 176/176, 144/144 | formes 68/78, mega 12643, swap 1658 |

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
