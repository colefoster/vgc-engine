# Generation branches: Showdown against the event core

Read at Rust commit d11a062e and Showdown fffbaec21, from the source; no battles were run. Rows were updated by hand as branches were
ported on 2026-12-24, so other Rust line numbers may have moved. Names of functions without a line are from that update.
Scope: gens 1-8, the plain mods (`data/mods/gen1` to `gen8`), no side mods. Handler hashes are those of `gen-data.cjs --sources`.

Counts are Showdown source lines that contain `.gen`, in the files with a table below:

| ported | to do | in the handler | not reachable | all |
|---|---|---|---|---|
| 143 | 0 | 36 | 7 | 186 |

Not in the counts, and not reachable in a battle: `sim/team-validator.ts` (77 lines), `data/rulesets.ts` and `data/mods/gen8/rulesets.ts` (validators, other metagames, rule text), and `sim/dex-*.ts` apart from `dex.ts:331/356`. The `dex-*.ts` lines decide which data exists in a generation, so the generator already bakes in their result.

## To do, in order

Ordered by how many generations and games each one probably touches. The order is a judgement; nothing was measured.

Nothing is left on this list: every item found on 2026-12-24 is ported (Mega, Z-Moves, Dynamax, formes, Transform, Parental Bond, Dragon Darts,
the scripts of gens 1-3). What remains are handlers (`--todo`) and what games show.

## Every branch

Rust paths are under `crates/vgc-engine-event/src`.

### sim/battle.ts

| lines | what it does | status | Rust, or what is missing |
|---|---|---|---|
| 208 | stores the generation | ported | team.rs `battle()` |
| 377 | Mold Breaker ignores its own holder's ability, gens ≤7 | ported | battle.rs:1005 |
| 487 | `Update` after `Weather`, gens ≥7 | ported | battle.rs:878 |
| 1049 | gen 3: weather abilities' `onAfterEntryHazard` runs as SwitchIn on turn 0, and never as SwitchIn later | ported | battle.rs `resolve`, actions.rs `switch_in` |
| 1341, 1349, 1351, 1365 | `skillSwap`: same ability fails (≤5); no names shown (≤4); no Start (3) | ported | pokemon.rs `skill_swap` |
| 1676 | gen 1: partial trapping ends when either side is gone | ported | by the Gens 1-2 PM, with gens/gen1.rs and gen2.rs |
| 1735 | being attacked reveals the type, gens ≥7 | ported | battle.rs:1641 |
| 1746 | silent `-start typechange` (and `typeadd`) when the real type differs from the shown one, gens ≥7 | ported | pokemon.rs `show_types` |
| 1767 | `FoeMaybeTrapPokemon` by possible abilities, gens ≥3 | ported | battle.rs:1652 |
| 1831, 1832 | Quick Claw roll at end of turn: 60/256 (gen 2), 1/5 (gen 3) | ported | `end_turn`: `Battle::quick_claw_roll`. Its readers come with the gens 2-3 scripts |
| 1842 | gen 1 endless battle: no progress possible | ported | by the Gens 1-2 PM, with gens/gen1.rs and gen2.rs |
| 1970 | `|gen|` line | ported | battle.rs:1984 |
| 2065 | `boost` fails with no foe left, gens ≥6 | ported | battle.rs:1219 |
| 2164, 2201, 2254 | gen 1 `lastDamage`; confusion and crash damage hit the foe's Substitute | ported | by the Gens 1-2 PM, with gens/gen1.rs and gen2.rs |
| 2198, 2204 | drain rounding: floor and at least 1 (≤4), round (≥5) | ported | battle.rs:1342 |
| 2218, 2220 | instafaint: `faint()` again (≤2), clear the queue (1) | ported | by the Gens 1-2 PM, with gens/gen1.rs and gen2.rs |
| 2410 | 40-PP moves get 61, not 64, gens ≤2 | ported | pokemon.rs `full_pp` |
| 2505 | fainted ally target: Acupressure falls back to the user, except gen 5 | ported | battle.rs:1150 |
| 2589 | pivot faints stay pending, gens ≤4 | ported | battle.rs:1447 |
| 2613, 2619 | `Faint` event before (≤4) or after (≥5) the faint line | ported | battle.rs:1476, 1486 |
| 2644 | gen 2: Destiny Bond during Pursuit stops the faint loop | ported | `resolve_faints`: `break` |
| 2646 | no win check for that case, gens ≤4 | ported | battle.rs:1497 |
| 2651 | gen 1: a faint clears the queue | ported | `resolve_faints` |
| 2655 | singles, gens ≤3: a faint skips to the residuals | ported | battle.rs:1501, but it tests gen 3 only: widen with 2658 |
| 2658 | gen 2: only moves are cancelled | ported | `resolve_faints`: `cancel_move` |
| 2678 | last faint decides a double KO, gens ≥5 | ported | battle.rs:1521 |
| 2719 | the queued move carries the modified priority, gens ≥6 | ported | queue.rs `action_speed`, actions.rs `run_move` |
| 2725 | negative fractional priority sorts by reverse speed, gens ≤4 | ported | queue.rs:33 |
| 2879, 2891 | active move cleared before (≤4) or after (≥5) phazing | ported | battle.rs:1818, 1832 |
| 2898 | gen 2: no faint check between switches | ported | battle.rs:1838 |
| 2903, 2906 | gen 4: no win check between replacements or before a pivot's ability | ported | battle.rs:1840, 1841 |
| 2918, 2921, 2923 | when replacements are requested, gens 3 / ≤3 / 4 | ported | battle.rs:1851-1853 |
| 2928 | gen 7: the Mega's move is re-queued with its new speed | ported | battle.rs `run_action`, formes.rs |
| 2942 | `Update` after every action, gens ≥5 | ported | battle.rs:1857 |
| 2988 | `Update` after non-switch actions, gens ≤4 | ported | battle.rs:1898 |
| 2994 | the queue is re-sorted before each move, gens ≥8 | ported | battle.rs:1901; `runDynamax` must join the check when it exists |
| 3276, 3277 | open team sheets | not reachable | output of a rule outside the scored formats |
| 3394 | turn count wraps at 256, gens ≥8 | ported | battle.rs:2009. Gens <8 return `turn`, Showdown `turn - 1`: only safe while both sides of a comparison use it (see Future Sight below) |

