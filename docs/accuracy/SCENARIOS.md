# Scenarios: every legal move and ability

Written by `node tools/allgens/allgens.js scenarios report`. Do not edit by hand.

A scenario is a short random battle recorded from Showdown, kept because Showdown was seen to run the move or ability in it. `tools/allgens/lib/mine.js` finds them, `tools/allgens/lib/gate.js` runs them. Rows of the same game type on the same mod share a set.

- **Proven:** the move worked and its own code had an effect, or the ability's code did.
- **Worked only:** the move worked, but none of its own code had an effect that could be seen.
- **No effect seen:** the move was only seen to fail, or the ability was on an active Pokemon and nothing came of it. These never count as passing.
- **Listed:** the same, but `tools/allgens/listed.json` has the name for this row, with the proof from Showdown's code that it has no effect to show there. These count when the game matches: the ability was on an active Pokemon, or the move was used.
- **Handlers:** extra scenarios for effect handlers of moves, abilities and items that none of the others showed, and for lines of Showdown that no batch ran (`blind/`). A row does not need them to pass; those never shown are listed below.

| Row | Moves and abilities | Pass | Proven | Worked only | No effect seen | Listed | None | Handler scenarios passing | Handlers never shown | Set |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| Gen 1 singles | 164 | 164 | 164 | 0 | 0 | 0 | 0 | 14/14 | 13 | `gen1` |
| Gen 2 singles | 250 | 250 | 250 | 0 | 0 | 0 | 0 | 93/93 | 17 | `gen2` |
| Gen 3 singles | 429 | 0 | 423 | 0 | 0 | 6 | 0 | 0/158 | 0 | `gen3` |
| Gen 4 singles | 589 | 0 | 579 | 0 | 0 | 10 | 0 | 0/270 | 0 | `gen4` |
| Gen 5 singles | 722 | 0 | 710 | 0 | 0 | 12 | 0 | 0/349 | 0 | `gen5` |
| Gen 6 singles | 808 | 0 | 795 | 0 | 0 | 13 | 0 | 0/418 | 0 | `gen6` |
| Gen 7 singles | 941 | 0 | 932 | 0 | 0 | 9 | 0 | 0/489 | 0 | `gen7` |
| Gen 8 singles | 938 | 0 | 928 | 0 | 0 | 10 | 0 | 0/390 | 0 | `gen8` |
| Gen 9 singles | 957 | 0 | 938 | 0 | 0 | 19 | 0 | 0/426 | 0 | `gen9` |
| Gen 3 doubles | 429 | 0 | 426 | 0 | 0 | 3 | 0 | 0/144 | 57 | `gen3-doubles` |
| Gen 4 doubles | 589 | 0 | 585 | 0 | 0 | 4 | 0 | 0/249 | 69 | `gen4-doubles` |
| Gen 5 doubles | 722 | 0 | 719 | 0 | 0 | 3 | 0 | 0/301 | 72 | `gen5-doubles` |
| Gen 6 doubles | 808 | 0 | 805 | 0 | 0 | 3 | 0 | 0/381 | 71 | `gen6-doubles` |
| Gen 7 doubles | 941 | 0 | 938 | 0 | 0 | 3 | 0 | 0/477 | 73 | `gen7-doubles` |
| Gen 8 doubles | 938 | 0 | 934 | 0 | 0 | 4 | 0 | 0/359 | 73 | `gen8-doubles` |
| Gen 9 doubles | 957 | 0 | 955 | 0 | 0 | 2 | 0 | 0/384 | 81 | `gen9-doubles` |
| Champions Reg M-B VGC | 695 | 0 | 695 | 0 | 0 | 0 | 0 | 0/278 | 53 | `champions-regmb` |
| Champions Reg M-C VGC | 725 | 0 | 725 | 0 | 0 | 0 | 0 | 0/329 | 61 | `champions-doubles` |
| Champions Reg M-D VGC | 748 | 0 | 748 | 0 | 0 | 0 | 0 | 0/329 | 61 | `champions-doubles` |
| Champions Reg M-C BSS | 725 | 0 | 710 | 0 | 0 | 0 | 15 | 0/356 | 0 | `champions` |
| Champions Reg M-D BSS | 748 | 0 | 731 | 0 | 0 | 0 | 17 | 0/356 | 0 | `champions` |
| Champions OU | 724 | 0 | 707 | 0 | 0 | 0 | 17 | 0/356 | 0 | `champions` |
| Champions UU | 664 | 0 | 650 | 0 | 0 | 0 | 14 | 0/356 | 0 | `champions` |
| Champions Draft | 739 | 0 | 722 | 0 | 0 | 0 | 17 | 0/356 | 0 | `champions` |
| Champions National Dex | 1102 | 0 | 1077 | 0 | 0 | 21 | 4 | 0/675 | 177 | `champions-natdex` |
| Champions NatDex Draft | 1137 | 0 | 1118 | 0 | 0 | 14 | 5 | 0/675 | 177 | `champions-natdex` |
| Champions Doubles OU | 736 | 0 | 736 | 0 | 0 | 0 | 0 | 0/329 | 61 | `champions-doubles` |
| Champions 4v4 Doubles Draft | 748 | 0 | 748 | 0 | 0 | 0 | 0 | 0/329 | 61 | `champions-doubles` |
| Champions 4v4 Doubles UU | 668 | 0 | 668 | 0 | 0 | 0 | 0 | 0/278 | 53 | `champions-regmb` |
| Gen 1 clause mods | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0/0 | 0 | `clauses` |
| Gen 2 clause mods | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0/0 | 0 | `clauses` |
| Gen 3 clause mods | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0/0 | 0 | `clauses` |
| Gen 4 clause mods | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0/0 | 0 | `clauses` |
| Gen 4 clause mods | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0/0 | 0 | `clauses` |
| Gen 5 clause mods | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0/0 | 0 | `clauses` |
| Gen 6 clause mods | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0/0 | 0 | `clauses` |
| Gen 7 clause mods | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0/0 | 0 | `clauses` |
| Gen 8 clause mods | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0/0 | 0 | `clauses` |
| Gen 9 clause mods | 1 | 1 | 1 | 0 | 0 | 0 | 0 | 0/0 | 0 | `clauses` |
| Champions Draft clause mods | 1 | 1 | 1 | 0 | 0 | 0 | 0 | 0/0 | 0 | `clauses` |

