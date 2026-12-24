# Scenarios: every legal move and ability

Written by `node tools/allgens/allgens.js scenarios report`. Do not edit by hand.

A scenario is a short random battle recorded from Showdown, kept because Showdown was seen to run the move or ability in it. `tools/allgens/lib/mine.js` finds them, `tools/allgens/lib/gate.js` runs them. Rows on the same mod share a set, so a scenario may be from the other game type.

- **Proven:** the move worked and its own code had an effect, or the ability's code did.
- **Worked only:** the move worked, but none of its own code had an effect that could be seen.
- **No effect seen:** the move was only seen to fail, or the ability was on an active Pokemon and nothing came of it. These never count as passing. "No code" means that Showdown gives it no code of its own in that generation, so there is no effect to see.
- **Handlers:** extra scenarios for effect handlers of moves, abilities and items that none of the others showed.

| Row | Moves and abilities | Pass | Proven | Worked only | No effect seen | No effect, no code | None | From the other game type | Handler scenarios passing | Set |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| Gen 1 singles | 164 | 164 | 164 | 0 | 0 | 0 | 0 | 0 | 14/14 | `gen1` |
| Gen 2 singles | 250 | 250 | 250 | 0 | 0 | 0 | 0 | 0 | 93/93 | `gen2` |
| Gen 3 singles | 429 | 0 | 425 | 0 | 0 | 4 | 0 | 4 | 0/169 | `gen3` |
| Gen 4 singles | 589 | 0 | 584 | 0 | 0 | 5 | 0 | 7 | 0/278 | `gen4` |
| Gen 5 singles | 722 | 0 | 719 | 0 | 0 | 3 | 0 | 10 | 0/369 | `gen5` |
| Gen 6 singles | 808 | 0 | 805 | 0 | 0 | 3 | 0 | 10 | 0/449 | `gen6` |
| Gen 7 singles | 941 | 0 | 938 | 0 | 0 | 3 | 0 | 15 | 0/531 | `gen7` |
| Gen 8 singles | 938 | 0 | 934 | 0 | 0 | 4 | 0 | 15 | 0/426 | `gen8` |
| Gen 9 singles | 957 | 954 | 955 | 0 | 0 | 2 | 0 | 17 | 460/464 | `gen9` |
| Gen 3 doubles | 429 | 0 | 425 | 0 | 0 | 4 | 0 | 421 | 0/169 | `gen3` |
| Gen 4 doubles | 589 | 0 | 584 | 0 | 0 | 5 | 0 | 577 | 0/278 | `gen4` |
| Gen 5 doubles | 722 | 0 | 719 | 0 | 0 | 3 | 0 | 709 | 0/369 | `gen5` |
| Gen 6 doubles | 808 | 0 | 805 | 0 | 0 | 3 | 0 | 795 | 0/449 | `gen6` |
| Gen 7 doubles | 941 | 0 | 938 | 0 | 0 | 3 | 0 | 923 | 0/531 | `gen7` |
| Gen 8 doubles | 938 | 0 | 934 | 0 | 0 | 4 | 0 | 919 | 0/426 | `gen8` |
| Gen 9 doubles | 957 | 954 | 955 | 0 | 0 | 2 | 0 | 938 | 460/464 | `gen9` |
| Champions Reg M-B VGC | 695 | 695 | 695 | 0 | 0 | 0 | 0 | 0 | 283/283 | `champions-regmb` |
| Champions Reg M-C VGC | 725 | 725 | 725 | 0 | 0 | 0 | 0 | 710 | 383/383 | `champions` |
| Champions Reg M-D VGC | 748 | 748 | 748 | 0 | 0 | 0 | 0 | 731 | 383/383 | `champions` |
| Champions Reg M-C BSS | 725 | 725 | 725 | 0 | 0 | 0 | 0 | 15 | 383/383 | `champions` |
| Champions Reg M-D BSS | 748 | 748 | 748 | 0 | 0 | 0 | 0 | 17 | 383/383 | `champions` |
| Champions OU | 724 | 724 | 724 | 0 | 0 | 0 | 0 | 17 | 383/383 | `champions` |
| Champions UU | 664 | 664 | 664 | 0 | 0 | 0 | 0 | 14 | 383/383 | `champions` |
| Champions Draft | 739 | 739 | 739 | 0 | 0 | 0 | 0 | 17 | 383/383 | `champions` |
| Champions National Dex | 1102 | 278 | 1074 | 0 | 19 | 5 | 4 | 0 | 181/675 | `champions-natdex` |
| Champions NatDex Draft | 1137 | 290 | 1108 | 0 | 19 | 5 | 5 | 0 | 181/675 | `champions-natdex` |
| Champions Doubles OU | 736 | 736 | 736 | 0 | 0 | 0 | 0 | 719 | 383/383 | `champions` |
| Champions 4v4 Doubles Draft | 748 | 748 | 748 | 0 | 0 | 0 | 0 | 731 | 383/383 | `champions` |
| Champions 4v4 Doubles UU | 668 | 668 | 668 | 0 | 0 | 0 | 0 | 0 | 283/283 | `champions-regmb` |
| Gen 1 clause mods | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0/0 | `clauses` |
| Gen 2 clause mods | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0/0 | `clauses` |
| Gen 3 clause mods | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0/0 | `clauses` |
| Gen 4 clause mods | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0/0 | `clauses` |
| Gen 4 clause mods | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0/0 | `clauses` |
| Gen 5 clause mods | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0/0 | `clauses` |
| Gen 6 clause mods | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0/0 | `clauses` |
| Gen 7 clause mods | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0/0 | `clauses` |
| Gen 8 clause mods | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0/0 | `clauses` |
| Gen 9 clause mods | 1 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0/0 | `clauses` |
| Champions Draft clause mods | 1 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0/0 | `clauses` |

