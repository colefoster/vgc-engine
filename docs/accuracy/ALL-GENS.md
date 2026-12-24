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
| Gen 9 singles | 99.75% | dev | 2000 | `fffbaec2` | `658e75ed-dirty` | 895/895, 647/684, 267/267, 249/249 | log: \|split\| differs: 1; log: \|-activate\| vs \|split\| (ability: Protosynthesis): 1; log: \|faint\| differs: 1 | 2026-12-24 |
| Gen 3 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 389/389, 339/353, 76/76, 106/106 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 4 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 526/526, 442/466, 123/123, 210/210 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 5 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 693/695, 516/558, 164/164, 239/239 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 6 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 796/801, 554/617, 183/186, 284/284 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 7 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 942/950, 579/673, 225/227, 339/339 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 8 doubles | 0.00% | dev | 400 | `fffbaec2` | `2c00b598` | 765/767, 543/643, 242/243, 354/354 | refused: exit #: error: Unidentified format (vgc-engine knows gen # and Champions formats): 400 | 2026-12-24 |
| Gen 9 doubles | 99.55% | dev | 2000 | `fffbaec2` | `658e75ed-dirty` | 895/895, 651/684, 267/267, 249/249 | log: \|-boost\| differs (item: Starf Berry): 1; log: \|-activate\| vs \|-end\| (move: Destiny Bond): 1; log: \|-boost\| vs \|faint\| (item: Kee Berry): 1 | 2026-12-24 |
| Champions Reg M-B VGC | 99.95% | dev | 2000 | `fffbaec2` | `658e75ed-dirty` | 264/264, 490/495, 186/186, 148/148 | log: \|-end\| differs (move: Future Sight): 1 | 2026-12-24 |
| Champions Reg M-C VGC | 99.80% | dev | 2000 | `fffbaec2` | `658e75ed-dirty` | 293/293, 507/510, 202/202, 166/166 | log: \|-start\| vs \|move\| (ability: Mimicry): 1; log: \|drag\| differs: 1; log: \|move\| differs (Sucker Punch): 1 | 2026-12-24 |
| Champions Reg M-D VGC | 99.85% | dev | 2000 | `fffbaec2` | `658e75ed-dirty` | 319/319, 511/520, 213/213, 178/178 | log: \|-damage\| differs: 1; log: \|move\| differs (Metal Burst): 1; log: \|cant\| vs \|move\| (Focus Punch): 1 | 2026-12-24 |
| Champions Reg M-C BSS | 100.00% | dev | 2000 | `fffbaec2` | `658e75ed-dirty` | 293/293, 503/510, 202/202, 166/166 |  | 2026-12-24 |
| Champions Reg M-D BSS | 99.85% | dev | 2000 | `fffbaec2` | `658e75ed-dirty` | 319/319, 504/520, 213/213, 178/178 | log: \|-start\| vs \|turn\| (ability: Mimicry): 1; log: \|-end\| vs \|-unboost\| (Syrup Bomb): 1; log: \|-damage\| differs: 1 | 2026-12-24 |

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
