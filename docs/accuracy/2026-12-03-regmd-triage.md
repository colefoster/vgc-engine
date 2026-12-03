# Reg M-D: remaining differences by cause, 2026-12-03

Every game of the three Reg M-D fuzz batches (see [2026-12-03-regmd.md](2026-12-03-regmd.md)) that still
differs from Showdown `4d52ec0f` on the engine at the PR head, grouped by the first differing line. md3 is the
sealed batch; md1 and md2 were the development batches. Most groups are one-offs: uncommon moves, abilities
and items meeting in uniform random teams.

## Reproducing a game

The input logs are on unraid, `/mnt/cache/share/vgc-parity/md/triage/<batch>/diff/<game>.in` (inside the
`vgc-parity` container: `/w/md/triage/...`), with each batch's `results.jsonl` beside them. Showdown at
`4d52ec0f` is built at `/w/md/psgit`; `/w/md/env.sh` sets `PS_DIR` and `PS_DIST` to it.

```sh
# first differing line and the aligned PRNG draws around it
docker exec vgc-parity bash -c '. /w/md/env.sh; cd <engine checkout>; \
  VGC_BIN=<engine>/target/release/vgc node tools/protocol/draw-trace.cjs /w/md/triage/md3/diff/s220056-552.in --around 6'
# full comparison (log, requests, end record) of one or more games
docker exec vgc-parity /w/md/chk.sh <engine>/target/release/vgc /w/md/triage/md3/diff/s220056-552.in
# a whole batch: the inputs are /w/md/runs/md{1,2,3}/*.inputs.jsonl
docker exec vgc-parity bash -c '. /w/md/env.sh; node /w/sim_check.mjs --out /tmp/md3 --vgc-bin <vgc> /w/md/runs/md3/*.inputs.jsonl'
```

`<game>` is `s<seed>-<index>`; `s220056-552` is game 552 of `s220056.inputs.jsonl`.

## Groups

### Color Change order across a spread move's targets (4)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md3/s220042-651` | 4 | text | `\|-start\|p2b: Grafaiai\|typechange\|Rock\|[from] ability: Color Change` | `\|-start\|p2a: Annihilape\|typechange\|Rock\|[from] ability: Color Change` |
| `md3/s220049-658` | 17 | text | `\|-start\|p1b: Kecleon\|typechange\|Normal\|[from] ability: Color Change` | `\|-start\|p2a: Heatran\|typechange\|Normal\|[from] ability: Color Change` |
| `md3/s220056-245` | 3 | text | `\|-start\|p2b: Grafaiai\|typechange\|Dark\|[from] ability: Color Change` | `\|-start\|p2a: Heatran\|typechange\|Dark\|[from] ability: Color Change` |
| `md3/s220056-552` | 1 | text | `\|-start\|p2a: Kecleon\|typechange\|Ground\|[from] ability: Color Change` | `\|-start\|p1a: Kecleon\|typechange\|Ground\|[from] ability: Color Change` |

### Conversion 2's type pick (3)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md3/s220021-973` | 14 | state | `\|-start\|p2a: Porygon-Z\|typechange\|Ghost` | `\|-start\|p2a: Porygon-Z\|typechange\|Rock` |
| `md3/s220042-207` | 15 | text | `\|-start\|p2a: Porygon-Z\|typechange\|Psychic` | `\|-start\|p2a: Porygon-Z\|typechange\|Rock` |
| `md3/s220063-231` | 7 | state | `\|-start\|p1a: Porygon-Z\|typechange\|Steel` | `\|-start\|p1a: Porygon-Z\|typechange\|Rock` |

### Substitute damage (sub breaks in one sim only) (4)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md2/s210000-390` | 5 | text | `\|-activate\|p2a: Dondozo\|move: Substitute\|[damage]` | `\|-end\|p2a: Dondozo\|Substitute` |
| `md2/s210000-739` | 6 | state | `\|-end\|p1a: Heatran\|Substitute` | `\|-activate\|p1a: Heatran\|move: Substitute\|[damage]` |
| `md2/s210007-198` | 13 | state | `\|-end\|p2a: Regigigas\|Substitute` | `\|-activate\|p2a: Regigigas\|move: Substitute\|[damage]` |
| `md2/s210042-572` | 13 | text | `\|-end\|p1a: Dondozo\|Substitute` | `\|-activate\|p1a: Dondozo\|move: Substitute\|[damage]` |