## By row

### Gen 1 singles

- Handlers never shown in `gen1` (13): bide.beforeMoveCallback, bide.condition.onDisableMove, dig.onPrepareHit, fly.onPrepareHit, haze.onHitField, razorwind.onPrepareHit, skullbash.onPrepareHit, skyattack.onPrepareHit, solarbeam.onPrepareHit, splash.onTry, thunder.onModifyMove, toxic.condition.onSourceAccuracy, toxic.condition.onSourceInvulnerability

### Gen 2 singles

- Handlers never shown in `gen2` (17): item:berry.onTryEatItem, item:goldberry.onTryEatItem, item:mail.onTakeItem, batonpass.self.onHit, beatup.condition.onFoeModifySpD, beatup.condition.onModifySpA, foresight.condition.onModifyBoost, foresight.condition.onNegateImmunity, furycutter.onHit, hiddenpower.onModifyType, rapidspin.onAfterSubDamage, rapidspin.self.onHit, rollout.condition.onResidual, rollout.onAfterMove, splash.onTry, toxic.condition.onSourceAccuracy, toxic.condition.onSourceInvulnerability

### Gen 3 singles

- Not run on an engine since the scenarios were recorded.
- Listed (6): followme, helpinghand, runaway, illuminate, stench, lightningrod

### Gen 4 singles

- Not run on an engine since the scenarios were recorded.
- Listed (10): followme, helpinghand, runaway, plus, minus, illuminate, stormdrain, stench, lightningrod, honeygather

### Gen 5 singles

- Not run on an engine since the scenarios were recorded.
- Listed (12): followme, ragepowder, helpinghand, afteryou, friendguard, plus, healer, runaway, telepathy, minus, illuminate, honeygather

### Gen 6 singles

- Not run on an engine since the scenarios were recorded.
- Listed (13): holdhands, followme, helpinghand, ragepowder, afteryou, aromaticmist, runaway, illuminate, friendguard, telepathy, healer, honeygather, symbiosis

### Gen 7 singles

- Not run on an engine since the scenarios were recorded.
- Listed (9): telepathy, friendguard, runaway, powerofalchemy, healer, illuminate, honeygather, symbiosis, receiver

### Gen 8 singles

- Not run on an engine since the scenarios were recorded.
- Listed (10): runaway, friendguard, healer, illuminate, curiousmedicine, telepathy, honeygather, symbiosis, receiver, ballfetch

### Gen 9 singles

- Not run on an engine since the scenarios were recorded.
- Listed (19): helpinghand, dragoncheer, afteryou, followme, ragepowder, coaching, aromaticmist, friendguard, runaway, powerofalchemy, healer, curiousmedicine, honeygather, telepathy, symbiosis, receiver, costar, commander, hospitality

### Gen 3 doubles