## By row

### Gen 1 singles

- Handlers never shown in `gen1` (13): bide.beforeMoveCallback, bide.condition.onDisableMove, dig.onPrepareHit, fly.onPrepareHit, haze.onHitField, razorwind.onPrepareHit, skullbash.onPrepareHit, skyattack.onPrepareHit, solarbeam.onPrepareHit, splash.onTry, thunder.onModifyMove, toxic.condition.onSourceAccuracy, toxic.condition.onSourceInvulnerability

### Gen 2 singles

- Handlers never shown in `gen2` (17): item:berry.onTryEatItem, item:goldberry.onTryEatItem, item:mail.onTakeItem, batonpass.self.onHit, beatup.condition.onFoeModifySpD, beatup.condition.onModifySpA, foresight.condition.onModifyBoost, foresight.condition.onNegateImmunity, furycutter.onHit, hiddenpower.onModifyType, rapidspin.onAfterSubDamage, rapidspin.self.onHit, rollout.condition.onResidual, rollout.onAfterMove, splash.onTry, toxic.condition.onSourceAccuracy, toxic.condition.onSourceInvulnerability

### Gen 3 singles

- Failing: all 425
- No effect, no code (4): runaway, illuminate, pickup, stench
- Handlers never shown in `gen3` (37): damp.onAnyDamage, immunity.onUpdate, magmaarmor.onUpdate, oblivious.onTryHit, oblivious.onUpdate, vitalspirit.onUpdate, waterveil.onUpdate, item:aguavberry.onTryEatItem, item:figyberry.onTryEatItem, item:iapapaberry.onTryEatItem, item:magoberry.onTryEatItem, item:mail.onTakeItem, item:mentalherb.fling.effect, item:oranberry.onTryEatItem, item:sitrusberry.onTryEatItem, item:whiteherb.fling.effect, item:whiteherb.onAnyAfterMega, item:whiteherb.onResidual, item:wikiberry.onTryEatItem, batonpass.self.onHit, foresight.onTryHit, furycutter.onHit, helpinghand.condition.onRestart, hiddenpower.onModifyType, iceball.condition.onResidual, iceball.onAfterMove, odorsleuth.onTryHit, rapidspin.onAfterHit, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, secretpower.onModifyMove, splash.onTry, torment.condition.onEnd, toxic.condition.onSourceAccuracy, toxic.condition.onSourceInvulnerability, weatherball.onModifyType

### Gen 4 singles

- Failing: all 584
- No effect, no code (5): runaway, illuminate, pickup, stench, honeygather
- Handlers never shown in `gen4` (49): angerpoint.onAfterSubDamage, damp.onAnyDamage, immunity.onUpdate, insomnia.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, magicguard.onSetStatus, magmaarmor.onUpdate, minus.onModifySpA, slowstart.onModifySpA, vitalspirit.onUpdate, waterveil.onUpdate, item:aguavberry.onTryEatItem, item:enigmaberry.onTryEatItem, item:figyberry.onTryEatItem, item:iapapaberry.onTryEatItem, item:leppaberry.onUpdate, item:magoberry.onTryEatItem, item:mentalherb.fling.effect, item:micleberry.condition.onSourceAccuracy, item:oranberry.onTryEatItem, item:sitrusberry.onTryEatItem, item:whiteherb.fling.effect, item:whiteherb.onAnyAfterMega, item:whiteherb.onResidual, item:wikiberry.onTryEatItem, batonpass.self.onHit, chatter.onModifyMove, foresight.onTryHit, gastroacid.condition.onCopy, gravity.condition.onModifyMove, healblock.condition.onModifyMove, helpinghand.condition.onRestart, iceball.condition.onResidual, iceball.onAfterMove, lunardance.condition.onStart, magnetrise.condition.onImmunity, magnetrise.onTry, odorsleuth.onTryHit, powertrick.condition.onCopy, rapidspin.onAfterHit, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, secretpower.onModifyMove, splash.onTry, torment.condition.onEnd, toxic.condition.onSourceAccuracy, toxic.condition.onSourceInvulnerability

