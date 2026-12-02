# State-only value net (solver leaf)

A small value function that reads an engine `Battle` directly, for the
solver's leaf. Before it the choices were `hp_ratio_leaf` (fast, weak) or
mimikyu's WIN model (~15 ms per position, because it re-parses the protocol
history).

Code: `crates/vgc-solver/src/value_net.rs` (encoder, CPU net, weight
loader), `crates/vgc-engine-py` (`value_net_spec`, `value_net_encode`,
`ValueNet`, `value_net=` on `solve_endgame_anytime` /
`solve_endgame_worlds`), `tools/value-net/` (training, export, WIN
comparison). Nothing in the engine's default path changes; the solver's
default leaf is still `hp_ratio_leaf`.

## Features

`value_net::encode(&Battle, cats, nums)` writes 240 int ids and 448 floats.
No protocol history.

- 12 mon tokens, 6 per side: active a, active b, then the living bench in
  team order. Fainted mons are empty tokens.
- Per mon, 20 ids: species, item, effective ability, 4 moves, 2 effective
  types, Tera type, status, role (active a / active b / bench), up to 8
  volatiles. 32 floats: HP fraction, max HP, the 5 stats, 7 boosts, PP
  fraction per move, Terastallized, first turn out, turns active,
  Substitute HP, recharge / charging / semi-invulnerable / locked-in,
  level, no move used yet (Fake Out), ability suppressed, toxic counter.
- 64 globals: per side (16 each) Tailwind, screens, Safeguard, Mist,
  Wide / Quick Guard, hazards, Tera and Mega used, mons alive, team size;
  then weather and terrain (one-hot plus turns left), Trick Room, Gravity,
  Magic / Wonder Room, Fairy Lock, turn, replacement pending.

The encoding is of the **full state of both sides**. A leaf inside a solver
over determinized worlds sees full state, so the net is trained on full
state. It is not a model of what one player can see.

Ids are engine dex rows. The weight file carries the slugs of the species,
item, ability and move tables and the loader remaps by slug, so a weight
file survives dex rebuilds (an unknown slug reads as "none").

## Model

DeepSets over mon tokens with an antisymmetric trunk:

```
h(m)   = relu(sum of the mon's id embeddings + W_num · floats + b1)   (h1)
e(m)   = relu(W2 · h(m) + b2)                                           (d)
side   = [e(a) + e(b), max(e(a), e(b)), sum of bench e]                 (3d)
f(x)   = MLP(x) -> scalar                                               (h2, h3)
logit  = f(side_p1, side_p2, g) - f(side_p2, side_p1, swap(g))
value  = 2 * sigmoid(logit) - 1        (P1's payoff, as the solver expects)
```

Swapping the sides negates the value exactly and a mirror position scores
0. Terminal states score exactly (+1 / -1 / 0), as with `hp_ratio_leaf`.

## Training data

`examples/value_net_dataset.rs` rebuilds every usable Reg M-C ladder replay
(natural end, both sides showed 4 mons: the `recon_corpus` filter) at each
turn's move request and each faint-replacement stop. It uses
`vgc_engine_replay::position::reconstruct` with `lookahead` and no viewer:
both sides' later reveals fill each side, and the Reg M-C prior fills the rest
(spreads, unrevealed moves and items). Label = who won. About 2,500
positions/s on 4 threads.

| split | days | replays | positions |
|---|---|---|---|
| train | 2026-10-10 .. 11-25 | 393,783 | 4,373,786 |
| val | 11-26 .. 11-27 | 25,690 | 295,872 |
| test | 11-28 .. 12-01 | 46,148 | 527,990 |

Self-play data (the brief's second source) is not built yet.

## Results

Model `vn_octnov_d2`: h1 128, d 64, h2 256, h3 64 (575k weights, 2.3 MB
file), dropout 0.2, weight decay 0.05, AdamW 1e-3 one-cycle, 4 epochs, best
val epoch. Trained on the unraid RTX 4060 in about 5 minutes.

Without dropout the net overfits after one epoch: val LL went from 0.495 to
0.570 over 8 epochs, because every position of a game shares its label.
Adding Oct data (2.0M -> 4.4M positions) took test LL from 0.494 to 0.482.

Test days, all 527,990 positions (log loss, lower is better; ECE, 10 bins):

| bucket | n | value net | hp_ratio_leaf as P (fit k = 4.34 on val) |
|---|---|---|---|
| all | 527,990 | **0.482** (ECE 0.007) | 0.611 (0.008) |
| turn 1 | 46,148 | 0.670 | 0.693 |
| <= 4 mons alive in total (2v2 or less) | 143,029 | **0.332** | 0.516 |
| 5-6 alive | 176,110 | 0.461 | 0.580 |
| >= 7 alive | 208,851 | 0.603 | 0.702 |
| replacement stops | 138,916 | 0.480 | 0.601 |

The small variant (h1 64, d 32, h2 128, h3 32; 257k weights) scores 0.491.

### Against mimikyu's WIN champion (WIN-ditto-1130 s42)

Comparison data: WIN's own heldout predictions (11-28..29, from the fleet M8 run's `eval_winrate.py
--predictions-out`), matched on (replay id, turn) to our move-request
stops: 175,552 positions from 20,308 replays, with labels agreeing on 100%. WIN's
11-28..29 window is held out for both models. `win_sym` averages WIN's p1-view
and flipped p2-view predictions.