- Not run on an engine since the scenarios were recorded.
- Listed (3): runaway, illuminate, stench
- Handlers never shown in `gen3-doubles` (57): damp.onAnyDamage, immunity.onUpdate, magmaarmor.onUpdate, oblivious.onTryHit, oblivious.onUpdate, vitalspirit.onUpdate, waterveil.onUpdate, item:aguavberry.onTryEatItem, item:belueberry.onEat, item:blukberry.onEat, item:cornnberry.onEat, item:durinberry.onEat, item:figyberry.onTryEatItem, item:grepaberry.onEat, item:hondewberry.onEat, item:iapapaberry.onTryEatItem, item:kelpsyberry.onEat, item:magoberry.onTryEatItem, item:magostberry.onEat, item:mail.onTakeItem, item:mentalherb.fling.effect, item:nanabberry.onEat, item:nomelberry.onEat, item:oranberry.onTryEatItem, item:pamtreberry.onEat, item:pinapberry.onEat, item:pomegberry.onEat, item:qualotberry.onEat, item:rabutaberry.onEat, item:razzberry.onEat, item:sitrusberry.onTryEatItem, item:spelonberry.onEat, item:tamatoberry.onEat, item:watmelberry.onEat, item:wepearberry.onEat, item:whiteherb.fling.effect, item:whiteherb.onAnyAfterMega, item:whiteherb.onResidual, item:wikiberry.onTryEatItem, batonpass.self.onHit, foresight.onTryHit, furycutter.onHit, helpinghand.condition.onRestart, hiddenpower.onModifyType, iceball.condition.onResidual, iceball.onAfterMove, odorsleuth.onTryHit, rapidspin.onAfterHit, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, secretpower.onModifyMove, splash.onTry, torment.condition.onEnd, toxic.condition.onSourceAccuracy, toxic.condition.onSourceInvulnerability, weatherball.onModifyType

### Gen 4 doubles

- Not run on an engine since the scenarios were recorded.
- Listed (4): runaway, illuminate, stench, honeygather
- Handlers never shown in `gen4-doubles` (69): angerpoint.onAfterSubDamage, damp.onAnyDamage, icebody.onImmunity, immunity.onUpdate, insomnia.onTryAddVolatile, insomnia.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, magicguard.onSetStatus, magmaarmor.onUpdate, multitype.onSetAbility, oblivious.onUpdate, owntempo.onUpdate, slowstart.onModifySpA, vitalspirit.onSetStatus, vitalspirit.onUpdate, waterveil.onUpdate, item:aguavberry.onTryEatItem, item:dracoplate.onTakeItem, item:dreadplate.onTakeItem, item:earthplate.onTakeItem, item:enigmaberry.onTryEatItem, item:figyberry.onTryEatItem, item:griseousorb.onSetAbility, item:iapapaberry.onTryEatItem, item:icicleplate.onTakeItem, item:ironplate.onTakeItem, item:kasibberry.onSourceModifyDamage, item:kebiaberry.onSourceModifyDamage, item:leppaberry.onUpdate, item:magoberry.onTryEatItem, item:meadowplate.onTakeItem, item:mentalherb.fling.effect, item:micleberry.condition.onSourceAccuracy, item:mindplate.onTakeItem, item:oranberry.onTryEatItem, item:sitrusberry.onTryEatItem, item:splashplate.onTakeItem, item:spookyplate.onTakeItem, item:stoneplate.onTakeItem, item:whiteherb.fling.effect, item:whiteherb.onAnyAfterMega, item:whiteherb.onResidual, item:wikiberry.onTryEatItem, item:zapplate.onTakeItem, batonpass.self.onHit, chatter.onModifyMove, foresight.onTryHit, gastroacid.condition.onCopy, gravity.condition.onModifyMove, healblock.condition.onModifyMove, helpinghand.condition.onRestart, iceball.condition.onResidual, iceball.onAfterMove, lunardance.condition.onStart, magnetrise.condition.onImmunity, magnetrise.onTry, minimize.condition.onSourceModifyDamage, odorsleuth.onTryHit, powertrick.condition.onCopy, rapidspin.onAfterHit, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, secretpower.onModifyMove, splash.onTry, torment.condition.onEnd, toxic.condition.onSourceAccuracy, toxic.condition.onSourceInvulnerability

### Gen 5 doubles

- Not run on an engine since the scenarios were recorded.
- Listed (3): runaway, illuminate, honeygather
- Code that mentions allies or a spread move, never seen touching one (2): defiant, pressure
- Handlers never shown in `gen5-doubles` (72): damp.onAnyDamage, illusion.onBeforeSwitchIn, illusion.onFaint, immunity.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, limber.onUpdate, magmaarmor.onUpdate, naturalcure.onCheckShow, normalize.onModifyMove, oblivious.onUpdate, owntempo.onUpdate, slowstart.onModifySpA, snowcloak.onImmunity, vitalspirit.onUpdate, waterveil.onUpdate, item:aguavberry.onTryEatItem, item:choicescarf.onStart, item:choicespecs.onStart, item:enigmaberry.onTryEatItem, item:figyberry.onTryEatItem, item:iapapaberry.onTryEatItem, item:leppaberry.onUpdate, item:mentalherb.fling.effect, item:oranberry.onTryEatItem, item:sitrusberry.onTryEatItem, item:whiteherb.onAnyAfterMega, item:whiteherb.onResidual, item:wikiberry.onTryEatItem, allyswitch.condition.onRestart, allyswitch.condition.onStart, batonpass.self.onHit, bounce.condition.onSourceBasePower, chatter.onModifyMove, firepledge.condition.onResidual, firepledge.condition.onSideEnd, firepledge.condition.onSideStart, firepledge.onPrepareHit, foresight.onTryHit, fusionbolt.onBasePower, fusionflare.onBasePower, gastroacid.condition.onCopy, grasspledge.condition.onSideEnd, grasspledge.onModifyMove, gravity.condition.onModifyMove, healblock.condition.onModifyMove, helpinghand.condition.onRestart, iceball.condition.onResidual, iceball.onAfterMove, magnetrise.condition.onImmunity, magnetrise.onTry, miracleeye.condition.onNegateImmunity, odorsleuth.onTryHit, powertrick.condition.onCopy, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, round.onTry, secretpower.onModifyMove, skydrop.condition.onAnyBasePower, skydrop.condition.onAnyDragOut, skydrop.condition.onRedirectTarget, smackdown.condition.onRestart, splash.onTry, telekinesis.condition.onImmunity, telekinesis.condition.onUpdate, telekinesis.onTry, toxic.condition.onSourceAccuracy, toxic.condition.onSourceInvulnerability, waterpledge.condition.onModifyMove, waterpledge.condition.onSideEnd, wonderroom.condition.onModifyMove