### Gen 5 singles

- Failing: all 719
- No effect, no code (3): runaway, illuminate, honeygather
- Handlers never shown in `gen5` (68): damp.onAnyDamage, illusion.onBeforeSwitchIn, illusion.onFaint, immunity.onUpdate, insomnia.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, limber.onUpdate, magmaarmor.onUpdate, naturalcure.onCheckShow, normalize.onModifyMove, oblivious.onUpdate, owntempo.onUpdate, slowstart.onModifySpA, snowcloak.onImmunity, vitalspirit.onUpdate, waterveil.onUpdate, item:aguavberry.onTryEatItem, item:choicescarf.onStart, item:choicespecs.onStart, item:enigmaberry.onTryEatItem, item:figyberry.onTryEatItem, item:iapapaberry.onTryEatItem, item:leppaberry.onUpdate, item:mentalherb.fling.effect, item:oranberry.onTryEatItem, item:sitrusberry.onTryEatItem, item:whiteherb.onAnyAfterMega, item:wikiberry.onTryEatItem, allyswitch.condition.onRestart, allyswitch.condition.onStart, batonpass.self.onHit, chatter.onModifyMove, firepledge.condition.onResidual, firepledge.condition.onSideEnd, firepledge.condition.onSideStart, firepledge.onPrepareHit, foresight.onTryHit, fusionflare.onBasePower, gastroacid.condition.onCopy, grasspledge.condition.onSideEnd, grasspledge.onModifyMove, gravity.condition.onModifyMove, healblock.condition.onModifyMove, helpinghand.condition.onRestart, iceball.condition.onResidual, iceball.onAfterMove, magnetrise.condition.onImmunity, miracleeye.condition.onNegateImmunity, odorsleuth.onTryHit, powertrick.condition.onCopy, rollout.condition.onResidual, rollout.onAfterMove, round.onTry, secretpower.onModifyMove, skydrop.condition.onAnyBasePower, skydrop.condition.onAnyDragOut, skydrop.condition.onRedirectTarget, smackdown.condition.onRestart, splash.onTry, telekinesis.condition.onImmunity, telekinesis.condition.onUpdate, telekinesis.onTry, toxic.condition.onSourceAccuracy, toxic.condition.onSourceInvulnerability, waterpledge.condition.onModifyMove, waterpledge.condition.onSideEnd, wonderroom.condition.onModifyMove

### Gen 6 singles

- Failing: all 805
- No effect, no code (3): runaway, illuminate, honeygather
- Handlers never shown in `gen6` (63): damp.onAnyDamage, illusion.onBeforeSwitchIn, illusion.onFaint, insomnia.onTryAddVolatile, insomnia.onUpdate, klutz.onStart, limber.onUpdate, magmaarmor.onUpdate, naturalcure.onCheckShow, normalize.onModifyMove, oblivious.onImmunity, slowstart.onModifySpA, vitalspirit.onUpdate, waterveil.onUpdate, item:choicescarf.onStart, item:enigmaberry.onTryEatItem, item:figyberry.onTryEatItem, item:iapapaberry.onTryEatItem, item:leppaberry.onUpdate, item:magoberry.onTryEatItem, item:mentalherb.fling.effect, item:oranberry.onTryEatItem, item:whiteherb.fling.effect, item:whiteherb.onResidual, item:wikiberry.onTryEatItem, allyswitch.condition.onRestart, allyswitch.condition.onStart, batonpass.self.onHit, firepledge.condition.onSideEnd, firepledge.onModifyMove, foresight.onTryHit, fusionbolt.onBasePower, gastroacid.condition.onCopy, grasspledge.condition.onModifySpe, grasspledge.condition.onSideEnd, grasspledge.condition.onSideStart, grasspledge.onPrepareHit, gravity.condition.onModifyMove, happyhour.onTryHit, helpinghand.condition.onRestart, iceball.condition.onResidual, iceball.onAfterMove, kingsshield.condition.onHit, magnetrise.condition.onImmunity, miracleeye.onTryHit, odorsleuth.onTryHit, powertrick.condition.onCopy, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, round.onTry, skydrop.condition.onAnyBasePower, skydrop.condition.onAnyDragOut, skydrop.condition.onRedirectTarget, spikyshield.condition.onHit, splash.onTry, telekinesis.condition.onImmunity, telekinesis.condition.onUpdate, telekinesis.onTry, waterpledge.condition.onModifyMove, waterpledge.condition.onSideEnd, waterpledge.onPrepareHit, wonderroom.condition.onModifyMove

### Gen 7 singles

