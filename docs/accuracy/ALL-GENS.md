# Accuracy in every generation

Written by `node tools/allgens/allgens.js scoreboard` from the seeds ledger. Do not edit by hand.

Random legal games played on the pinned Pokemon Showdown and replayed on the engine. A game counts only if every message matches, in order, with the input log. Every game asked for is in the score: crashes, timeouts, refused games and failures of the tool or of Showdown itself count as misses.

A row has two scores, and passes only if both do:

- **Uniform:** species, ability, moves and item are each uniform over what is legal for the Pokemon, and choices are uniform over everything Showdown accepts.
- **Mechanics:** teams lean on items that go with the species, and players use Megas, Z-Moves, Dynamax and so on at set rates, because uniform games rarely get to them.

Each needs a final: 20,000 games on seeds nobody has used or read, with at most 12 misses. There is one final for each part and engine commit. After one that didn't pass, the next needs a newer engine commit and a development batch as large and as good. The row also needs, on the same engine commit and with today's tool, pool and Showdown:

- a passing scenario for every legal move and ability, in which it had its effect (`SCENARIOS.md`)
- the full test suite

A `dev` score comes from a smaller batch whose misses may be read, and never passes. A row that passed turns to `regressed` when a later development batch, on an engine that includes the one that passed, has too many misses.

| Row | Uniform | Mechanics | Games | Showdown | Engine | Scenarios | Passes | Date | What is missing |
|---|---:|---:|---|---|---|---:|---|---|---|
| Gen 1 singles | 100.00% dev | 100.00% dev | 20000 | `fffbaec2` | `d658ffd7` | 164/164 `8621bb3e` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios ran on another engine; test suite not run on this engine |
| Gen 2 singles | 100.00% dev | 100.00% dev | 20000 | `fffbaec2` | `d658ffd7` | 250/250 `8621bb3e` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios ran on another engine; test suite not run on this engine |
| Gen 3 singles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | 0/429 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/429; test suite not run on this engine |
| Gen 4 singles | 0.00% dev | 0.33% dev | 300 | `fffbaec2` | `795b2dfd` | 0/589 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/589; test suite not run on this engine |
| Gen 5 singles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | 0/722 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/722; test suite not run on this engine |
| Gen 6 singles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | 0/808 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/808; test suite not run on this engine |
| Gen 7 singles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | 0/941 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/941; test suite not run on this engine |
| Gen 8 singles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | 0/938 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/938; test suite not run on this engine |
| Gen 9 singles | 100.00% dev | 99.80% dev | 1000 | `fffbaec2` | `041da0b2` | 954/957 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 954/957; test suite not run on this engine |
| Gen 3 doubles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | 0/429 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/429; test suite not run on this engine |
| Gen 4 doubles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | 0/589 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/589; test suite not run on this engine |
| Gen 5 doubles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | 0/722 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/722; test suite not run on this engine |
| Gen 6 doubles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | 0/808 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/808; test suite not run on this engine |
| Gen 7 doubles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | 0/941 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/941; test suite not run on this engine |
| Gen 8 doubles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | 0/938 (not run) | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/938; test suite not run on this engine |
| Gen 9 doubles | 99.60% dev | 99.60% dev | 1000 | `fffbaec2` | `041da0b2` | 954/957 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 954/957; test suite not run on this engine |
| Champions Reg M-B VGC | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 695/695 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios ran on another engine; test suite not run on this engine |
| Champions Reg M-C VGC | 99.80% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 725/725 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios ran on another engine; test suite not run on this engine |
| Champions Reg M-D VGC | 99.80% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 748/748 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios ran on another engine; test suite not run on this engine |
| Champions Reg M-C BSS | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 725/725 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios ran on another engine; test suite not run on this engine |
| Champions Reg M-D BSS | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 748/748 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios ran on another engine; test suite not run on this engine |
| Champions OU | 99.70% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 724/724 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios ran on another engine; test suite not run on this engine |
| Champions UU | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 664/664 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios ran on another engine; test suite not run on this engine |
| Champions Draft | 99.80% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 739/739 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios ran on another engine; test suite not run on this engine |
| Champions National Dex | 0.00% dev | 0.25% dev | 400 | `fffbaec2` | `b7d9c679` | none of 1102 | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/1102; test suite not run on this engine |
| Champions NatDex Draft | 5.25% dev | 0.00% dev | 400 | `fffbaec2` | `b7d9c679` | none of 1137 | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/1137; test suite not run on this engine |
| Champions Doubles OU | 99.80% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 736/736 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios ran on another engine; test suite not run on this engine |
| Champions 4v4 Doubles Draft | 99.90% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 748/748 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios ran on another engine; test suite not run on this engine |
| Champions 4v4 Doubles UU | 100.00% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 668/668 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios ran on another engine; test suite not run on this engine |