### sim/battle-actions.ts

| lines | what it does | status | Rust, or what is missing |
|---|---|---|---|
| 66, 69 | Pursuit: `Update` and win check, gens ≥5 | ported | actions.rs:26, 30 |
| 111 | a Pursuit KO cancels the switch, gens ≥5 | ported | actions.rs:60 |
| 127 | gen 4: the switched-in Pokemon keeps the last move | ported | actions.rs:68 |
| 147 | last item stays with the slot, gens ≤4 | ported | actions.rs:93 |
| 162 | a knocked-off item is lost on switching in, gens ≤4 | ported | actions.rs:108 |
| 167 | a switch resets everyone's last move, gens ≤2 | ported | actions.rs, after the item check |
| 170 | gen 1: last selected slot, Metronome with partial trapping | ported | by the Gens 1-2 PM, with gens/gen1.rs and gen2.rs |
| 195, 198, 202 | `EntryHazard`, `AfterSwitchInSelf` (≤2), `AfterEntryHazard` (3) | ported | actions.rs:123, 125, 131 |
| 243 | gen 4 `substitutebroken` | ported | actions.rs:176 |
| 404, 414 | `Faint` events and the active move after a move, gens ≤4 | ported | actions.rs:242, 255 |
| 531, 580 | `-fail` or `-notarget` | ported | actions.rs:421 `no_target` |
| 568, 583 | when Explosion's user faints (gen 4 later) | ported | actions.rs:369, 384 |
| 602 | faints resolved before AfterMoveSecondarySelf, gens ≤4 | ported | actions.rs:406 |
| 645, 649 | hit step order, gens ≤6 and 4 | ported | actions.rs:458, 461 |
| 693, 797 | Toxic by a Poison type never misses, gens ≥8 | ported | actions.rs:508, 593. `move.alwaysHit` on 797: no move sets it |
| 735 | powder immunity, gens ≥6 | ported | actions.rs:541 (Grass written in, not read from the type chart) |
| 742 | Dark is immune to Prankster, gens ≥7 | ported | actions.rs:545, but nothing sets `prankster` yet: see battle.ts:2719 |
| 765 | Sheer Cold 20% for non-Ice users, gens ≥7 | ported | actions.rs:567 |
| 830, 841 | Feint and side protections, stall counter, gens ≥6 | ported | actions.rs:618, 629 |
| 931 | 2-5 hit distribution | ported | actions.rs:689 |
| 955 | gen 4: Sleep Talk multi-hits stop | ported | actions.rs:710 |
| 1039 | faints resolved after the hits, gens ≥5 | ported | actions.rs:760 |
| 1181, 1189 | `DamagingHit` before (≥5) or after (≤4) `AfterHit` | ported | actions.rs:942, 950 |
| 1269 | heal rounding | ported | actions.rs:985 |
| 1405 | secondary chance wraps at 256 for boosts and self effects, gens ≤8 | ported | actions.rs `secondaries` |
| 1664 | OHKO damage: current HP in gen 3 | ported | actions.rs:1133 |
| 1683, 1688 | crit ratio tables | ported | actions.rs:1153 |
| 1769 | Explosion halves Defense, gens ≤4 | ported | actions.rs:1193 |
| 1798 | Parental Bond second hit: 0.5 (6), 0.25 (≥7) | ported | actions.rs `base_modify_damage` |
| 1809 | crit 1.5 or 2 | ported | actions.rs:1213 |
| 1875 | Facade ignores burn, gens ≥6 | ported | actions.rs:1222 |
| 1881, 1896 | minimum damage before (5) or after the final modifier | ported | actions.rs:1225, 1233 |
| 1932, 1941 | which Megas exist (Rayquaza by move, gens ≤7) | ported | formes.rs `can_mega_evo`; data `no_mega_rayquaza` |
| 1983 | Terastallization | not reachable | gen 9 only |