- Failing: all 938
- No effect, no code (3): runaway, illuminate, honeygather
- Handlers never shown in `gen7` (66): damp.onAnyDamage, flowerveil.onAllyTryAddVolatile, illusion.onBeforeSwitchIn, illusion.onFaint, immunity.onUpdate, insomnia.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, limber.onUpdate, naturalcure.onCheckShow, oblivious.onUpdate, owntempo.onUpdate, snowcloak.onImmunity, vitalspirit.onUpdate, waterveil.onUpdate, item:aguavberry.onTryEatItem, item:choiceband.onStart, item:choicespecs.onStart, item:enigmaberry.onTryEatItem, item:figyberry.onTryEatItem, item:leppaberry.onUpdate, item:magoberry.onTryEatItem, item:mentalherb.fling.effect, item:oranberry.onTryEatItem, item:sitrusberry.onTryEatItem, item:whiteherb.onAnyAfterMega, allyswitch.condition.onRestart, allyswitch.condition.onStart, banefulbunker.condition.onHit, batonpass.self.onHit, firepledge.condition.onResidual, firepledge.condition.onSideEnd, firepledge.condition.onSideStart, firepledge.onModifyMove, firepledge.onPrepareHit, foresight.onTryHit, gastroacid.condition.onCopy, grasspledge.condition.onSideEnd, grasspledge.onPrepareHit, gravity.condition.onModifyMove, happyhour.onTryHit, helpinghand.condition.onRestart, iceball.condition.onResidual, iceball.onAfterMove, magnetrise.condition.onImmunity, odorsleuth.onTryHit, pollenpuff.onTryMove, powertrick.condition.onCopy, rollout.condition.onResidual, rollout.onAfterMove, round.onTry, skydrop.condition.onAnyBasePower, skydrop.condition.onAnyDragOut, skydrop.condition.onRedirectTarget, spikyshield.condition.onHit, splash.onTry, splinteredstormshards.onAfterSubDamage, telekinesis.condition.onImmunity, telekinesis.condition.onUpdate, telekinesis.onTry, throatchop.condition.onModifyMove, waterpledge.condition.onModifyMove, waterpledge.condition.onSideEnd, waterpledge.condition.onSideStart, waterpledge.onModifyMove, wonderroom.condition.onModifyMove

### Gen 8 singles

- Failing: all 934
- No effect, no code (4): runaway, illuminate, honeygather, ballfetch
- Handlers never shown in `gen8` (70): damp.onAnyDamage, flowerveil.onAllyTryAddVolatile, gorillatactics.onBeforeMove, illusion.onBeforeSwitchIn, illusion.onFaint, immunity.onUpdate, insomnia.onTryAddVolatile, insomnia.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, limber.onUpdate, naturalcure.onCheckShow, oblivious.onImmunity, oblivious.onUpdate, ripen.onChangeBoost, soundproof.onAllyTryHitSide, vitalspirit.onUpdate, waterbubble.onUpdate, waterveil.onUpdate, item:aguavberry.onTryEatItem, item:choiceband.onStart, item:deepseascale.onModifySpD, item:deepseatooth.onModifySpA, item:ejectpack.onAnyAfterMega, item:ejectpack.onEnd, item:enigmaberry.onTryEatItem, item:figyberry.onTryEatItem, item:iapapaberry.onTryEatItem, item:leppaberry.onUpdate, item:magoberry.onTryEatItem, item:mentalherb.fling.effect, item:oranberry.onTryEatItem, item:sitrusberry.onTryEatItem, item:utilityumbrella.onStart, item:whiteherb.onAnyAfterMega, item:wikiberry.onTryEatItem, allyswitch.condition.onRestart, allyswitch.condition.onStart, banefulbunker.condition.onHit, batonpass.self.onHit, encore.condition.onResidual, firepledge.condition.onResidual, firepledge.condition.onSideEnd, firepledge.onPrepareHit, fusionbolt.onBasePower, fusionflare.onBasePower, gastroacid.condition.onCopy, gmaxsnooze.onAfterSubDamage, grasspledge.onModifyMove, gravity.condition.onModifyMove, happyhour.onTryHit, helpinghand.condition.onRestart, kingsshield.condition.onHit, magnetrise.condition.onImmunity, obstruct.condition.onHit, pollenpuff.onTryMove, powertrick.condition.onCopy, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, round.onTry, shellsidearm.onPrepareHit, spikyshield.condition.onHit, splash.onTry, steelroller.onAfterSubDamage, throatchop.condition.onModifyMove, waterpledge.condition.onModifyMove, waterpledge.condition.onSideEnd, waterpledge.condition.onSideStart, waterpledge.onPrepareHit

### Gen 9 singles

