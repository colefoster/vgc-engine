# State of the all-generations work

As of 2026-12-24, 19:50 EST. Work ledger item: w86b7bfc3. Nothing is pushed; pushing needs Cole's yes.

## Branches
| Branch | At | What it is |
|---|---|---|
| main | f0101f1b | Gen 9 and Champions, reviewed. No Gens 1-8 yet |
| allgens/freeze | 59072fe3 | Gens 1-8 finals engine **8a333eb6** plus scenario files and records. main is its ancestor |
| allgens/natdex | 8c0a3834 | Champions National Dex on the event core, engine 3fe8aaac, reviewed. Finals come after Gens 1-8 |
| allgens/gen9 | moving | Gen 9 and Champions fixes. Not reviewed since 9cac1bfa; about +7.5% instructions, must be +3% or less |
| allgens/oracle | moving | Scorer. 98953e6a scores the first finals; 0c756df2 is approved for retries |
| allgens/rare | fdd1ab3b | Tests and tools only for Gens 3-8; merge after the finals |

## Running
First finals of the 14 Gens 1-8 rows, since 19:04, on unraid, from the worktree allgens-freeze-run (leave it alone).
The Oracle PM's note is docs/all-gens/state-oracle.md on allgens/oracle; a cut-off final is ended with `allgens.js finish BATCH`.

## Next
1. Oracle: correct the list of names that can't act in singles (Commander, Receiver, Power of Alchemy, tie shuffles), by playing
   each name against a stand-in. No affected singles row counts as passed before that.
2. Gens 1-8 finals done and scenarios gated: publish the scoreboard, then merge allgens/freeze into local main.
3. National Dex finals on 3fe8aaac, after `tests` with Python and the scenario gate on that commit.
4. Gen 9: speed, last misses, review, merge, then 20,000 games per part, then finals for 13 rows.
5. Merge allgens/rare's tests, recheck finished rows for regressions, remove the allgens-* worktrees and unraid folders.

## Waiting for Cole
- Decision 6f504ebbb10e: Embody Aspect and Teraform Zero in the two National Dex rows, which no legal game can contain.
- Whether the grouped port commits (several mechanics each) stay as they are. They stay unless Cole says otherwise.
- Any push or release.