### Gen 6 doubles

- Not run on an engine since the scenarios were recorded.
- Listed (3): runaway, illuminate, honeygather
- Code that mentions allies or a spread move, never seen touching one (3): competitive, defiant, pressure
- Handlers never shown in `gen6-doubles` (71): damp.onAnyDamage, illusion.onBeforeSwitchIn, illusion.onFaint, insomnia.onTryAddVolatile, insomnia.onUpdate, klutz.onStart, limber.onUpdate, magmaarmor.onUpdate, naturalcure.onCheckShow, normalize.onModifyMove, oblivious.onImmunity, slowstart.onModifySpA, vitalspirit.onUpdate, waterveil.onUpdate, item:aguavberry.onTryEatItem, item:choicescarf.onStart, item:choicespecs.onStart, item:enigmaberry.onTryEatItem, item:figyberry.onTryEatItem, item:habanberry.onSourceModifyDamage, item:iapapaberry.onTryEatItem, item:leppaberry.onUpdate, item:magoberry.onTryEatItem, item:mentalherb.fling.effect, item:oranberry.onTryEatItem, item:whiteherb.fling.effect, item:whiteherb.onResidual, item:wikiberry.onTryEatItem, allyswitch.condition.onRestart, allyswitch.condition.onStart, batonpass.self.onHit, encore.condition.onResidual, firepledge.condition.onSideEnd, firepledge.onModifyMove, foresight.onTryHit, fusionbolt.onBasePower, fusionflare.onBasePower, gastroacid.condition.onCopy, grasspledge.condition.onModifySpe, grasspledge.condition.onSideEnd, grasspledge.condition.onSideStart, grasspledge.onPrepareHit, gravity.condition.onModifyMove, happyhour.onTryHit, helpinghand.condition.onRestart, iceball.condition.onResidual, iceball.onAfterMove, kingsshield.condition.onHit, magnetrise.condition.onImmunity, miracleeye.condition.onNegateImmunity, miracleeye.onTryHit, odorsleuth.onTryHit, powertrick.condition.onCopy, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, round.onTry, secretpower.onModifyMove, skydrop.condition.onAnyBasePower, skydrop.condition.onAnyDragOut, skydrop.condition.onRedirectTarget, smackdown.condition.onRestart, spikyshield.condition.onHit, splash.onTry, telekinesis.condition.onImmunity, telekinesis.condition.onUpdate, telekinesis.onTry, waterpledge.condition.onModifyMove, waterpledge.condition.onSideEnd, waterpledge.onPrepareHit, wonderroom.condition.onModifyMove

### Gen 7 doubles

- Not run on an engine since the scenarios were recorded.
- Listed (3): runaway, illuminate, honeygather
- Code that mentions allies or a spread move, never seen touching one (2): competitive, defiant
- Handlers never shown in `gen7-doubles` (73): damp.onAnyDamage, flowerveil.onAllyTryAddVolatile, illusion.onBeforeSwitchIn, illusion.onFaint, immunity.onUpdate, insomnia.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, limber.onUpdate, magmaarmor.onUpdate, naturalcure.onCheckShow, oblivious.onUpdate, owntempo.onUpdate, snowcloak.onImmunity, vitalspirit.onUpdate, waterveil.onUpdate, item:aguavberry.onTryEatItem, item:choiceband.onStart, item:choicespecs.onStart, item:enigmaberry.onTryEatItem, item:figyberry.onTryEatItem, item:kebiaberry.onSourceModifyDamage, item:leppaberry.onUpdate, item:magoberry.onTryEatItem, item:mentalherb.fling.effect, item:oranberry.onTryEatItem, item:sitrusberry.onTryEatItem, item:whiteherb.onAnyAfterMega, allyswitch.condition.onRestart, allyswitch.condition.onStart, banefulbunker.condition.onHit, batonpass.self.onHit, firepledge.condition.onResidual, firepledge.condition.onSideEnd, firepledge.condition.onSideStart, firepledge.onModifyMove, firepledge.onPrepareHit, foresight.onTryHit, gastroacid.condition.onCopy, grasspledge.condition.onSideEnd, grasspledge.onPrepareHit, gravity.condition.onModifyMove, happyhour.onTryHit, helpinghand.condition.onRestart, iceball.condition.onResidual, iceball.onAfterMove, kingsshield.condition.onHit, magnetrise.condition.onImmunity, odorsleuth.onTryHit, pollenpuff.onTryMove, powertrick.condition.onCopy, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, round.onTry, skydrop.condition.onAnyBasePower, skydrop.condition.onAnyDragOut, skydrop.condition.onRedirectTarget, smackdown.condition.onRestart, spikyshield.condition.onHit, splash.onTry, splinteredstormshards.onAfterSubDamage, spotlight.onTryHit, telekinesis.condition.onImmunity, telekinesis.condition.onUpdate, telekinesis.onTry, throatchop.condition.onModifyMove, torment.condition.onEnd, waterpledge.condition.onModifyMove, waterpledge.condition.onSideEnd, waterpledge.condition.onSideStart, waterpledge.onModifyMove, wonderroom.condition.onModifyMove

