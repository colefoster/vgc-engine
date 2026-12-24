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