### Lock-On against a semi-invulnerable or untargetable foe (2)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md3/s220021-370` | 15 | text | `\|move\|p1a: Regice\|Lock-On\|\|[still]` | `\|move\|p1a: Regice\|Lock-On\|p2a: Latios\|[miss]` |
| `md3/s220035-541` | 4 | text | `\|move\|p1a: Regirock\|Lock-On\|\|[still]` | `\|move\|p1a: Regirock\|Lock-On\|p2b: Grafaiai\|[miss]` |

### Doodle-copied abilities (Storm Drain, Curious Medicine ...) (3)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md2/s210014-517` | 7 | state | `\|move\|p2a: Grafaiai\|Doodle\|p1b: Latias` | `\|move\|p2b: Emolga\|Pounce\|p1b: Latias` |
| `md2/s210056-164` | 2 | state | `\|-ability\|p2a: Tatsugiri\|Storm Drain\|boost` | `\|-status\|p2a: Tatsugiri\|slp\|[from] move: Sing` |
| `md2/s210056-1440` | 8 | text | `\|-supereffective\|p1a: Vivillon\|1` | `\|-activate\|p1a: Vivillon\|ability: Storm Drain` |

### Mirror Herb (1)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md1/s200000-277` | 3 | text | `\|` | `\|-enditem\|p1b: Greninja\|Mirror Herb` |

### Symbiosis / Pickpocket / Weakness Policy item handoffs (5)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md3/s220007-785` | 6 | text | `\|-item\|p1a: Weavile\|Air Balloon` | `\|-enditem\|p2b: Vivillon\|Air Balloon\|[silent]\|[from] ability: Pickpocket\|[of] p2b: Vivillon` |
| `md3/s220035-780` | 6 | state | `\|-enditem\|p1a: Terrakion\|Weakness Policy` | `\|upkeep` |
| `md3/s220049-761` | 9 | state | `\|-activate\|p1a: Oranguru\|ability: Symbiosis\|Pecha Berry\|[of] p1b: Espeon` | `\|move\|p1a: Oranguru\|Imprison\|p1a: Oranguru` |
| `md2/s210000-716` | 1 | state | `\|-activate\|p1b: Florges\|ability: Symbiosis\|Flame Orb\|[of] p1a: Regice` | `\|move\|p1a: Regice\|Brick Break\|p2a: Grumpig` |
| `md2/s210028-411` | 14 | state | `\|-enditem\|p1b: Lopunny\|White Herb` | `\|-item\|p1b: Lopunny\|White Herb\|[from] move: Switcheroo` |

### Toxic / Flame Orb timing (2)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md3/s220042-890` | 1 | state | `\|-status\|p2b: Flamigo\|brn\|[from] item: Flame Orb` | `\|split\|p1` |
| `md2/s210014-1330` | 5 | state | `\|upkeep` | `\|-status\|p1a: Dedenne\|brn\|[from] item: Flame Orb` |

### Slow Start End timing (2)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md3/s220056-151` | 9 | text | `\|-end\|p2b: Regigigas\|Slow Start\|[silent]` | `\|` |
| `md2/s210014-199` | 10 | text | `\|-end\|p2a: Regigigas\|Slow Start` | `\|faint\|p2a: Regigigas` |

### Protean / Mimicry type changes (2)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md2/s210063-379` | 12 | state | `\|-activate\|p2a: Kecleon\|ability: Mimicry` | `\|cant\|p1a: Tatsugiri\|slp` |
| `md2/s210063-709` | 1 | text | `\|-fieldstart\|move: Grassy Terrain\|[from] ability: Seed Sower\|[of] p1b: Arboliva` | `\|-activate\|p1a: Stunfisk\|ability: Mimicry` |

