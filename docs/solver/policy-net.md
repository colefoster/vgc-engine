# Policy head (interior menus for belief search)

A small policy on the frozen value-net trunk, run in Rust in microseconds,
that prunes the interior of a depth-2+ belief search to each side's top-k
joint actions. The root is unchanged: our menu (ACT top-8) and the
opponent at full width in every world. Spec and pre-registration: mimikyu
`plans/act_policy_head_20261205.md`.

Code: `crates/vgc-solver/src/policy_net.rs` (candidate features, the head,
`NodePolicy`), `crates/vgc-solver/examples/policy_net_dataset.rs` (training
data), `crates/vgc-solver/examples/policy_net_parity.rs` (torch parity),
`crates/vgc-engine-py` (`PolicyNet`, `solve_belief(policy_net=, node_k=,
node_random_seed=)`), `tools/value-net/pnet.py` (torch model, `.pol` dtype,
export).

## Features

Per side `s` and active slot `k`, every entry of `battle.legal_choices(s, k)`
is a candidate (an empty slot gets one Pass) with five ints
(`policy_net::candidates`):

| field | values |
|---|---|
| `kind` | 0 move, 1 Mega + move, 2 Tera + move, 3 switch, 4 pass |
| `move_row` | the value net's `move` table row of the move (engine dex id + 1; Struggle's id for Struggle; 0 none) |
| `target_code` | 0 no single target (spread, self, field, `None`), 1 foe slot a, 2 foe slot b, 3 ally |
| `rel_tok` | value-net token 0-11 of the targeted mon (codes 1-3) or the switch-in, else -1 |
| `move_slot` | 0-3, 4 none (switch, pass, Struggle) |

Tokens are absolute (P1 0-5, P2 6-11) and laid out as `value_net::encode`
does: active slot k at token k when alive, then the living bench in team
order from token 2. A target slot with no living mon gets `rel_tok = -1`.

The slot score, with `e`, the side vectors `[sum(actives), max(actives),
sum(bench)]` and the globals taken from the trunk (`ValueNet::trunk_parts`,
the same numbers the value path computes; P2 reads the side-swapped
globals):

```text
c     = relu(Wc . [e(actor), side_own, side_opp, g_s] + bc)        actor = token 6s + k
cand  = E_kind[kind] + E_move[move_row] + E_tgt[target_code] + Wr . e(rel_tok)
score = w2 . relu(W1 . relu(c + cand) + b1) + b2
```

A joint action's logit is slot a's score plus slot b's, the slots matched by
the joint's first two entries (mid-turn pick entries are ignored). A joint
whose entries are not in the slots' legal lists scores `-inf`.

## Files

`.pnet` (written by `pnet.export_head`): `b"VGCPNET1"`, u32 LE header
length, JSON header, then f32 LE tensors: `E_kind (5,H)`, `E_move
(move_rows,H)`, `E_tgt (4,H)`, `Wc (7d+G,H)`, `bc (H)`, `Wr (d,H)`, `W1 (H,H)`,
`b1 (H)`, `w2 (H)`, `b2 (1)`; Linear weights stored `[in][out]`. The header
carries `H`, `d`, `n_global`, `move_rows`, `move_slugs` and `trunk_sha256`.
`PolicyNet::load(path, vnet)` refuses a head whose `trunk_sha256` is not the
SHA-256 of the value-net file it is given, or whose `d` / `n_global` differ.
`E_move` is remapped onto the engine's move table by slug (row 0 stays row
0; an unknown slug reads as a zero vector).

Training data (`policy_net_dataset`): the value-net dataset's replay filter
and `reconstruct(lookahead, no viewer)`, move stops only. `.cats` / `.nums` /
`.meta` / `.replays.jsonl` as the value-net dataset (row = `pos`), plus one
904-byte `.pol` record per position and side (`POL_DTYPE`): `pos`, `side`,
`na`, `nb`, `flags` (bit k: slot k unconstrained), the candidates (32 x 5
i16 per slot, -1 padded), and 1024-bit `legal` / `label` masks over `(ia,
ib)` (bit `ia*32 + ib`, LSB first).

