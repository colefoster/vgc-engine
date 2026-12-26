# Python wheel releases

Consumers (mimikyu) pin the wheel version listed here. Wheels are built locally into `dist/` (not committed):

```bash
cd crates/vgc-engine-py
CARGO_BUILD_JOBS=4 maturin build --release --features ps-rng -i PYTHON -o ../../dist
```

This needs maturin 1.13.2 or newer; versions 1.9.6 to 1.12.0 can't read `pyproject.toml`'s feature list at all. With `--features` maturin ignores that list, so the command gives a wheel for that one Python version, as before. Without it you get what a release has: `ps-rng` on, and from Python 3.11 one `cp311-abi3` wheel for 3.11 and every later version.

| Version | Commit | Features | Wheels | Installed into |
|---|---|---|---|---|
| 0.2.0 | 3251ded (phase 2: PS session, requests, `observe(side)`) | `protocol` (default), `ps-rng` | cp39, cp312 macOS arm64 | system Python (user site), mimikyu analytics venv |
| 0.3.0 | 78b4cd9 (phase 4: `Battle.from_position`, `position_from_board`) | `protocol` (default), `ps-rng` | cp39, cp312 macOS arm64 | system Python (user site), mimikyu analytics venv |
| 0.3.1 | 8294d87 (round 11: Receiver, Spirit Shackle, spread-drain order, Imposter, Protean) | `protocol` (default), `ps-rng` | cp39, cp312 macOS arm64 | system Python (user site), mimikyu analytics venv |
| 0.4.0 | 3492745 (`position_from_replay`, `vgc recon`) | `protocol` (default), `ps-rng` | cp39, cp312 macOS arm64 | system Python (user site), mimikyu analytics venv |
| 0.4.1 | 6b8461d (default prior `smogon:2026-09/gen9championsvgc2026regmc-1500`, pinnable prior ids) | `protocol` (default), `ps-rng` | cp39, cp312 macOS arm64 | system Python (user site), mimikyu analytics venv |
| 0.4.2 | 426ac13 (explicit recharge/lock `legal_choices`, `prior_sample_seed`) | `protocol` (default), `ps-rng` | cp39, cp312 macOS arm64 | system Python (user site), mimikyu analytics venv |
| 0.5.0 | a2d60bf niche doubles pass: opt-in `ally_targets` (default off; on = larger doubles action space), Mean Look/Block/Jaw Lock/Fairy Lock traps, Parting Shot ally/no-change fixes, Pollen Puff ally Telepathy/Heal Block, Quick Guard adjusted priority + Triage/Gale Wings, Utility Umbrella holder orientation, Weakness Policy real type, bincode round-trip fix. Battle JSON now always carries `fairy_lock_turns`. | `protocol` (default), `ps-rng` | cp39, cp312 macOS arm64 | **not installed** (dist only; install per the rule below) |
| 0.6.0 | 27ea4dc61 Showdown parity rounds 2-5, `save_load` gate; same-seed results change, older snapshots don't load | `protocol` (default), `ps-rng` | cp39, cp312 macOS arm64 | system Python (user site) |
| 0.7.0 | 0418d839 Showdown parity rounds 6-11, Showdown PRNG draw order (`ps_events.rs`), 1,200-scenario suite gate with 0 known gaps; same-seed results change; default build ~41% more time per step | `protocol` (default), `ps-rng` | none in `dist/` | **not installed** |
| 0.8.0 | 0b17d64a Showdown pin `16db150a` → `4d52ec0f`; Pokémon Champions Reg M-D (`gen9championsvgc2026regmd`, `regmd`); Champions 1.3.0 balance patch for every Champions format but Reg M-B, which keeps the old rules (`Battle::champions_mb`); same-seed results change | `protocol` (default), `ps-rng` | see below | see below |
| 0.9.0 | the commit `vgc_engine.__commit__` reports. 50 standard Gen 9 moves and As One, `step_move` / `step_switch` checks and `strict=`, `ValueError` for corrupted snapshots and other generations, `unimplemented_moves`, `__commit__`. Champions results don't change; older `to_bytes` snapshots don't load | `protocol` (default), `ps-rng` | not built | **not installed** |
| next | the all-generations work; the commit is named at the release. Showdown parity of the Gen 9 and Champions formats, with 5 or fewer of 20,000 random games different in each final ([table](accuracy/ALL-GENS.md)); same-seed results change. Solver results can change too: some different positions were treated as one before. The full text is under "Release-note text" in [state-gen9.md](all-gens/state-gen9.md). Saved battles have new keys: JSON saves back to f0101f1b still load, a key they lack gets its rest value. `to_bytes` (bincode) saves don't carry over: they load only in the build that wrote them. Team moves are read through Showdown's aliases ("Vice Grip"); a team with a move or Tera type the engine doesn't know is refused with an error that names it, where Showdown keeps the name. Also new: `BattleStream` plays Gens 1 to 8, and `vgc_engine.poke_env` | `protocol` (default), `ps-rng` | not built | **not installed** |