### sim/battle-queue.ts

| lines | what it does | status | Rust, or what is missing |
|---|---|---|---|
| 258 | gen 7: a Mega's move gets its priority after it evolves | ported | queue.rs `resolve_action` |

### sim/pokemon.ts

| lines | what it does | status | Rust, or what is missing |
|---|---|---|---|
| 423 | IVs forced even (DVs), gens ≤2 | ported | team.rs `mon` |
| 520 | gen 1 `modifiedStats` | ported | by the Gens 1-2 PM, with gens/gen1.rs and gen2.rs |
| 880, 902 | inactive Pokemon ignore ability and item, gens ≥5 | ported | pokemon.rs:249, 275 |
| 905 | Klutz and Fling, gens ≥5 | ported | pokemon.rs `ignores_item` |
| 926, 932 | gen 2: calling moves clear the last move; separate Encore move | ported | by the Gens 1-2 PM, with gens/gen1.rs and gen2.rs |
| 1013, 1189 | Hidden Power type and power in the request's names and ids | ported | request.rs `move_suffix` |
| 1120 | gen 1 `Fight` request when asleep, frozen or trapped | ported | by the Gens 1-2 PM, with gens/gen1.rs and gen2.rs |
| 1201 | `ability` in the request, gens ≥7 | ported | request.rs:37 |
| 1202, 1206 | `commanding`, `reviving`, Tera fields | not reachable | gen 9 only |
| 1294, 1295, 1327, 1328, 1341, 1352, 1373, 1374, 1378 | `transformInto` | ported | `transform_into` for gens 5-8 and, without items, gen 4. Gens 1-3, Giratina and Arceus in gen 4 stop the game |
| 1435 | gen 1: a new species keeps the burn and paralysis drops | ported | by the Gens 1-2 PM, with gens/gen1.rs and gen2.rs |
| 1458 | `formeChange` is silent, gens ≤2 | ported | formes.rs `forme_change` |
| 1876 | gen 4 only: a knocked-off item blocks `takeItem` | ported | pokemon.rs `take_item` |
| 1964, 1965 | `setAbility` runs Start, gens ≥4, and on Transform | ported | pokemon.rs:430 |
| 2098 | HP shown as a percentage, gens ≥7 | ported | log.rs:53 |
| 2114 | colour letters at 9 and 24 pixels, gens ≥5 | ported | log.rs:62-63 |
| 2137, 2138 | Arceus and Silvally cannot change type | ported | pokemon.rs `set_type` |
| 2166 | no type left: Normal or ??? | ported | pokemon.rs:141 |
| 2173 | Ingrain grounds, gens ≥4 | ported | pokemon.rs:153 |
| 2293 | Ghosts cannot be trapped, gens ≥6 | ported | pokemon.rs:208 |

### sim/side.ts

