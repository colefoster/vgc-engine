# Action-independence factoring (PR-I.2)

Lossless relative to the flat cross product over per-site expansions
(`expand`, damage segments): a factored cell has the same canonical states
with the same probabilities. Opt-in via
`SolverConfig::use_action_independence_factoring` (default off).

**Since #5, outcome classes (`classes.rs`) are the default lossless path.**
They are verified per context and more exact than the segment expansions.
Factoring defers to them (`FactorBail::Classes`), so it engages only when
classes are off (`set_outcome_classes_disabled`) or a lossy damage collapse
is on. The census, fuzz and A/B below ran on the segment path, which is
where factoring applies.

Code: `crates/vgc-solver/src/factoring.rs` (the gate, `factor_groups`),
`crates/vgc-solver/src/factored.rs` (the tensor enumerator). Design history:
`docs/design/pr-i-action-independence.md`.

## What changed

- **The old classifier was unsound.** It listed breakers it knew about and
  said `FullyFactor` otherwise. On real Switch positions it passed a Life Orb
  Leaf Storm user hit by a Berserk Dragon Pulse (L1 0.027 between the factored
  and flat frontiers). In July the `NO_SLOT` tiebreak bail hid this. Main has
  since stopped recording tiebreak draws on turns without a speed tie, so on
  current main the old path would have engaged and been wrong.
- **New gate, deny by default** (`factor_groups`). Every mon on the field and
  every chosen action must be on an allow-list with a known effect class.
  Damaging moves come from a table generated from PS `data/moves.ts` (plain
  data keys only), plus a short hand-audited list. Unknown → refuse. The gate
  does not make a yes/no call per cell. It splits the acting slots into
  groups with a union-find:
  1. **One writer per mon.** Every action whose draws can change a mon is put
     in one group with the others that can: attackers (spread targets
     included), status-move users, and the mon's own action when it changes
     itself (recoil, drain, Life Orb, Shell Bell, self stat change, contact
     punishment taken, Protect, status move on itself, wake-up / thaw /
     confusion).
  2. **Reads follow writes.** An action that reads its own mon's state joins
     every other-group writer that resolves first. "Reads its own mon's state"
     means a secondary or status move landing on it, an on-hit
     ability or item (Berserk, Weakness Policy, Stamina, ...), an HP-threshold
     ability (Blaze, ...), or a self-reading move (Eruption, Gyro Ball, ...).
     The pre-turn order is trusted only when no mon can speed up mid turn.
     That excludes Mega Evolution, Trick Room, switches,
     weather/terrain-speed abilities, Quick Feet, Unburden and Grassy Glide.
     Otherwise every writer counts as earlier.
  3. **No other channels.** Refused outright: field, side and ally effects
     (weather/terrain/screen moves, redirection, Helping Hand, Veils, Friend
     Guard), reordering (Tailwind, Trick Room, After You), pivots, forced
     moves, mid-turn picks, speed ties.
- **Tensor enumerator** (`factored.rs`). It groups draw sites by gate group.
  For each group it replays that group's sites with every other site pinned,
  then merges the group's tuples into classes by the real `canonical_hash`.
  Next it replays one real `step()` per combination of class representatives,
  with probability equal to the product of the class masses. States are never
  composed by hand. Runtime guards fall back to the flat path; they never
  return an estimate:
  - a draw with no acting slot, or keyed against a slot its action cannot
    change;
  - a counter-factual site seen only in a product replay;
  - a product replay that consumes a group's draws differently from its own
    pass, unless the group did not act at all.

  Lazy re-record runs per group pass.
- **Battle-ending cells.** Classes merge states after the whole turn,
  end-of-turn residuals included. A product cell where the battle ends skips
  those residuals. Those cells are replayed member by member instead.
  Adversarial review found this case; the real census then confirmed it.
- Diagnostics: `factorability_refusal`, `FactorReport`,
  `tensor_enumerate_ungated` (audit only), `budget::replays_total`.

## Numbers

Census: `factoring_census` on 1,043 real positions (mimikyu Switch and
kcheck-mt decision records), 6 sampled cells each. Every cell is compared
against the flat cross product (mutual-focus tensor off) with lossless
enumeration. Cells over 100k combinations (795) are not verified. Run on
colepc, shared with other jobs. Replay counts are deterministic.