- Failing (1): steadfast
- No effect, no code (2): runaway, honeygather
- Handlers never shown in `gen9` (75): battlebond.onModifyMove, commander.onStart, flowerveil.onAllyTryAddVolatile, icebody.onImmunity, illusion.onBeforeSwitchIn, illusion.onFaint, insomnia.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, limber.onUpdate, magmaarmor.onUpdate, naturalcure.onCheckShow, opportunist.onAnyAfterMega, opportunist.onEnd, owntempo.onUpdate, sapsipper.onAllyTryHitSide, snowcloak.onImmunity, soundproof.onAllyTryHitSide, thermalexchange.onUpdate, vitalspirit.onUpdate, waterbubble.onUpdate, waterveil.onUpdate, item:choiceband.onStart, item:choicescarf.onStart, item:ejectpack.onAnyAfterMega, item:ejectpack.onEnd, item:enigmaberry.onTryEatItem, item:habanberry.onSourceModifyDamage, item:iapapaberry.onTryEatItem, item:leppaberry.onUpdate, item:mirrorherb.onAnyAfterMega, item:mirrorherb.onAnyAfterTerastallization, item:mirrorherb.onEnd, item:utilityumbrella.onStart, item:whiteherb.onAnyAfterMega, banefulbunker.condition.onHit, batonpass.self.onHit, burningbulwark.condition.onHit, charge.condition.onMoveAborted, firepledge.condition.onResidual, firepledge.condition.onSideEnd, firepledge.condition.onSideStart, firepledge.onModifyMove, fly.condition.onSourceModifyDamage, fusionbolt.onBasePower, fusionflare.onBasePower, gastroacid.condition.onCopy, grassknot.onTryHit, grasspledge.condition.onSideEnd, gravity.condition.onModifyMove, happyhour.onTryHit, heatcrash.onTryHit, heavyslam.onTryHit, helpinghand.condition.onRestart, icespinner.onAfterSubDamage, ivycudgel.onPrepareHit, lowkick.onTryHit, magnetrise.condition.onImmunity, orderup.onAfterMoveSecondarySelf, pollenpuff.onTryMove, powertrick.condition.onCopy, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, round.onTry, saltcure.condition.onEnd, shedtail.self.onHit, shellsidearm.onPrepareHit, silktrap.condition.onHit, spikyshield.condition.onHit, splash.onTry, terablast.onPrepareHit, throatchop.condition.onModifyMove, waterpledge.condition.onModifyMove, waterpledge.condition.onSideEnd

### Gen 3 doubles

- Failing: all 425
- No effect, no code (4): runaway, illuminate, pickup, stench

### Gen 4 doubles

- Failing: all 584
- No effect, no code (5): runaway, illuminate, pickup, stench, honeygather

### Gen 5 doubles

- Failing: all 719
- No effect, no code (3): runaway, illuminate, honeygather

### Gen 6 doubles

- Failing: all 805
- No effect, no code (3): runaway, illuminate, honeygather

### Gen 7 doubles

- Failing: all 938
- No effect, no code (3): runaway, illuminate, honeygather

### Gen 8 doubles

- Failing: all 934
- No effect, no code (4): runaway, illuminate, honeygather, ballfetch

### Gen 9 doubles

- Failing (1): steadfast
- No effect, no code (2): runaway, honeygather

### Champions Reg M-B VGC

- Handlers never shown in `champions-regmb` (53): damp.onAnyDamage, flowerveil.onAllyTryAddVolatile, icebody.onImmunity, illusion.onBeforeSwitchIn, illusion.onFaint, immunity.onUpdate, insomnia.onUpdate, klutz.onStart, magmaarmor.onUpdate, oblivious.onUpdate, opportunist.onAnyAfterMega, opportunist.onAnyAfterTerastallization, opportunist.onAnySwitchIn, opportunist.onEnd, owntempo.onUpdate, parentalbond.onSourceModifySecondaries, ripen.onChangeBoost, sapsipper.onAllyTryHitSide, snowcloak.onImmunity, vitalspirit.onSetStatus, vitalspirit.onUpdate, waterbubble.onUpdate, item:habanberry.onSourceModifyDamage, item:leppaberry.onUpdate, item:mentalherb.fling.effect, item:oranberry.onTryEatItem, item:whiteherb.fling.effect, banefulbunker.condition.onHit, batonpass.self.onHit, bounce.condition.onSourceBasePower, fly.condition.onSourceModifyDamage, gastroacid.condition.onCopy, grassknot.onTryHit, gravity.condition.onModifyMove, heatcrash.onTryHit, heavyslam.onTryHit, icespinner.onAfterSubDamage, kingsshield.condition.onHit, lowkick.onTryHit, magnetrise.condition.onImmunity, mortalspin.onAfterSubDamage, pollenpuff.onTryMove, powertrick.condition.onCopy, rapidspin.onAfterSubDamage, round.onTry, saltcure.condition.onEnd, shedtail.self.onHit, shellsidearm.onPrepareHit, smackdown.condition.onRestart, spikyshield.condition.onHit, steelroller.onAfterSubDamage, stoneaxe.onAfterSubDamage, throatchop.condition.onModifyMove

### Champions Reg M-C VGC

