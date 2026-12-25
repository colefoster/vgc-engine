# State of the all-generations work

As of 2026-12-24, 22:25 EST. Work ledger item: w86b7bfc3. Nothing is pushed; pushing needs Cole's yes.

## Branches
| Branch | At | What it is |
|---|---|---|
| main | allgens/freeze and this file | Gens 1-8 on the event core, all 14 rows passed on engine **8a333eb6**; Gen 9 and Champions as before |
| allgens/freeze | e622e06f | Merged into main |
| allgens/natdex | d44744b8 | Champions National Dex on the event core, engine 3fe8aaac, reviewed. Finals come after Gens 1-8 |
| allgens/gen9 | moving | Gen 9 and Champions fixes. Not reviewed since 9cac1bfa; about +7.5% instructions, must be +3% or less |
| allgens/oracle | moving | Scorer. 98953e6a scores the first finals; 0c756df2 is approved for retries |
| allgens/rare | fdd1ab3b | Tests and tools only for Gens 3-8; merge after the finals |

## Next
1. National Dex finals on 3fe8aaac, after `tests` with Python and the scenario gate on that commit. Then merge allgens/natdex.
2. Causes of the three misses in the Gens 1-8 finals (gen7doubles mechanics 12392, gen6doubles mechanics 15151 and 18059).
3. Gen 9 (allgens/gen9): Slow Start regression, Dancer, Future Sight, speed at +3% or less, review, merge, then finals for
   Gen 9 singles and doubles and the ten Champions rows.
4. Merge allgens/calc-hp (calculator and joint_actions fixes, in review), harvest/2026-12-24-engine-launch (Python packaging and
   docs, reviewed) and allgens/rare (tests only). Then recheck every finished row, since the engine commit changes.
5. Measure the README's speed figures again on unraid. Update the README Status section.
6. Remove the allgens-* worktrees and our unraid folders.

## Waiting for Cole
- Decision 6f504ebbb10e: Embody Aspect and Teraform Zero in the two National Dex rows, which no legal game can contain.
- Whether the grouped port commits (several mechanics each) stay as they are. They stay unless Cole says otherwise.
- Any push or release.
