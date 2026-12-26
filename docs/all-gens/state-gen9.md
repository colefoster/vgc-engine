# State: Gen 9 and Champions rows

Showdown `fffbaec2`. Updated 2026-12-26.

- **Finals**: all 13 rows passed, with at most 5 misses in any part of 20,000. Twelve were played on `9d9728a8` (the core of `7c8d7914`), champdou on `53b94b86` (the core of `794de2b2`; 4 and 5 misses).
- **Now**: `9c9141c9`, merged with main as `604abf02` on `allgens/final-trial`. It is on main: the recheck of all 29 rows had 1 miss in 116,000 development games (regmb mechanics 42489, under "Known differences"). It holds `794de2b2`, `allgens/gen9-three` (0 PP, Magic Room, Baton Pass and Ally Switch), the Core PM's `allgens/gen9-after-c` and the review's three fixes. By the Core PM's runs: 4,964 tests passed, none failed; 40,194 instructions a step.
- **Paired games** of `9c9141c9` against `794de2b2` show nothing new in gen9doubles, champdou, champ4v4draft, gen9singles and champdraft. regmb, regmc, regmd, champ4v4uu and champou played `4794ff5e`, the version before the three fixes; champuu, bssmc and bssmd neither.
- **No fix is in work.** What is left is under "Known differences".
- **Results per row**: [gen9-rounds.md](../accuracy/gen9-rounds.md). Scores and engines: `docs/accuracy/seeds.jsonl`.
- **Commits that don't build without `ps-rng`**: `c18b613d`, `179ef412`, `492adc3c`, `3d5d8d7f`. Skip them in a bisect. `28068cb0` up to, not including, `421e0c61` need the feature too.

## For the merge note

- These commits change `step_digest` battles: `90fed6e8`, `b67b62b6`, `88862fc6`, `530aa781`, `e44657a7`, `0d3d4b56`, `c8e91f96`, `15c1e67c`, `75f79be1`, `4bc0e85e` (98 battles), `fb7dca3d` and `3c1dd555` (every battle). After `7c8d7914`: `f2b04083` (17 of 10,125; in exactly those a mon uses Burn Up and keeps the `???` half) and `c431b3cb` (2). The three commits of `allgens/gen9-three` change none; the other commits after `794de2b2` weren't measured one by one.
- Saves have new keys, `hit_by`, `wish_swapped`, `recharge_after`, `chain_ignores`, `gem_lit`, `gluttony_off` and `show_cure`, `revive_waiting` and `ps_charge_after` among them. JSON saves from before load; bincode saves don't carry over.
- Solver results could be wrong before. The key by which the solver merges positions left out fields that change play, so
  two different positions could be treated as one. For the release notes:
  - With a speed tie and a Copycat user, "A moved last" and "B moved last" were treated as one position.
  - So were positions that differ only in one of these, among others: a type added by Forest's Curse or Trick-or-Treat;
    an Illusion being up, for Transform or Terastallizing; the team's order, for Illusion or Beat Up; a Berry eaten, for
    Belch; the Tatsugiri in a Dondozo's mouth; a Mega Stone gained; a waiting Healing Wish; revived mons, for Last Respects;
    the last move, for Conversion 2; Defense Curl, for Rollout; happiness; the order of two Lightning Rods, Storm Drains or
    Dancers; the order hazards were laid; who hit a Metal Burst or Comeuppance user, for Pressure.
  - Still approximate, on purpose, at a cost in accuracy: positions share a key when HP is in the same bucket (all from half
    to full is one, except for users of moves that read exact HP), and when a Substitute is up, whatever its HP.
    `exact_hp` turns the table off, but outcomes of a single node still merge that way.
- `af523c7a` also changed the re-sort after Revival Blessing, through the renamed `asl`; its message doesn't say so.
- `step()` without a log no longer allocates (`step_allocations` in vgc-engine-golden).
- An unknown move or Tera type is refused on purpose ([fix-log.md](../accuracy/fix-log.md)).

- A caller that drives `step_one` itself with `Rng::ps` misses the end-of-turn draws: since `78a4ff37` `step()` makes them after the turn's last phase (`ps_disable_move_ties`), no longer at the start of the next turn.

## Release-note text

