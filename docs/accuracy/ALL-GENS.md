# Accuracy in every generation

Written by `node tools/allgens/allgens.js scoreboard` from the seeds ledger. Do not edit by hand.

Random legal games played on the pinned Pokemon Showdown and replayed on the engine. A game counts only if every message matches, in order, with the input log. Every game asked for is in the score: crashes, timeouts, refused games and failures of the tool or of Showdown itself count as misses.

A row has two scores, and passes only if both do:

- **Uniform:** species, ability, moves and item are each uniform over what is legal for the Pokemon, and choices are uniform over everything Showdown accepts.
- **Mechanics:** teams lean on items that go with the species, and players use Megas, Z-Moves, Dynamax and so on at set rates, because uniform games rarely get to them.

Each needs at most 12 misses in 20,000 games on seeds nobody has used or read. The row also needs a passing scenario for every legal move and ability on the same engine commit; `SCENARIOS.md` has the details. A `dev` score comes from a smaller batch whose misses may be read, and never passes.

| Row | Uniform | Mechanics | Games | Showdown | Engine | Scenarios | Passes | Date | Notes |
|---|---:|---:|---|---|---|---:|---|---|---|
| Gen 1 singles | not run | not run |  |  |  | none of 164 | no |  |  |
| Gen 2 singles | not run | not run |  |  |  | none of 250 | no |  |  |
| Gen 3 singles | not run | not run |  |  |  | none of 429 | no |  |  |
| Gen 4 singles | not run | not run |  |  |  | none of 589 | no |  |  |
| Gen 5 singles | not run | not run |  |  |  | none of 722 | no |  |  |
| Gen 6 singles | not run | not run |  |  |  | none of 808 | no |  |  |
| Gen 7 singles | not run | not run |  |  |  | none of 941 | no |  |  |
| Gen 8 singles | not run | not run |  |  |  | none of 938 | no |  |  |
| Gen 9 singles | not run | not run |  |  |  | none of 957 | no |  |  |
| Gen 3 doubles | not run | not run |  |  |  | none of 429 | no |  |  |
| Gen 4 doubles | not run | not run |  |  |  | none of 589 | no |  |  |
| Gen 5 doubles | not run | not run |  |  |  | none of 722 | no |  |  |
| Gen 6 doubles | not run | not run |  |  |  | none of 808 | no |  |  |
| Gen 7 doubles | not run | not run |  |  |  | none of 941 | no |  |  |
| Gen 8 doubles | not run | not run |  |  |  | none of 938 | no |  |  |
| Gen 9 doubles | not run | not run |  |  |  | none of 957 | no |  |  |
| Champions Reg M-B VGC | not run | not run |  |  |  | none of 695 | no |  |  |
| Champions Reg M-C VGC | not run | not run |  |  |  | none of 725 | no |  |  |
| Champions Reg M-D VGC | not run | not run |  |  |  | none of 748 | no |  |  |
| Champions Reg M-C BSS | not run | not run |  |  |  | none of 725 | no |  |  |
| Champions Reg M-D BSS | not run | not run |  |  |  | none of 748 | no |  |  |
| Champions OU | not run | not run |  |  |  | none of 724 | no |  |  |
| Champions UU | not run | not run |  |  |  | none of 664 | no |  |  |
| Champions Draft | not run | not run |  |  |  | none of 739 | no |  |  |
| Champions National Dex | not run | not run |  |  |  | none of 1102 | no |  |  |
| Champions NatDex Draft | not run | not run |  |  |  | none of 1137 | no |  |  |
| Champions Doubles OU | not run | not run |  |  |  | none of 736 | no |  |  |
| Champions 4v4 Doubles Draft | not run | not run |  |  |  | none of 748 | no |  |  |
| Champions 4v4 Doubles UU | not run | not run |  |  |  | none of 668 | no |  |  |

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
| Gen 9 doubles |  |  |
| Champions Reg M-B VGC |  |  |
| Champions Reg M-C VGC |  |  |
| Champions Reg M-D VGC |  |  |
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
