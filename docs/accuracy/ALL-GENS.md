# Accuracy in every generation

Written by `node tools/allgens/allgens.js scoreboard` from the seeds ledger. Do not edit by hand.

Random legal games played on the pinned Pokemon Showdown and replayed on the engine. A game counts only if every message matches, in order, with the input log. Every game asked for is in the score: crashes, timeouts, refused games and failures of the tool or of Showdown itself count as misses.

A row has two scores, and passes only if both do:

- **Uniform:** species, ability, moves and item are each uniform over what is legal for the Pokemon, and choices are uniform over everything Showdown accepts.
- **Mechanics:** teams lean on items that go with the species, and players use Megas, Z-Moves, Dynamax and so on at set rates, because uniform games rarely get to them.

Each needs at most 12 misses in 20,000 games on seeds nobody has used or read. The row also needs a passing scenario for every legal move and ability on the same engine commit; `SCENARIOS.md` has the details. A `dev` score comes from a smaller batch whose misses may be read, and never passes.

| Row | Uniform | Mechanics | Games | Showdown | Engine | Scenarios | Passes | Date | Notes |
|---|---:|---:|---|---|---|---:|---|---|---|
| Gen 1 singles | 0.00% dev | 0.00% dev | 400 | `fffbaec2` | `b7d9c679` | none of 164 | no | 2026-12-24 |  |
| Gen 2 singles | 0.00% dev | 0.00% dev | 400 | `fffbaec2` | `b7d9c679` | none of 250 | no | 2026-12-24 |  |
| Gen 3 singles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | none of 429 | no | 2026-12-24 |  |
| Gen 4 singles | 0.00% dev | 0.33% dev | 300 | `fffbaec2` | `795b2dfd` | none of 589 | no | 2026-12-24 |  |
| Gen 5 singles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | none of 722 | no | 2026-12-24 |  |
| Gen 6 singles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | none of 808 | no | 2026-12-24 |  |
| Gen 7 singles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | none of 941 | no | 2026-12-24 |  |
| Gen 8 singles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | none of 938 | no | 2026-12-24 |  |
| Gen 9 singles | 68.00% dev | 68.25% dev | 400 | `fffbaec2` | `b7d9c679` | none of 957 | no | 2026-12-24 |  |
| Gen 3 doubles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | none of 429 | no | 2026-12-24 |  |
| Gen 4 doubles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | none of 589 | no | 2026-12-24 |  |
| Gen 5 doubles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | none of 722 | no | 2026-12-24 |  |
| Gen 6 doubles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | none of 808 | no | 2026-12-24 |  |
| Gen 7 doubles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | none of 941 | no | 2026-12-24 |  |
| Gen 8 doubles | 0.00% dev | 0.00% dev | 300 | `fffbaec2` | `795b2dfd` | none of 938 | no | 2026-12-24 |  |
| Gen 9 doubles | 0.00% dev | 0.00% dev | 400 | `fffbaec2` | `b7d9c679` | none of 957 | no | 2026-12-24 |  |
| Champions Reg M-B VGC | 17.75% dev | 19.75% dev | 400 | `fffbaec2` | `b7d9c679` | none of 695 | no | 2026-12-24 |  |
| Champions Reg M-C VGC | 18.50% dev | 20.25% dev | 400 | `fffbaec2` | `b7d9c679` | none of 725 | no | 2026-12-24 |  |
| Champions Reg M-D VGC | 19.00% dev | 18.25% dev | 400 | `fffbaec2` | `b7d9c679` | none of 748 | no | 2026-12-24 |  |
| Champions Reg M-C BSS | 65.25% dev | 68.25% dev | 400 | `fffbaec2` | `b7d9c679` | none of 725 | no | 2026-12-24 |  |
| Champions Reg M-D BSS | 65.25% dev | 60.75% dev | 400 | `fffbaec2` | `b7d9c679` | none of 748 | no | 2026-12-24 |  |
| Champions OU | 64.00% dev | 65.25% dev | 400 | `fffbaec2` | `b7d9c679` | none of 724 | no | 2026-12-24 |  |
| Champions UU | 59.75% dev | 61.50% dev | 400 | `fffbaec2` | `b7d9c679` | none of 664 | no | 2026-12-24 |  |
| Champions Draft | 68.75% dev | 65.75% dev | 400 | `fffbaec2` | `b7d9c679` | none of 739 | no | 2026-12-24 |  |
| Champions National Dex | 0.00% dev | 0.25% dev | 400 | `fffbaec2` | `b7d9c679` | none of 1102 | no | 2026-12-24 |  |
| Champions NatDex Draft | 5.25% dev | 0.00% dev | 400 | `fffbaec2` | `b7d9c679` | none of 1137 | no | 2026-12-24 |  |
| Champions Doubles OU | 8.50% dev | 11.75% dev | 400 | `fffbaec2` | `b7d9c679` | none of 736 | no | 2026-12-24 |  |
| Champions 4v4 Doubles Draft | 17.75% dev | 21.50% dev | 400 | `fffbaec2` | `b7d9c679` | none of 748 | no | 2026-12-24 |  |
| Champions 4v4 Doubles UU | 16.50% dev | 21.00% dev | 400 | `fffbaec2` | `b7d9c679` | none of 668 | no | 2026-12-24 |  |