### Trapping (Thunder Cage / Magma Storm end, trapped requests) (4)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md3/s220007-128` | 2 | text | `\|-end\|p1b: Sceptile\|Thunder Cage\|[partiallytrapped]\|[silent]` | `\|split\|p1` |
| `md3/s220021-1261` | None | state | `\|request\|{"active":[{"moves":[{"move":"Recharge","id":"recharge"}],"trapped":true},{"moves":[{"move":"Dragon D` | `\|request\|{"active":[{"moves":[{"move":"Recharge","id":"recharge"}],"trapped":true},{"moves":[{"move":"Dragon D` |
| `md3/s220035-546` | None | state | `\|request\|{"active":[{"moves":[{"move":"Lunge","id":"lunge","pp":16,"maxpp":16,"target":"normal","disabled":fal` | `\|request\|{"active":[{"moves":[{"move":"Recharge","id":"recharge"}],"trapped":true},{"moves":[{"move":"Wave Cra` |
| `md2/s210000-1480` | 8 | state | `\|-end\|p2b: Regigigas\|Thunder Cage\|[partiallytrapped]\|[silent]` | `\|split\|p2` |

### Status / sleep / paralysis turn (cant vs move) (4)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md3/s220000-1047` | 11 | state | `\|cant\|p1b: Kecleon\|par` | `\|move\|p1b: Kecleon\|Charge Beam\|p2b: Slowking` |
| `md2/s210028-406` | 7 | state | `\|cant\|p2b: Zangoose\|slp` | `\|move\|p2b: Zangoose\|Disable\|\|[still]` |
| `md2/s210056-676` | 17 | state | `\|move\|p2a: Tatsugiri\|Counter\|\|[still]` | `\|cant\|p2a: Tatsugiri\|par` |
| `md1/s200021-18` | 8 | state | `\|cant\|p2a: Registeel\|slp` | `\|move\|p2a: Registeel\|Bulldoze\|\|[still]` |

### Damage roll or modifier (HP differs, same draws or a draw earlier) (21)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md3/s220000-324` | 7 | state | `\|-damage\|p2b: Rhyperior\|25/190` | `\|-damage\|p2b: Rhyperior\|24/190` |
| `md3/s220000-629` | 10 | state | `\|-damage\|p2b: Grafaiai\|3/138` | `\|-damage\|p2b: Grafaiai\|0 fnt` |
| `md3/s220000-1174` | 15 | state | `\|-damage\|p1a: Porygon-Z\|94/171 par` | `\|-damage\|p1a: Porygon-Z\|92/171 par` |
| `md3/s220007-1289` | 7 | text | `\|-damage\|p2b: Regieleki\|58/187` | `\|-damage\|p2b: Regieleki\|57/187` |
| `md3/s220021-1195` | 12 | state | `\|-damage\|p2b: Cobalion\|107/177` | `\|-damage\|p2b: Cobalion\|102/177` |
| `md3/s220028-207` | 7 | state | `\|-damage\|p1b: Greninja\|28/177` | `\|-damage\|p1b: Greninja\|30/177` |
| `md3/s220028-301` | 10 | state | `\|-damage\|p1a: Gliscor\|121/157 tox\|[from] psn` | `\|-damage\|p1a: Gliscor\|148/157 tox\|[from] psn` |
| `md3/s220028-593` | 6 | state | `\|-damage\|p1a: Bastiodon\|80/135` | `\|-damage\|p1a: Bastiodon\|85/135` |
| `md3/s220056-866` | 4 | state | `\|-damage\|p2b: Sceptile\|59/153` | `\|-damage\|p2b: Sceptile\|56/153` |
| `md3/s220056-1142` | 1 | state | `\|-damage\|p2a: Tatsugiri\|100/155` | `\|-damage\|p2a: Tatsugiri\|93/155` |
| `md2/s210000-1112` | 9 | state | `\|-damage\|p1b: Dondozo\|222/234 slp` | `\|-damage\|p1b: Dondozo\|224/234 slp` |
| `md2/s210021-870` | 6 | state | `\|-damage\|p2b: Cobalion\|148/176` | `\|-damage\|p2b: Cobalion\|147/176` |
| `md2/s210028-379` | 9 | state | `\|-damage\|p1a: Terrakion\|167/179` | `\|-damage\|p1a: Terrakion\|168/179` |
| `md2/s210049-805` | 3 | state | `\|-damage\|p2a: Runerigus\|104/147` | `\|-damage\|p2a: Runerigus\|125/147` |
| `md2/s210049-1174` | 24 | state | `\|-damage\|p1b: Terrakion\|144/167` | `\|-damage\|p1b: Terrakion\|147/167` |
| `md2/s210056-365` | 2 | state | `\|-damage\|p2a: Virizion\|5/172` | `\|-damage\|p2a: Virizion\|3/172` |
| `md2/s210056-442` | 7 | state | `\|-damage\|p2b: Registeel\|95/159` | `\|-damage\|p2b: Registeel\|93/159` |
| `md2/s210056-1028` | 10 | state | `\|-damage\|p1a: Seviper\|93/155 par` | `\|-damage\|p1a: Seviper\|96/155 par` |
| `md2/s210063-158` | 29 | state | `\|-damage\|p1b: Registeel\|121/160 slp` | `\|-damage\|p1b: Registeel\|122/160 slp` |
| `md2/s210063-1367` | 6 | state | `\|-damage\|p1a: Mawile\|136/142` | `\|-damage\|p1a: Mawile\|137/142` |
| `md2/s210063-1371` | 25 | state | `\|-damage\|p1a: Regirock\|29/178` | `\|-damage\|p1a: Regirock\|28/178` |