- Handlers never shown in `champions` (65): battlebond.onModifyMove, commander.onStart, damp.onAnyDamage, flashfire.condition.onEnd, flowerveil.onAllyTryAddVolatile, icebody.onImmunity, illusion.onBeforeSwitchIn, illusion.onFaint, immunity.onUpdate, insomnia.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, limber.onUpdate, magmaarmor.onUpdate, oblivious.onUpdate, opportunist.onAnyAfterTerastallization, opportunist.onEnd, owntempo.onUpdate, parentalbond.onSourceModifySecondaries, ripen.onChangeBoost, runaway.onMaybeTrapPokemon, sandforce.onImmunity, sapsipper.onAllyTryHitSide, snowcloak.onImmunity, soundproof.onAllyTryHitSide, thermalexchange.onUpdate, vitalspirit.onUpdate, waterbubble.onUpdate, waterveil.onUpdate, item:choiceband.onStart, item:choicescarf.onStart, item:choicespecs.onStart, item:mentalherb.fling.effect, item:mirrorherb.onAnyAfterTerastallization, item:oranberry.onTryEatItem, item:shedshell.onMaybeTrapPokemon, item:sitrusberry.onTryEatItem, item:whiteherb.fling.effect, item:whiteherb.onAnyAfterMega, banefulbunker.condition.onHit, batonpass.self.onHit, bounce.condition.onSourceBasePower, charge.condition.onMoveAborted, firstimpression.onTry, fly.condition.onSourceModifyDamage, gastroacid.condition.onCopy, grassknot.onTryHit, gravity.condition.onModifyMove, heatcrash.onTryHit, heavyslam.onTryHit, helpinghand.condition.onRestart, kingsshield.condition.onHit, lowkick.onTryHit, magnetrise.condition.onImmunity, mortalspin.onAfterSubDamage, orderup.onAfterMoveSecondarySelf, pollenpuff.onTryMove, powertrick.condition.onCopy, rapidspin.onAfterSubDamage, round.onTry, saltcure.condition.onEnd, shedtail.self.onHit, shellsidearm.onPrepareHit, spikyshield.condition.onHit, throatchop.condition.onModifyMove

### Champions Reg M-D VGC


### Champions Reg M-C BSS


### Champions Reg M-D BSS


### Champions OU


### Champions UU


### Champions Draft


### Champions National Dex

