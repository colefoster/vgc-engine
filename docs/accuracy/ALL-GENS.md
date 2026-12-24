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
| Gen 1 singles | 100.00% dev | 100.00% dev | 300 | `fffbaec2` | `9ba2cfc9` | 164/164 `8621bb3e` | no | 2026-12-24 | no uniform final; no mechanics final |
| Gen 2 singles | 100.00% dev | 100.00% dev | 300 | `fffbaec2` | `9ba2cfc9` | 250/250 `8621bb3e` | no | 2026-12-24 | no uniform final; no mechanics final |
| Gen 3 singles | 11.67% dev | 9.33% dev | 300 | `fffbaec2` | `00df3aab` | 0/429 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/429 |
| Gen 4 singles | 4.00% dev | 4.67% dev | 300 | `fffbaec2` | `00df3aab` | 0/589 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/589 |
| Gen 5 singles | 2.33% dev | 3.00% dev | 300 | `fffbaec2` | `00df3aab` | 0/722 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/722 |
| Gen 6 singles | 1.33% dev | 2.00% dev | 300 | `fffbaec2` | `00df3aab` | 0/808 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/808 |
| Gen 7 singles | 0.00% dev | 2.67% dev | 300 | `fffbaec2` | `00df3aab` | 0/941 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/941 |
| Gen 8 singles | 1.33% dev | 2.33% dev | 300 | `fffbaec2` | `00df3aab` | 0/938 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/938 |
| Gen 9 singles | 100.00% dev | 99.80% dev | 1000 | `fffbaec2` | `041da0b2` | 954/957 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 954/957 |
| Gen 3 doubles | 9.00% dev | 8.00% dev | 300 | `fffbaec2` | `00df3aab` | 0/429 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/429 |
| Gen 4 doubles | 2.67% dev | 3.67% dev | 300 | `fffbaec2` | `00df3aab` | 0/589 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/589 |
| Gen 5 doubles | 0.33% dev | 2.00% dev | 300 | `fffbaec2` | `00df3aab` | 0/722 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/722 |
| Gen 6 doubles | 1.00% dev | 0.00% dev | 300 | `fffbaec2` | `00df3aab` | 0/808 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/808 |
| Gen 7 doubles | 0.67% dev | 1.00% dev | 300 | `fffbaec2` | `00df3aab` | 0/941 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/941 |
| Gen 8 doubles | 2.00% dev | 2.67% dev | 300 | `fffbaec2` | `00df3aab` | 0/938 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 0/938 |
| Gen 9 doubles | 99.60% dev | 99.60% dev | 1000 | `fffbaec2` | `041da0b2` | 954/957 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 954/957 |
| Champions Reg M-B VGC | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 695/695 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final |
| Champions Reg M-C VGC | 99.80% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 725/725 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final |
| Champions Reg M-D VGC | 99.80% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 748/748 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final |
| Champions Reg M-C BSS | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 725/725 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final |
| Champions Reg M-D BSS | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 748/748 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final |
| Champions OU | 99.70% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 724/724 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final |
| Champions UU | 100.00% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 664/664 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final |
| Champions Draft | 99.80% dev | 100.00% dev | 1000 | `fffbaec2` | `041da0b2` | 739/739 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final |
| Champions National Dex | 0.00% dev | 0.25% dev | 400 | `fffbaec2` | `b7d9c679` | 278/1102 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 278/1102 |
| Champions NatDex Draft | 5.25% dev | 0.00% dev | 400 | `fffbaec2` | `b7d9c679` | 290/1137 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final; scenarios 290/1137 |
| Champions Doubles OU | 99.80% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 736/736 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final |
| Champions 4v4 Doubles Draft | 99.90% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 748/748 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final |
| Champions 4v4 Doubles UU | 100.00% dev | 99.90% dev | 1000 | `fffbaec2` | `041da0b2` | 668/668 `041da0b2` | no | 2026-12-24 | no uniform final; no mechanics final |