## Finals

Every final ever opened, whatever became of it.
None yet.

## Top causes

First differences in the newest development batches. The causes of a final are not listed: reading them would spend its seeds.

| Row | Uniform | Mechanics |
|---|---|---|
| Gen 1 singles |  |  |
| Gen 2 singles |  |  |
| Gen 3 singles | refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 31; refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 19; refused: exit #: error: gen # not ported: ability:pressure.onStart (dc#a#b): 17 | refused: exit #: error: gen # not ported: ability:pressure.onStart (dc#a#b): 25; refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 25; refused: exit #: error: gen # not ported: ability:intimidate.onStart (f#dd#bc#): 24 |
| Gen 4 singles | refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 17; refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 13; refused: exit #: error: gen # not ported: ability:oblivious.onUpdate (beb#e#cc): 11 | refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 18; refused: exit #: error: gen # not ported: ability:anticipation.onStart (#a#cd#): 12; refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 12 |
| Gen 5 singles | crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 24; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 17; crash: exit #: error: gen # not ported: ability:oblivious.onUpdate (beb#e#cc): 13 | crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 13; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 12; crash: exit #: error: gen # not ported: ability:oblivious.onUpdate (beb#e#cc): 8 |
| Gen 6 singles | crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 21; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 19; crash: exit #: error: gen # not ported: ability:frisk.onStart (#bd#e#): 8 | crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 12; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 10; crash: exit #: error: gen # not ported: engine.Mega Evolution: 8 |
| Gen 7 singles | crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 18; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 14; crash: exit #: error: gen # not ported: ability:limber.onUpdate (#e#e#e#): 7 | crash: exit #: error: gen # not ported: engine.Z-Moves: 42; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 11; crash: exit #: error: gen # not ported: ability:oblivious.onUpdate (e#ea#): 11 |
| Gen 8 singles | crash: exit #: error: gen # not ported: engine.Dynamax: 107; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 13; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 7 | crash: exit #: error: gen # not ported: engine.Dynamax: 55; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 11; crash: exit #: error: gen # not ported: ability:owntempo.onUpdate (#e#f#a): 8 |
| Gen 9 singles |  | log: \|split\| vs \|-activate\| (ability: Hydration): 1; log: \|\| vs \|-activate\| (ability: Dancer): 1 |
| Gen 3 doubles | refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 56; refused: exit #: error: gen # not ported: ability:pressure.onStart (dc#a#b): 34; refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 29 | refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 52; refused: exit #: error: gen # not ported: ability:pressure.onStart (dc#a#b): 34; refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 30 |
| Gen 4 doubles | refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 38; refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 27; refused: exit #: error: gen # not ported: ability:anticipation.onStart (#a#cd#): 10 | refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 34; refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 24; refused: exit #: error: gen # not ported: ability:insomnia.onUpdate (#d#): 11 |
| Gen 5 doubles | crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 30; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 28; crash: exit #: error: gen # not ported: ability:oblivious.onUpdate (beb#e#cc): 13 | crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 29; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 24; crash: exit #: error: gen # not ported: ability:oblivious.onUpdate (beb#e#cc): 7 |
| Gen 6 doubles | crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 27; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 19; crash: exit #: error: gen # not ported: ability:frisk.onStart (#bd#e#): 16 | crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 26; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 23; crash: exit #: error: gen # not ported: ability:frisk.onStart (#bd#e#): 10 |
| Gen 7 doubles | crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 24; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 14; crash: exit #: error: gen # not ported: ability:shieldsdown.onStart (#c#c#): 8 | crash: exit #: error: gen # not ported: engine.Z-Moves: 37; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 27; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 18 |
| Gen 8 doubles | crash: exit #: error: gen # not ported: engine.Dynamax: 62; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 20; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 16 | crash: exit #: error: gen # not ported: engine.Dynamax: 43; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 15; crash: exit #: error: gen # not ported: ability:download.onStart (#b#c#): 11 |
| Gen 9 doubles | log: \|-enditem\| vs \|move\| (Mirror Herb): 1; log: \|-unboost\| vs \|-hint\| (spe): 1; log: \|-damage\| differs: 1 | log: \|-end\| differs (Protosynthesis): 1; log: \|faint\| vs \|-status\| (ability: Static): 1; log: \|-damage\| differs: 1 |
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
| Champions Doubles OU | log: \|move\| differs (Poison Powder): 1; request: side.pokemon[].stats.atk: 1 | log: \|faint\| differs: 1 |
| Champions 4v4 Doubles Draft | log: \|-immune\| vs \|-fail\| (ability: Insomnia): 1 | log: \|move\| vs \|-ability\| (Psyshock): 1 |
| Champions 4v4 Doubles UU |  | log: \|cant\| vs \|move\| (move: Throat Chop): 1 |