### Gen 8 doubles

- Not run on an engine since the scenarios were recorded.
- Listed (4): runaway, illuminate, honeygather, ballfetch
- Code that mentions allies or a spread move, never seen touching one (3): competitive, defiant, pressure
- Handlers never shown in `gen8-doubles` (73): damp.onAnyDamage, flowerveil.onAllyTryAddVolatile, gorillatactics.onBeforeMove, icebody.onImmunity, illusion.onBeforeSwitchIn, illusion.onFaint, immunity.onUpdate, insomnia.onTryAddVolatile, insomnia.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, limber.onUpdate, naturalcure.onCheckShow, oblivious.onImmunity, oblivious.onUpdate, soundproof.onAllyTryHitSide, vitalspirit.onUpdate, waterbubble.onUpdate, waterveil.onUpdate, item:aguavberry.onTryEatItem, item:choiceband.onStart, item:deepseascale.onModifySpD, item:deepseatooth.onModifySpA, item:ejectpack.onAnyAfterMega, item:ejectpack.onEnd, item:ejectpack.onResidual, item:enigmaberry.onTryEatItem, item:figyberry.onTryEatItem, item:iapapaberry.onTryEatItem, item:leppaberry.onUpdate, item:magoberry.onTryEatItem, item:mentalherb.fling.effect, item:oranberry.onTryEatItem, item:sitrusberry.onTryEatItem, item:utilityumbrella.onStart, item:whiteherb.onAnyAfterMega, item:wikiberry.onTryEatItem, allyswitch.condition.onRestart, allyswitch.condition.onStart, banefulbunker.condition.onHit, batonpass.self.onHit, encore.condition.onResidual, firepledge.condition.onResidual, firepledge.condition.onSideEnd, firepledge.onPrepareHit, fusionbolt.onBasePower, fusionflare.onBasePower, gastroacid.condition.onCopy, gmaxsnooze.onAfterSubDamage, grasspledge.onModifyMove, gravity.condition.onModifyMove, happyhour.onTryHit, helpinghand.condition.onRestart, kingsshield.condition.onHit, magnetrise.condition.onImmunity, magnetrise.onTry, obstruct.condition.onHit, pollenpuff.onTryMove, powertrick.condition.onCopy, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, round.onTry, shellsidearm.onPrepareHit, smackdown.condition.onRestart, spikyshield.condition.onHit, splash.onTry, steelroller.onAfterSubDamage, throatchop.condition.onModifyMove, waterpledge.condition.onModifyMove, waterpledge.condition.onSideEnd, waterpledge.condition.onSideStart, waterpledge.onPrepareHit

### Gen 9 doubles

- Not run on an engine since the scenarios were recorded.
- Listed (2): runaway, honeygather
- Code that mentions allies or a spread move, never seen touching one (3): competitive, defiant, pressure
- Handlers never shown in `gen9-doubles` (81): battlebond.onModifyMove, commander.onStart, flowerveil.onAllyTryAddVolatile, icebody.onImmunity, illusion.onBeforeSwitchIn, illusion.onFaint, insomnia.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, limber.onUpdate, magmaarmor.onUpdate, naturalcure.onCheckShow, opportunist.onAnyAfterMega, opportunist.onEnd, owntempo.onUpdate, sapsipper.onAllyTryHitSide, snowcloak.onImmunity, soundproof.onAllyTryHitSide, thermalexchange.onUpdate, vitalspirit.onUpdate, waterbubble.onUpdate, waterveil.onUpdate, item:aguavberry.onTryEatItem, item:choiceband.onStart, item:choicescarf.onStart, item:destinyknot.onAttract, item:ejectpack.onAnyAfterMega, item:ejectpack.onEnd, item:ejectpack.onResidual, item:enigmaberry.onTryEatItem, item:habanberry.onSourceModifyDamage, item:iapapaberry.onTryEatItem, item:leppaberry.onUpdate, item:magoberry.onTryEatItem, item:mirrorherb.onAnyAfterMega, item:mirrorherb.onEnd, item:mistyseed.onStart, item:oranberry.onTryEatItem, item:utilityumbrella.onStart, item:whiteherb.onAnyAfterMega, banefulbunker.condition.onHit, batonpass.self.onHit, burningbulwark.condition.onHit, firepledge.condition.onResidual, firepledge.condition.onSideEnd, firepledge.condition.onSideStart, firepledge.onModifyMove, fly.condition.onSourceModifyDamage, fusionbolt.onBasePower, fusionflare.onBasePower, gastroacid.condition.onCopy, grassknot.onTryHit, grasspledge.condition.onSideEnd, gravity.condition.onModifyMove, happyhour.onTryHit, heatcrash.onTryHit, heavyslam.onTryHit, helpinghand.condition.onRestart, icespinner.onAfterSubDamage, ivycudgel.onPrepareHit, lowkick.onTryHit, magnetrise.condition.onImmunity, orderup.onAfterMoveSecondarySelf, pollenpuff.onTryMove, powertrick.condition.onCopy, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, round.onTry, saltcure.condition.onEnd, shedtail.self.onHit, shellsidearm.onPrepareHit, silktrap.condition.onHit, smackdown.condition.onRestart, spikyshield.condition.onHit, splash.onTry, steelroller.onAfterSubDamage, terablast.onPrepareHit, throatchop.condition.onModifyMove, waterpledge.condition.onModifyMove, waterpledge.condition.onSideEnd