| lines | what it does | status | Rust, or what is missing |
|---|---|---|---|
| 256, 304, 798 | Dynamax once per battle, gen 8 | ported | side.rs, `Side::dynamax_used` |
| 690, 726, 1149 | gen 1: `Fight`, disabled by slot, last selected move | ported | by the Gens 1-2 PM, with gens/gen1.rs and gen2.rs |
| 703 | Struggle notice to its own side, gens ≤4 | ported | side.rs:161 |
| 816 | Terastallize outside gen 9 | not reachable | gen 9 only |
| 839, 861, 868 | hidden disabled moves: cancel and update rules | ported | side.rs:185, 199, 207 |

### sim/field.ts

| lines | what it does | status | Rust, or what is missing |
|---|---|---|---|
| 47 | the same weather from an ability | ported | field.rs:23 |
| 50 | the same weather from a move restarts it, gens ≤2, except Sandstorm | ported | field.rs `set_weather` |

### sim/dex.ts

| lines | what it does | status | Rust, or what is missing |
|---|---|---|---|
| 331, 356 | `getHiddenPower`: type and power from DVs (≤2) or IVs; power 60 from gen 6 | ported | pokemon.rs `hidden_power` |

### data/abilities.ts

| lines | what it does | status | Rust, or what is missing |
|---|---|---|---|
| 984, 996, 1998 | Disguise and Ice Face through a Substitute with Infiltrator | in the handler | hashes 1845dbb7, 3f1ebe67, 24ec6851 |

### data/items.ts

| lines | what it does | status | Rust, or what is missing |
|---|---|---|---|
| 365, 834, 921, 1052, 1131, 1155, 2774, 3153, 3177, 4377, 4479, 4503, 5239, 5396, 5726, 6258, 7529, 7805 | type-resist Berries through a Substitute with Infiltrator, gens ≥6 | in the handler | one hash per Berry. Shuca Berry is ported with the branch (handlers/items.rs:140); the rest need the same check with their own type |

### data/moves.ts

| lines | what it does | status | Rust, or what is missing |
|---|---|---|---|
| 20936, 20941 | Wish started on turn 255, gens ≥8 | in the handler | edc8f38d reports itself as missing on that turn; 789d9ce6 is ported without the gen 8 hint |

### data/conditions.ts

| lines | what it does | status | Rust, or what is missing |
|---|---|---|---|
| 385, 390, 411, 414, 420 | Future Sight and Doom Desire: stuck after turn 255 (≥8), Infiltrator and Normalize (≥6), Life Orb (≥5) | in the handler | hashes 7696c385, 711f3bc6, b3e350ef |
| 503, 577, 652, 682 | weather from an ability has no end, gens ≤5 | in the handler | ported: handlers/conditions.rs:382 |
| 718 | the same for Snowscape | not reachable | gen 9 weather |
| 860, 875 | Arceus and Silvally types without their ability, gens ≥8 | in the handler | hashes bafd25c2, 81064efd |

### data/mods/gen4/moves.ts

| lines | what it does | status | Rust, or what is missing |
|---|---|---|---|
| 727 | Knock Off hint, gen 4 only | in the handler | ported: handlers/moves.rs:67 |
| 866 | Metronome skips known moves, gens 2 and 4 | in the handler | hash b26bd72c |

## Script overrides

Every override in `data/mods/gen1` to `gen8/scripts.ts`. Gens 5-8 override nothing. A generation inherits the overrides of the next one up, so gen 3 also gets gen 4's.

| gen | function | status | notes |
|---|---|---|---|
| 4 | `getActionSpeed` | ported | pokemon.rs:68. `twisteddimensionmod` is not reachable |
| 4 | `checkFainted` | ported | battle.rs:1433 |
| 4 | `modifyDamage` | ported | gens/gen4.rs. No move sets `spreadModifier` |
| 4 | `hitStepInvulnerabilityEvent`, `hitStepAccuracy` | ported | gens/gen4.rs. No move sets `alwaysHit` |
| 4 | `applyRecoilDamage` | ported | `recoil_round` in gens/gen4.rs; gens 1-3 must point to it too |
| 3 | `init` | ported by data | category from the type; the generator reads it after `init` (Shadow Ball is Physical in gen 3) |
| 3 | `checkFainted` | ported | gens/gen3.rs |
| 3 | `getActionSpeed` | ported | gens/gen3.rs |
| 3 | `modifyDamage` | ported | gens/gen3.rs |
| 3 | `useMoveInner` | ported | gens/gen3.rs |
| 3 | `tryMoveHit` | ported | gens/gen3.rs |
| 2 | `getStat`, `boostBy` | ported | gens/gen2.rs |
| 2 | `runMove`, `tryMoveHit`, `moveHit` | ported | gens/gen2.rs |
| 2 | `getDamage` | ported | gens/gen2.rs |
| 1 | `init` | ported by data | no genders (Tauros is N) |
| 1 | `deductPP`, `getStat`, `modifyStat`, `boostBy`, `clearBoosts` | ported | gens/gen1.rs |
| 1 | `runMove`, `useMove`, `useMoveInner`, `tryMoveHit`, `moveHit`, `getDamage` | ported | gens/gen1.rs |
| 1 | `boost` (battle) | ported | gens/gen1.rs |