## Coverage

Out of what is legal in the row, how much the batch above exercised: species seen on the field, moves used, abilities and items whose code had an effect or that the log named. Then formes that exist only in battle, Z-Moves and Max Moves by name, and how often each mechanic was used.

| Row | Part | Species, moves, abilities, items | Mechanics |
|---|---|---|---|
| Gen 1 singles | uniform | 151/151, 164/164 |  |
| Gen 1 singles | mechanics | 151/151, 164/164 |  |
| Gen 2 singles | uniform | 251/251, 250/250, 62/62 |  |
| Gen 2 singles | mechanics | 251/251, 250/250, 62/62 |  |
| Gen 3 singles | uniform | 389/389, 332/353, 67/76, 60/106 | formes 3/3 |
| Gen 3 singles | mechanics | 389/389, 337/353, 63/76, 68/106 | formes 0/3 |
| Gen 4 singles | uniform | 526/526, 425/466, 107/123, 160/210 | formes 2/4 |
| Gen 4 singles | mechanics | 525/526, 438/466, 96/123, 163/210 | formes 3/4 |
| Gen 5 singles | uniform | 693/695, 503/558, 138/164, 187/239 | formes 2/6 |
| Gen 5 singles | mechanics | 689/695, 504/558, 130/164, 167/239 | formes 3/6 |
| Gen 6 singles | uniform | 790/801, 543/617, 148/186, 210/284 | formes 5/57 |
| Gen 6 singles | mechanics | 785/801, 525/617, 144/186, 188/284 | formes 34/57, mega 68, primal 1 |
| Gen 7 singles | uniform | 911/950, 566/673, 178/227, 224/339 | formes 12/64, Z-Moves 8/35, zmove 22, mega 1 |
| Gen 7 singles | mechanics | 913/950, 580/673, 169/227, 161/339 | formes 20/64, Z-Moves 24/35, zmove 471, mega 10, primal 1 |
| Gen 8 singles | uniform | 758/767, 528/643, 198/243, 253/354 | formes 23/47, Max Moves 21/52, dynamax 583, gigantamax 14 |
| Gen 8 singles | mechanics | 752/767, 529/643, 183/243, 195/354 | formes 21/47, Max Moves 26/52, dynamax 570, gigantamax 19 |
| Gen 9 singles | uniform | 895/895, 609/684, 235/267, 248/249 | formes 12/16, tera 2000 |
| Gen 9 singles | mechanics | 895/895, 615/684, 225/267, 243/249 | formes 13/16, tera 1962 |
| Gen 3 doubles | uniform | 389/389, 329/353, 68/76, 61/106 | formes 2/3 |
| Gen 3 doubles | mechanics | 389/389, 327/353, 64/76, 72/106 | formes 3/3 |
| Gen 4 doubles | uniform | 526/526, 423/466, 106/123, 172/210 | formes 2/4 |
| Gen 4 doubles | mechanics | 526/526, 436/466, 103/123, 146/210 | formes 3/4 |
| Gen 5 doubles | uniform | 690/695, 496/558, 137/164, 197/239 | formes 2/6 |
| Gen 5 doubles | mechanics | 685/695, 500/558, 133/164, 170/239 | formes 2/6, swap 3 |
| Gen 6 doubles | uniform | 785/801, 526/617, 146/186, 230/284 | formes 6/57, mega 2, swap 3 |
| Gen 6 doubles | mechanics | 790/801, 538/617, 155/186, 210/284 | formes 42/57, mega 61, primal 4, swap 4 |
| Gen 7 doubles | uniform | 924/950, 548/673, 180/227, 218/339 | formes 7/64, Z-Moves 11/35, zmove 23, swap 18 |
| Gen 7 doubles | mechanics | 924/950, 561/673, 178/227, 171/339 | formes 23/64, Z-Moves 26/35, zmove 463, swap 48, mega 12, primal 3 |
| Gen 8 doubles | uniform | 757/767, 519/643, 198/243, 228/354 | formes 18/47, Max Moves 22/52, dynamax 585, gigantamax 15, swap 24 |
| Gen 8 doubles | mechanics | 753/767, 526/643, 193/243, 226/354 | formes 29/47, Max Moves 25/52, gigantamax 27, dynamax 569, swap 69 |
| Gen 9 doubles | uniform | 895/895, 601/684, 248/267, 247/249 | formes 13/16, tera 2000, swap 19 |
| Gen 9 doubles | mechanics | 895/895, 610/684, 240/267, 241/249 | formes 12/16, tera 1984, swap 28 |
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
| Champions Doubles OU | uniform | 316/316, 499/511, 197/209, 178/178 | formes 19/95, swap 44, mega 16 |
| Champions Doubles OU | mechanics | 316/316, 499/511, 193/209, 178/178 | formes 95/95, mega 896, swap 95 |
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
