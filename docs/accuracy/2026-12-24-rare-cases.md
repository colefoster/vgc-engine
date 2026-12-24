# Rare cases, 2026-12-24

The differences from Showdown that random games still turned up after 0.9.0, most of them in standard gen 9 and in
Champions games built around one kind of mechanic. Showdown is `fffbaec2`, as in 0.9.0.

## Results

Games identical to Showdown line by line. An unseen batch is one nobody had looked at before that score.

| Unseen batch | Games | 0.9.0 | Now |
|---|---:|---:|---:|
| Random Reg M-D | 15,000 | 99.86% (another batch) | 14,992 (99.95%) |
| Random Reg I, standard gen 9 | 4,000 | 72.6% (another batch) | 3,990 (99.75%) |

Fourteen more kinds, 2,000 unseen games each, on a build about 20 fixes earlier. All but the first three are
Champions or standard custom games that lean on one mechanic, where rare cases come up far more often.

| Kind | Identical |
|---|---:|
| Reg M-B | 2,000 |
| Champions BSS (singles) | 2,000 |
| Standard gen 9 OU doubles | 1,998 |
| Long games | 1,996 |
| Substitutes | 2,000 |
| Dancer | 1,999 |
| Weather and terrain | 1,998 |
| Equal Speeds | 1,997 |
| Trick Room with equal Speeds | 1,997 |
| Items | 1,996 |
| Pivoting moves | 1,996 |
| Locked and copied moves | 1,994 |
| Abilities | 1,987 |
| Any move and ability, legal or not | 1,973 and 1,972 |

Same-seed results change, in the default build too.

## What changed

About 190 commits, one mechanic each, with Showdown's handler named in the message. The larger groups:

- **Berries and items:** Jaboca, Rowap, Enigma, Kee, Maranga, Micle and Custap Berry, Ripen, Eject Pack (the player
  chooses, at the end of the move), Blunder Policy, the Speed-halving Power items, Macho Brace, Utility Umbrella,
  Protective Pads.
- **Abilities:** Neutralizing Gas's start and end, Trace that waits for a target, Emergency Exit's second request,
  Protosynthesis and Quark Drive in Speed order, Shields Down, Mimicry, Cloud Nine and Air Lock leaving, Ability
  Shield's messages, Battery and Flare Boost on a physical Tera Blast, Aura Guard against a punch with Punching Glove.
- **Moves:** Fire, Grass and Water Pledge combinations, Power Shift, Future Sight and Doom Desire (Sturdy, Moxie,
  Ruin abilities, Stellar), Brine, Retaliate, Fusion Bolt and Fusion Flare, Metal Burst and Counter with a fainted
  target, Instruct and Dancer copies, called moves.
- **PRNG draws and order:** Speed ties of single events, Updates, Quash, Trick Room and spread moves.

All 685 standard gen 9 moves now match in `ps-moves.js`; Matcha Gotcha was the last.

`tools/protocol/ps-suite/extra.jsonl` has 356 new scenarios. Each differed before its fix and matches now.

## The check

`ps-fuzz.cjs` has new options for games that stay on one mechanic: `FUZZ_MOVES`, `FUZZ_ABILITIES`, `FUZZ_TIE`,
`FUZZ_SWITCH`, `FUZZ_STATUS` and `FUZZ_ANY` (its header describes them).

## What is left

Known differences:

- **Order of log lines:** Syrup Bomb's and Attract's end when several end together, Eject Button before Berserk on one
  holder, Rest under Leaf Guard, Receiver when both sides' last Pokémon go down, `|-fieldend|` of Magic Room by a user
  that left, Illusion's `|replace|` on a Zoroark dragged out after Endure.
- **Effects:** Normal Gem boosts a Future Sight that lands the same turn, Payback and Lash Out on Parental Bond's second
  hit, Stone Axe and Ceaseless Edge with Parental Bond, Pressure on the second Pledge, Neutralizing Gas ending while an
  Intimidate holder is at 0 HP, Mimicry on a Transformed Ditto, Own Tempo after Baton Pass onto Sticky Web,
  Yawn ending under Electric Terrain set the same turn, Wandering Spirit taking Download from a mon that goes down,
  Receiver before Destiny Bond.
- **PRNG draws:** Instruct on Chilly Reception with equal Speeds, some of Instruct's random targets.
- **Ties:** one long game that Showdown calls a tie runs on.
- About 25 more games, nearly all with any move and ability allowed, are not traced.
