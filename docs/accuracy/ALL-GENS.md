# Accuracy in every generation

Written by `node tools/allgens/allgens.js scoreboard` from `docs/accuracy/seeds.jsonl`. Do not edit by hand.

Random legal games played on the pinned Pokemon Showdown and replayed on the engine. A game counts only if every log line, request, error and the end record match. Crashes, timeouts and refused games count as misses. A row passes with at most 12 misses in 20,000 games on seeds nobody has used; a `dev` score comes from a smaller batch whose misses may be read. Passing also needs scenarios for every legal move and ability, which this table does not show yet.

Coverage is species, moves, abilities and items actually played in that batch, out of those legal.

| Row | Score | Batch | Games | Showdown | Engine | Coverage | Top remaining causes | Date |
|---|---:|---|---:|---|---|---|---|---|
| Gen 1 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 151/151, 163/164 | refused: exit #: error: Unidentified format AG (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 2 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 251/251, 246/250, 61/62 | refused: exit #: error: Unidentified format AG (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 3 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 389/389, 344/353, 75/76, 106/106 | refused: exit #: error: Unidentified format Draft,Standard AG,+Assist (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 4 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 526/526, 441/466, 122/123, 210/210 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 5 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 693/695, 517/558, 162/164, 239/239 | refused: exit #: error: Unidentified format Clause Mod,Standard AG (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 6 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 799/801, 550/617, 184/186, 284/284 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 7 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 942/950, 585/673, 223/227, 339/339 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 8 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 765/767, 545/643, 240/243, 354/354 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 9 singles | 64.00% | dev | 400 | `fffbaec2` | `2c00b598` | 886/895, 564/684, 259/267, 249/249 | request: side.pokemon[].details: 127; log: \|poke\| differs: 11; log: \|-damage\| differs: 3 | 2026-12-24 |
| Gen 3 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 389/389, 342/353, 75/76, 106/106 | refused: exit #: error: Unidentified format Clause Mod,!Species Clause,!Nickname Clause,!OHKO Clause,!Evasion Items Clause,!Evasion Moves Clause,+Uber,+Quick Claw,+Soul : 400 | 2026-12-24 |
| Gen 4 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 526/526, 442/466, 123/123, 210/210 | refused: exit #: error: Unidentified format Rules,Standard AG,+Soul Dew (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 5 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 695/695, 519/558, 162/164, 239/239 | refused: exit #: error: Unidentified format Rules,Standard AG,+Chatot,+Dark Void,+Sky Drop,+Soul Dew (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 6 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 800/801, 554/617, 183/186, 284/284 | refused: exit #: error: Unidentified format Rules,!Min Source Gen,Standard AG,+Soul Dew (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 7 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 942/950, 592/673, 223/227, 338/339 | refused: exit #: error: Unidentified format Rules,!Min Source Gen,Standard AG,+Battle Bond (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 8 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 764/767, 537/643, 239/243, 354/354 | refused: exit #: error: Unidentified format Clause,!Nickname Clause,!OHKO Clause,!Evasion Moves Clause (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 9 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 883/895, 556/684, 258/267, 249/249 | refused: exit #: error: Unidentified format Clause,!Nickname Clause,!OHKO Clause,!Evasion Moves Clause (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Champions Reg M-B VGC | 62.50% | dev | 400 | `fffbaec2` | `2c00b598` | 264/264, 443/495, 185/186, 148/148 | log: \|poke\| differs: 141; log: \|move\| differs (Sucker Punch): 4; log: \|split\| vs \|\|: 2 | 2026-12-24 |
| Champions Reg M-C VGC | 64.75% | dev | 400 | `fffbaec2` | `2c00b598` | 293/293, 455/510, 200/202, 166/166 | log: \|poke\| differs: 135; log: \|split\| vs \|\|: 2; log: \|move\| differs (Upper Hand): 1 | 2026-12-24 |
| Champions Reg M-D VGC | 63.00% | dev | 400 | `fffbaec2` | `2c00b598` | 319/319, 462/520, 211/213, 178/178 | log: \|poke\| differs: 141; log: \|move\| differs (Sucker Punch): 4; log: \|move\| vs \|-status\| (Toxic): 1 | 2026-12-24 |
| Champions Reg M-C BSS | 66.75% | dev | 400 | `fffbaec2` | `2c00b598` | 293/293, 445/510, 195/202, 166/166 | log: \|poke\| differs: 133 | 2026-12-24 |
| Champions Reg M-D BSS | 64.25% | dev | 400 | `fffbaec2` | `2c00b598` | 319/319, 454/520, 209/213, 178/178 | log: \|poke\| differs: 143 | 2026-12-24 |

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
