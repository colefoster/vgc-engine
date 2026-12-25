# How to port a handler (event core: gens 1-8 and Champions National Dex)

`crates/vgc-engine-event` runs battles the way Showdown does: `runEvent` collects handlers from the effects in play, sorts
them and calls them. Data, priorities and orders are generated from Showdown for every generation. What is left by hand is
one Rust function for each distinct handler *source text*. Generations and effects that share a source share the function.

## Interface changes (newest first)

- **2026-12-24, Champions National Dex** (`gen9championsnationaldex`, `gen9championsnatdexdraft`; the other Gen 9 formats stay on the other core).
  - Gen 9 is whole in this core for singles, less Terastallization, which both formats refuse. `data/champions.json` is Showdown's
    `champions` mod as changes to gen 9; its scripts are in `gens/champions.rs`. Ask `b.dex.champions` where the mod changes a long function;
    `b.dex.gen_` is 9. `gen-data.cjs --todo --champions` lists what is missing.
  - Commander and Costar act only in doubles, and stop the battle there.
  - `SideConditionStart` is an event (`ev::SIDE_CONDITION_START`), not `ConditionStart` with the prefix `Side`.
  - An older handler's source can name something new in gen 9 (Snowscape, Ability Shield): port those branches too.
- **2026-12-24, moves T to Z.** Shared helpers in `handlers/util.rs`: `try_take` (`takeItem` where refused and no item differ), `guarded` (Wide
  and Quick Guard's line), and `persistent_duration`. The pledge helpers are in `moves/f.rs`. `t::swap_items(b, a, name)` is Trick and
  Switcheroo. All three pledges are done, in `f.rs`, `g.rs` and `w.rs`.
- `b.m(m).self_chance` is `move.self.chance` and `b.m(m).off_stat` is `move.overrideOffensiveStat`: change those, not the move's data.
- `b.run_immunity_to(p, type)` is `runImmunity(type)`. A queued action's `source_effect` now reaches `run_move` as its source.
- `cargo test --test engine_ids` checks the ids Showdown's engine code names. After a new Showdown pin: `engine-ids.cjs --write`.
- **2026-12-24, Core stage 2.** Mega Evolution, Primal Reversion, Ultra Burst, Z-Moves, Dynamax, forme changes, Parental Bond, Dragon Darts,
  Illusion and the scripts of gens 1-3 are in. In `formes.rs`:
  - `b.forme_change(p, species, source, permanent, message)`; `Fx::NONE` as source means `this.effect`. `b.species(p)` is `pokemon.species`,
    `b.base_base(p)` the id of `species.baseSpecies`. `run_forme` is gone.
  - `b.undynamaxed_hp(p)`, `b.is_sky_dropped(p)`, `b.z_move(..)`, `b.max_move(..)`, `b.run_z_power(..)`.
  - `b.p(p).last_move` is the Max Move's id after one; `last_move_base` is `lastMove.baseMove`, `last_move_z` is `lastMove.isZ`.
  - `b.m(m).z_or_max` is `isZOrMaxPowered`; `mp::IS_Z` and `mp::IS_MAX` say what the move itself is.
- `b.move_used(p, m, loc)` takes the active move's number, not a move id. `b.no_longer_smart(m)` ends `smartTarget`.
- `b.bypasses(fx, attacker, defender, block_status)` is `checkMoveBypassesProtect` with its last argument; `bypasses_protect` passes `true`.
- `b.weather_of(p)` is `pokemon.effectiveWeather()` (Utility Umbrella). Terrains are in `handlers/conditions/terrain.rs`.
- `ReqMove.tg` is an `Option`; `choose_move` takes the chosen move with its extra word (`mega`, `zmove`, `dynamax`).
- `b.queue[i]` replaces `b.queue.v[i]`; `b.queue.clear()` empties it.
- `ModifySecondaries`: the list is `b.secs`. Change it there (`b.secs.retain(..)`) and return `Val::S`; there is no `Val::S(list)` any more.
- `b.slot_name(p, id)` is `moveSlot.move`, which has the type of a Hidden Power that Transform copied. Forewarn and Anticipation look moves up by it.
- After you write `item`, `ability`, `status` or `base_species` directly, call `b.touch_poke(p)`. Debug builds stop with "stale event masks" if you forget.
- `tests/gate` holds whole games from the wide pool, input log included. `--todo` marks a handler that still stops the game somewhere as `PARTIAL`.

## The loop

```sh
G="node tools/event-core/gen-data.cjs"                  # Showdown: ../ps-pin, or PS_DIST
$G --todo --gen 6 --kind ability --free                 # unported, most generations first; --tsv, --match TEXT, --all
$G --show ability:drizzle                               # every version's source, its generations, where it goes
$G --stub ability:drizzle                               # the same as Rust to paste, marks included
cargo test -p vgc-engine-event                          # recorded games and the event machinery
node tools/allgens/allgens.js probe gen6singles --count 500 --want drizzle    # games that have it (tools/allgens/README.md)
```

1. Claim a block: one file in `docs/all-gens/claims/`, with patterns such as `ability:a*`.
2. Run `--stub`, paste each function into the file it names, and write the body. The mark must stay right above the function:
   ```rust
   //= 9940e3c1 ability:drizzle.onStart
   pub fn drizzle_start(b: &mut Battle, a: &Args) -> Val {
   ```
   `build.rs` collects the marks, so there is no list to edit. It stops the build on a hash marked twice or a mark without a function.
3. Port the same handler for *all* its versions while it is in your head. `_g4` in a name means "the version whose last generation is 4".
4. Probe rows of the oldest and the newest generation that use it. Then commit: one mechanic, the Showdown file and line, the Bulbapedia link.

Files: `handlers/{moves,abilities,items}/<first letter>.rs`; a condition defined with a move, ability or item lives with it.
`handlers/conditions/` holds `data/conditions.ts` by theme. `util.rs` is for what a second file needs. The core files
(`battle.rs`, `actions.rs`, `pokemon.rs`, ...) and the generator belong to the Core PM: ask, or claim them for a set time.

## What a handler gets and returns

`b` is `this` (the battle). `a: &Args` is the event: `a.target`, `a.source`, `a.fx`, `a.relay`.

| JavaScript | Rust |
|---|---|
| `onX(target, source, effect)` | `a.target`, `a.source`, `a.fx` |
| `onX(relay, target, source, effect)`, events with a value (`onModifyAtk(atk, attacker, defender, move)`) | `a.relay`, then the same three. Read who `runEvent` is called on: for `ModifyAtk` the target is the *attacker* |
| `onModifyMove(move, pokemon, target)`, `onPrepareHit`, `onTry` | `a.fx.m` is the move; check the call site for who is target and source |
| `this.effectState` | read `b.st()` (a copy), write `b.stm()` |
| `this.effectState.target` | `b.st().target`, the holder. In `onSourceX`, `onFoeX`, `onAllyX`, `onAnyX` it is not `a.target` |
| `this.effect` | `b.effect` |
| `move` as an argument | `b.m(a.fx.m)`, `b.mm(a.fx.m)`: the active move. `b.md(id)`: its data. `a.fx.m == NOMV` when the effect is no move |
| `pokemon.volatiles.x` | `b.has_vol(p, cn::X)`, `b.vol(p, cn::X)`, `b.vol_mut(..)` |
| `this.damage(n)`, `this.heal(n)`, `this.boost({spe: 1})` | `b.dmg(n)`, `b.heal_t(n)`, `b.boost(Boosts::of(&[(SPE, 1)]), NONE, NONE, Fx::NONE, false, false)` |
| `this.chainModify([5325, 4096])` | `b.chain_modify(5325.0, 4096.0)`; it returns `Val::U` as Showdown's does |
| `this.add('-x', pokemon, 'y')` | `add!(b, "\|-x\|{}\|y", b.nm(p))`; HP lines through `b.add_hp` |
| `this.random(n)`, `randomChance(a, b)`, `sample(list)` | `b.prng.random(n)`, `b.random_chance(a, b)`, `list[b.prng.random(len)]` |
| `move.x = y` in a handler | `b.mm(a.fx.m)`: see `ActiveMove` in state.rs. What the move does itself is in `main`, `self_`, `on_hit` and `secs`, never written to the data |
| `move.secondaries.push({chance, volatileStatus})` | `b.mm(m).secs`, with a `static LazyLock<HitFx>` for what it does |
| `addVolatile(a, source, effect, linked)` | `b.add_linked_volatile(p, a, source, fx, linked)` |
| `throw`, or a case you leave out | `b.stop("not ported: move:x.onHit, the case")` ends the game with that error |

Return values are JavaScript's, and the differences matter:

| `Val` | means | effect |
|---|---|---|
| `U` | `undefined`, a function without `return` | no opinion; the relay value stays |
| `F` | `false` | stops the event; the move usually shows `-fail` |
| `Null` | `null` | stops the event, silently |
| `NotFail` | `''` (`Battle.NOT_FAIL`) | stops it; counts as neither hit nor fail |
| `T` | `true` | becomes the relay value |
| `N(x)` | a number; `0` stops the event as `false` does | new relay value |
| `E` `P` `M` `B` `Ty` `S` | an effect, Pokemon, active move, boosts, types, secondaries | new relay value |

`truthy()` is JavaScript's truth. `hit()` is "truthy or 0", for damage results. Never turn a `null` into `false`.

## State

An effect's own data is `d: [i16; 4]`, `mv` (a move id), `types`, `source`, `source_slot` (slot + 1, 0 = unset), `duration` and `linked`
in `EffectState`. Say what each `d[i]` holds in a comment on `onStart`. `init_state` clears them.

After changing a field by hand, call `b.touch()` if it changes *which effects are in play* (ability, item, status, species,
weather). The core's own setters already do. Without it `run_event` may skip a handler, because it keeps a mask of the events
anything listens to.

## The rule on gaps

Port every branch, for every generation that has the source. If one has to wait, call `b.stop("not ported: ...")` in it. A comment is not enough:
the game would go on and be wrong.

## Traps

- **Draws.** Showdown draws first and tests later in many places. Keep the order of every `random` call, also when the result is unused.
- **Evaluation order of events.** `effectiveWeather()`, `getTypes()`, `getStat()` and others run events that can draw or write lines.
- **Several versions.** `--show` lists every source an effect has had. The hash covers the source text only. `// note:` lines name the
  helpers it calls that differ by generation, and [gen-branches.md](gen-branches.md) says how. Calls through a second helper are not listed.
- **`this.gen` inside a handler** becomes `b.gen_`.
- **`onStart` of a status, weather or side condition** may return `false` and undo itself. Log lines come from `onStart`, so the order counts.
- **Copies.** `let k = *b.p(p)` is a snapshot. Read again after any call that can change the Pokemon.
- **Rounding.** Use `f64` as JavaScript does, `trunc` for `this.trunc`, `.floor()` for `Math.floor` and `(x + 0.5).floor()` for `Math.round`.
- **Active moves live in 8 slots.** A move being run is held, any other is reused. The number you hold names one use of a slot. Reading it after the slot
  was used again, or reading `NOMV`, panics. Call `b.hold(m)` to keep a move across `use_move`, and put `b.held` back.
- **No allocation.** Build strings only inside `add!`, or after checking `b.log.is_some()`.
- **Requests, choices and formes** are core work: send a request or a small patch with a failing game.

## When something is missing

The game ends with an error that the scorer's triage counts by name:
`gen 6 not ported: ability:drizzle.onStart (9940e3c1)`. A full buffer says `overflow: ...` in the same way. `commit_choices` returns the same error.

## Testing one handler

- Games: `allgens.js probe ROW --count N --want NAME`, then `triage` and `show`.
- Recorded games: `node tools/event-core/gate.cjs --record ROW` keeps the games that get furthest before the first difference.
  Record a row again when its handlers have grown. Never do it to make the test pass: find out why it fails first.
- Events: `tests/events.rs` shows how to set up a battle and call `run_event`. Take expected values from Showdown, not from this core.

## Buffer sizes

`node tools/event-core/capacity.cjs --games 1000`: 14,000 random games on Showdown alone, 1,000 in each row of gens 1-8 (2026-12-24).

| Buffer | Most seen | Limit |
|---|---|---|
| volatiles on one Pokemon | 5 | 17 in a legal game (`limits.cjs`); all Pokemon share 160 |
| conditions on one side | 3 | 24 (22 exist; 17 in a legal game) |
| conditions on one slot | 2 | 6 (all that exist) |
| field conditions | 3 | 9 (all that exist) |
| action queue | 11 | 16 (at most 14: `beforeTurn`, `residual`, and for each of four Pokemon a move, its callback and a forme change) |
| handlers of one event | 4 | 48 (at most 45) |
| handlers of one field event | 14 | 255 (the 160 volatiles and at most 95 others) |
| moves in use at once | 4 | 8 (at most 5 held: `ACTIVE_MOVES`) |
| secondaries of one move | 2 | 5 (at most 4: two of its own, one from an item, one from an ability) |
| choices of one side | 6 (Team Preview) | 6 |
| attackers of one Pokemon | 7 | 22 (two for each of the 11 others) |

The counts of all that exist, and the lists of lasting and timed volatiles behind the 160: `node tools/event-core/limit-counts.cjs --kinds`.

Random games are not a proof. Going over a limit ends the game with an `overflow` error, so the scorer would show it.
