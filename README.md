# vgc-engine

A from-scratch, data-oriented Pokémon battle simulator in Rust, with Python bindings. It targets Gen 9 doubles, including the Champions VGC rules, and is built for code that clones a battle and plays out turns thousands of times.

**Product page:** https://vgc-engine.colefoster.ca

## Who it's for

- **Search and planning:** MCTS rollouts, endgame solvers. A `Battle` is a fixed-size struct with no shared state, so `clone()` gives an independent branch. The bundled endgame solvers take a wall-clock budget and return when it runs out.
- **ML pipelines:** self-play and evaluation data from Python via the `vgc_engine` module.
- **Mechanics tooling:** damage, speed and EV questions from the `vgc` CLI, and Champions team legality checks.

It is not a bot. It simulates the turns your code chooses.

## Quickstart

Nothing is published yet: there is no PyPI, crates.io or npm package and no GitHub release, so build from source. You need git, Rust (stable), Python 3.9 to 3.13 (the pinned PyO3 does not build for 3.14) and `curl`. On Debian and Ubuntu, also install the `python3-venv` package. The data build reads the `@pkmn/dex` JSON from `$VGC_DEX_DIR` and fails without it; the steps below fetch the pinned copy CI uses.

```sh
git clone https://github.com/colefoster/vgc-engine.git
cd vgc-engine

# @pkmn/dex JSON for build.rs (localdex 0.1.1, as in CI)
mkdir -p .dex
curl -fsSL https://registry.npmjs.org/localdex/-/localdex-0.1.1.tgz | tar xz -C .dex
export VGC_DEX_DIR="$PWD/.dex/package/data"

# Build and install the Python module.
# --features ps-rng enables ps_seed and Showdown sessions; without it they raise.
python3 -m venv .venv
.venv/bin/pip install maturin
.venv/bin/maturin build --release -m crates/vgc-engine-py/Cargo.toml \
    --features ps-rng -i .venv/bin/python -o dist
.venv/bin/pip install --force-reinstall --no-index --find-links dist vgc-engine
.venv/bin/python -c "import vgc_engine; print('ok')"

# Optional: the vgc CLI
cargo build --release -p vgc-engine-cli --bin vgc
./target/release/vgc calc chomp rillaboom eq
```

Verified at 0.8.0 on macOS arm64 with Python 3.9.6 and 3.13.18 (2026-12-05), and in a clean Debian 12 container on x86_64 with Python 3.11 (2026-12-20). On Linux, CI runs `cargo test` and the Python tests on 3.9 and 3.13, and wheels for x86_64 serving hosts are built natively with `--features ps-rng` (see [`docs/releases.md`](docs/releases.md)). A wheel built without the flag is missing the Showdown-RNG entry points that bots and replay tooling call.

## Status

**Version 0.9.0, pre-1.0.** Gen 9 doubles only, and a format id of another generation is refused; earlier generations have not been started. The API is still wire-level (choices are plain tuples) and may change before 1.0.

