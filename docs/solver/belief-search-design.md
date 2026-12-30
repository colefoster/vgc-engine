# Belief search: deciding when the opponent's sets are hidden

Status: implemented in `crates/vgc-solver/src/belief.rs` (`belief_solve`), Python `vgc_engine.solve_belief`.
The mimikyu kcheck-mt driver is `belief:` (`ml/vgc_model/audit/kcheck_mt/belief_driver.py`).

## The problem

On Switch (closed team sheets) the opponent's moves, item, ability, spread and tera are hidden until the log
reveals them. The searches mimikyu has tried so far each picked one or a few guesses and searched as if the guess
were true:

- **Depth-1 determinized search (2026-10-20):** 4 prior worlds, the opponent restricted to ACT's top-4, LP
  maximin over the worlds' matrices with the opponent's strategy shared across worlds. NEUTRAL.
- **Sampled worlds, `worlds.rs` (2026-10-25):** solve each world separately, average each of our actions' values
  against each world's equilibrium opponent strategy, take the argmax. K=4 NEUTRAL.
- **Depth-2 tree (2026-11-16):** one prior-modal world, ACT top-4 menus on both sides, WIN leaf. +3.2pp in sim,
  +11.1pp against ACT-self, −1.1pp [−3.4, +1.1] on the PS ladder: it planned against ACT's guess of the opponent.

Two separate faults run through these:

1. **Information structure.** We cannot see the world, so our strategy must be the same in every world. The
   opponent can see it (it knows its own sets), so its strategy may differ per world. Averaging per-world solves
   (`worlds.rs`) breaks both halves: each world's opponent strategy is an equilibrium against *our* strategy for
   that world, as if we knew it (strategy fusion), and our actions are scored against those fixed strategies
   rather than against an opponent who replies to what we actually play. Sharing one opponent strategy across
   worlds (the 10-20 LP) breaks the other half: it pretends the opponent does not know its own set.
2. **Opponent model.** Restricting the opponent to ACT's top-k replies makes the search exploit ACT's
   predictions. Against ACT it wins big; against people it does not.

## Approaches considered

**A. Bayesian game at the root, double oracle, determinized continuation (chosen).** Sample K worlds from the
posterior. At the root, solve the zero-sum Bayesian game exactly: one mixed strategy `x` for us, one strategy
`y_w` per world for the opponent,

```
max_x  sum_w p_w  min_{y_w}  x' M_w y_w
```

where `M_w[a][b]` is the value of the joint pair in world w: chance enumerated by the existing frontier code,
children solved `d-1` more plies in that world by the existing recursive solver, then a leaf. This is one LP; double
oracle keeps it lazy (our best response against every world's opponent strategy, each world's best response
against `x`). The opponent is an equilibrium player over its full legal action set in its own world, never a model
of one.

- Exact for the decision we actually take (the root information set). Below the root each world is solved as if
  both players knew it. That fuses strategies at depth ≥ 2 only, and depth was not the binding constraint in any
  mimikyu experiment (the tree reached depth 2 on 95% of decisions and turned it into nothing on the ladder).
- Reuses everything already built and verified: frontier enumeration, chance compression and outcome classes,
  per-world TT, deadline and replay budget, the double-oracle pattern.
- Cost: K worlds x the cells double oracle touches. Full-width opponents are affordable because only best-response
  scans touch every opponent action, against a small support of ours.

**B. Simultaneous-move information-set MCTS (SO-ISMCTS with decoupled regret matching or Exp3).** Resample a
world each iteration from the belief and descend a tree keyed by public history; selection at each joint node by
decoupled regret matching. Handles multi-turn information sets and information-gathering lines approximately.
Rejected for now: a doubles node has ~10^2 x 10^2 joint actions and the chance outcomes are wide, so decoupled
bandits need visits we cannot buy in a few seconds (one `step()` plus a leaf per visit); sampled chance adds noise
the enumerated frontier does not have; and SO-ISMCTS still fuses the *opponent's* strategy (its nodes are keyed by
our information). Its values would be noisy exactly where the gate needs them sharp.