Labels come from turn N's log (`|turn|N` to the next `|turn|` / `|win|`):

- the first `|move|` per slot without `[from]` gives the move (matched to
  the actor's move slots by slug). A single-target candidate must match
  the logged target position; when none does (the engine offers no ally
  target for "normal" moves, which players sometimes use), any target of
  that move is accepted;
- `|switch|` before the turn's first `|move|` / `|upkeep|` is a voluntary
  switch, matched to the team member by species (then by base species);
- `|-mega|` (`|-terastallize|`) selects Mega (Tera) candidates; a slot that
  Mega Evolved but never moved allows every Mega candidate;
- actors are found by the name they had at the turn start, so Ally Switch
  does not mislabel;
- a slot with no matched action (fainted first, flinch, sleep, `|cant|`,
  locked move, a move the rebuilt set does not have) is unconstrained, all
  its candidates allowed. A slot with a single choice counts as matched.
- Skipped records: both slots unconstrained, label = legal (nothing
  learned), empty label, or a truncated candidate (more than 32) in the
  label.

`POLDEBUG=1` prints every unconstrained slot with its parsed action.

One day of Reg M-C (2026-11-28, two hours, 1,740 replays): 957 replays kept,
7,908 positions, 15,131 records; mean 49.7 legal joints, mean label 2.13
(77% exactly 1, 90% <= 6); 12.2% of multi-choice slots unconstrained (almost
all fainted-first / flinch / sleep); no truncation.

## Belief wiring

`BeliefConfig.node_policy: Option<NodePolicy>`:

- `NodePolicy::Net { net, k }`: each side's top-k joints by the head;
- `NodePolicy::Random { seed, k }`: k uniform picks per side, seeded by
  `seed` and the node's canonical hash (the control).

It restricts every expanded interior move node (below the root; never the
root, never a faint-replacement node) through the node-menu mechanism of the
batched leaf: picks memoized per world and canonical hash, an unusable pick
list keeps the full list (`interior_menu_fallbacks`). `k = 0` or `k >=` the
list size keeps the list.

With a policy set, the per-world continuation runs on a hooked leaf: each
depth-limit frontier is scored in one leaf call and interior leaf values are
memoized by canonical hash (as `BatchedLeaf` does). Before this, the belief
interior ran the plain recursive path with a scalar leaf, so `with_node_menu`
never reached it. Root cells at the depth limit are unchanged, and a depth-1
search takes the plain path even with a policy, so the depth-1 fallback of
an anytime depth-2 search equals the served depth-1 search. With
`node_policy: None` the search is bit-identical to before (values pinned in
`tests/belief.rs::no_node_policy_reproduces_pinned_values`, including a
replay-bounded depth-2 doubles solve).

Stats: `BeliefStats.interior_menu_calls` / `interior_menu_fallbacks`
(Python: the same keys in the `solve_belief` dict).

## Parity

`policy_net_parity --vnet V --pnet P --data PREFIX` (run from the directory
the dataset was built in: replay paths in `.replays.jsonl` are as given)
rebuilds every record's position, checks the candidates and trunk features
against the files, and writes 64 f32 per record (slot a's scores then slot
b's, 0-padded) to `PREFIX.rs_scores`. Against `pnet.PNet.slot_scores` on a
random head over `vn_octnov_d2` and the 15,131 records above: max |torch -
Rust| 2.1e-7, argmax joint agreement 100%, 0 candidate or feature
mismatches.

## Reproduce

```bash
cargo build --release -p vgc-solver --example policy_net_dataset --example policy_net_parity
find <replay day dirs> -name '*.json' | sort | \
  target/release/examples/policy_net_dataset --out data/train --threads 8
cargo test --release -p vgc-solver --lib policy_net
cargo test --release -p vgc-solver --test belief
cd crates/vgc-engine-py && maturin build --release --features ps-rng && pytest tests/test_policy_net.py
```