> - Gen 9 and the Champions formats follow Showdown's battle log line by line. In the final test of each of the 13 formats at most 5 of 20,000 random games differed, in uniform and in mechanics-heavy games alike.
> - **Saved battles**: JSON saves from earlier versions still load. Bincode saves don't; play those battles to the end first, or save them as JSON.
> - **Solver**: earlier results can be wrong. Positions that play differently could be treated as one, for example with a speed tie and a Copycat user, a type added by Forest's Curse or Trick-or-Treat, an active Illusion, a revived team member with Last Respects, or a Defense Curl before Rollout. Solve such positions again.
> - **Rust, `step_one` with `Rng::ps`**: Showdown's end-of-turn draws are now made by `step()`. If you drive `step_one` yourself, you miss them, and later rolls differ from Showdown's.
> - An unknown move or Tera type is refused instead of ignored.

## Solver key

`05b9a4db` against `b04e2946`: hashing a state takes about 650 to 700 ns, before 555 to 586 ns; over 630,823 states the fast and
the reference key merge the same ones. On 8 of 12 bench positions values, merges and table are equal, and three positions visit a few
more nodes. The four doubles positions are unmeasured: they ran past 15 minutes.

## Known differences, for the next version

The saved games were replayed on `9c9141c9`: 57 of 78 still differ, and the 21 that match are gone from the file and from this list. The recheck's one miss was added since, so the file holds 58.
The points without a game number weren't tested again.

From the reviews:

- Emergency Exit at recoil with Eject Button and Pickpocket; Pastel Veil's cure on switching in.
- A suppressed Opportunist loses the boosts it had collected; its copy skips TryBoost under its own Mist.
- Clear Amulet against a Coaching, Decorate or Howl that Contrary turns into a drop.
- Teraform Zero and the AfterTera sort.
- Magic Guard returning as the gas ends; two mons down in one tick under gas; the order of speed-tied restarts after a Future Sight KO.
- White Herb between a turn's switches; choices refused later in a game that already went wrong.
- Stale names left in comments: `battle.rs` near `white_herb_move_defer`, `item.rs` near the White Herb.

- Two tied Figy or Starf holders in a spread move's hit loop or in sand's Update; tied Unnerve holders after gas.
- Prankster powder into a Dark type; Commander and Quark Drive together.

- From the review of b04e2946: a second gas holder fainting in the same batch prints an extra `-end`; a flung Berry's
  flipped boost against Clear Amulet with Contrary; Parental Bond's KO on the first hit has no `-hitcount|1` (not Champions);
  a primal weather's `-weather|none` after all the faints; the Figy line before Attract's end when a residual Red Card drags.

From games:

- Two tied Syrup Bombs that end in one Update (regmd uniform 37322).
- A Slow Start that a gas's end sets off on a mon queued to faint in the same faintMessages prints its `-end` twice.
- A Pickup holder at 0 HP after Perish Song.
- From the paired games against `7c8d7914` (probe games from 400000; the newer engine differs on them too). Read from the logs and Showdown's source, not yet traced in the engine:
  - A Magic Bounce holder under Throat Chop can't bounce a sound move: Showdown prints `cant` for the holder and lists the targets left in `[spread]` (`data/moves.ts` throatchop onModifyMove; gen9doubles mechanics 403706, uniform 404889).
  - Gulp Missile set off by an ally: its Defense drop comes from an ally, so Defiant stays quiet (gen9doubles mechanics 402640).
  - Unnerve holds nothing back before its own start: a poisoned mon that comes in beside it eats its Lum Berry first (`data/abilities.ts` unnerve onFoeTryEatItem; champdou mechanics 401958).
  - An Eject Pack at the end of the turn is a request of its own, ahead of the one for the fainted (gen9doubles mechanics 400650).
- From champdou's probe games on `794de2b2` (from 500000). Read from the logs, the draws and Showdown's source, not proven by a fix:
  - Mimicry onto the type the mon already has clears `type_unseen`, so Reflect Type's silent line at the end of the turn is missing (mechanics 508519).
  - Seed Sower's terrain is up before a spread move's secondary statuses, so Misty Terrain no longer stops them (mechanics 534904).
  - Corrosive Gas with nobody left to hit lacks `[notarget]` (mechanics 544690).
  - A repeated Destiny Bond fails in its own onPrepareHit, before Protean's (mechanics 545154).
  - A Curse chosen as a Ghost by Trick-or-Treat still draws a target once its user has fainted (mechanics 558571; the least certain).
  - Friend Guard of an attacker hitting its partner ends with the hit on which Mummy replaces it; we keep it for the whole move (uniform 538154).
