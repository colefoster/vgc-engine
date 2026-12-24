//! Handlers on items, and on their conditions: K.

use super::super::prelude::*;

/// The secondary King's Rock adds in gen 2. Its `kingsrock: true` is this address.
pub fn kings_rock_g2() -> &'static HitFx {
    static FX: std::sync::LazyLock<HitFx> = std::sync::LazyLock::new(|| HitFx { volatile: cn::FLINCH, chance: 12, ..Default::default() });
    &FX
}
//= e7cd61a5 item:kingsrock.onModifyMove
pub fn kingsrock_modify_move_g2(b: &mut Battle, a: &Args) -> Val {
    let id = b.m(a.fx.m).id;
    let affected = matches!(
        id,
            mv::ABSORB | mv::AEROBLAST | mv::BARRAGE | mv::BEATUP | mv::BIDE | mv::BONERUSH | mv::BONEMERANG | mv::COMETPUNCH | mv::COUNTER | mv::CRABHAMMER | mv::CROSSCHOP | mv::CUT | mv::DIG | mv::DOUBLEKICK | mv::DOUBLESLAP | mv::DOUBLEEDGE | mv::DRAGONRAGE | mv::DRILLPECK | mv::EGGBOMB | mv::EXPLOSION | mv::EXTREMESPEED | mv::FALSESWIPE | mv::FEINTATTACK | mv::FLAIL | mv::FLY | mv::FRUSTRATION | mv::FURYATTACK | mv::FURYCUTTER | mv::FURYSWIPES | mv::GIGADRAIN | mv::HIDDENPOWER | mv::HIGHJUMPKICK | mv::HORNATTACK | mv::HYDROPUMP | mv::JUMPKICK | mv::KARATECHOP | mv::LEECHLIFE | mv::MACHPUNCH | mv::MAGNITUDE | mv::MEGADRAIN | mv::MEGAKICK | mv::MEGAPUNCH | mv::MEGAHORN | mv::MIRRORCOAT | mv::NIGHTSHADE | mv::OUTRAGE | mv::PAYDAY | mv::PECK | mv::PETALDANCE | mv::PINMISSILE | mv::POUND | mv::PRESENT | mv::PURSUIT | mv::PSYWAVE | mv::QUICKATTACK | mv::RAGE | mv::RAPIDSPIN | mv::RAZORLEAF | mv::RAZORWIND | mv::RETURN | mv::REVERSAL | mv::ROCKTHROW | mv::ROLLOUT | mv::SCRATCH | mv::SEISMICTOSS | mv::SELFDESTRUCT | mv::SKULLBASH | mv::SKYATTACK | mv::SLAM | mv::SLASH | mv::SNORE | mv::SOLARBEAM | mv::SONICBOOM | mv::SPIKECANNON | mv::STRENGTH | mv::STRUGGLE | mv::SUBMISSION | mv::SUPERFANG | mv::SURF | mv::SWIFT | mv::TACKLE | mv::TAKEDOWN | mv::THIEF | mv::THRASH | mv::TRIPLEKICK | mv::TWINEEDLE | mv::VISEGRIP | mv::VINEWHIP | mv::VITALTHROW | mv::WATERGUN | mv::WATERFALL | mv::WINGATTACK
    );
    if affected {
        b.mm(a.fx.m).secs.get_or_insert_default().push(kings_rock_g2(), 12);
    }
    Val::U
}
//= d71c0c9d item:kasibberry.onSourceModifyDamage
pub fn kasibberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::GHOST)
}
//= 55528bbb item:kebiaberry.onSourceModifyDamage
pub fn kebiaberry_modify_damage(b: &mut Battle, a: &Args) -> Val {
    resist_berry(b, a, ty::POISON)
}
//= e2e49a9e item:keeberry.onAfterMoveSecondary
pub fn keeberry_after_move_secondary(b: &mut Battle, a: &Args) -> Val {
    let k = b.m(a.fx.m);
    if k.cat == Cat::Physical && !(k.id == mv::PRESENT && k.main.heal.is_some()) {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
/// `{chance: 10, volatileStatus: 'flinch'}`
fn flinch_10() -> &'static HitFx {
    static FX: std::sync::LazyLock<HitFx> = std::sync::LazyLock::new(|| HitFx { volatile: cn::FLINCH, chance: 10, ..Default::default() });
    &FX
}
//= 956fbc09 item:kingsrock.onModifyMove item:razorfang.onModifyMove
pub fn kingsrock_modify_move(b: &mut Battle, a: &Args) -> Val {
    let k = b.mm(a.fx.m);
    if k.cat != Cat::Status {
        let secs = k.secs.get_or_insert_default();
        if !secs.list().iter().any(|s| s.fx.is_some_and(|f| f.volatile == cn::FLINCH)) {
            secs.push(flinch_10(), 10);
        }
    }
    Val::U
}
//= 9f526cb3 item:kingsrock.onModifyMove
//= bf7d1834 item:razorfang.onModifyMove
/// King's Rock and Razor Fang list the same moves.
pub fn kingsrock_modify_move_g4(b: &mut Battle, a: &Args) -> Val {
    let id = b.m(a.fx.m).id;
    let affected = matches!(
        id,
        mv::AERIALACE | mv::AEROBLAST | mv::AIRCUTTER | mv::AIRSLASH | mv::AQUAJET | mv::AQUATAIL | mv::ARMTHRUST | mv::ASSURANCE | mv::ATTACKORDER | mv::AURASPHERE | mv::AVALANCHE | mv::BARRAGE | mv::BEATUP | mv::BIDE | mv::BIND | mv::BLASTBURN | mv::BONERUSH | mv::BONEMERANG | mv::BOUNCE | mv::BRAVEBIRD | mv::BRICKBREAK | mv::BRINE | mv::BUGBITE | mv::BULLETPUNCH | mv::BULLETSEED | mv::CHARGEBEAM | mv::CLAMP | mv::CLOSECOMBAT | mv::COMETPUNCH | mv::CRABHAMMER | mv::CROSSCHOP | mv::CROSSPOISON | mv::CRUSHGRIP | mv::CUT | mv::DARKPULSE | mv::DIG | mv::DISCHARGE | mv::DIVE | mv::DOUBLEHIT | mv::DOUBLEKICK | mv::DOUBLESLAP | mv::DOUBLEEDGE | mv::DRACOMETEOR | mv::DRAGONBREATH | mv::DRAGONCLAW | mv::DRAGONPULSE | mv::DRAGONRAGE | mv::DRAGONRUSH | mv::DRAINPUNCH | mv::DRILLPECK | mv::EARTHPOWER | mv::EARTHQUAKE | mv::EGGBOMB | mv::ENDEAVOR | mv::ERUPTION | mv::EXPLOSION | mv::EXTREMESPEED | mv::FALSESWIPE | mv::FEINTATTACK | mv::FIREFANG | mv::FIRESPIN | mv::FLAIL | mv::FLASHCANNON | mv::FLY | mv::FORCEPALM | mv::FRENZYPLANT | mv::FRUSTRATION | mv::FURYATTACK | mv::FURYCUTTER | mv::FURYSWIPES | mv::GIGAIMPACT | mv::GRASSKNOT | mv::GUNKSHOT | mv::GUST | mv::GYROBALL | mv::HAMMERARM | mv::HEADSMASH | mv::HIDDENPOWER | mv::HIGHJUMPKICK | mv::HORNATTACK | mv::HYDROCANNON | mv::HYDROPUMP | mv::HYPERBEAM | mv::ICEBALL | mv::ICEFANG | mv::ICESHARD | mv::ICICLESPEAR | mv::IRONHEAD | mv::JUDGMENT | mv::JUMPKICK | mv::KARATECHOP | mv::LASTRESORT | mv::LAVAPLUME | mv::LEAFBLADE | mv::LEAFSTORM | mv::LOWKICK | mv::MACHPUNCH | mv::MAGICALLEAF | mv::MAGMASTORM | mv::MAGNETBOMB | mv::MAGNITUDE | mv::MEGAKICK | mv::MEGAPUNCH | mv::MEGAHORN | mv::METEORMASH | mv::MIRRORSHOT | mv::MUDBOMB | mv::MUDSHOT | mv::MUDDYWATER | mv::NIGHTSHADE | mv::NIGHTSLASH | mv::OMINOUSWIND | mv::OUTRAGE | mv::OVERHEAT | mv::PAYDAY | mv::PAYBACK | mv::PECK | mv::PETALDANCE | mv::PINMISSILE | mv::PLUCK | mv::POISONJAB | mv::POISONTAIL | mv::POUND | mv::POWERGEM | mv::POWERWHIP | mv::PSYCHOBOOST | mv::PSYCHOCUT | mv::PSYWAVE | mv::PUNISHMENT | mv::QUICKATTACK | mv::RAGE | mv::RAPIDSPIN | mv::RAZORLEAF | mv::RAZORWIND | mv::RETURN | mv::REVENGE | mv::REVERSAL | mv::ROAROFTIME | mv::ROCKBLAST | mv::ROCKCLIMB | mv::ROCKTHROW | mv::ROCKWRECKER | mv::ROLLINGKICK | mv::ROLLOUT | mv::SANDTOMB | mv::SCRATCH | mv::SEEDBOMB | mv::SEEDFLARE | mv::SEISMICTOSS | mv::SELFDESTRUCT | mv::SHADOWCLAW | mv::SHADOWFORCE | mv::SHADOWPUNCH | mv::SHADOWSNEAK | mv::SHOCKWAVE | mv::SIGNALBEAM | mv::SILVERWIND | mv::SKULLBASH | mv::SKYATTACK | mv::SKYUPPERCUT | mv::SLAM | mv::SLASH | mv::SNORE | mv::SOLARBEAM | mv::SONICBOOM | mv::SPACIALREND | mv::SPIKECANNON | mv::SPITUP | mv::STEELWING | mv::STONEEDGE | mv::STRENGTH | mv::STRUGGLE | mv::SUBMISSION | mv::SUCKERPUNCH | mv::SURF | mv::SWIFT | mv::TACKLE | mv::TAKEDOWN | mv::THRASH | mv::THUNDERFANG | mv::TRIPLEKICK | mv::TRUMPCARD | mv::TWISTER | mv::UTURN | mv::UPROAR | mv::VACUUMWAVE | mv::VISEGRIP | mv::VINEWHIP | mv::VITALTHROW | mv::VOLTTACKLE | mv::WAKEUPSLAP | mv::WATERGUN | mv::WATERPULSE | mv::WATERFALL | mv::WEATHERBALL | mv::WHIRLPOOL | mv::WINGATTACK | mv::WOODHAMMER | mv::WRAP | mv::WRINGOUT | mv::XSCISSOR | mv::ZENHEADBUTT
    );
    if affected {
        b.mm(a.fx.m).secs.get_or_insert_default().push(flinch_10(), 10);
    }
    Val::U
}
//= b3e51b6c item:kingsrock.onModifyMove
pub fn kingsrock_modify_move_g3(b: &mut Battle, a: &Args) -> Val {
    let id = b.m(a.fx.m).id;
    let affected = matches!(
        id,
        mv::AERIALACE | mv::AEROBLAST | mv::AIRCUTTER | mv::ARMTHRUST | mv::BARRAGE | mv::BEATUP | mv::BIDE | mv::BIND | mv::BLASTBURN | mv::BONERUSH | mv::BONEMERANG | mv::BOUNCE | mv::BRICKBREAK | mv::BULLETSEED | mv::CLAMP | mv::COMETPUNCH | mv::CRABHAMMER | mv::CROSSCHOP | mv::CUT | mv::DIG | mv::DIVE | mv::DOUBLEKICK | mv::DOUBLESLAP | mv::DOUBLEEDGE | mv::DRAGONBREATH | mv::DRAGONCLAW | mv::DRAGONRAGE | mv::DRILLPECK | mv::EARTHQUAKE | mv::EGGBOMB | mv::ENDEAVOR | mv::ERUPTION | mv::EXPLOSION | mv::EXTREMESPEED | mv::FALSESWIPE | mv::FEINTATTACK | mv::FIRESPIN | mv::FLAIL | mv::FLY | mv::FRENZYPLANT | mv::FRUSTRATION | mv::FURYATTACK | mv::FURYCUTTER | mv::FURYSWIPES | mv::GUST | mv::HIDDENPOWER | mv::HIGHJUMPKICK | mv::HORNATTACK | mv::HYDROCANNON | mv::HYDROPUMP | mv::HYPERBEAM | mv::ICEBALL | mv::ICICLESPEAR | mv::JUMPKICK | mv::KARATECHOP | mv::LEAFBLADE | mv::LOWKICK | mv::MACHPUNCH | mv::MAGICALLEAF | mv::MAGNITUDE | mv::MEGAKICK | mv::MEGAPUNCH | mv::MEGAHORN | mv::METEORMASH | mv::MUDSHOT | mv::MUDDYWATER | mv::NIGHTSHADE | mv::OUTRAGE | mv::OVERHEAT | mv::PAYDAY | mv::PECK | mv::PETALDANCE | mv::PINMISSILE | mv::POISONTAIL | mv::POUND | mv::PSYCHOBOOST | mv::PSYWAVE | mv::QUICKATTACK | mv::RAGE | mv::RAPIDSPIN | mv::RAZORLEAF | mv::RAZORWIND | mv::RETURN | mv::REVENGE | mv::REVERSAL | mv::ROCKBLAST | mv::ROCKTHROW | mv::ROLLINGKICK | mv::ROLLOUT | mv::SANDTOMB | mv::SCRATCH | mv::SEISMICTOSS | mv::SELFDESTRUCT | mv::SHADOWPUNCH | mv::SHOCKWAVE | mv::SIGNALBEAM | mv::SILVERWIND | mv::SKULLBASH | mv::SKYATTACK | mv::SKYUPPERCUT | mv::SLAM | mv::SLASH | mv::SNORE | mv::SOLARBEAM | mv::SONICBOOM | mv::SPIKECANNON | mv::SPITUP | mv::STEELWING | mv::STRENGTH | mv::STRUGGLE | mv::SUBMISSION | mv::SURF | mv::SWIFT | mv::TACKLE | mv::TAKEDOWN | mv::THRASH | mv::TRIPLEKICK | mv::TWISTER | mv::UPROAR | mv::VISEGRIP | mv::VINEWHIP | mv::VITALTHROW | mv::VOLTTACKLE | mv::WATERGUN | mv::WATERPULSE | mv::WATERFALL | mv::WEATHERBALL | mv::WHIRLPOOL | mv::WINGATTACK | mv::WRAP
    );
    if affected {
        b.mm(a.fx.m).secs.get_or_insert_default().push(flinch_10(), 10);
    }
    Val::U
}