### Champions Reg M-B VGC

- Not run on an engine since the scenarios were recorded.
- Code that mentions allies or a spread move, never seen touching one (3): competitive, defiant, pressure
- Handlers never shown in `champions-regmb` (53): damp.onAnyDamage, flowerveil.onAllyTryAddVolatile, icebody.onImmunity, illusion.onBeforeSwitchIn, illusion.onFaint, immunity.onUpdate, insomnia.onUpdate, klutz.onStart, magmaarmor.onUpdate, oblivious.onUpdate, opportunist.onAnyAfterMega, opportunist.onAnyAfterTerastallization, opportunist.onAnySwitchIn, opportunist.onEnd, owntempo.onUpdate, parentalbond.onSourceModifySecondaries, ripen.onChangeBoost, sapsipper.onAllyTryHitSide, snowcloak.onImmunity, vitalspirit.onSetStatus, vitalspirit.onUpdate, waterbubble.onUpdate, item:habanberry.onSourceModifyDamage, item:leppaberry.onUpdate, item:mentalherb.fling.effect, item:oranberry.onTryEatItem, item:whiteherb.fling.effect, banefulbunker.condition.onHit, batonpass.self.onHit, bounce.condition.onSourceBasePower, fly.condition.onSourceModifyDamage, gastroacid.condition.onCopy, grassknot.onTryHit, gravity.condition.onModifyMove, heatcrash.onTryHit, heavyslam.onTryHit, icespinner.onAfterSubDamage, kingsshield.condition.onHit, lowkick.onTryHit, magnetrise.condition.onImmunity, mortalspin.onAfterSubDamage, pollenpuff.onTryMove, powertrick.condition.onCopy, rapidspin.onAfterSubDamage, round.onTry, saltcure.condition.onEnd, shedtail.self.onHit, shellsidearm.onPrepareHit, smackdown.condition.onRestart, spikyshield.condition.onHit, steelroller.onAfterSubDamage, stoneaxe.onAfterSubDamage, throatchop.condition.onModifyMove

### Champions Reg M-C VGC

- Not run on an engine since the scenarios were recorded.
- Code that mentions allies or a spread move, never seen touching one (2): competitive, defiant
- Handlers never shown in `champions-doubles` (61): battlebond.onModifyMove, commander.onStart, damp.onAnyDamage, flashfire.condition.onEnd, flowerveil.onAllyTryAddVolatile, icebody.onImmunity, illusion.onBeforeSwitchIn, illusion.onFaint, insomnia.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, limber.onUpdate, magmaarmor.onUpdate, oblivious.onUpdate, opportunist.onAnyAfterTerastallization, opportunist.onEnd, owntempo.onUpdate, parentalbond.onSourceModifySecondaries, ripen.onChangeBoost, sapsipper.onAllyTryHitSide, snowcloak.onImmunity, soundproof.onAllyTryHitSide, thermalexchange.onUpdate, vitalspirit.onUpdate, waterbubble.onUpdate, waterveil.onUpdate, item:choiceband.onStart, item:choicescarf.onStart, item:choicespecs.onStart, item:mentalherb.fling.effect, item:mirrorherb.onAnyAfterTerastallization, item:mirrorherb.onEnd, item:shedshell.onMaybeTrapPokemon, item:sitrusberry.onTryEatItem, item:whiteherb.onAnyAfterMega, banefulbunker.condition.onHit, batonpass.self.onHit, bounce.condition.onSourceBasePower, charge.condition.onMoveAborted, fakeout.onTry, fly.condition.onSourceModifyDamage, gastroacid.condition.onCopy, grassknot.onTryHit, gravity.condition.onModifyMove, heatcrash.onTryHit, heavyslam.onTryHit, helpinghand.condition.onRestart, kingsshield.condition.onHit, lowkick.onTryHit, magnetrise.condition.onImmunity, mortalspin.onAfterSubDamage, pollenpuff.onTryMove, powertrick.condition.onCopy, rapidspin.onAfterSubDamage, round.onTry, saltcure.condition.onEnd, shedtail.self.onHit, shellsidearm.onPrepareHit, spikyshield.condition.onHit, steelroller.onAfterSubDamage, throatchop.condition.onModifyMove

