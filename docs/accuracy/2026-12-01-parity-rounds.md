# Showdown parity rounds 6-11, 2026-11-30 to 2026-12-01

Six rounds of fixes against Showdown `16db150a`, continuing [the 2026-11-05 rounds](2026-11-05-parity-rounds.md).
The goal was to fix every difference from Showdown, including RNG draw-order differences (the engine now makes
Showdown's PRNG draws, in Showdown's order, wherever it was found to differ). 682 fix commits, merged lane by lane
into this branch; each lane's fixes cite the Showdown file and function they match.

## Results

### Random legal Reg M-C games (`tools/protocol/ps-fuzz.cjs`, replayed with `sim_check`)

Each fresh batch is 15,000 games on seeds no fix was developed against, measured on the tip of the time.
"Identical" means logs, both sides' requests and the end record match byte for byte.

| Batch (seeds) | Engine | Identical | State differs | Text only |
|---|---|---|---|---|
| r6a (30000, 3,000 games) | start (`36e9c43e`) | 97.27% | 41 | 41 |
| r6b (31000) | start | 97.26% | 181 | 230 |
| r7b (50000) | after round 6 | 99.12% | 62 | 70 |
| r8a (70000) | after round 7 | 99.52% | 42 | 30 |
| r9a (80000) | after round 8 | 99.75% | 21 | 17 |
| r10a (90000) | after round 9 | 99.73% | 22 | 19 |
| r11a (100000) | after round 10 | **99.73%** | 21 | 20 |

Every batch a round worked on now replays 100% identically (r6a, r7a-style subsets, r8a, r9a and r10a are all
3,000/3,000 or 15,000/15,000), but each fresh batch still turns up about 40 new rare causes: the accuracy on unseen
games has levelled off at about 99.73%. The remaining causes are mostly one-off combinations of uncommon moves,
abilities and items that uniform random teams reach and real teams rarely do. Reaching zero on fresh batches would
take many more rounds; r11a's 41 games are the starting point for the next one.

### Showdown's own test suite (`tools/protocol/ps-suite`)

| | Scenarios in the gate | Known gaps |
|---|---|---|
| Start | 447 | 150 |
| Now | **1,200** | **0** |

The gate gained 563 regression scenarios (one per fix where practical, in `extra.jsonl`), and all 128 Showdown
test scenarios that were known gaps now pass, including singles and mechanics outside Reg M-C (Primal weathers,
Tera, Commander, Dancer, Neutralizing Gas and others).

### Tera formats (new)

The fuzzer can now play Tera formats (`FUZZ_FORMAT=gen9vgc2025regi`, `FUZZ_TERA`, `FUZZ_POOL=champions`).

| Batch (3,000 games each) | Start | Now |
|---|---|---|
| tera1 | 40.3% | **100%** |
| tera2 | 36.1% | **100%** |

### Real Reg M-C ladder replays (Nov 20-29, `tools/accuracy`)

Two new samples of 1,300 battles each from the same 3,000-replay draw. F was open (its divergences were fixed);
E was sealed until the final measurement.

| Sample | Mode | Start | Now |
|---|---|---|---|
| E (sealed) | Showdown's PRNG | 99.5% | **99.8%** (1,297) |
| E (sealed) | forced outcomes | 98.8% | **98.9%** (1,286; 7 of 11,415 turns diverge) |
| F (open) | Showdown's PRNG | 99.4% | 100% |
| F (open) | forced outcomes | 98.5% | 99.2% (no state divergence; 11 battles leave unmatched draws) |

E's remaining forced-outcome divergences, not yet triaged: `619c917580` t6, `68c20e86e5` t5, `82b4b109fc` t4,
`8ce636b605` t2, `98840e3c8a` t2, `cd4874cb6f` t2, `de8e02c926` t2. On Showdown's PRNG: `5394660a05` t10,
`82b4b109fc` t5, `de8e02c926` t2.

## What changed, by area

- **Draw order** (`crates/vgc-engine-core/src/ps_events.rs`, new): Showdown-style handler collection for an event
  and its speedSort, with one tie shuffle per tied group, for BasePower, Modify{Atk,SpA,Def,SpD,Spe}, ModifyBoost,
  ModifyAccuracy, TryAddVolatile, TryMove, SetStatus, Immunity, BeforeMove, Damage and the Update/residual sorts.
  The residual runs every family in Showdown's (order, priority, speed, subOrder) order.
- **Mechanics**: several hundred fixes, among them Illusion kept in battle state, last move tracked by id
  (Disable, Encore, Spite, Instruct), Stalwart / Propeller Tail tracking, Ally Switch targeting, Counter / Mirror
  Coat arming, Emergency Exit, Eject Button / Red Card order, Future Sight (helping hand, Infiltrator, berries),
  Substitute targets resolved first in spread moves, DamagingHit order across targets, Receiver in the residual,
  strong weathers, Delta Stream, Download, Dancer, Commander, Neutralizing Gas, Bad Dreams and Nightmare
  (previously no damage), Collision Course / Electro Drift (previously no boost), Return / Frustration happiness
  (previously 0 power), Champions custom-game levels (stats at level 50), Stellar Tera and Tera formes.
- **Protocol**: hundreds of log-line, tag and ordering fixes, and request fields (`disabled`, `trapped`,
  `canTerastallize`, PP under Pressure).

## Compatibility

- **Same-seed results change.** Anything comparing seeded results (kcheck-mt baselines, stored fuzz results)
  needs a new baseline.
- **Saved state.** New serialized fields carry `serde(default)` values, so older snapshots load; the replay
  position digest (`crates/vgc-engine-replay/tests/position.rs`) drops each new field at its rest value.
- A move aimed at its user's own slot now fails with `[notarget]`, as in Showdown.
- `legal_choices` no longer offers Terastallization to a mon that can Mega Evolve.

## Regression gates at the tip

- `cargo test --workspace --exclude vgc-engine-py` (CI), `ps_suite` (1,200 scenarios) and `save_load`: pass.
- Core unit tests: 1,395 pass.
- No game that was identical at any point regressed: every merge ran the stored batches and required BROKEN 0.

## Speed

`perf_bench --battles 5000` (default build), 7 alternating runs each on unraid, median: **4,169 ns/step on
`main` (`36e9c43e`), 5,886 ns/step here**, about 41% more time per step (about 29% fewer steps per second).
`step()` still allocates nothing. Most of the cost is plausibly the new per-event handler collection and
the speed-ordered residual; it has not been profiled, and is the main follow-up for self-play throughput.

## Known gaps

- Fresh random batches: about 0.27% of games still differ (r11a's 41 games, unfixed).
- Seven moves that are Past in Champions but allowed in Champions custom games have no engine effect: Embargo,
  Foresight, Odor Sleuth, Miracle Eye, Telekinesis, Tar Shot and Spotlight.
- Standard Gen 9 with the full move pool (outside the Champions pool) is barely fuzzed; a trial showed many
  divergences on moves the Champions formats never needed (False Swipe, Metronome).
- Some intermediate commits on the lane branches don't build on their own; bisect on merge commits.
