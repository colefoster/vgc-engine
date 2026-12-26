# vgc-engine

A fast Pokémon battle simulator for bots, search and reinforcement learning, written in Rust with Python bindings. It plays every generation from 1 to 9 and Pokémon Champions, singles and doubles, follows Pokémon Showdown, and needs no server.

[Python guide](docs/python.md) · [With poke-env](docs/poke-env.md) · [Examples](examples/README.md) · [Speed test](benchmarks/README.md) · [Accuracy](docs/accuracy/ALL-GENS.md) · [Website](https://vgc-engine.colefoster.ca)

## Quickstart

You need Python 3.9 or newer, git, and a current stable [Rust](https://rustup.rs). Nothing is on PyPI yet, so this builds from source, which takes a minute or two.

```sh
python3 -m venv .venv          # Windows: py -m venv .venv
source .venv/bin/activate      # Windows: .venv\Scripts\activate
pip install "git+https://github.com/colefoster/vgc-engine#subdirectory=crates/vgc-engine-py"
```

Play a battle:

```python
import json, random, vgc_engine

team1 = json.dumps([{"species": "Garchomp", "ability": "Rough Skin", "moves": ["Earthquake", "Dragon Claw", "Protect"]},
                    {"species": "Whimsicott", "ability": "Prankster", "moves": ["Tailwind", "Moonblast", "Protect"]}])
team2 = json.dumps([{"species": "Incineroar", "ability": "Intimidate", "moves": ["Fake Out", "Flare Blitz", "Protect"]},
                    {"species": "Rillaboom", "ability": "Grassy Surge", "moves": ["Wood Hammer", "Fake Out", "Protect"]}])

battle = vgc_engine.Battle.from_teams(team1, team2, format="gen9championsvgc2026regmd", seed=7, decision_phases=True)
result = "continue"
while result == "continue":
    p1 = random.choice(vgc_engine.joint_actions(battle, "p1"))   # every legal action of a side
    p2 = random.choice(vgc_engine.joint_actions(battle, "p2"))
    result = battle.step_move(p1, p2)
print(result, "after", battle.turn, "turns")
```

To measure it against Pokémon Showdown on your machine, see [`benchmarks/`](benchmarks/README.md).

## What you can do with it

- Search from any position. Copying a battle is one call, and each copy can have its own dice. [`from_position.py`](examples/from_position.py) tries every action from a position you describe.
- Play many battles for training. [`parallel_battles.py`](examples/parallel_battles.py) uses every core, and [`rl_env.py`](examples/rl_env.py) is a Gymnasium environment with an action mask.
- Solve endgames: both sides' best mixed strategy inside a time limit, for one position or over several guesses of the opponent's hidden sets.
- Stand in for a local Showdown: the same requests, choice strings, log and random numbers. It can also rebuild positions from real replays.
- Run your [poke-env](https://github.com/hsahovic/poke-env) players and training environments without a server, [with two small changes](docs/poke-env.md). You bring the teams.
- Look up damage rolls and knockout chances, from Python or the `vgc` command.

It is not a bot, has no trained model, and doesn't generate random-battle teams.

## Status

**Version 0.9.0, pre-1.0.** `Battle`, search and the solvers play Gen 9 and Champions. Gens 1 to 8 play through [`BattleStream`](docs/python.md#older-generations) and poke-env only. The API is still wire-level (choices are plain tuples) and may change before 1.0.

- **Accuracy on random games:** in 1,160,000 random legal games, 36 differed from Pokémon Showdown `fffbaec2` anywhere in the battle log (99.997% identical). That is 40,000 games on unused seeds for each of 29 formats: singles in Gens 1 to 9, doubles in Gens 3 to 9 and 13 Champions formats. The worst format had 9. Each format played its games on the engine commit the table names; later engine changes are checked with smaller batches of every format. [The table](docs/accuracy/ALL-GENS.md) has every format, how it is scored and what is missing.
- **What was left out:** all 29 formats pass, on one condition. Showdown allows five abilities by name in the two Champions National Dex formats (Embody Aspect, four forms, and Teraform Zero) that no legal team there can have, because they need Terastallization. They don't count as missing, and the table lists them with the reason.
- **What random games don't show:** they rarely reach long, planned lines of play. The games built around rare situations, such as Speed ties, still turn up differences; the known ones are in [`docs/all-gens/state-gen9.md`](docs/all-gens/state-gen9.md). Outside the listed formats, moves that are Past in Champions can do nothing or lack an effect in Champions custom games; `vgc_engine.unimplemented_moves(format)` lists the ones that do nothing.
- **Accuracy on real battles:** on a sealed sample of 1,300 real Reg M-C ladder battles (Nov 20-29), 99.8% replayed identically on Showdown's PRNG, and 98.9% with random outcomes forced to match. This was measured at 0.7.0 against Showdown `16db150a` and not since. See [`docs/accuracy/2026-12-01-parity-rounds.md`](docs/accuracy/2026-12-01-parity-rounds.md).
- **Speed:** 11x Pokémon Showdown on one thread for the same battles with the same full output (165 µs against 1.8 ms per turn), which [`benchmarks/`](benchmarks/README.md) measures on your machine. Without a log, as search and self-play use it, a step takes about 7 µs with random teams, or 12 µs called from Python with fixed ones. Showdown needs about 2.1 ms per turn for its own random battles, about 300 times as long, but those are other battles and it writes its log. Measured on an i5-12600K for Gen 9 and Champions only; Gens 1 to 8 run on another core that hasn't been timed. CI fails a PR that adds more than 5% instructions per step.
- **Since 0.9.0:** Gens 1 to 8, on a core of their own, and `vgc_engine.poke_env`. For Gen 9 and Champions, the differences from Showdown that random games still turned up. Same-seed results change, and saved battles have new keys: older JSON saves still load, `to_bytes` ones don't. See [`docs/releases.md`](docs/releases.md).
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

## Command line and Rust

In a clone of this repository:

```sh
cargo build --release -p vgc-engine-cli --bin vgc
./target/release/vgc calc chomp rillaboom eq
./target/release/vgc survives chomp lando eq
./target/release/vgc outspeeds chomp lando
```

Tests: `cargo test --workspace --exclude vgc-engine-py` is what CI runs for Rust.

### Using the Rust crate

Add it as a git dependency, and pin a `rev`, since the API may change. A build outside this repository also needs the data tables: set `VGC_DEX_DIR` to a copy of [`data/dex`](data/dex).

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
| `examples/`, `benchmarks/` | Python examples, and the speed test against Showdown |
| `data/dex` | The `@pkmn/dex` tables the build reads |
| `tools/` | Accuracy, protocol and perf tooling |
| `docs/` | Plan, design, accuracy reports, protocol |
| `product-page/` | The static site at vgc-engine.colefoster.ca (Cloudflare Pages, deployed on push to `main`) |

## Contributing

Read [`docs/AGENTS.md`](docs/AGENTS.md) first. In short: one mechanic per PR, add a golden test for it, cite the Showdown file and line, and keep allocations out of `step()`. [`docs/REFERENCES.md`](docs/REFERENCES.md) lists the sources of truth. The roadmap is [`docs/PLAN.md`](docs/PLAN.md).

## License and attribution

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

Built binaries include data from `@pkmn/dex` and Pokémon Showdown (both MIT), and usage statistics from Smogon and Bring Four. See [`NOTICE`](NOTICE) and [`ATTRIBUTION.md`](ATTRIBUTION.md) for every third-party source.

Pokémon is a trademark of Nintendo, Creatures and GAME FREAK. This is an independent project.