### Champions Reg M-D VGC

- Not run on an engine since the scenarios were recorded.
- Code that mentions allies or a spread move, never seen touching one (2): competitive, defiant

### Champions Reg M-C BSS

- Not run on an engine since the scenarios were recorded.
- No scenario (15): helpinghand, dragoncheer, afteryou, followme, coaching, ragepowder, aromaticmist, curiousmedicine, telepathy, healer, friendguard, flowerveil, symbiosis, receiver, hospitality

### Champions Reg M-D BSS

- Not run on an engine since the scenarios were recorded.
- No scenario (17): helpinghand, dragoncheer, afteryou, followme, coaching, ragepowder, aromaticmist, curiousmedicine, telepathy, healer, friendguard, flowerveil, symbiosis, receiver, costar, commander, hospitality

### Champions OU

- Not run on an engine since the scenarios were recorded.
- No scenario (17): helpinghand, dragoncheer, afteryou, followme, coaching, ragepowder, aromaticmist, curiousmedicine, telepathy, healer, friendguard, flowerveil, symbiosis, receiver, costar, commander, hospitality

### Champions UU

- Not run on an engine since the scenarios were recorded.
- No scenario (14): helpinghand, dragoncheer, afteryou, coaching, ragepowder, aromaticmist, followme, telepathy, healer, friendguard, flowerveil, symbiosis, receiver, hospitality

### Champions Draft

- Not run on an engine since the scenarios were recorded.
- No scenario (17): helpinghand, dragoncheer, afteryou, followme, coaching, ragepowder, aromaticmist, curiousmedicine, telepathy, healer, friendguard, flowerveil, symbiosis, receiver, costar, commander, hospitality

### Champions National Dex

