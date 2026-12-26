# State of the all-generations work

As of 2026-12-26, 08:15 EST. Work ledger item: w86b7bfc3. Nothing is pushed; pushing needs Cole's yes.

- **Finals:** all 29 rows have played theirs within the limit, 36 misses in 1,160,000 games. All 29 rows pass.
- **Main's engine:** 9c9141c9. Every row was rechecked on it: tests, 21,563 scenarios, 1 miss in 116,000 games.
- **The two National Dex rows** pass because Cole decided on 2026-12-26 that five ability names no legal team can have (Embody
  Aspect, four forms, and Teraform Zero) don't count. `tools/allgens/lib/impossible.js` proves it each time the scoreboard is
  written, and ALL-GENS.md lists them.
- **Known differences:** [state-gen9.md](state-gen9.md) and [gen9-open-games.jsonl](gen9-open-games.jsonl) for Gen 9 and Champions.

## Waiting for Cole
- Any push, tag, release or PyPI upload. The release text is in state-gen9.md under "Release-note text".
- A Python API like `Battle` for Gens 1 to 8, which play through `BattleStream` only.

## After an engine change
Tests, the scenario gate, a development batch for every row and a review, before it goes to main. A row's final stays valid as
long as no later batch or scenario on a newer engine fails.