- From champdou's deciding batch on `794de2b2` (from 89400):
  - A Persim Berry on a mon Baton Pass brought confused is eaten before its Snow Warning (uniform 91212).
  - Cotton Spore whose only target is digging lacks `[miss]` on its `|move|` line (uniform 100674; champuu mechanics 400089).
- From the paired games on `794de2b2` (from 400000; `7c8d7914` misses them too, none is traced in the engine):
  - A Rowap Berry isn't eaten after a Stellar Tera Blast that lowers its user's Attack and Sp. Atk (gen9singles mechanics 401245). Likely cause: `retaliation_berry` asks `hit_category` again, which reads the boosts after the drop, while Showdown fixes the category in onModifyMove.
  - A damage roll in a tie game (champuu 400321).
- From the recheck of `53b94b86`; `9c9141c9` still misses both, read from the logs and both sources:
  - A type added by Forest's Curse or Trick-or-Treat stays on a mon that Terastallizes into Stellar; Showdown clears `addedType` (`sim/battle-actions.ts` terastallize), so an Ice Punch on Dodrio does double the damage (gen9doubles uniform 273717). `terastallized = true` in `battle.rs` clears no `added_type`.
  - Misty Terrain must halve Dragon moves from the hit after the one that pops an Air Balloon: the later hits of Scale Shot are at full damage (`data/moves.ts` mistyterrain onBasePower; regmd mechanics 46287).
- From the paired games of `4794ff5e` (from 600000) and `9c9141c9` (from 700000); `794de2b2` misses them too:
  - Charge at +6 Sp. Def counts as a failed move for us, so the next Stomping Tantrum is doubled; Showdown starts the volatile and it succeeds. Twice (champ4v4uu uniform 601681, gen9doubles mechanics 700679). Read from the logs, not traced in the engine.
  - No cause looked for: champdou mechanics 600314, 601136 and 704073, regmc uniform 601810, champ4v4draft uniform 700146, gen9singles mechanics 703198, and twelve tie games.
- From the recheck of `9c9141c9` on all 29 rows:
  - Mirror Armor must send nothing back to a source at 0 HP: Showdown deletes the drop, then prints and reflects only `if (source.hp)` (`data/abilities.ts` mirrorarmor onTryBoost). Gyarados knocks out its partner Runerigus, whose Wandering Spirit takes Intimidate; Corviknight's Mirror Armor then prints and lowers the downed Runerigus for us. `start_at_zero_hp` (`ability.rs:828`) lends the holder 1 HP for its start, so `source_alive` in `apply_boosts` (`battle.rs`, near line 4591) is true (regmb mechanics 42489).
- Weakness Policy, Enigma Berry and Cell Battery judge an Electrified caster's landing Future Sight as Electric (`item.rs:1548`, `ability.rs:2608`); a Normalize caster's Normal Gem boosts the landing but isn't used up (`battle.rs:30452`).
- Sand's upkeep sort right after a Revival Blessing (`battle.rs`, near line 6545); three Receiver and Shed Skin games of the review (`receiver_shedskin_1`, `_3`, `_5`).
- The whole End of Neutralizing Gas on its holder's faint; Trace answering a new ability later in the same Update. The Core PM worked on both; the gas of a holder that faints to Curse still ends ahead of its `|faint|` line (gen9doubles tie game 603018).
- A slower mon's Attract that ends in the Update after a faster mon's Berry prints first. The fix (one Update, mon by mon) was written but left out: it costs time in every Update. Tied mons take the drawn order.
- Milk Drink beside a swallowed Tatsugiri; a second dancer after a win; a Dancer's target after Armor Tail.
- Anger Shell before the Berry on a Future Sight hit; Yawn's end in Champions' Trick Room.
- Encore on a dancer whose recharge was used up, and Instruct on it.
- Ability Shield with Magic Room or Corrosive Gas; `|showteam|` of Zacian and Zamazenta with rusted items.
- Ally hits and Substitute hits don't count for a changed type becoming known (`hit_by`).
- Hidden Power's name in gen9customgame; a Tera type written in lower case.

The saved games that still differ are in [gen9-open-games.jsonl](gen9-open-games.jsonl).