Gens 1-3 were read for their function lists, comments and events, not line by line.

## Helpers a hash does not cover

A handler's hash covers its own source only. When two generations share a hash but a function it calls differs between them, the hash stays silent. The table lists 136 such hashes (28 already ported), found by searching each source for `.helper(`. Only direct calls are found: a helper reached through another helper is not. Effects are counted only from the generation that introduced them.

"Differs" groups the generations that behave alike. For a row marked "branches", porting the handler once is safe.

| helper | differs between gens | Rust helper today | shared handlers that call it |
|---|---|---|---|
| `boost` | 1 / 2 / 345 / 678 | branches at 6; gens 1-2 missing | 28 |
| `hasAbility` | 1234 / 5678 | branches | 24 |
| `useMove` | 1 / 2 / 3 / 4 / 56 / 78 | branches for 4-8; gens 1-3 missing | 18 |
| `hasItem` | 1234 / 5678 | branches | 10 |
| `hasType` | 1234 / 5678 | branches | 10 |
| `takeItem` | 4 / 1235678 | branches | 7 |
| `damage` | 1 / 2 / 345678 | gens 1-2 missing | 5 |
| `getDamage` | 1 / 2 / 3 / 4 / 5 / 6 / 78 | branches for 3-8 (Parental Bond missing); gens 1-2 missing; gen 3 `modifyDamage` missing | 4 |
| `ignoringItem` | 1234 / 5678 | branches | 4 |
| `setWeather` | 12 / 345 / 678 | branches | 4 |
| `suppressingAbility` | 1234567 / 8 | branches | 3 |
| `isGrounded` | 123 / 45678 | branches | 3 |
| `getOverflowedTurnCount` | 1234567 / 8 | branches | 3 |
| `transformInto` | 1 / 2 / 3 / 4 / 5 / 678 | branches for 4-8, gens 1-3 missing | 2 |
| `formeChange` | 12 / 345678 | no function | 2 |
| `setAbility` | 123 / 4 / 5678 | branches | 2 |
| `setType` | 123 / 4 / 5678 | branches | 2 |
| `clearBoosts` | 1 / 2345678 | gen 1 missing | 1 |
| `tryMoveHit` | 1 / 2 / 3 / 45678 | gens 1-3 missing | 1 |
| `skillSwap` | 3 / 4 / 5 / 678 | branches | 1 |
| `calculatePP` | 12 / 345678 | branches (`full_pp`) | 1 |
| `ignoringAbility` | 1234 / 5678 | branches | 1 |
| `runTrappingImmunity` | 12345 / 678 | branches | 1 |
| `runImmunity` | 123 / 45678 | branches | 1 |
| `trySpreadMoveHit` | 123 / 4 / 56 / 78 | branches for 4-8 | 1 |

### The hashes

`*` = already ported. In brackets: first and last generation that use this source.