- Not run on an engine since the scenarios were recorded.
- No scenario (4): embodyaspectteal, embodyaspectwellspring, embodyaspectcornerstone, teraformzero
- Listed (21): helpinghand, dragoncheer, holdhands, followme, ragepowder, afteryou, spotlight, coaching, aromaticmist, friendguard, powerofalchemy, healer, curiousmedicine, telepathy, honeygather, symbiosis, receiver, ballfetch, costar, commander, hospitality
- Handlers never shown in `champions-natdex` (177): angershell.onTryEatItem, battery.onAllyBasePower, battlebond.onModifyMove, berserk.onTryEatItem, commander.onAnySwitchIn, commander.onStart, commander.onUpdate, costar.onStart, curiousmedicine.onStart, damp.onAnyDamage, embodyaspectcornerstone.onStart, embodyaspecthearthflame.onStart, embodyaspectteal.onStart, embodyaspectwellspring.onStart, flashfire.condition.onEnd, flowerveil.onAllyTryAddVolatile, flowerveil.onAllyTryBoost, friendguard.onAnyModifyDamage, gorillatactics.onBeforeMove, healer.onResidual, heatproof.onDamage, hospitality.onStart, illusion.onBeforeSwitchIn, illusion.onFaint, immunity.onUpdate, insomnia.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, lightningrod.onAnyRedirectTarget, magmaarmor.onUpdate, minus.onModifySpA, opportunist.onAnyAfterMega, opportunist.onAnyAfterTerastallization, opportunist.onEnd, pastelveil.onAnySwitchIn, pastelveil.onStart, pastelveil.onUpdate, plus.onModifySpA, powerofalchemy.onAllyFaint, powerspot.onAllyBasePower, purifyingsalt.onTryAddVolatile, quarkdrive.condition.onModifyDef, receiver.onAllyFaint, ripen.onSourceModifyDamage, sapsipper.onAllyTryHitSide, soundproof.onAllyTryHitSide, stormdrain.onAnyRedirectTarget, sturdy.onTryHit, symbiosis.onAllyAfterUseItem, telepathy.onTryHit, teraformzero.onAfterTerastallization, thermalexchange.onUpdate, vitalspirit.onSetStatus, vitalspirit.onUpdate, waterbubble.onUpdate, waterveil.onUpdate, windrider.onStart, item:aguavberry.onTryEatItem, item:blueorb.onTakeItem, item:choicescarf.onStart, item:choicespecs.onStart, item:ejectpack.onAnyAfterMega, item:ejectpack.onEnd, item:electricseed.onStart, item:enigmaberry.onTryEatItem, item:figyberry.onTryEatItem, item:ghostiumz.onTakeItem, item:iapapaberry.onTryEatItem, item:leppaberry.onUpdate, item:loadeddice.onModifyMove, item:magoberry.onTryEatItem, item:mentalherb.fling.effect, item:mirrorherb.onAnyAfterMega, item:mirrorherb.onAnyAfterTerastallization, item:mirrorherb.onEnd, item:oranberry.onTryEatItem, item:psychicseed.onStart, item:sitrusberry.onTryEatItem, item:utilityumbrella.onStart, item:whiteherb.fling.effect, item:whiteherb.onAnyAfterMega, item:wikiberry.onTryEatItem, banefulbunker.condition.onHit, batonpass.onHit, batonpass.self.onHit, burningbulwark.condition.onHit, charge.condition.onMoveAborted, counter.condition.onRedirectTarget, curse.onModifyMove, dragoncheer.condition.onModifyCritRatio, dragoncheer.condition.onStart, fakeout.onTry, firepledge.condition.onResidual, firepledge.condition.onSideEnd, firepledge.condition.onSideStart, firepledge.onModifyMove, firepledge.onPrepareHit, flameburst.onAfterSubDamage, flameburst.onHit, fly.condition.onSourceModifyDamage, followme.condition.onFoeRedirectTarget, followme.condition.onStart, foresight.onTryHit, fusionbolt.onBasePower, gastroacid.condition.onCopy, grassknot.onTryHit, grasspledge.condition.onModifySpe, grasspledge.condition.onSideEnd, grasspledge.condition.onSideStart, grasspledge.onModifyMove, grasspledge.onPrepareHit, gravity.condition.onBeforeMove, gravity.condition.onModifyMove, happyhour.onTryHit, healblock.condition.onModifyMove, heatcrash.onTryHit, heavyslam.onTryHit, helpinghand.condition.onBasePower, helpinghand.condition.onRestart, helpinghand.condition.onStart, helpinghand.onTryHit, iceball.condition.onResidual, iceball.onAfterMove, icespinner.onAfterSubDamage, ivycudgel.onPrepareHit, kingsshield.condition.onHit, lowkick.onTryHit, lunardance.onTryHit, magnetrise.condition.onImmunity, metalburst.onModifyTarget, miracleeye.onTryHit, mirrorcoat.condition.onRedirectTarget, mortalspin.onAfterSubDamage, obstruct.condition.onHit, odorsleuth.onTryHit, orderup.onAfterMoveSecondarySelf, pollenpuff.onHit, pollenpuff.onTryHit, pollenpuff.onTryMove, powershift.condition.onCopy, powertrick.condition.onCopy, ragepowder.condition.onFoeRedirectTarget, ragepowder.condition.onStart, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, round.onTry, saltcure.condition.onEnd, shedtail.self.onHit, shellsidearm.onPrepareHit, silktrap.condition.onHit, skydrop.condition.onAnyBasePower, skydrop.condition.onAnyDragOut, skydrop.condition.onAnyInvulnerability, skydrop.condition.onRedirectTarget, smellingsalts.onHit, spikyshield.condition.onHit, splash.onTry, spotlight.condition.onFoeRedirectTarget, spotlight.condition.onStart, steelroller.onAfterSubDamage, stoneaxe.onAfterSubDamage, telekinesis.condition.onImmunity, telekinesis.condition.onUpdate, telekinesis.onTry, terablast.onModifyMove, terablast.onModifyType, terablast.onPrepareHit, terastarstorm.onModifyMove, terastarstorm.onModifyType, throatchop.condition.onModifyMove, torment.condition.onEnd, waterpledge.condition.onModifyMove, waterpledge.condition.onSideEnd, waterpledge.condition.onSideStart, waterpledge.onModifyMove, waterpledge.onPrepareHit

### Champions NatDex Draft

- Not run on an engine since the scenarios were recorded.
- No scenario (5): embodyaspectteal, embodyaspectwellspring, embodyaspecthearthflame, embodyaspectcornerstone, teraformzero
- Listed (14): dragoncheer, coaching, friendguard, powerofalchemy, healer, curiousmedicine, telepathy, honeygather, symbiosis, receiver, ballfetch, costar, commander, hospitality

### Champions Doubles OU

- Not run on an engine since the scenarios were recorded.
- Code that mentions allies or a spread move, never seen touching one (2): competitive, defiant

### Champions 4v4 Doubles Draft

- Not run on an engine since the scenarios were recorded.
- Code that mentions allies or a spread move, never seen touching one (2): competitive, defiant

### Champions 4v4 Doubles UU

- Not run on an engine since the scenarios were recorded.
- Code that mentions allies or a spread move, never seen touching one (3): competitive, defiant, pressure

### Gen 1 clause mods

- Failing: all 2

### Gen 2 clause mods

- Failing: all 2

### Gen 3 clause mods

- Failing: all 2

### Gen 4 clause mods

- Failing: all 1

### Gen 4 clause mods

- Failing: all 1

### Gen 5 clause mods

- Failing: all 1

### Gen 6 clause mods

- Failing: all 1

### Gen 7 clause mods

- Failing: all 1

### Gen 8 clause mods

- Failing: all 1

### Gen 9 clause mods


### Champions Draft clause mods