Three different builds call themselves 0.8.0, because `main` moved on without a version bump:

| 0.8.0 build | What it adds | Wheels in `dist/` | Installed into |
|---|---|---|---|
| 34ead30b (2026-12-03) | the release | `34ead30b/`: cp39 to cp313 macOS arm64; `linux/34ead30b/`: cp310 to cp312 x86_64 | mimikyu's serving environments (its `docs/model_state.md`) |
| 775afeea (2026-12-16) | `solve_belief(threads=)` | `775afeea/`: cp39 macOS arm64 | system Python (user site) on the Mac, as of 2026-12-23 |
| 06e278d9 (2026-12-16) | `solve_belief(opp_prior=, opp_prior_weight=)` | `06e278d9/`: cp39 macOS arm64; `opp-prior/`: cp311 x86_64 | not recorded |

From 0.9.0 on, `vgc_engine.__commit__` tells builds apart: the full commit hash, with `-dirty` after it when tracked files had changes. Bump the version whenever a wheel is built from a commit that behaves differently from the last one.

## Release workflow (CI wheels)

`.github/workflows/release.yml` builds three wheels (CPython 3.9, 3.10, and 3.11 and later) for each of Linux x86_64/aarch64 (manylinux), macOS x86_64/arm64 and Windows x64. It installs each on the oldest and newest Python it is for, and runs the documentation's examples, before anything is released.

There is no sdist. maturin can't put the repository's `data/` folder in one, so it wouldn't build. On other platforms (Alpine, for one) install from git, as [python.md](python.md#install) says.

- **Version bump:** set the same version in `crates/vgc-engine-py/pyproject.toml` and `crates/vgc-engine-py/Cargo.toml` (Cargo.toml's is what `vgc_engine.__version__` reports); `tests/test_version.py` fails when they differ.
- **Trigger:** push a `v*` tag (`git tag v0.6.0 && git push origin v0.6.0`). The wheels are attached to a GitHub Release for that tag.
- **PyPI is off.** Tag pushes never publish. The `pypi` job runs only from a manual dispatch (Actions > Release wheels > Run workflow) with `publish_pypi` ticked, which defaults to off.
- **Trusted publishing setup (once, before the first PyPI run):**
  1. On pypi.org, add a pending trusted publisher: project `vgc-engine`, owner `colefoster`, repository `vgc-engine`, workflow `release.yml`, environment `pypi`.
  2. In the GitHub repo settings, create the environment `pypi` (optionally with a required reviewer).
  3. No API token is stored; the job uses OIDC (`id-token: write`).
- A manual dispatch from a branch builds wheels as workflow artifacts without making a release.

## Install rule for mimikyu

Before installing a wheel into an environment mimikyu is using, check whether a long-running mimikyu evaluation job is still using the current wheel. If one is, build into `dist/` only and switch after it finishes. A mid-run version change forced a full evaluation restart on 2026-10-12.

## Linux x86_64 build host

Built natively on Linux (Ubuntu 24.04) from a `git archive` of the commit (set `VGC_SOURCE_COMMIT` to its hash, which an archive can't tell `build.rs`), with a user-local rustup and `maturin` in a dedicated build venv. `VGC_DEX_DIR` must point at the `@pkmn/dex` JSON dump there, unless the build runs inside the source tree, where `.cargo/config.toml` points it at `data/dex`. The source tree keeps a `REF` file with the commit; wheels go to a separate dist directory. The target environment has no pip, so install with `uv pip install --python <env>/bin/python <wheel>`.

| Version | Commit | Wheel | Installed into |
|---|---|---|---|
| 0.4.2 | 66c150b | cp311 manylinux_2_34 x86_64 | rollout env (Py 3.11) |
| 0.6.0 | 27ea4dc61 | cp311 manylinux_2_34 x86_64 | colepc `arena-env` and `mimikyu-train-env`; unraid wheel dir |
