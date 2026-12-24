//! Handlers on moves, and on the conditions Showdown defines with them: M.

use super::super::prelude::*;
//= 71c133ca move:maxairstream.self.onHit
pub fn maxairstream_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.allies(b.p(a.target).side, false) {
        b.boost(Boosts::of(&[(SPE, 1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 2cef6614 move:maxdarkness.self.onHit
pub fn maxdarkness_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.foes(a.target, false) {
        b.boost(Boosts::of(&[(SPD, -1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= cce4d1f5 move:maxflare.self.onHit
pub fn maxflare_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_weather(cn::SUNNYDAY, NONE, Fx::NONE);
    Val::U
}
//= 78e1e3b6 move:maxflutterby.self.onHit
pub fn maxflutterby_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.foes(a.target, false) {
        b.boost(Boosts::of(&[(SPA, -1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 4a8a365e move:maxgeyser.self.onHit
pub fn maxgeyser_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_weather(cn::RAINDANCE, NONE, Fx::NONE);
    Val::U
}
//= add24cff move:maxhailstorm.self.onHit
pub fn maxhailstorm_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_weather(cn::HAIL, NONE, Fx::NONE);
    Val::U
}
//= 1a4d0c0f move:maxknuckle.self.onHit
pub fn maxknuckle_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.allies(b.p(a.target).side, false) {
        b.boost(Boosts::of(&[(ATK, 1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= dac90c65 move:maxlightning.self.onHit
pub fn maxlightning_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_terrain(cn::ELECTRICTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= 5dc53e25 move:maxmindstorm.self.onHit
pub fn maxmindstorm_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_terrain(cn::PSYCHICTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= c7fca62b move:maxooze.self.onHit
pub fn maxooze_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.allies(b.p(a.target).side, false) {
        b.boost(Boosts::of(&[(SPA, 1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 506151d1 move:maxovergrowth.self.onHit
pub fn maxovergrowth_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_terrain(cn::GRASSYTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= 8c619e2f move:maxphantasm.self.onHit
pub fn maxphantasm_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.foes(a.target, false) {
        b.boost(Boosts::of(&[(DEF, -1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 291b334c move:maxquake.self.onHit
pub fn maxquake_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.allies(b.p(a.target).side, false) {
        b.boost(Boosts::of(&[(SPD, 1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 892a02a3 move:maxrockfall.self.onHit
pub fn maxrockfall_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_weather(cn::SANDSTORM, NONE, Fx::NONE);
    Val::U
}
//= a2ec922c move:maxstarfall.self.onHit
pub fn maxstarfall_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    b.set_terrain(cn::MISTYTERRAIN, NONE, Fx::NONE);
    Val::U
}
//= 6c7db498 move:maxsteelspike.self.onHit
pub fn maxsteelspike_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.allies(b.p(a.target).side, false) {
        b.boost(Boosts::of(&[(DEF, 1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 91036bfe move:maxstrike.self.onHit
pub fn maxstrike_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.foes(a.target, false) {
        b.boost(Boosts::of(&[(SPE, -1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= b61c6ae5 move:maxwyrmwind.self.onHit
pub fn maxwyrmwind_hit(b: &mut Battle, a: &Args) -> Val {
    if !b.has_vol(a.target, cn::DYNAMAX) {
        return Val::U;
    }
    for t in b.foes(a.target, false) {
        b.boost(Boosts::of(&[(ATK, -1)]), t, NONE, Fx::NONE, false, false);
    }
    Val::U
}
//= 02fbe4dc condition:maxguard.onStart
pub fn maxguard_start(b: &mut Battle, a: &Args) -> Val {
    add!(b, "|-singleturn|{}|Max Guard", b.nm(a.target));
    Val::U
}
//= 3b868128 condition:maxguard.onTryHit
pub fn maxguard_try_hit(b: &mut Battle, a: &Args) -> Val {
    const PASS: [u16; 27] = [
        mv::ACUPRESSURE, mv::AFTERYOU, mv::ALLYSWITCH, mv::AROMATHERAPY, mv::AROMATICMIST, mv::COACHING, mv::CONFIDE, mv::COPYCAT, mv::CURSE, mv::DECORATE, mv::DOOMDESIRE, mv::FEINT, mv::FUTURESIGHT, mv::GMAXONEBLOW, mv::GMAXRAPIDFLOW, mv::HEALBELL, mv::HOLDHANDS, mv::HOWL, mv::JUNGLEHEALING, mv::LIFEDEW, mv::MEANLOOK, mv::PERISHSONG, mv::PLAYNICE, mv::POWERTRICK, mv::ROAR, mv::ROLEPLAY, mv::TEARFULLOOK,
    ];
    if PASS.contains(&a.fx.e.id()) {
        return Val::U;
    }
    if !b.no_longer_smart(a.fx.m) {
        add!(b, "|-activate|{}|move: Max Guard", b.nm(a.target));
    }
    if b.vol(a.source, cn::LOCKEDMOVE).is_some_and(|s| s.duration == 2) {
        b.delete_vol(a.source, cn::LOCKEDMOVE);
    }
    Val::NotFail
}