### Move order or target (a different |move| line) (16)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md3/s220000-628` | 6 | state | `\|move\|p2b: Grafaiai\|Taunt\|\|[still]` | `\|move\|p1a: Flygon\|Round\|p2b: Grafaiai` |
| `md3/s220007-1297` | 1 | state | `\|move\|p1b: Espathra\|Hyper Voice\|p2b: Grafaiai` | `\|move\|p1a: Flamigo\|Low Kick\|p2b: Grafaiai` |
| `md3/s220028-1078` | 4 | text | `\|move\|p2a: Thievul\|Agility\|p2a: Thievul` | `\|move\|p2b: Vivillon\|Sleep Talk\|\|[still]` |
| `md3/s220042-125` | 2 | state | `\|move\|p2b: Squawkabilly\|Sky Attack\|\|[still]` | `\|move\|p2b: Squawkabilly\|Sky Attack\|p1b: Latias\|[from] lockedmove` |
| `md3/s220056-147` | 4 | state | `\|move\|p2b: Zangoose\|Thunder\|p1b: Porygon-Z` | `\|move\|p2b: Zangoose\|Thunder\|p1b: Porygon-Z\|[miss]` |
| `md3/s220056-272` | 20 | state | `\|-curestatus\|p1a: Sinistcha\|slp\|[msg]` | `\|move\|p1a: Sinistcha\|Stun Spore\|\|[still]` |
| `md3/s220063-499` | 5 | state | `\|move\|p1b: Cobalion\|Volt Switch\|p2b: Liepard` | `\|move\|p1a: Grafaiai\|Fling\|\|[still]` |
| `md3/s220063-789` | 5 | text | `\|move\|p2a: Registeel\|Metal Burst\|p1: Tatsugiri\|[notarget]` | `\|move\|p2a: Registeel\|Metal Burst\|p1: Regidrago\|[notarget]` |
| `md3/s220063-1310` | 6 | state | `\|move\|p1a: Primarina\|Psychic Noise\|p2b: Tatsugiri` | `\|move\|p1a: Primarina\|Psychic Noise\|p2a: Qwilfish` |
| `md2/s210007-1340` | 14 | text | `\|move\|p2b: Thievul\|Dark Pulse\|p1b: Mimikyu` | `\|move\|p2a: Grafaiai\|Pounce\|p1a: Golisopod` |
| `md2/s210014-363` | 8 | state | `\|move\|p1a: Grafaiai\|Dig\|\|[still]` | `\|move\|p2a: Grafaiai\|Poison Jab\|p1a: Grafaiai` |
| `md2/s210014-975` | 2 | state | `\|move\|p1a: Registeel\|Thunderbolt\|p2a: Lopunny` | `\|move\|p2b: Grafaiai\|Copycat\|p2b: Grafaiai` |
| `md2/s210035-401` | 1 | state | `\|move\|p1a: Grafaiai\|Facade\|p2b: Sceptile` | `\|move\|p2a: Corviknight\|Dual Wingbeat\|p1b: Regieleki` |
| `md2/s210056-425` | 8 | state | `\|-sidestart\|p2: p2\|move: Toxic Spikes` | `\|move\|p2b: Clefable\|Toxic Spikes\|p1b: Salazzle\|[from] ability: Magic Bounce` |
| `md2/s210063-1072` | 3 | state | `\|move\|p1a: Grafaiai\|Cross Poison\|p2a: Greninja` | `\|move\|p2b: Flygon\|Fissure\|p1a: Grafaiai\|[miss]` |
| `md1/s200028-62` | 18 | state | `\|move\|p2b: Liepard\|Copycat\|p2b: Liepard` | `\|move\|p1a: Heatran\|Magma Storm\|p2b: Liepard\|[miss]` |