- **boost**: bd3bfd35 skullbash.onTryMove (2-8); bb694f7f rage.onHit (2-8); e48f70c4 bellydrum.onHit (3-8); edcf028c speedboost.onResidual (3-8); f652cf63 apicotberry.onEat +1 (3-8); 3150a0dc ganlonberry.onEat +1 (3-8); 454a290f liechiberry.onEat (3-8); a44c1da8 petayaberry.onEat (3-8); b5a37f3e salacberry.onEat (3-8); ac62919e starfberry.onEat (3-8); eeff99c5 angerpoint.onHit (4-8); 4786d63a motordrive.onTryHit (4-8); 52925a81* steadfast.onFlinch (4-8); c10fe98d stockpile.onStart (4-6); f6ccf298 stockpile.onRestart (4-6); cc2d73ab stockpile.onEnd (4-6); 4433d425 acupressure.onHit (5-8); aacd5b9c sapsipper.onTryHit (5-8); 9f0e6a5b* weakarmor.onDamagingHit (5-6); 90c5618d moody.onResidual (5-7); 4dadf6a0 rattled.onDamagingHit (5-8); 98d75eeb defiant.onAfterEachBoost (5-8); 792b0c18 download.onStart (5-8); c3d93fd0* intimidate.onStart (5-8); fb344b1d justified.onDamagingHit (5-8); 2099b5e8 lightningrod.onTryHit (5-8); 19229b91* moxie.onSourceAfterFaint +1 (5-8); efa0558e stormdrain.onTryHit (5-8)
- **damage**: 4f16ed0c brn.onAfterSwitchInSelf +2 (1-2); b361f864 tox.onAfterMoveSelf (1-2); ddd38cab* hail.onWeather +1 (2-8); fbe7a6a2* spikes.onEntryHazard (2-4); 3f7a47a5 partiallytrapped.onResidual (2-5)
- **getDamage**: 200ce18d futuresight.onTry (2-4); 7a27e047* confusion.onBeforeMove (3-4); ca552d97* substitute.onTryPrimaryHit (3-4); c8c69dfb substitute.onTryPrimaryHit (6-8)
- **clearBoosts**: 7fabcc44 haze.onHitField (1-8)
- **useMove**: 63b07589 magiccoat.onTryHit (3-4); 20d3edc7 snatch.onAnyPrepareHit (3-4); b26bd72c metronome.onHit (2-4); 9368e01b assist.onHit (3-4); 75126d85 rebound.onTryHit (3-8); 48400b30 rebound.onAllyTryHitSide (3-5); eca74c24 mefirst.onTryHit (4-8); 0fa6bd03* sleeptalk.onHit (4-8); d70d490a assist.onHit (5-8); 50b2cf65 metronome.onHit (5-8); 203cfa7a mirrormove.onTryHit (5-8); 431c8d54 magicbounce.onTryHit (5-8); c6937841 magiccoat.onTryHit (5-8); cc250f60 snatch.onAnyPrepareHit (5-8); 9b182c50 copycat.onHit (6-8); 9c1a9478 naturepower.onTryHit (6-8); 91227b74 magicbounce.onAllyTryHitSide +1 (6-8); ed40c194 rebound.onAllyTryHitSide (6-8)
- **tryMoveHit**: 4d0cdbbe bide.onBeforeMove (2-3)
- **suppressingAbility**: 0a405b52 aromatherapy.onHit (6-8); 98cb3160 darkaura.onStart (6-8); 4f1038c3 fairyaura.onStart (6-8)
- **skillSwap**: 82b32554 skillswap.onHit (3-8)
- **calculatePP**: 194474cf mimic.onHit (2-4)
- **ignoringAbility**: 17bb1962 unburden.onModifySpe (4-8)
- **hasAbility**: b3e350ef futuremove.onEnd (2-8); 4a430185 nightmare.onStart (2-8); c85b9f86 safeguard.durationCallback (2-8); 30f54fe5 safeguard.onSideStart (2-8); fe4f4e8a gravity.durationCallback (4-8); f76ac054 gravity.onFieldStart (4-8); d9440046 healblock.durationCallback (4-8); 18cba0dd tailwind.onSideStart (4-8); c23811f4* trickroom.durationCallback (4-8); cff3dbcb* trickroom.onFieldStart (4-8); 232804a8* sleeptalk.onTry +1 (2-8); 80cf7f97 dive.onTryMove (3-8); 26509a39* rest.onTry (3-8); fed827f8 trick.onTryImmunity +1 (3-8); 436eb9bb shadowtag.onFoeMaybeTrapPokemon (3-8); d7bcaf49 leppaberry.onEat (3-8); 033a1316 wakeupslap.basePowerCallback (4-8); 92c4278e baddreams.onResidual (4-8); 5d69ca7b shadowtag.onFoeTrapPokemon (4-8); 2c621330 micleberry.onResidual (4-8); f3b40aaa apicotberry.onUpdate +11 (4-8); 07c54d7d jabocaberry.onDamagingHit (4-6); 63016b52 rowapberry.onDamagingHit (4-6); 9ab78d04* slp.onBeforeMove (4-8)
- **ignoringItem**: 41947b5c* choicelock.onDisableMove (3-8); 8dc6c7f5 judgment.onModifyType (4-8); 7399fc6b naturalgift.onModifyType (4-8); dd916060 naturalgift.onPrepareHit (4-8)
- **hasItem**: 97132019 gastroacid.onStart (4-8); b3e350ef futuremove.onEnd (2-8); 099b8b70* raindance.durationCallback (2-8); 1301688c* sunnyday.durationCallback (2-8); 8d39568a* sandstorm.durationCallback (2-8); bfd24aed* hail.durationCallback (3-8); a10556f2* auroraveil.durationCallback +2 (1-8); 3c2a51cd partiallytrapped.onStart (2-5); a425a340 gastroacid.onTryHit (4-8); 559774f7 trace.onStart (4-8)
- **transformInto**: fcfe1a05 transform.onHit (1-8); d80672c5 imposter.onSwitchIn (5-8)
- **formeChange**: dca993d9 polarflare.onAfterMoveSecondarySelf (1-8); 9bef19d5* frz.onStart (2-8)
- **takeItem**: a17f14b2 covet.onAfterHit (3-8); f6c56879 thief.onAfterHit (3-8); 8d10ac92 trick.onHit (3-8); daeb289c switcheroo.onHit (4-7); 9a1601e8 bugbite.onHit (4-8); 6cc9d931 pluck.onHit (4-8); 7af65934 stickybarb.onHit (4-8)
- **setAbility**: 1086ef05 roleplay.onHit (3-8); 4121b10b worryseed.onHit (4-8)
- **setType**: dd194b31 camouflage.onHit (3-4); 26ab3d24 colorchange.onDamagingHit (3-4)
- **hasType**: 76ac336a* leechseed.onTryImmunity (1-8); a1ca19da foresight.onNegateImmunity (2-8); 8dec92a5 miracleeye.onNegateImmunity (4-8); 76a813d5* roost.onStart (4-8); 23f04a7f curse.onTryHit (2-8); 677073ee adaptability.onModifySTAB (4-8); 466b82f3 magnetpull.onFoeTrapPokemon (4-8); 1b050f97 magnetpull.onFoeMaybeTrapPokemon (4-8); 9d1cca24* blacksludge.onResidual (4-8); c1a6d90c* sandstorm.onModifySpD (4-8)
- **isGrounded**: fbe7a6a2* spikes.onEntryHazard (2-4); 183b0acd arenatrap.onFoeTrapPokemon (3-8); d645cfae arenatrap.onFoeMaybeTrapPokemon (3-8)
- **runTrappingImmunity**: 3e88bd22 meanlook.onTryImmunity +3 (2-8)
- **getOverflowedTurnCount**: 31742949 futuremove.onResidual (2-8); edc8f38d* wish.onStart (5-8); f7270ba7* wish.onResidual (5-8)
- **setWeather**: 9940e3c1 drizzle.onStart (3-8); fd280761 drought.onStart (3-8); 02203c3d* sandstream.onStart (3-8); 9a558b0b snowwarning.onStart (4-8)
- **runImmunity**: e7b75a4f wonderguard.onTryHit (3-4)
- **trySpreadMoveHit**: b3e350ef futuremove.onEnd (2-8)

