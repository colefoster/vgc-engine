# Accuracy in every generation

Written by `node tools/allgens/allgens.js scoreboard` from `docs/accuracy/seeds.jsonl`. Do not edit by hand.

Random legal games played on the pinned Pokemon Showdown and replayed on the engine. A game counts only if every log line, request, error and the end record match. Crashes, timeouts and refused games count as misses. A row passes with at most 12 misses in 20,000 games on seeds nobody has used; a `dev` score comes from a smaller batch whose misses may be read. Passing also needs a passing scenario for every legal move and ability, on the same engine commit: the Scenarios column, with details in `SCENARIOS.md`. A final batch that someone has read no longer counts.

Coverage is species, moves, abilities and items actually played in that batch, out of those legal.

| Row | Score | Batch | Games | Showdown | Engine | Scenarios | Coverage | Top remaining causes | Date |
|---|---:|---|---:|---|---|---:|---|---|---|
| Gen 1 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 0/164 (not run) | 151/151, 162/164 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 2 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 0/250 (not run) | 251/251, 246/250, 62/62 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 3 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 0/429 (not run) | 389/389, 341/353, 76/76, 106/106 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 4 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 0/589 (not run) | 526/526, 440/466, 123/123, 210/210 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 5 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 0/722 (not run) | 691/695, 512/558, 164/164, 239/239 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 6 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 0/808 (not run) | 796/801, 555/617, 185/186, 284/284 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 7 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 0/941 (not run) | 943/950, 590/673, 227/227, 339/339 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 8 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 0/938 (not run) | 762/767, 542/643, 240/243, 354/354 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 9 singles | 69.75% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (957) | 888/895, 544/684, 258/267, 249/249 | request: side.pokemon[].details: 105; log: \|poke\| differs: 14; log: \|-ability\| vs \|-sideend\| (Neutralizing Gas): 1 | 2026-12-24 |
| Gen 3 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (429) | 389/389, 339/353, 76/76, 106/106 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 4 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (589) | 526/526, 442/466, 123/123, 210/210 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 5 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (722) | 693/695, 516/558, 164/164, 239/239 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 6 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (808) | 796/801, 554/617, 183/186, 284/284 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 7 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (941) | 942/950, 579/673, 225/227, 339/339 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 8 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (938) | 765/767, 543/643, 242/243, 354/354 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 9 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (957) | 885/895, 560/684, 259/267, 249/249 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Champions Reg M-B VGC | 64.00% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (695) | 264/264, 441/495, 183/186, 148/148 | log: \|poke\| differs: 138; log: \|split\| vs \|\|: 2; log: \|move\| differs (Sucker Punch): 2 | 2026-12-24 |
| Champions Reg M-C VGC | 67.50% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (725) | 293/293, 457/510, 202/202, 166/166 | log: \|poke\| differs: 120; log: \|move\| differs (Sucker Punch): 6; log: \|move\| differs (Trick): 2 | 2026-12-24 |
| Champions Reg M-D VGC | 66.50% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (748) | 319/319, 458/520, 211/213, 178/178 | log: \|poke\| differs: 132; log: \|split\| vs \|\|: 1; log: \|move\| differs (Sucker Punch): 1 | 2026-12-24 |
| Champions Reg M-C BSS | 69.00% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (725) | 293/293, 444/510, 198/202, 166/166 | log: \|poke\| differs: 124 | 2026-12-24 |
| Champions Reg M-D BSS | 67.75% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (748) | 319/319, 443/520, 209/213, 178/178 | log: \|poke\| differs: 129 | 2026-12-24 |
| Champions OU | 66.25% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (724) | 315/315, 457/502, 206/207, 173/173 | log: \|poke\| differs: 132; log: \|move\| differs (Fling): 3 | 2026-12-24 |
| Champions UU | 69.00% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (664) | 258/258, 441/468, 182/182, 173/173 | log: \|poke\| differs: 124 | 2026-12-24 |
| Champions Draft | 62.75% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (739) | 319/319, 475/513, 211/211, 177/177 | log: \|poke\| differs: 145; log: \|-message\| vs \|-status\| (move: Sleep Powder): 1; log: \|move\| differs (Rest): 1 | 2026-12-24 |
| Champions National Dex | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (1102) | 1152/1172, 603/809, 268/276, 490/490 | request: side.pokemon[].condition: 267; log: \|poke\| differs: 132; request: side.pokemon[].stats.atk: 1 | 2026-12-24 |
| Champions NatDex Draft | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (1137) | 1196/1234, 637/821, 289/296, 526/528 | request: active[].canZMove: 187; log: \|poke\| differs: 138; request: side.pokemon[].moves[]: 45 | 2026-12-24 |
| Champions Doubles OU | 60.50% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (736) | 315/316, 470/511, 209/209, 178/178 | log: \|poke\| differs: 144; log: \|split\| vs \|\|: 7; log: \|move\| differs (Sucker Punch): 4 | 2026-12-24 |
| Champions 4v4 Doubles Draft | 62.75% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (748) | 319/319, 467/520, 211/213, 178/178 | log: \|poke\| differs: 141; log: \|move\| differs (Sucker Punch): 4; log: \|move\| differs (Baby-Doll Eyes): 1 | 2026-12-24 |
| Champions 4v4 Doubles UU | 68.00% | dev | 400 | `fffbaec2` | `2c00b598` | not recorded (668) | 241/242, 436/478, 176/176, 144/144 | log: \|poke\| differs: 120; log: \|move\| differs (Fling): 1; log: \|move\| differs (Expanding Force): 1 | 2026-12-24 |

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