- **Accuracy on random games:** on a fresh batch of 9,000 random Reg M-D games, 8,987 (99.86%) were identical line by line to Pokémon Showdown `fffbaec2`. Reading it showed one bug in the newest fixes, fixed since; nothing else in it was used. Every scenario in the Showdown-suite gate (`tools/protocol/ps-suite/scenarios.jsonl`, over 1,500) passes, with no known gaps. See [`docs/accuracy/2026-12-20-showdown-sync.md`](docs/accuracy/2026-12-20-showdown-sync.md).
- **Accuracy on real battles:** on a sealed sample of 1,300 real Reg M-C ladder battles (Nov 20-29), 99.8% replayed identically on Showdown's PRNG, and 98.9% with random outcomes forced to match. This was measured at 0.7.0 against Showdown `16db150a`. See [`docs/accuracy/2026-12-01-parity-rounds.md`](docs/accuracy/2026-12-01-parity-rounds.md).
- **Standard Gen 9 is less finished than Champions.** All 685 legal moves are played against Showdown in two or three short battles each, and 684 match line by line; the other differs in one log line. That is a check of each move, not of everything it can meet: on 1,000 uniform random Reg I games, 72.6% were identical to Showdown (55.1% before 0.9.0). Most of the rest comes from abilities and items Champions doesn't have, such as Shields Down, Rowap, Jaboca and Micle Berry, and the Speed-halving Power items. Known gaps are in [`known-failures.json`](tools/protocol/ps-moves/known-failures.json).
- **What hasn't passed yet:** about 0.12% of random Reg M-D games still differ from Showdown. Moves that are Past in Champions can do nothing or lack an effect in Champions custom games; `vgc_engine.unimplemented_moves(format)` lists the ones that do nothing. The original phase gates in [`docs/PLAN.md`](docs/PLAN.md) are still formally open; see the [finish-line checklist](docs/finish-line-2026-10-06.md).
- **Speed:** about 330x Pokémon Showdown's per-turn speed on one thread with fresh random teams per battle (7.1 µs per step against 2.4 ms per turn, same machine), about 500x on fixed teams, and 560-740x in aggregate on 16 cores. After 0.7.0, output-neutral fixes took 26% off the time per step; it is about 5% above 0.6.0, with the same instructions per step. CI fails a PR that adds more than 5% instructions per step. See [`docs/perf/2026-12-perf-recovery.md`](docs/perf/2026-12-perf-recovery.md).
- **0.9.0** implements 50 standard Gen 9 moves that lost an effect or did nothing (Sacred Fire, Bleakwind Storm, Metronome, Rollout and others) and the Unnerve half of As One, checks `step_move` and `step_switch` arguments, refuses corrupted snapshots and other generations' formats with `ValueError`, and adds `vgc_engine.__commit__`. Champions results don't change. Snapshots from older builds don't load with `from_bytes`; JSON ones do. See [`docs/accuracy/2026-12-23-standard-moves.md`](docs/accuracy/2026-12-23-standard-moves.md).
- **0.8.0** moves the Showdown reference to `4d52ec0f` (2026-12-03) and adds Pokémon Champions Regulation M-D (`gen9championsvgc2026regmd`): 24 new Pokémon, the Latias, Latios, Heatran and Tatsugiri Megas, Special Order, Greninja-Bond and eight items. Champions' 1.3.0 balance patch (Rock Slide, Screech, Metal Sound, Steel Wing, Frost Breath, Flash Fire, Stalwart) applies to every Champions format but Reg M-B, which Showdown keeps on the old rules. Same-seed results change. On fresh uniform random legal M-D games, 99.71% replay byte-identically, and the stored M-C batches replay as before against the new pin. See [`docs/accuracy/2026-12-03-regmd.md`](docs/accuracy/2026-12-03-regmd.md).
- **0.7.0** fixes the Showdown differences found in six fuzz rounds, Showdown's own suite and real replays, and matches Showdown's PRNG draw order (new `ps_events.rs` handler sorts). Same-seed results change. The default build took about 41% longer per step than 0.6.0 (zero allocations, as before); see the report. Most of that was recovered since (above).
- **0.6.0** closes most remaining Showdown gaps: 97.3% of uniform random legal games on unused seeds now replay byte-identically, up from 10%, at about 8% lower speed. Same-seed results change and older snapshots don't load. See [`docs/accuracy/2026-11-05-parity-rounds.md`](docs/accuracy/2026-11-05-parity-rounds.md).
- **0.5.0** adds opt-in ally targets in `legal_choices` (off by default, because it changes the action space) and fixes niche doubles mechanics: Mean Look, Block, Jaw Lock and Fairy Lock traps, Parting Shot and Pollen Puff on an ally, Quick Guard with Triage and Gale Wings, Utility Umbrella, Weakness Policy, and the `to_bytes` / `from_bytes` round-trip. See [`docs/releases.md`](docs/releases.md).
- **Since 0.5.0 (included in 0.6.0):** the endgame solvers are budget-hardened. The hard deadline and `replay_budget` are checked before every simulated turn on every solver path; an over-budget solve returns a well-formed best-so-far result with `truncated` and a reason, and engine panics are caught. On 1,031 real positions the largest overrun was 0.5 ms (served 1.5 s config); cells dominated by speed ties, such as four Protect-only Rillaboom, can still overrun by tens of ms (see the coverage map). A frontier-merge bug that made results depend on enumeration order was fixed, cutting the largest value error against a brute-force reference from 0.85 to 0.24. `solve_endgame_worlds` solves under several sampled opponent sets in one budget. `position_from_replay` now handles temporary formes such as Aegislash-Blade. See [`docs/solver_coverage_map.md`](docs/solver_coverage_map.md).
- **Showdown reference:** `main` tracks Showdown `fffbaec21d70695badea6bdf6b6c2d2747c56954`. Release 0.8.0 tracked `4d52ec0f`.
- **What the solver does not do:** in pre-registered tests in a downstream bot project, letting the solver override the bot's play model in endgames produced **no measurable win-rate lift** (sampled-worlds override vs the model alone: +0.12 pp, 95% CI −1.91 to +1.92). Its value is correct answers that arrive inside a guaranteed time budget, not stronger play on its own.
- **Verification:** [`docs/accuracy/fix-log.md`](docs/accuracy/fix-log.md) records each fix with its Showdown source line. [`docs/accuracy/2026-09-accuracy-proof.md`](docs/accuracy/2026-09-accuracy-proof.md) is the earlier forced-RNG study. CI runs the workspace tests, including the strict golden-battle parity gate, on every PR.