Three to watch:

- **Future Sight** (31742949 `onResidual`): `overflowed_turn()` returns `turn - 1`, as Showdown does, in every generation. `onStart` stores `(turn - 1) + 2`.
- **Gen 2 `residualdmg()`** (data/mods/gen2/conditions.ts:247) is the only module-level helper function in the data files. Hashes 5943faaf (`brn.onAfterMoveSelf`) and a8dfaedc (`brn.onAfterSwitchInSelf`) call it. Both are gen 2 only.
- **White Herb, Air Lock and Cloud Nine** (01de4336, 8035350d, 5ab01e28, af9e065e, 7d63ef35, d390703f, 2bec0f07) call another callback of the same effect, which has its own hash.

### Flags and other data read inside handlers

Move flags differ between generations for `metronome`, `noassist`, `failcopycat`, `failmefirst`, `failencore`, `failinstruct`, `failmimic`, `nosketch`, `nosleeptalk`, `protect`, `mirror`, `contact`, `bypasssub`, `minimize`, `snatch`, `reflectable`, `heal`, `sound`, `bullet`, `powder`, `wind`, `dance`, `mustpressure`, `nonsky`, `allyanim`, `distance` and `noparentalbond`. Ability flags differ for `notrace`, `failroleplay`, `noreceiver`, `noentrain`, `breakable`, `failskillswap` and `cantsuppress`. Both kinds load per generation (dex.rs), so a handler that reads the flag is safe. One that lists move or ability names is not.