- Failing (796): celebrate, confide, curse, cut, defensecurl, echoedvoice, falseswipe, grasspledge, growl, megadrain, mimic, protect, razorleaf, rocksmash, sludge, tackle, takedown, terablast, workup, acidspray, attract, bide, bind, captivate, doubleedge, endure, energyball, flash, frustration, gigadrain, grassknot, grassyglide, hiddenpower, ingrain, leafstorm, leechseed, lightscreen, mudslap, naturalgift, naturepower, petaldance, poisonpowder, powerwhip, rage, razorwind, reflect, rest, return, seedbomb, skullbash, sleeptalk, solarbeam, stringshot, substitute, sunnyday, swagger, sweetscent, synthesis, toxic, trailblaze, venoshock, weatherball, worryseed, roar, earthpower, earthquake, gigaimpact, hyperbeam, petalblizzard, stompingtantrum, terrainpulse, ember, firepledge, honeclaws, howl, leer, megapunch, metalclaw, rockslide, scratch, slash, smokescreen, swift, wingattack, acrobatics, aerialace, aircutter, bellydrum, dig, dragondance, dragonpulse, dragonrage, dragonrush, dragontail, dynamicpunch, firepunch, firespin, flameburst, flamecharge, flamethrower, flareblitz, focusblast, focuspunch, heatwave, inferno, overheat, poweruppunch, rocktomb, submission, temperflare, thunderpunch, airslash, brutalswing, defog, dualwingbeat, fly, heatcrash, hurricane, mysticalfire, ominouswind, scorchingsands, skydrop, brine, bubblebeam, confusion, mist, rollout, tailwhip, waterpledge, withdraw, aquajet, aquaring, aquatail, aurasphere, blizzard, bubble, chillingwater, dive, flail, flipturn, foresight, gyroball, hail, haze, icebeam, icepunch, icespinner, icywind, lifedew, liquidation, muddywater, mudsport, rapidspin, refresh, scald, shellsmash, surf, waterfall, waterpulse, waterspout, wavecrash, whirlpool, zenheadbutt, ironhead, darkpulse, flashcannon, signalbeam, smackdown, bugbite, dreameater, gust, psybeam, supersonic, teleport, infestation, pollenpuff, psychup, psywave, quiverdance, shadowball, silverwind, strugglebug, uturn, whirlwind, poisonsting, furyattack, screech, agility, crosspoison, doublehit, drillrun, endeavor, focusenergy, laserfocus, lunge, payback, pinmissile, pounce, skittersmack, throatchop, and 596 more
- No scenario (4): embodyaspectteal, embodyaspectwellspring, embodyaspectcornerstone, teraformzero
- No effect seen (19): helpinghand, dragoncheer, followme, ragepowder, afteryou, spotlight, friendguard, powerofalchemy, healer, curiousmedicine, telepathy, flowerveil, symbiosis, battery, receiver, powerspot, costar, commander, hospitality
- No effect, no code (5): holdhands, coaching, aromaticmist, honeygather, ballfetch
- Handlers never shown in `champions-natdex` (177): angershell.onTryEatItem, battery.onAllyBasePower, battlebond.onModifyMove, berserk.onTryEatItem, commander.onAnySwitchIn, commander.onStart, commander.onUpdate, costar.onStart, curiousmedicine.onStart, damp.onAnyDamage, embodyaspectcornerstone.onStart, embodyaspecthearthflame.onStart, embodyaspectteal.onStart, embodyaspectwellspring.onStart, flashfire.condition.onEnd, flowerveil.onAllyTryAddVolatile, flowerveil.onAllyTryBoost, friendguard.onAnyModifyDamage, gorillatactics.onBeforeMove, healer.onResidual, heatproof.onDamage, hospitality.onStart, illusion.onBeforeSwitchIn, illusion.onFaint, immunity.onUpdate, insomnia.onUpdate, klutz.onStart, leafguard.onTryAddVolatile, lightningrod.onAnyRedirectTarget, magmaarmor.onUpdate, minus.onModifySpA, opportunist.onAnyAfterMega, opportunist.onAnyAfterTerastallization, opportunist.onEnd, pastelveil.onAnySwitchIn, pastelveil.onStart, pastelveil.onUpdate, plus.onModifySpA, powerofalchemy.onAllyFaint, powerspot.onAllyBasePower, purifyingsalt.onTryAddVolatile, quarkdrive.condition.onModifyDef, receiver.onAllyFaint, ripen.onSourceModifyDamage, sapsipper.onAllyTryHitSide, soundproof.onAllyTryHitSide, stormdrain.onAnyRedirectTarget, sturdy.onTryHit, symbiosis.onAllyAfterUseItem, telepathy.onTryHit, teraformzero.onAfterTerastallization, thermalexchange.onUpdate, vitalspirit.onSetStatus, vitalspirit.onUpdate, waterbubble.onUpdate, waterveil.onUpdate, windrider.onStart, item:aguavberry.onTryEatItem, item:blueorb.onTakeItem, item:choicescarf.onStart, item:choicespecs.onStart, item:ejectpack.onAnyAfterMega, item:ejectpack.onEnd, item:electricseed.onStart, item:enigmaberry.onTryEatItem, item:figyberry.onTryEatItem, item:ghostiumz.onTakeItem, item:iapapaberry.onTryEatItem, item:leppaberry.onUpdate, item:loadeddice.onModifyMove, item:magoberry.onTryEatItem, item:mentalherb.fling.effect, item:mirrorherb.onAnyAfterMega, item:mirrorherb.onAnyAfterTerastallization, item:mirrorherb.onEnd, item:oranberry.onTryEatItem, item:psychicseed.onStart, item:sitrusberry.onTryEatItem, item:utilityumbrella.onStart, item:whiteherb.fling.effect, item:whiteherb.onAnyAfterMega, item:wikiberry.onTryEatItem, banefulbunker.condition.onHit, batonpass.onHit, batonpass.self.onHit, burningbulwark.condition.onHit, charge.condition.onMoveAborted, counter.condition.onRedirectTarget, curse.onModifyMove, dragoncheer.condition.onModifyCritRatio, dragoncheer.condition.onStart, fakeout.onTry, firepledge.condition.onResidual, firepledge.condition.onSideEnd, firepledge.condition.onSideStart, firepledge.onModifyMove, firepledge.onPrepareHit, flameburst.onAfterSubDamage, flameburst.onHit, fly.condition.onSourceModifyDamage, followme.condition.onFoeRedirectTarget, followme.condition.onStart, foresight.onTryHit, fusionbolt.onBasePower, gastroacid.condition.onCopy, grassknot.onTryHit, grasspledge.condition.onModifySpe, grasspledge.condition.onSideEnd, grasspledge.condition.onSideStart, grasspledge.onModifyMove, grasspledge.onPrepareHit, gravity.condition.onBeforeMove, gravity.condition.onModifyMove, happyhour.onTryHit, healblock.condition.onModifyMove, heatcrash.onTryHit, heavyslam.onTryHit, helpinghand.condition.onBasePower, helpinghand.condition.onRestart, helpinghand.condition.onStart, helpinghand.onTryHit, iceball.condition.onResidual, iceball.onAfterMove, icespinner.onAfterSubDamage, ivycudgel.onPrepareHit, kingsshield.condition.onHit, lowkick.onTryHit, lunardance.onTryHit, magnetrise.condition.onImmunity, metalburst.onModifyTarget, miracleeye.onTryHit, mirrorcoat.condition.onRedirectTarget, mortalspin.onAfterSubDamage, obstruct.condition.onHit, odorsleuth.onTryHit, orderup.onAfterMoveSecondarySelf, pollenpuff.onHit, pollenpuff.onTryHit, pollenpuff.onTryMove, powershift.condition.onCopy, powertrick.condition.onCopy, ragepowder.condition.onFoeRedirectTarget, ragepowder.condition.onStart, rapidspin.onAfterSubDamage, rollout.condition.onResidual, rollout.onAfterMove, round.onTry, saltcure.condition.onEnd, shedtail.self.onHit, shellsidearm.onPrepareHit, silktrap.condition.onHit, skydrop.condition.onAnyBasePower, skydrop.condition.onAnyDragOut, skydrop.condition.onAnyInvulnerability, skydrop.condition.onRedirectTarget, smellingsalts.onHit, spikyshield.condition.onHit, splash.onTry, spotlight.condition.onFoeRedirectTarget, spotlight.condition.onStart, steelroller.onAfterSubDamage, stoneaxe.onAfterSubDamage, telekinesis.condition.onImmunity, telekinesis.condition.onUpdate, telekinesis.onTry, terablast.onModifyMove, terablast.onModifyType, terablast.onPrepareHit, terastarstorm.onModifyMove, terastarstorm.onModifyType, throatchop.condition.onModifyMove, torment.condition.onEnd, waterpledge.condition.onModifyMove, waterpledge.condition.onSideEnd, waterpledge.condition.onSideStart, waterpledge.onModifyMove, waterpledge.onPrepareHit

