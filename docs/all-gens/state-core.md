# State of the core work

Written 2026-12-24, for whoever picks this up. Check a hash with `git log` before you rely on it.

## Branches

| Branch | Engine commit | State |
|---|---|---|
| `allgens/freeze` | `8a333eb6` | Gens 1-8, frozen for the finals. After it only scenario files, `listed.json` and docs |
| `allgens/natdex` | `3fe8aaac` | Champions National Dex on the same core, frozen for its finals. It contains `8a333eb6` |

The engine commit is the last one that touches `crates/`, `data/` or a Cargo file, tests included: a new test game moves it.
The finals of Gens 1-8 run from the detached worktree `allgens-freeze-run`. Change nothing there while they do.

## Results

- `8a333eb6`: `allgens.js tests` passes whole, with Python 3.9 and 3.13; 28,000 of 28,000 development games; `step_digest` and
  instructions per step the same as on `f0101f1b`. An independent review found nothing to fix.
- `3fe8aaac`: engine source is that of `87fdd001`, which a review found fit for its finals. Mechanics games: 9,998 of 10,000 on
  the older `cd4aaa1e`; both misses (Eelevate) are fixed and replayed. **The 10,000 uniform games were never played**, and
  `allgens.js tests` has not run on it.

## To do

1. National Dex on unraid, once the finals of Gens 1-8 are over: `allgens.js build --where unraid`, `tests`, then games or finals.
2. `embodyaspect*` and `teraformzero` have no scenario in the National Dex rows. They need entries in `listed.json` with a proof.
3. The merge into main (below).
4. Clean-up: `target` in both worktrees, and the worktree `allgens-freeze-run` when the finals are over.

## Follow-ups from the review of `allgens/calc-hp` (d9f1cc59), for the next version

- `battle.rs:25657`: `force_switch_auto` takes the mon that the partner's queued switch names. Skip queued targets.
- `calc.rs:1223`: Knock Off's later uses keep the removed item.
- `choice_check.rs:122`: default mode accepts `[pass, switch x]` with a living partner, and a replacement plus a free switch of the
  living partner. Showdown refuses both.
- `tools/perf/ci_guard.sh:34`: use `--legal-pairs` once base and head both have it.

## Good to know

- `allgens.js build`, big probes and batches take the Mac's heavy lock themselves. Putting `lockf` in front of them deadlocks.
- `allgens.js scenarios gate` takes a Mac engine only. For the Linux build run `lib/gate.js` in a container.
- Branches of the engine that no recorded game takes: build with `-C instrument-coverage`, run the gate test and the scenarios, and
  read the regions with count 0 (`llvm-cov export` of Homebrew's `llvm@23`; Apple's is too old for the profile format).
- Still without a game in National Dex: what needs a partner or Terastallization, Zygardite being taken, Salt Cure's end line, and
  Disable on Gigaton Hammer or Blood Moon.

## The merge into main, tried on 2026-12-24 and thrown away

`allgens/freeze` (b7215ee6), then `allgens/natdex` (37d02c28), then `allgens/rare` (fdd1ab3b), on main at f0101f1b. Then
`allgens/gen9` (d56df8a3) on top. Both states built (`--workspace --exclude vgc-engine-py`, debug) and passed the event-core tests
(20) and the library tests of `vgc-engine-core` (1,378, and 1,379 with Gen 9). Nothing else was run on them.

Conflicts, all outside the engine:

- `docs/accuracy/SCENARIOS.md` (natdex) and `docs/accuracy/ALL-GENS.md` (rare, gen9) are generated. Take either side, then run
  `allgens.js scenarios report` and `allgens.js scoreboard`.
- `tools/allgens/allgens.js` (rare), one line: the memory of a probe on unraid. Keep the side of `allgens/freeze`, which gives 3 GB.

`scenarios.json` merges without a conflict, but its records name the engines of the branches: run all sets again on the merged engine.
Without Gen 9, engine source and data after the merge are exactly those of `allgens/natdex`.

## `allgens/misses`, written 2026-12-25

On main at 4a7daf81. Last engine commit `ad09eebf` (test games and a test included; the last change of engine source is `962782fc`).
The finals stay as they are: this is for the next engine version, and moves the engine commit of every row of the event core.