## Events the core never fires

Callbacks that gens 1-8 effects define, against `ev::` names in the core files (not `ids.rs`, not `handlers/`). This finds events with no call at all; it does not check that each call sits at every place Showdown has one.

| event | gens | defined by | fired in Showdown by |
|---|---|---|---|
| `AfterMoveSelf` | 1-2 | brn, psn, tox, slp, residualdmg, leechseed, curse, nightmare | gen 1 and 2 `runMove`, gen 1 `useMove` |
| `ChargeMove` | 4-8 | powerherb | two-turn moves' `onTryMove` (their handlers must fire it) |
| `ModifyWeight` | 5-8 | heavymetal, lightmetal, floatstone, autotomize | `getWeight`, pokemon.ts:707 |
| `AfterMega` | 6-7 | whiteherb (`onAnyAfterMega`; ejectpack is gen 8, which has no Megas) | battle-actions.ts:1972 |
| `Swap` | 8 | healingwish, lunardance | `swapPosition`, battle.ts:1637 |

`StallMove`, `AfterSubDamage`, `Flinch`, `Custap` and `Attract` appear only in Rust handlers, which matches Showdown for handler-fired events; each new handler that should fire them must do so itself. `HitProtect` and `TryTerrain` are fired by Showdown, but no gen 1-8 effect listens. The gen 1-2 scripts also fire `TrySecondaryHit`, and gen 1 `TryFieldHit` and `AfterBoost`, which the ported pipeline does not contain.

## Data Showdown reads that does not arrive

| data | gens | generator | core | read by |
|---|---|---|---|---|
| Hidden Power itself | 2-7 | overwritten by the Water entry | wrong move | everything |
| move `num` | 1-8 | yes | loaded | Metronome and other random calls sort by it |
| move `isNonstandard`, `callsMove` | 1-8 | yes | loaded | Metronome, Assist, Copycat and similar |
| move `stallingMove`, `hasCrashDamage` | 2-8 | yes | loaded | handlers (Reckless and others) |
| move `noDamageVariance` | 2 | emitted since 2026-12-24 | - | gen 2 `getDamage` (Flail, Reversal) |
| move `zMove`, `maxMove` | 7, 8 | emitted since 2026-12-24 | - | Z-Moves, Max Moves |
| move `isZ`, `isMax` | 7, 8 | yes | loaded | many handlers |
| move `multihitType` | 6-8 | set at run time by Parental Bond | no field | `modifyDamage` |
| item `onMemory`, `onDrive` | 7-8, 5-8 | emitted since 2026-12-24 | - | Multi-Attack, Techno Blast, Silvally, Genesect |
| item `onPlate`, `fling`, `naturalGift` | 4-8 | yes | loaded | Arceus, Judgment, Fling, Natural Gift |
| item `megaStone`, `isPrimalOrb` | 6-7 | yes | loaded | Mega Evolution, `ignoringItem`, formes |
| item `zMove` | 7 | yes | loaded | Z-Moves |
| item `itemUser`, `zMoveFrom`, `zMoveType` | 7 | emitted since 2026-12-24 | - | `getZMove` |
| species `nfe` | 5-8 | yes | loaded | Eviolite |
| species `otherFormes`, `requiredItem`, `isMega`, `isPrimal`, `forme`, `battleOnly`, `cannotDynamax`, `canGigantamax` | 4-8 | emitted since 2026-12-24 | - | formes, Megas, Dynamax |

Checked and harmless: `realMove`, `spreadModifier`, `alwaysHit`, `basePowerModifier`, `hasSheerForceBoost` (no gen 1-8 move sets any of them), `baseMoveType` (runtime copy of the type), `forcedForme` (validator only).

## Not checked

- Whether each ported branch behaves like Showdown in a battle. "Ported" means the Rust line was read.
- Event call sites one by one, and helpers called through other helpers.
- The gen 1-3 scripts line by line.