### Champions NatDex Draft

- Failing (818): celebrate, confide, curse, cut, defensecurl, echoedvoice, falseswipe, grasspledge, growl, megadrain, mimic, protect, razorleaf, rocksmash, sludge, tackle, takedown, terablast, workup, acidspray, attract, bide, bind, captivate, doubleedge, endure, energyball, flash, frustration, gigadrain, grassknot, grasswhistle, grassyglide, hiddenpower, ingrain, leafstorm, leechseed, lightscreen, mudslap, naturalgift, naturepower, petaldance, poisonpowder, powerwhip, rage, razorwind, reflect, rest, return, seedbomb, skullbash, sleeppowder, sleeptalk, solarbeam, stringshot, substitute, sunnyday, swagger, sweetscent, synthesis, toxic, trailblaze, venoshock, weatherball, worryseed, roar, earthpower, earthquake, gigaimpact, hyperbeam, petalblizzard, stompingtantrum, terrainpulse, ember, firepledge, honeclaws, howl, leer, megapunch, metalclaw, rockslide, scratch, slash, smokescreen, swift, wingattack, acrobatics, aerialace, aircutter, bellydrum, dig, dragondance, dragonpulse, dragonrage, dragonrush, dragontail, dynamicpunch, firepunch, firespin, flameburst, flamecharge, flamethrower, flareblitz, focusblast, focuspunch, heatwave, inferno, overheat, poweruppunch, rocktomb, submission, temperflare, thunderpunch, airslash, brutalswing, defog, dualwingbeat, fly, heatcrash, hurricane, mysticalfire, ominouswind, scorchingsands, skydrop, brine, bubblebeam, confusion, mist, rollout, tailwhip, waterpledge, withdraw, aquajet, aquaring, aquatail, aurasphere, blizzard, bubble, chillingwater, dive, flail, flipturn, foresight, gyroball, hail, haze, icebeam, icepunch, icespinner, icywind, lifedew, liquidation, muddywater, mudsport, rapidspin, refresh, scald, shellsmash, surf, waterfall, waterpulse, waterspout, wavecrash, whirlpool, zenheadbutt, ironhead, darkpulse, flashcannon, signalbeam, smackdown, bugbite, dreameater, gust, psybeam, supersonic, teleport, batonpass, infestation, pollenpuff, psychup, psywave, quiverdance, shadowball, silverwind, strugglebug, uturn, whirlwind, poisonsting, furyattack, screech, agility, crosspoison, doublehit, drillrun, endeavor, focusenergy, laserfocus, lunge, payback, pinmissile, and 618 more
- No scenario (5): embodyaspectteal, embodyaspectwellspring, embodyaspecthearthflame, embodyaspectcornerstone, teraformzero
- No effect seen (19): helpinghand, dragoncheer, followme, ragepowder, afteryou, spotlight, friendguard, powerofalchemy, healer, curiousmedicine, telepathy, flowerveil, symbiosis, battery, receiver, powerspot, costar, commander, hospitality
- No effect, no code (5): holdhands, coaching, aromaticmist, honeygather, ballfetch

### Champions Doubles OU


### Champions 4v4 Doubles Draft


### Champions 4v4 Doubles UU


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