## Top causes

First differences in the newest development batches. The causes of a final are not listed: reading them would spend its seeds.

| Row | Uniform | Mechanics |
|---|---|---|
| Gen 1 singles | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 |
| Gen 2 singles | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 |
| Gen 3 singles | refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 31; refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 19; refused: exit #: error: gen # not ported: ability:pressure.onStart (dc#a#b): 17 | refused: exit #: error: gen # not ported: ability:pressure.onStart (dc#a#b): 25; refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 25; refused: exit #: error: gen # not ported: ability:intimidate.onStart (f#dd#bc#): 24 |
| Gen 4 singles | refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 17; refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 13; refused: exit #: error: gen # not ported: ability:oblivious.onUpdate (beb#e#cc): 11 | refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 18; refused: exit #: error: gen # not ported: ability:anticipation.onStart (#a#cd#): 12; refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 12 |
| Gen 5 singles | crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 24; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 17; crash: exit #: error: gen # not ported: ability:oblivious.onUpdate (beb#e#cc): 13 | crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 13; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 12; crash: exit #: error: gen # not ported: ability:oblivious.onUpdate (beb#e#cc): 8 |
| Gen 6 singles | crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 21; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 19; crash: exit #: error: gen # not ported: ability:frisk.onStart (#bd#e#): 8 | crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 12; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 10; crash: exit #: error: gen # not ported: engine.Mega Evolution: 8 |
| Gen 7 singles | crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 18; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 14; crash: exit #: error: gen # not ported: ability:limber.onUpdate (#e#e#e#): 7 | crash: exit #: error: gen # not ported: engine.Z-Moves: 42; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 11; crash: exit #: error: gen # not ported: ability:oblivious.onUpdate (e#ea#): 11 |
| Gen 8 singles | crash: exit #: error: gen # not ported: engine.Dynamax: 107; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 13; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 7 | crash: exit #: error: gen # not ported: engine.Dynamax: 55; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 11; crash: exit #: error: gen # not ported: ability:owntempo.onUpdate (#e#f#a): 8 |
| Gen 9 singles | request: side.pokemon[].details: 108; log: \|poke\| differs: 7; log: \|move\| differs (Trick): 4 | request: side.pokemon[].details: 109; log: \|poke\| differs: 11; log: \|-damage\| differs: 2 |
| Gen 3 doubles | refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 56; refused: exit #: error: gen # not ported: ability:pressure.onStart (dc#a#b): 34; refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 29 | refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 52; refused: exit #: error: gen # not ported: ability:pressure.onStart (dc#a#b): 34; refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 30 |
| Gen 4 doubles | refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 38; refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 27; refused: exit #: error: gen # not ported: ability:anticipation.onStart (#a#cd#): 10 | refused: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 34; refused: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 24; refused: exit #: error: gen # not ported: ability:insomnia.onUpdate (#d#): 11 |
| Gen 5 doubles | crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 30; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 28; crash: exit #: error: gen # not ported: ability:oblivious.onUpdate (beb#e#cc): 13 | crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 29; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 24; crash: exit #: error: gen # not ported: ability:oblivious.onUpdate (beb#e#cc): 7 |
| Gen 6 doubles | crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 27; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 19; crash: exit #: error: gen # not ported: ability:frisk.onStart (#bd#e#): 16 | crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 26; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 23; crash: exit #: error: gen # not ported: ability:frisk.onStart (#bd#e#): 10 |
| Gen 7 doubles | crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 24; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 14; crash: exit #: error: gen # not ported: ability:shieldsdown.onStart (#c#c#): 8 | crash: exit #: error: gen # not ported: engine.Z-Moves: 37; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 27; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 18 |
| Gen 8 doubles | crash: exit #: error: gen # not ported: engine.Dynamax: 62; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 20; crash: exit #: error: gen # not ported: ability:chlorophyll.onModifySpe (#fde#): 16 | crash: exit #: error: gen # not ported: engine.Dynamax: 43; crash: exit #: error: gen # not ported: ability:swiftswim.onModifySpe (#f#): 15; crash: exit #: error: gen # not ported: ability:download.onStart (#b#c#): 11 |
| Gen 9 doubles | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 |
| Champions Reg M-B VGC | end: inputLog[]: 163; log: \|poke\| differs: 148; log: \|move\| differs (Sucker Punch): 6 | end: inputLog[]: 172; log: \|poke\| differs: 143; log: \|move\| differs (Sucker Punch): 2 |
| Champions Reg M-C VGC | end: inputLog[]: 173; log: \|poke\| differs: 137; log: \|move\| differs (Sucker Punch): 7 | end: inputLog[]: 184; log: \|poke\| differs: 131; log: \|move\| differs (Sucker Punch): 2 |
| Champions Reg M-D VGC | end: inputLog[]: 177; log: \|poke\| differs: 127; log: \|split\| vs \|\|: 9 | end: inputLog[]: 186; log: \|poke\| differs: 135; log: \|move\| differs (Sucker Punch): 2 |
| Champions Reg M-C BSS | log: \|poke\| differs: 139 | log: \|poke\| differs: 126; log: \|move\| differs (Trick): 1 |
| Champions Reg M-D BSS | log: \|poke\| differs: 139 | log: \|poke\| differs: 154; log: \|move\| differs (Fling): 1; log: \|move\| differs (Switcheroo): 1 |
| Champions OU | log: \|poke\| differs: 144 | log: \|poke\| differs: 139 |
| Champions UU | log: \|poke\| differs: 160; log: \|replace\| vs \|\|: 1 | log: \|poke\| differs: 152; log: \|move\| differs (Fling): 1; log: \|-damage\| differs: 1 |
| Champions Draft | log: \|poke\| differs: 117; log: \|-message\| vs \|-status\| (slp): 4; log: \|-message\| vs \|-status\| (move: Sleep Powder): 2 | log: \|poke\| differs: 134; log: \|-message\| vs \|-status\| (slp): 2; log: \|-message\| vs \|-status\| (move: Hypnosis): 1 |
| Champions National Dex | request: side.pokemon[].condition: 277; log: \|poke\| differs: 123 | request: side.pokemon[].condition: 266; log: \|poke\| differs: 130; request: side.pokemon[].moves[]: 2 |
| Champions NatDex Draft | log: \|poke\| differs: 120; request: side.pokemon[].moves[]: 58; log: \|-damage\| differs: 16 | request: active[].canZMove: 196; log: \|poke\| differs: 106; request: side.pokemon[].moves[]: 67 |
| Champions Doubles OU | end: inputLog[]: 208; log: \|poke\| differs: 130; log: \|move\| differs (Sucker Punch): 8 | end: inputLog[]: 217; log: \|poke\| differs: 126; log: \|-damage\| differs: 2 |
| Champions 4v4 Doubles Draft | end: inputLog[]: 161; log: \|poke\| differs: 146; log: \|move\| differs (Sucker Punch): 9 | end: inputLog[]: 161; log: \|poke\| differs: 147; log: \|split\| vs \|\|: 2 |
| Champions 4v4 Doubles UU | end: inputLog[]: 170; log: \|poke\| differs: 144; log: \|move\| differs (Sucker Punch): 6 | end: inputLog[]: 170; log: \|poke\| differs: 141; log: \|move\| differs (Sucker Punch): 2 |

