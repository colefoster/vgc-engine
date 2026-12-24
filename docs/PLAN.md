# PLAN

Incremental phased roadmap. **Each phase ships a usable artifact and ends with a measurable gate.** Do not start phase N+1 until phase N's gate is green and documented in `data/runs.md` (or this file's "Phase log" section).

## Ordering principle

**Modern-gen first, then backfill.** mimikyu (the consumer) needs gen 9 doubles VGC. Building gens 1→9 in order would burn months on detour work with no payoff. So:

- **Phase 1–4** ship gen 9 doubles end-to-end (minimum viable VGC sim).
- **Phase 5+** backfill earlier gens, share code where mechanics didn't change, only diverge where they did.

Within gen 9 itself we **slice by mechanic coverage, not by feature completeness**: implement the moves/abilities/items that appear most in the mimikyu replay corpus first, climb the long tail later.

## Current phase

Status on 2026-12-23. **The work of Phases 2 to 4 is largely done; none of their gates
has been passed as written.** The gates score agreement with real replays from mimikyu's
corpus, which was not available to run them on (see the finish-line checklist). Accuracy
is measured against Showdown directly instead, on random games and its own test suite.

| Phase | Where it stands |
|---|---|
| 2, top-50 mechanics | Done, and long passed. Tera came with it, so "No Tera yet" below no longer holds. |
| 3, long tail | Champions (Reg M-B, M-C, M-D): 99.86% of random Reg M-D games match Showdown line by line. Standard gen 9: every legal move is checked and all but one log line match, but 72.6% of random Reg I games do, because abilities and items that Champions lacks are still missing. **This is the open work.** |
| 4, performance and integration | About 330x Showdown's per-turn speed on one thread, and mimikyu uses the Python bindings for search and self-play. No integration PR was measured against the gate. |

The [README's status section](../README.md#status) has the current figures and their
sources, and `tools/protocol/ps-moves/known-failures.json` the known move gaps.

> **Finish-line checklist (2026-10-06):** see
> [`docs/finish-line-2026-10-06.md`](finish-line-2026-10-06.md) for the Gen 9
> doubles milestones (including Champions), evidence status and open decisions.
> It does not change the phase gates below. It was last updated on 2026-10-07, so
> the counts in it are older than the table above.

> **Supporting docs backlog (2026-10-07):** see
> [`docs/reach-backlog-2026-10-07.md`](reach-backlog-2026-10-07.md) for planned
> quickstarts, a coverage/accuracy matrix, benchmarks and writeups. Planning
> only; it is not a gate change.

> **Target regressions (2026-10-07):** see
> [`docs/target-regressions-2026-10-07.md`](target-regressions-2026-10-07.md)
> for the pre-fix Ripen / Keen Eye / Mind's Eye baseline and next fix owners.
> Not a gate change.

---

## Phase 0 — Scaffold (DONE 2026-06-15)

- Repo created, docs written, license chosen.
- No Rust code yet.
- **Gate:** docs reviewed, mimikyu team agrees on scope.

## Phase 1 — Skeleton + corpus analysis (~1 week)

- Cargo workspace: `vgc-engine-core` (sim), `vgc-engine-data` (build-time data gen), `vgc-engine-py` (pyo3), `vgc-engine-cli` (debug harness).
- `build.rs` pulls `@pkmn/dex` JSON dumps for gen 9 + Champions mod overlay, generates Rust source for: species table, move table, item table, ability table, type chart.
- Corpus analysis script: scan mimikyu's replay corpus, output frequency tables for moves / abilities / items / formats. **This drives the Phase 2 work order.**
- `Battle::new()` + `step()` stubs that compile but always return `Continue`.
- **Gate:** `cargo test` passes (with empty tests); `python -c "import vgc-engine; vgc-engine.Battle()"` works from mimikyu's venv; corpus frequency report committed to `data/corpus_frequency.md`.

## Phase 2 — Top-50 mechanic coverage, gen 9 doubles (~3–4 weeks)

- Implement the 50 most-frequent moves, 30 most-frequent abilities, 20 most-frequent items from Phase 1's corpus analysis.
- Doubles targeting (`-1`/`-2`/`+1`/`+2` per PS spec), spread move damage rolloff, redirection (Follow Me / Rage Powder), Protect family.
- Weather (Sun/Rain/Sand/Snow), terrain (4 types), screens, Tailwind, Trick Room.
- Status conditions, stat stages, type chart, crit, accuracy/evasion.
- No Tera yet (it has landed since), no Z-moves (gen 7 only), no Dynamax (gen 8 only) — gen 9 doesn't have those except Tera.
- **Gate:** 1000-replay differential vs. PS — ≥80% turn-level agreement on the mimikyu corpus, ≥95% on battles that only use the implemented mechanic set.

## Phase 3 — Long-tail coverage to 95% (~4–6 weeks)

- Climb the corpus frequency curve. Target: implement everything that appears in ≥0.1% of corpus turns.
- Tera (gen 9 signature mechanic).
- Champions VGC Reg M-B mod overlay — Mega Evolution + new abilities/moves. **Full impl plan: [`docs/gaps/champions-impl-plan.md`](gaps/champions-impl-plan.md).**
- All edge-case interactions surfaced by the differential harness.
- **Gate:** ≥95% turn-level agreement on full mimikyu replay corpus (≥10k battles).

## Phase 4 — Performance + MCTS integration (~2–3 weeks)

- Profile, eliminate remaining allocations, vectorize hot paths.
- `Battle: Clone + Copy` if struct size permits (target ≤2KB).
- `chance` feature flag emits enumerated outcome frontier for MCTS.
- pyo3 bindings finalized: `Battle`, `Choice`, `step`, `legal_choices`, `clone`, `serialize`, `deserialize`.
- **Gate:** mimikyu integration PR — `vgc-engine` replaces PS in at least one rollout path, ≥10× wall-clock speedup measured.

## Phase 5+ — Backfill earlier gens (open-ended)

Order TBD; likely **gen 8 → 7 → 6 → 5 → 4 → 3 → 2 → 1** (newest backward, since the delta shrinks each step). Driven by external demand, not the mimikyu roadmap.

Each backfill gen follows the same phase structure (corpus → top-50 → long-tail → perf), against that gen's competitive replay corpus.

---

## Phase log

| date       | phase | result | notes |
|------------|-------|--------|-------|
| 2026-06-15 | 0     | DONE   | repo scaffolded, no code |
| 2026-06-15 | 1     | DONE   | cargo workspace (core/data/py/cli), build.rs codegens 1416 species / 935 moves / 581 items / 311 abilities / 18-type chart from @pkmn/dex; pyo3 wheel installs into mimikyu's .venv-analytics and `import vgc_engine; vgc_engine.Battle()` works; corpus_frequency.md generated from 1,047,787 replays (top-95% cutoffs: 166 moves / 27 abilities / 10 items / 152 species — Phase 2 work order) |