### Other (16)

| Game | Turn | Kind | Showdown | Engine |
|---|---|---|---|---|
| `md3/s220000-918` | 5 | text | `\|` | `\|-activate\|p1: Regieleki\|move: Gravity` |
| `md3/s220007-71` | 13 | state | `\|` | `\|-status\|p2a: Regigigas\|tox` |
| `md3/s220042-807` | 18 | text | `\|-unboost\|p2a: Regice\|def\|0` | `\|-fail\|p2a: Regice\|unboost\|[from] ability: Clear Body\|[of] p2a: Regice` |
| `md3/s220042-1445` | 8 | state | `\|split\|p2` | `\|-crit\|p2a: Primarina` |
| `md3/s220042-1476` | 3 | state | `\|-end\|p2b: Grumpig\|Substitute` | `\|-crit\|p2b: Grumpig` |
| `md3/s220049-49` | None | state | `\|request\|{"active":[{"moves":[{"move":"Facade","id":"facade","pp":16,"maxpp":20,"target":"normal","disabled":f` | `\|request\|{"active":[{"moves":[{"move":"Facade","id":"facade","pp":16,"maxpp":20,"target":"normal","disabled":f` |
| `md3/s220056-607` | 7 | state | `\|-crit\|p2a: Dondozo` | `\|split\|p2` |
| `md2/s210007-625` | 2 | text | `\|split\|p2` | `\|split\|p1` |
| `md2/s210021-613` | 5 | state | `\|split\|p1` | `\|-crit\|p1a: Hippowdon` |
| `md2/s210021-1182` | 6 | text | `\|-ability\|p1b: Passimian\|Defiant\|boost` | `\|` |
| `md2/s210021-1417` | 1 | state | `\|-resisted\|p2b: Vivillon\|2` | `\|split\|p2` |
| `md2/s210042-30` | 8 | text | `\|faint\|p1a: Altaria` | `\|-ability\|p1a: Altaria\|Download\|boost` |
| `md2/s210056-802` | 8 | text | `\|` | `\|-end\|p1a: Kecleon\|Attract\|[silent]` |
| `md2/s210056-1417` | 7 | text | `\|-supereffective\|p2a: Cobalion\|1` | `\|-hint\|Psychic Terrain doesn't affect airborne Pokémon.` |
| `md2/s210063-525` | 18 | text | `\|faint\|p1b: Alcremie` | `\|faint\|p1a: Rhyperior` |
| `md2/s210063-547` | 8 | text | `\|-unboost\|p1b: Regigigas\|spe\|1` | `\|-ability\|p2a: Goodra\|Gooey` |