| Commit | What |
|---|---|
| `8cdc045f` | Magic Room, Embargo and Klutz do not stop the Red Orb and the Blue Orb. Gens 6-7 and Champions NatDex Draft |
| `6ae87943` | Choices are refused as Showdown refuses them |
| `855529a4`, `962782fc` | Gens 1-2: even IVs in the end record and the packed team |
| `e43fe875` | A team given as a list is logged packed |
| `1bb87a86` | Recharge is no Status move, and has its name when Dancer took the turn. Gen 7 and National Dex |
| `124a34b6` | Two teams in one choice are refused, and the battle goes on |

Checked:

- On `ad09eebf`: all 15,174 recorded scenarios of Gens 1-8 and National Dex, the event-core tests, builds with and without `ps-rng`.
- On `1960316d`, which has the engine source of `1bb87a86`: the commands of `allgens.js tests`, all passed. Not in the ledger. The two
  engine changes after it have not had them.
- `step_digest` the same as on `3fe8aaac`, on `4dc98f68`; only the event core has changed since.
- Probes that lean on odd mechanics: Gen 6 doubles 30,000 of 30,000 and Gen 7 doubles 29,999 of 30,000; the miss is `1bb87a86`.

The three misses of the finals of Gens 1-8 stay sealed. Whether these fixes are their causes is not known.

Known differences, not fixed:

- "default, team" and "team, team" in doubles: Showdown takes both teams and then has Pokemon twice. Refused here.
- Letters that JavaScript's `toLowerCase` turns into ASCII ("İ"): `to_id` of `vgc-engine-core` drops them. Only the words of a refusal.
- Nicknames are cut at 20 characters, not 20 UTF-16 units (`ps_teams.rs`). `gen4vgc2010` puts its `|poke|` lines in a `|split|` block.
- `parse_int` in `side.rs` should be `js_parse_int` of `vgc-engine-core`, made public and with hex.
- The Gen 9 core lets Dancer's Pokemon use Hyper Beam again on that recharge turn: with the Gen 9 PM.

`tools/event-core/fuzz-choices.cjs` puts bad choices between those of recorded games and compares every answer.

## Boost reactions: 14 games that still differ, written 2026-12-25

For the next engine version. Found in random games weighted towards abilities, items and moves that answer a stat change, not in
uniform games. Each was played again on `a7344312` (the Gen 9 branch `897dd042` with `allgens/noalloc`) and still differs; the first
difference is given. Inputs: `docs/all-gens/boost-open-games.jsonl`.

| Game | First difference |
|---|---|
| 11000055 | A Steel Beam into Protect: Opportunist copies the Berry's rise at once; Showdown runs the next move first. |
| 11000397 | Opportunist lists its two rises in the wrong order: Lightning Rod's Sp. Atk came before Defiant's Attack. |
| 11600992 | The same with Spicy Extract into Competitive: Sp. Atk comes before Attack. |
| 11000530 | At the end of the turn, a Mirror Herb and a partner's Opportunist answer the same rise in the wrong order. |
| 11100432 | Berserk does not answer a hit that Endure stopped at 1 HP. |
| 11200539 | Spin Out into Gooey at -6 Speed: the user's own drop is written after Gooey's, and Gooey's `-unboost` of 0 is missing. |
| 5400933 | Superpower's user has Defiant and hits Gooey: `Defiant` and its rise are missing, a `-boost` of 0 stands there. |
| 8700065 | The same, with Life Orb. |
| 5100040 | Anger Shell's holder hits itself in confusion: its Berry waits for a later hit in Showdown, and is eaten at once here. |
| 5100457 | An Eject Pack just handed over by Symbiosis does not answer the drops of its new holder's Anger Shell. |
| 5200931 | Symbiosis hands a Berry to a partner that has just eaten its own; here the giver eats it. |
| 8400032 | Flower Veil blocks the drops that Mirror Herb copies from a Contrary mon. |
| 8000918 | Tera Blast does less damage here (272 for 264 HP left). Cause not known. |
| 8600579 | The confusion roll after a partner's Brave Bird comes out otherwise: Showdown's mon hits itself, here it moves. Cause not known. |

Also open:

- Pastel Veil does not cure again at a later switch-in as Showdown does.
- 11 more misses of the same kind of game were counted and not looked at: 7 from start 16000000, 4 from 14000000.

## No allocation in `step()`, written 2026-12-25

Without a protocol log a step does not touch the heap, on the default dice or on Showdown's. The test is
`crates/vgc-engine-golden/tests/step_allocations.rs`. With a log, a step allocates its lines: about 187 times in random games.
Text for a log line belongs behind `if self.plog()`.