## Features

- The Champions rules (Reg M-B, Reg M-C, Reg M-D) with Mega Evolution and Stat Points, and standard Gen 9 doubles with Terastallization, selected by format id. Champions is the better tested of the two (see [Status](#status)).
- Doubles targeting, spread damage, redirection, the Protect family, weather, terrain, screens, Tailwind and Trick Room.
- Fixed-size state, no heap allocation inside `step()`, and tables generated at build time from `@pkmn/dex`.
- Snapshots to compact bytes or JSON; positions rebuilt from real replays (`position_from_replay`, `vgc recon`).
- `chance` feature: `Battle::step_chance()` returns a `ChanceFrontier`, the possible next states of a turn with their probabilities.
- `vgc-solver`: endgame solvers for mixed policies. `solve_endgame_exact` (depth/node limits), `solve_endgame_anytime` (iterative deepening to a wall-clock budget, optional compressed chance enumeration), `solve_endgame_worlds` (one budget across K sampled opponent sets, own action by expected value with the worst case reported) and single-ply `solve_endgame`. All take `time_budget_ms` and `replay_budget` and report `truncated`. The first three release the GIL and also return `truncation_reason` and `elapsed_ms`. `solve_endgame` calls your Python leaf function, so it holds the GIL; it returns `truncation_reason` only when the budget cut it short.
- `ps-rng` feature: a bit-exact port of Showdown's PRNG and draw order, for seeded differential testing ([`docs/accuracy/ps-rng.md`](docs/accuracy/ps-rng.md)).
- Showdown protocol output, and `vgc sim`, a local stand-in for `pokemon-showdown simulate-battle` ([`docs/protocol.md`](docs/protocol.md)).

## Example

Python, after the quickstart:

```python
import json, vgc_engine

team1 = json.dumps([{"species": "garchomp", "moves": ["earthquake", "protect"]},
                    {"species": "rillaboom", "moves": ["woodhammer", "protect"]}])
team2 = json.dumps([{"species": "incineroar", "moves": ["flareblitz", "protect"]},
                    {"species": "kingambit", "moves": ["ironhead", "protect"]}])
b = vgc_engine.Battle.from_teams(team1, team2, format="gen9doublescustomgame", seed=7)

# Choices are (kind, actor_slot, move_or_team_idx, target_side, target_slot)
p1 = [b.legal_choices(0, s)[0] for s in (0, 1)]
p2 = [b.legal_choices(1, s)[0] for s in (0, 1)]

branch = b.clone()                  # independent copy; same PRNG state, same dice
result = branch.step_move(p1, p2)   # "continue" | "p1_win" | "p2_win" | "tie"
# Raises ValueError for lists that can't be a turn, like two actions for one slot.
# step_move(p1, p2, strict=True) also requires every action to be legal.
again = vgc_engine.Battle.from_bytes(branch.to_bytes())
rollout = b.clone(seed=1)           # copy with its own dice (= b.clone() then .reseed(1))

r = vgc_engine.calc("chomp", "rillaboom", "eq")   # r["min"], r["max"]

# Endgame solve with a 1.5 s budget. This position is too big to finish, so you get
# the deepest completed depth, with truncated=True.
sol = vgc_engine.solve_endgame_anytime(b, time_budget_ms=1500)
sol["value"], sol["depth_completed"], sol["truncated"], sol["truncation_reason"]

# Same budget split across sampled opponent sets (e.g. from position_from_replay).
w = vgc_engine.solve_endgame_worlds([b, b.clone()], side="p1", time_budget_ms=1500)
w["chosen"], w["chosen_ev_own"], w["robust"]   # None until some world finishes depth 1
```

CLI and Rust tests (with `VGC_DEX_DIR` set):

```sh
./target/release/vgc survives chomp lando eq
./target/release/vgc outspeeds chomp lando
cargo test --workspace --exclude vgc-engine-py    # what CI runs for Rust
cargo test -p vgc-engine-core --features chance
```

### Using the Rust crate

Add it as a git dependency. Pin a `rev`, since the API may change, and keep `VGC_DEX_DIR` set when you build.

```toml
[dependencies]
vgc-engine-core = { git = "https://github.com/colefoster/vgc-engine" }
```

```rust
use vgc_engine_core::{Battle, BattleConfig, Format, SideRef, TeamBuilder};

fn main() {
    let team = r#"[
        {"species": "Garchomp", "moves": ["Earthquake", "Protect"]},
        {"species": "Rillaboom", "moves": ["Wood Hammer", "Protect"]}
    ]"#;
    let p1 = TeamBuilder::from_json(team).unwrap();
    let p2 = p1.clone();
    let mut b = Battle::new(BattleConfig { format: Format::Doubles, seed: 7 }, p1, p2);

    // One choice per active slot. This takes the first legal one.
    let first = |b: &Battle, side| [0, 1].map(|slot| b.legal_choices(side, slot)[0]);
    let (c1, c2) = (first(&b, SideRef::P1), first(&b, SideRef::P2));

    let mut branch = b.clone(); // independent copy
    println!("{:?}", branch.step(&c1, &c2)); // Continue
    println!("{:?}", b.step(&c1, &c2)); // Continue
}
```

`Battle::new` plays standard Gen 9. For Champions rules, build the teams with `TeamBuilder::from_json_in(team, true)` and call `b.set_format_id("gen9championsvgc2026regmd")` before the first step. (In Python, `format` does both.)

[`docs/protocol.md`](docs/protocol.md) covers the Showdown log, sessions and mid-game positions from Rust. For the rest of the API, run `cargo doc --open -p vgc-engine-core`.

### WebAssembly

There is no wasm package and no JavaScript binding. `vgc-engine-core` compiles for `wasm32-unknown-unknown`, but it has not been run or tested there.

## How it relates to Pokémon Showdown

Showdown is the correctness oracle. vgc-engine reimplements its mechanics and protocol in Rust, and is measured against it: the accuracy reports compare full battles turn by turn, and the golden tests replay scripted battles against Showdown-recorded results. Where Showdown and the cartridge disagree, vgc-engine follows Showdown. It is not affiliated with Showdown. Design background, including why this isn't a fork of `pkmn/engine`, is in [`docs/DESIGN.md`](docs/DESIGN.md).

## Project layout

| Path | What it is |
|---|---|
| `crates/vgc-engine-core` | The simulator |
| `crates/vgc-engine-data` | Build-time tables from `@pkmn/dex` |
| `crates/vgc-engine-py` | Python bindings (`vgc_engine`) |
| `crates/vgc-engine-cli` | The `vgc` CLI |
| `crates/vgc-solver` | Outcome frontiers and endgame solver |
| `crates/vgc-engine-replay` | Showdown replay parser |
| `crates/vgc-engine-golden`, `vgc-engine-conformance` | Differential harnesses against Showdown |
| `crates/vgc-engine-calc-oracle-web` | Local web page that compares damage rolls with `@smogon/calc` |
| `tools/` | Accuracy, protocol and perf tooling |
| `docs/` | Plan, design, accuracy reports, protocol |
| `product-page/` | The static site at vgc-engine.colefoster.ca (Cloudflare Pages, deployed on push to `main`) |

## Contributing

Read [`docs/AGENTS.md`](docs/AGENTS.md) first. In short: one mechanic per PR, add a golden test for it, cite the Showdown file and line, and keep allocations out of `step()`. [`docs/REFERENCES.md`](docs/REFERENCES.md) lists the sources of truth. The roadmap is [`docs/PLAN.md`](docs/PLAN.md).

## License and attribution

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

Built binaries include data from `@pkmn/dex` and Pokémon Showdown (both MIT). See [`NOTICE`](NOTICE) and [`ATTRIBUTION.md`](ATTRIBUTION.md) for every third-party source.

Pokémon is a trademark of Nintendo, Creatures and GAME FREAK. This is an independent project.