**C. Public-belief-state search with a learned value (ReBeL-lite), or online outcome-sampling MCCFR.** The
principled answer for imperfect information at depth: subgame solving over a public belief state with a value
network that takes the belief as input. Rejected for this piece: it needs a PBS-conditioned value net (the `vn`
net is state-only) and a self-play training loop; MCCFR over this tree would not converge inside a turn's budget.
It stays the long-term direction if A shows the information structure matters and depth starts to bind.

A also has the property the brief asks for at opponent nodes: equilibrium play over the belief, with no learned
opponent model to overfit to.

## The belief

**Prior.** `position_from_replay(..., prior_sample_seed=s)` draws a full set for every opponent mon from the usage
prior (Smogon 1500 + Bring Four chain, the same prior the rules decision maker found best), conditioned on every
hard reveal: moves used, items and abilities named, and the item clause. Drawing M candidates (16 by default) gives
an importance sample of the prior; identical draws merge, adding their counts.

**Bayesian update.** Each candidate is weighted by the likelihood of what the log showed beyond the hard reveals
(`belief_evidence.py` in mimikyu; it reads only the player's own stream):

| evidence | what the log shows | world penalized | factor |
|---|---|---|---|
| Choice lock | two different moves in one stint | holds a Choice item | 0.02 |
| Life Orb | a damaging hit with no recoil line | holds Life Orb (not Magic Guard / Sheer Force) | 0.05 |
| Leftovers | below full HP at end of turn, no Leftovers heal | holds Leftovers | 0.05 |
| speed order | our mon and theirs used same-priority damaging moves in one turn | its stat x Scarf x boosts x paralysis x Tailwind (x Trick Room) predicts the other order | 0.1 |

Factors are soft (a misread log or an unmodelled effect costs a factor, not the world). Speed pairs are skipped on
turns with Quick Claw, Custap, After You or Quash, and for mons whose world ability changes speed or priority.
The K heaviest distinct worlds (4 by default) enter the search with their posterior weights.

Not modelled yet: damage dealt and taken (spread and attack/defense items: needs the damage calc with the full
field context per past hit), and the opponent's past choices as evidence about its set (a mon that never attacks
is likelier to carry support moves). The engine API takes arbitrary weights, so either can be added in the caller.

## Simultaneous moves

Each turn is one simultaneous move, which is why the root is a matrix game per world and why the root problem is
an LP rather than a max over actions. Pivot picks (U-turn etc.) are separate joint actions, as in the recursive
solver.

## What is implemented

`crates/vgc-solver/src/belief.rs`:

- `solve_bayes_lp(p, mats)`: the restricted Bayesian game as one LP (`max sum_w p_w t_w`, `t_w <= x' M_w e_j`).
  Payoffs are shifted to ≥ 1 so `sum x <= 1` binds and the slack basis is feasible; tableau simplex with Bland's
  rule; the opponent strategies are the duals. The LP is very degenerate (every world row starts at rhs 0): pivots
  below 1e-9 are refused (a 1e-12 pivot wrecked a real 4x4 two-world game), and every answer is certified by its
  duality gap (primal guarantee vs our best response to the duals), with a perturbed rerun as fallback.
- `bayes_double_oracle(game, seeds)`: lazy cells; reports `converged`, the exploitability of the final strategies
  over the full game (0 at an equilibrium), every own action's value against the final opponent strategies, and
  the last restricted solution if the budget cut it.