## Coverage

Out of what is legal in the row, how much the batch above exercised: species seen on the field, moves used, abilities and items whose code had an effect or that the log named. Then formes that exist only in battle, Z-Moves and Max Moves by name, and how often each mechanic was used.

| Row | Part | Species, moves, abilities, items | Mechanics |
|---|---|---|---|
| Gen 1 singles | uniform | 151/151, 164/164 |  |
| Gen 1 singles | mechanics | 151/151, 164/164 |  |
| Gen 2 singles | uniform | 250/251, 245/250, 36/62 |  |
| Gen 2 singles | mechanics | 250/251, 245/250, 35/62 |  |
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
| Gen 9 singles | uniform | 890/895, 544/684, 199/267, 229/249 | formes 10/16, tera 797 |
| Gen 9 singles | mechanics | 888/895, 546/684, 191/267, 207/249 | formes 12/16, tera 788 |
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
| Gen 9 doubles | uniform | 888/895, 540/684, 214/267, 223/249 | formes 8/16, tera 800, swap 10 |
| Gen 9 doubles | mechanics | 885/895, 549/684, 217/267, 207/249 | formes 13/16, tera 787, swap 9 |
| Champions Reg M-B VGC | uniform | 264/264, 447/495, 150/186, 138/148 | formes 7/83, mega 2, swap 7 |
| Champions Reg M-B VGC | mechanics | 264/264, 454/495, 152/186, 141/148 | formes 81/83, mega 310, swap 25 |
| Champions Reg M-C VGC | uniform | 293/293, 458/510, 162/202, 158/166 | formes 10/89, swap 13, mega 3 |
| Champions Reg M-C VGC | mechanics | 293/293, 464/510, 159/202, 149/166 | formes 84/89, mega 265, swap 32 |
| Champions Reg M-D VGC | uniform | 318/319, 457/520, 168/213, 162/178 | formes 9/95, swap 11, mega 6 |
| Champions Reg M-D VGC | mechanics | 319/319, 461/520, 162/213, 160/178 | formes 86/95, mega 272, swap 47 |
| Champions Reg M-C BSS | uniform | 293/293, 439/510, 146/202, 140/166 | formes 10/89, mega 6 |
| Champions Reg M-C BSS | mechanics | 293/293, 422/510, 142/202, 141/166 | formes 82/89, mega 202 |
| Champions Reg M-D BSS | uniform | 319/319, 450/520, 140/213, 133/178 | formes 13/95, mega 7 |
| Champions Reg M-D BSS | mechanics | 319/319, 436/520, 154/213, 141/178 | formes 87/95, mega 215 |
| Champions OU | uniform | 315/315, 462/502, 167/207, 170/173 | formes 9/93, mega 3 |
| Champions OU | mechanics | 315/315, 457/502, 165/207, 162/173 | formes 79/93, mega 331 |
| Champions UU | uniform | 258/258, 442/468, 148/182, 170/173 | formes 7/79, mega 3 |
| Champions UU | mechanics | 258/258, 447/468, 148/182, 162/173 | formes 59/79, mega 307 |
| Champions Draft | uniform | 319/319, 476/513, 171/211, 169/177 | formes 12/95, mega 5 |
| Champions Draft | mechanics | 319/319, 467/513, 166/211, 167/177 | formes 92/95, mega 366 |
| Champions National Dex | uniform | 1145/1172, 626/809, 204/276, 284/490 | formes 11/111 |
| Champions National Dex | mechanics | 1125/1172, 619/809, 197/276, 247/490 | formes 58/111, mega 83 |
| Champions NatDex Draft | uniform | 1210/1234, 637/821, 236/296, 350/528 | formes 11/121, zmove 20 |
| Champions NatDex Draft | mechanics | 1198/1234, 655/821, 227/296, 214/528 | formes 44/121, mega 39, zmove 651, primal 1 |
| Champions Doubles OU | uniform | 316/316, 463/511, 178/209, 173/178 | formes 13/95, swap 27, mega 6 |
| Champions Doubles OU | mechanics | 316/316, 461/511, 176/209, 174/178 | formes 89/95, mega 372, swap 49 |
| Champions 4v4 Doubles Draft | uniform | 319/319, 444/520, 159/213, 165/178 | formes 12/95, swap 23, mega 6 |
| Champions 4v4 Doubles Draft | mechanics | 319/319, 450/520, 170/213, 161/178 | formes 87/95, mega 268, swap 19 |
| Champions 4v4 Doubles UU | uniform | 242/242, 439/478, 148/176, 140/144 | formes 10/78, swap 8, mega 5 |
| Champions 4v4 Doubles UU | mechanics | 242/242, 436/478, 140/176, 135/144 | formes 65/78, mega 271, swap 29 |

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