| bucket | n | value net | WIN p1 view | WIN sym | hp_ratio |
|---|---|---|---|---|---|
| all | 175,552 | **0.475** (ECE 0.009) | 0.494 (0.035) | 0.491 (0.042) | 0.615 |
| turn 1 | 20,308 | 0.669 | 0.667 | 0.662 | 0.693 |
| <= 4 alive | 47,569 | **0.308** | 0.341 | 0.339 | 0.506 |
| 5-6 alive | 49,738 | **0.437** | 0.458 | 0.456 | 0.573 |
| >= 7 alive | 78,245 | 0.601 | 0.611 | 0.606 | 0.707 |

dLL (net - WIN sym) = **-0.016**, 95% replay-bootstrap CI [-0.020, -0.013].
This is not a like-for-like contest: the net sees both sides' full sets
(reconstructed with lookahead), while WIN sees one player's view plus history.
On a solver leaf over determinized worlds, full state is what the leaf gets.
The comparison says the state-only net is at least as sharp as the
history-based WIN model where a leaf needs it, at about 1/1000 of the cost.
Do not read it as a better WIN model for serving.

### Speed

Single thread, i5-12600K (unraid, shared box, pinned):

| | us / position |
|---|---|
| `encode` (Battle -> features) | 0.09 |
| `hp_ratio_leaf` | 0.02 |
| CPU net, `value` (encode + net), endgame fixtures | 9.3 (small variant 4.3) |
| CPU net, mid-game test rows (more mons) | 11.4 (small 5.1) |
| torch on the RTX 4060, batch 512 / 4096 (forward only) | 1.96 / 1.77 (small 1.00 / 0.86) |
| torch on the RTX 4060, batch 64 | 6.9 |
| mimikyu WIN (protocol re-encode), for reference | ~15,000 |

The CPU path uses AVX2+FMA when the CPU has them (runtime detection;
baseline x86-64 build: ~22 us). Rust and torch logits agree to 3e-6.

### In the solver (`endgame_anytime_bench --leaf`)

600 real endgames from the test days: move requests with both sides at <= 2
mons, sampled with a fixed seed (`bench_fx600.jsonl`). Compression 0.02 / 64.
Run on colepc (i7-12700K), pinned to one core. Another agent's jobs shared the box
(load ~15), with hp / net runs alternating in blocks of 100. "Root value LL"
scores `(value + 1) / 2` against the real winner: a solve-quality proxy,
not a play result.

| | hp_ratio_leaf | value net |
|---|---|---|
| **anytime, 500 ms budget** | | |
| mean depth completed | 1.98 | 1.86 |
| no depth completed | 103 / 600 | 112 / 600 |
| exact solves | 33 | 31 |
| time in the leaf | 0.0% | 4.2% (5.8 us / call) |
| root argmax joint action differs from hp's | — | 36% (of 482) |
| root value LL / accuracy (482 with a value in both) | 0.454 / 85.5% | **0.369 / 86.9%** |
| **fixed depth 1, no deadline** | | |
| mean / p50 / p90 solve ms | 287 / 13 / 1063 | 338 / 17 / 1120 |
| leaf calls per solve | 426 | 476 |
| time in the leaf | 0.0% | 1.6% |
| root argmax joint action differs | — | 48% |
| root value LL / accuracy (600) | 0.543 / 79.7% | **0.372 / 83.7%** |

The net alone, with no search, scores LL 0.397 / 81.8% on the same 600
positions. The leaf itself costs little (1.6-4.2% of solve time). The
depth-1 slowdown (+17% mean) comes from the double oracle: it needs more
cells when payoffs are no longer near-ties, which is the same reason it
completes slightly less depth at a fixed budget.

## Reproduce

```sh
# data (unraid, replays at /replays)
cargo build --release -p vgc-solver --example value_net_dataset
find <day dirs> -name '*.json' | sort | target/release/examples/value_net_dataset --out data/test --threads 4 --fixtures 60
# train + export (torch, CUDA)
python tools/value-net/train.py --data data --train train,train_oct --out runs/vn_octnov_d2 \
  --epochs 4 --lr 1e-3 --dropout 0.2 --wd 0.05
# WIN comparison, timing, solver bench
python tools/value-net/compare_win.py --data data --run runs/vn_octnov_d2 --win <WIN predictions.parquet>
target/release/examples/value_net_bench --model runs/vn_octnov_d2/model.vnet --data data/test --fixtures data/bench_fx600.jsonl
target/release/examples/endgame_anytime_bench data/bench_fx600.jsonl --budget-ms 500 --compress 0.02,64 --leaf <hp|model.vnet>
python tools/value-net/bench_compare.py hp.jsonl vn.jsonl
```

## Left

- Self-play positions (states humans rarely reach) are not in the data yet.
- The net was still improving at the last epoch with 4.4M positions. More
  days (Sep) or more epochs are likely worth a few thousandths of LL.
- The volatile table is indexed by `VolatileKind` discriminant, so reordering
  that enum needs a retrain (the dex tables are slug-remapped; this one is
  not).
- Whether a better leaf plays better is untested: that needs a play
  evaluation (bs / kcheck-mt), not log loss.

