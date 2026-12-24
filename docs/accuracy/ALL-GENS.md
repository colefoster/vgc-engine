# Accuracy in every generation

Written by `node tools/allgens/allgens.js scoreboard` from `docs/accuracy/seeds.jsonl`. Do not edit by hand.

Random legal games played on the pinned Pokemon Showdown and replayed on the engine. A game counts only if every log line, request, error and the end record match. Crashes, timeouts and refused games count as misses. A row passes with at most 12 misses in 20,000 games on seeds nobody has used; a `dev` score comes from a smaller batch whose misses may be read. Passing also needs scenarios for every legal move and ability, which this table does not show yet.

Coverage is species, moves, abilities and items actually played in that batch, out of those legal.

| Row | Score | Batch | Games | Showdown | Engine | Coverage | Top remaining causes | Date |
|---|---:|---|---:|---|---|---|---|---|
| Gen 1 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 151/151, 162/164 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 2 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 251/251, 246/250, 62/62 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 3 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 389/389, 341/353, 76/76, 106/106 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 4 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 526/526, 440/466, 123/123, 210/210 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 5 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 691/695, 512/558, 164/164, 239/239 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 6 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 796/801, 555/617, 185/186, 284/284 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 7 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 943/950, 590/673, 227/227, 339/339 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 8 singles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 762/767, 542/643, 240/243, 354/354 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 9 singles | 97.40% | dev, read | 1000 | `fffbaec2` | `7ed373e0-dirty` | 895/895, 609/684, 267/267, 249/249 | log: \|-damage\| differs: 8; log: \|move\| differs (Trick): 6; log: \|move\| differs (Fling): 3 | 2026-12-24 |
| Gen 3 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 389/389, 339/353, 76/76, 106/106 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 4 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 526/526, 442/466, 123/123, 210/210 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 5 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 693/695, 516/558, 164/164, 239/239 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 6 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 796/801, 554/617, 183/186, 284/284 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 7 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 942/950, 579/673, 225/227, 339/339 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 8 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 765/767, 543/643, 242/243, 354/354 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 9 doubles | 94.40% | dev, read | 1000 | `fffbaec2` | `7ed373e0-dirty` | 895/895, 625/684, 267/267, 249/249 | log: \|move\| differs (Sucker Punch): 12; log: \|-damage\| differs: 11; log: \|move\| differs (Trick): 5 | 2026-12-24 |
| Champions Reg M-B VGC | 98.00% | dev, read | 1000 | `fffbaec2` | `7ed373e0-dirty` | 264/264, 478/495, 186/186, 148/148 | log: \|move\| differs (Sucker Punch): 5; log: \|split\| vs \|\|: 5; log: \|move\| differs (Will-O-Wisp): 3 | 2026-12-24 |
| Champions Reg M-C VGC | 98.00% | dev, read | 1000 | `fffbaec2` | `7ed373e0-dirty` | 293/293, 494/510, 202/202, 166/166 | log: \|move\| differs (Sucker Punch): 5; log: \|split\| vs \|\|: 4; log: \|move\| differs (Future Sight): 1 | 2026-12-24 |
| Champions Reg M-D VGC | 97.70% | dev, read | 1000 | `fffbaec2` | `7ed373e0-dirty` | 319/319, 494/520, 213/213, 178/178 | log: \|move\| differs (Sucker Punch): 8; log: \|split\| vs \|\|: 2; log: \|-damage\| differs: 2 | 2026-12-24 |
| Champions Reg M-C BSS | 99.90% | dev, read | 1000 | `fffbaec2` | `7ed373e0-dirty` | 293/293, 482/510, 202/202, 166/166 | log: \|move\| differs (Fling): 1 | 2026-12-24 |
| Champions Reg M-D BSS | 99.70% | dev, read | 1000 | `fffbaec2` | `7ed373e0-dirty` | 319/319, 487/520, 212/213, 178/178 | request: active[].moves[].pp: 1; log: \|-end\| vs \|turn\| (Attract): 1; log: \|move\| differs (Fling): 1 | 2026-12-24 |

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