## Finals

Every final ever opened, whatever became of it.
None yet.

## Top causes

First differences in the newest development batches. The causes of a final are not listed: reading them would spend its seeds.

| Row | Uniform | Mechanics |
|---|---|---|
| Gen 1 singles |  |  |
| Gen 2 singles |  |  |
| Gen 3 singles | crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 62; crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 61; crash: exit #: error: gen # not ported: move:solarbeam.onBasePower (fa#e#df): 23 | crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 70; crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 60; crash: exit #: error: gen # not ported: move:solarbeam.onBasePower (fa#e#df): 16 |
| Gen 4 singles | crash: exit #: error: gen # not ported: move:naturalgift.onModifyType (#fc#b): 38; crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 34; crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 25 | crash: exit #: error: gen # not ported: move:naturalgift.onModifyType (#fc#b): 31; crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 29; crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 28 |
| Gen 5 singles | crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 33; crash: exit #: error: gen # not ported: move:naturalgift.onModifyType (#fc#b): 20; crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 19 | crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 36; crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 32; crash: exit #: error: gen # not ported: move:naturalgift.onModifyType (#fc#b): 12 |
| Gen 6 singles | crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 30; crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 30; crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 24 | crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 18; crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 18; crash: exit #: error: gen # not ported: condition:substitute.onTryPrimaryHit (c#c#dfb): 17 |
| Gen 7 singles | crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 27; crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 26; crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 14 | crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 21; crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 17; crash: exit #: error: gen # not ported: move:solarbeam.onBasePower (fa#e#df): 15 |
| Gen 8 singles | crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 24; crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 23; crash: exit #: error: gen # not ported: condition:substitute.onTryPrimaryHit (c#c#dfb): 12 | crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 29; crash: exit #: error: gen # not ported: condition:substitute.onTryPrimaryHit (c#c#dfb): 21; crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 20 |
| Gen 9 singles |  | log: \|split\| vs \|-activate\| (ability: Hydration): 1; log: \|\| vs \|-activate\| (ability: Dancer): 1 |
| Gen 3 doubles | crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 76; crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 64; crash: exit #: error: gen # not ported: move:solarbeam.onBasePower (fa#e#df): 19 | crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 67; crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 62; crash: exit #: error: gen # not ported: move:solarbeam.onBasePower (fa#e#df): 17 |
| Gen 4 doubles | crash: exit #: error: gen # not ported: move:naturalgift.onModifyType (#fc#b): 48; crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 44; crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 37 | crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 39; crash: exit #: error: gen # not ported: move:naturalgift.onModifyType (#fc#b): 31; crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 31 |
| Gen 5 doubles | crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 36; crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 24; crash: exit #: error: gen # not ported: move:naturalgift.onModifyType (#fc#b): 22 | crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 30; crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 30; crash: exit #: error: gen # not ported: move:naturalgift.onModifyType (#fc#b): 18 |
| Gen 6 doubles | crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 30; crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 26; crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 20 | crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 26; crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 23; crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 19 |
| Gen 7 doubles | crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 34; crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 28; crash: exit #: error: gen # not ported: move:secretpower.onModifyMove (f#cc#b): 27 | crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 25; crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 24; crash: exit #: error: gen # not ported: condition:substitute.onTryPrimaryHit (c#c#dfb): 22 |
| Gen 8 doubles | crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 28; crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 22; crash: exit #: error: gen # not ported: move:fling.onPrepareHit (#b#a#): 13 | crash: exit #: error: gen # not ported: move:round.onTry (#e#b#a): 32; crash: exit #: error: gen # not ported: condition:substitute.onTryPrimaryHit (c#c#dfb): 16; crash: exit #: error: gen # not ported: move:facade.onBasePower (#b#): 16 |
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
| Gen 1 singles | uniform | 151/151, 161/164 |  |
| Gen 1 singles | mechanics | 151/151, 162/164 |  |
| Gen 2 singles | uniform | 251/251, 243/250, 33/62 |  |
| Gen 2 singles | mechanics | 250/251, 239/250, 33/62 |  |
| Gen 3 singles | uniform | 389/389, 339/353, 64/76, 61/106 | formes 1/3 |
| Gen 3 singles | mechanics | 389/389, 335/353, 63/76, 67/106 | formes 1/3 |
| Gen 4 singles | uniform | 526/526, 428/466, 98/123, 157/210 | formes 2/4 |
| Gen 4 singles | mechanics | 524/526, 434/466, 98/123, 156/210 | formes 1/4 |
| Gen 5 singles | uniform | 694/695, 508/558, 137/164, 194/239 | formes 4/6 |
| Gen 5 singles | mechanics | 683/695, 505/558, 125/164, 177/239 | formes 4/6 |
| Gen 6 singles | uniform | 786/801, 552/617, 153/186, 221/284 | formes 5/57 |
| Gen 6 singles | mechanics | 778/801, 541/617, 148/186, 203/284 | formes 38/57, mega 57, primal 1 |
| Gen 7 singles | uniform | 918/950, 565/673, 179/227, 237/339 | formes 11/64, Z-Moves 10/35, zmove 24 |
| Gen 7 singles | mechanics | 913/950, 563/673, 166/227, 168/339 | formes 27/64, Z-Moves 23/35, zmove 453, ultraburst 1, mega 19 |
| Gen 8 singles | uniform | 756/767, 540/643, 194/243, 234/354 | formes 18/47, Max Moves 24/52, dynamax 586, gigantamax 13 |
| Gen 8 singles | mechanics | 749/767, 524/643, 184/243, 203/354 | formes 21/47, Max Moves 24/52, dynamax 579, gigantamax 16 |
| Gen 9 singles | uniform | 895/895, 609/684, 235/267, 248/249 | formes 12/16, tera 2000 |
| Gen 9 singles | mechanics | 895/895, 615/684, 225/267, 243/249 | formes 13/16, tera 1962 |
| Gen 3 doubles | uniform | 389/389, 330/353, 67/76, 69/106 | formes 3/3 |
| Gen 3 doubles | mechanics | 389/389, 338/353, 66/76, 68/106 | formes 3/3 |
| Gen 4 doubles | uniform | 526/526, 429/466, 103/123, 162/210 | formes 1/4 |
| Gen 4 doubles | mechanics | 525/526, 434/466, 102/123, 163/210 | formes 3/4 |
| Gen 5 doubles | uniform | 692/695, 503/558, 143/164, 196/239 | formes 3/6, swap 3 |
| Gen 5 doubles | mechanics | 687/695, 497/558, 141/164, 191/239 | formes 2/6, swap 9 |
| Gen 6 doubles | uniform | 791/801, 528/617, 159/186, 215/284 | formes 5/57, mega 2, swap 1 |
| Gen 6 doubles | mechanics | 786/801, 536/617, 152/186, 219/284 | formes 37/57, mega 66, swap 3, primal 4 |
| Gen 7 doubles | uniform | 906/950, 552/673, 185/227, 248/339 | formes 9/64, Z-Moves 9/35, swap 28, zmove 22 |
| Gen 7 doubles | mechanics | 919/950, 559/673, 185/227, 191/339 | formes 24/64, Z-Moves 24/35, zmove 468, swap 46, primal 1, ultraburst 3, mega 15 |
| Gen 8 doubles | uniform | 757/767, 525/643, 201/243, 252/354 | formes 14/47, Max Moves 21/52, dynamax 586, gigantamax 13, swap 54 |
| Gen 8 doubles | mechanics | 758/767, 532/643, 196/243, 253/354 | formes 16/47, Max Moves 21/52, dynamax 582, swap 30, gigantamax 12 |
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