- `belief_solve(worlds, side, cfg, leaf)`: the engine game. Our actions are the joints legal in every world
  (optionally a menu, e.g. ACT's top-k, in preference order); each world's opponent actions are its full legal set
  (or an optional menu). Iterative deepening over `max_depth`, one deadline and replay budget for everything
  (thread-local budget, as `solve_endgame_anytime`). At the depth limit the leaf is **batched**: one call per root
  cell with all non-terminal children (terminals are ±1 / 0 in Rust), optional memo per world by canonical hash.
  Deeper children go through the recursive solver (`CellCtx`, a borrowed per-world solver context that reuses the
  exact `RecursiveGame::payoff` code paths; `cell_frontier` was split out of `payoff` without changing it).
- Python: `vgc_engine.solve_belief(battles, weights, side, time_budget_ms, max_depth, compress, mass_eps,
  max_combos, outcome_classes, chance_samples, replay_budget, own_menu, opp_menus, leaf, anytime)` and
  `vgc_engine.joint_actions(battle, side)`. `leaf=None` runs the Rust `hp_ratio_leaf` with the GIL released; a
  callable gets `list[observation]` and returns P1-perspective scores (the `solve_endgame` contract).
  `value_net=vgc_engine.ValueNet(path)` scores the leaves with the `vn` state-only value net in Rust
  (`docs/solver/value-net.md`), GIL released.
  `threads=N` spreads the search over cores at any depth ([`parallel-deep.md`](parallel-deep.md)).

The engine's default path is untouched: no `vgc-engine-core` change; the recursive solver's only change is the
`cell_frontier` extraction.

## Tests

`cargo test --release -p vgc-solver belief` (unit) and `--test belief` (engine):

- LP = matrix-game value with one world (50 random games); LP = brute force over the opponent's pure tuples with
  1-3 worlds (60 random + 300 degenerate games); the LP strategies are unexploitable; double oracle reaches the
  same value with exploitability < 1e-8 and stays lazy (40 dominated columns per world, ≤ 2 enter).
- Strategy fusion, measured: on 300 random two-world 3x3 games, `worlds.rs`'s averaging pick does worse than the
  best pure Bayesian row (against an opponent that knows the world) in a substantial share of games, and never
  better than the Bayesian maximin.
- One world reproduces the plain recursive solve: same value at depth 1 (2v2 fixtures, both sides) and depth 2
  (1v1 fixtures), exploitability < 1e-6, and the chosen action scores the value.
- Hidden ability (Bronzong Levitate / Heatproof): the pick follows the belief, and agrees with `worlds.rs` where
  the opponent's reply barely matters.
- **Hidden Focus Sash** (Cinccino vs Alakazam): Double-Edge is the sure KO with no sash; Tail Slap breaks a sash.
  Certain no-sash → Double-Edge; certain sash → Tail Slap; 5% sash → Double-Edge; 50% → Tail Slap. The prior-modal
  world alone (no sash) would always pick Double-Edge.
- One deadline for all worlds (2v2, 4 worlds, 200 / 800 ms: returns within budget + 150 ms); replay-bounded solves
  are deterministic; batched leaf: one call per root cell at most.
- Python: one world = `solve_endgame_anytime` at depth 1 (both sides), hidden-ability pick, batched callable leaf
  and error propagation, deadline.

## Cost (first numbers)

kcheck-mt smoke (unraid E-cores, loaded box, real150 scenarios, ACT-doduo-ar-2 menus k=8, K=4 worlds, depth 1,
`hp_ratio_leaf`, outcome classes): drawing and weighting 16 candidate worlds 35-60 ms; the Bayesian solve
converged on every decision in 0.04-4.9 s (median ~0.7 s) against full-width opponents of 40-60 joint actions per
world, 50-1,400 root cells, exploitability 0.

## Sim result (mimikyu kcheck-mt, pre-registered)

Fresh pool realBZ900 (hil 2026-12-01) x 8 seeds, ACT-doduo-ar-2 menus (top 8), K=4 worlds, depth 1, gate 0.02,
leaf = value net **`vn_d2_wd05`** (sha256 `a84cc988a86bb1af...`; the final `vn_octnov_d2` came later and was not
scored): search − ACT as served **+1.4pp [+0.1, +2.7]**; the same search on one prior-modal world +0.0pp; belief −
one world +1.4pp [+0.3, +2.5]. Opponent guards: usage_prior +1.3, heuristic +1.9, held-out neural +7.8, ACT-self
+7.1. Not served. Details: mimikyu `plans/act_belief_search_20261202.md`.

## Reproduce

```
cargo test --release -p vgc-solver --lib belief
cargo test --release -p vgc-solver --test belief -- --nocapture
cd crates/vgc-engine-py && maturin build --release --features ps-rng && pytest tests/test_solve_belief.py
```