| | cells | flat replays |
|---|---|---|
| verified cells | 5,190 | 19.9 M |
| per-actor tensor, **no gate** (audit mode): engaged | 946 | |
| ↳ exact | 759 | 5.07 M → 0.39 M (13×) |
| ↳ **wrong** (states dropped, L1 up to 1.87) | 187 | |
| old catalog classifier + tensor: wrong cells seen | ≥1 (the Life Orb / Berserk case) | |
| **new gate: engaged** | 23 | 91.6 k → 13.4 k (6.8×) |
| ↳ wrong | **0** | |
| gate accepted, tensor bailed (single drawing group 1,168, nothing to draw 136, site shape 65, not smaller 49, consumption 4, unattributed 3) | 1,425 | |

Effect on the whole cell population: 19.93 M → 19.72 M flat replays (−1%).
The 23 engaged cells hold 0.5% of the replay mass. Over 100k combinations,
the gate engaged on 1 of 795 cells. Those monster cells (spread plus focus
fire) are coupled, and a correct gate merges them into one group.

Where the gate refuses cells, by first failing rule (uncapped): status move
not listed (Tailwind, Trick Room, Follow Me, Helping Hand, screens, Parting
Shot, ...) 1,526; damaging move not listed (pivots, Sucker Punch, Last
Respects, ...) 712; ability 703; item 568; Unburden 99; speed tie 88.

Solve A/B (`factoring_solve_ab`, depth 1, lossless, 11 real positions
solved by both arms): identical values and top actions. Replays were
672,760 off and 672,790 on. Factoring never engaged in these solves; the
extra replays were wasted record passes, now trimmed for draw-free cells.

**Verdict.** The ungated census puts the upper bound at 25% of replay mass,
but 20% of the cells it engages come out wrong. Cells that are both sound and
splittable are rare in real play, and most of them are cheap. The pivots,
field moves and focus fire that dominate real turns couple the actors. The
feature stays opt-in. It is now sound, where before it was a latent hazard.
Larger wins have to come from per-site outcome classes, depth reduction or
a learned leaf, not from action factoring.

## Soundness evidence

- Real positions: `factoring_census` compares every engaged cell against the
  flat cross product (mutual-focus tensor off).
- Random positions: `tests/factoring_fuzz.rs`. The positions are random
  doubles teams drawn from a pool that mixes listed and unlisted traits. Half
  are endgames with the bench fainted. Joint actions are random, and so is
  the record seed. The default test runs 80 cells. The `#[ignore]` run covers
  20 × 200 cells (cap 50k combinations): 1,037 engaged cells, all exact;
  2,993 refused (2026-12-02).
- Unit fixtures: one test per gate rule (`factoring::tests`). Exactness
  fixtures cover four-way attacks, faint-before-acting, Protect, a switch, a
  secondary and battle-ending cells. The gate is load-bearing: on Life Orb +
  Leaf Storm into Berserk, the ungated tensor drops mass and the gate refuses
  (`factored::tests`).
- An independent adversarial review of the gate found four holes before
  merge: mid-turn speed-ups from switch-in weather/terrain, Quick Feet and
  Grassy Glide; and the Veils lapsing on a faint. The census found the fifth,
  battle-ending cells. All five are fixed, with tests.

Representatives: a factored state's `Battle` is the replay of the most
probable class combination. The flat path keeps the most probable single
combo. Both carry the same canonical hash and the same mass, but exact HP
within an HP bucket can differ. The mutual-focus tensor that is on by default
has the same property. A leaf that reads exact HP can see a different value.

## Reproduce

```
cargo run --release -p vgc-solver --example factoring_census -- <positions.jsonl> --cells 6 --cap 100000
cargo run --release -p vgc-solver --example factoring_solve_ab -- <positions.jsonl> --depth 1 --replays 500000
cargo run --release -p vgc-solver --example factoring_probe -- <positions.jsonl> <line> <cell>
cargo test --release -p vgc-solver --test factoring_fuzz -- --ignored --nocapture
```

Positions: mimikyu decision records with a `battle` field (the census used
1,082 Switch / kcheck-mt positions, `real_positions.jsonl`).
