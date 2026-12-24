//! What several handler files share. Add a helper here only when a second file needs it.

use super::prelude::*;

impl Battle {
    /// Pursuit: the attacker's queued Mega Evolution comes first.
    pub fn forme_before_pursuit(&mut self, p: P) {
        if let Some(i) = self.queue.list().iter().position(|a| a.pokemon == p && a.ch == Ch::MegaEvo) {
            self.queue.remove(i);
            self.run_mega_evo(p);
        }
    }
    /// `checkMoveMakesContact(move, attacker, defender)`.
    pub fn makes_contact(&self, m: u8, attacker: P) -> bool {
        self.m(m).flag(mf::CONTACT) && !self.has_item(attacker, it::PROTECTIVEPADS)
    }
    /// `getConfusionDamage`.
    pub fn confusion_damage(&mut self, p: P, bp: f64) -> f64 {
        let (x, y) = (self.p(p).boosts[ATK], self.p(p).boosts[DEF]);
        let atk = self.calculate_stat(p, ATK, x, p);
        let def = self.calculate_stat(p, DEF, y, p);
        let lv = self.p(p).level as f64;
        let d = trunc(trunc(trunc(trunc(2.0 * lv / 5.0 + 2.0) * bp * atk) / def) / 50.0) + 2.0;
        self.randomizer(trunc_bits(d, 16)).max(1.0)
    }
}
pub fn pinch(b: &mut Battle, a: &Args, t: u8) -> Val {
    let k = b.p(a.target);
    if b.mt(a) == t && k.hp as f64 <= k.maxhp as f64 / 3.0 { b.chain_modify(1.5, 1.0) } else { Val::U }
}
pub fn would_ko(b: &Battle, a: &Args) -> bool {
    let k = b.p(a.target);
    k.hp == k.maxhp && a.relay.n0() >= k.hp as f64 && b.is_move(a.fx)
}
pub fn taunted(b: &Battle, id: u16) -> bool {
    b.md(id).cat == Cat::Status && id != mv::MEFIRST
}
pub fn leaving(b: &Battle, t: P) -> bool {
    is_poke(t) && (b.p(t).being_called_back || b.p(t).switch_flag != SW_NO)
}
pub fn opposite(b: &Battle, x: P, y: P) -> bool {
    use crate::dex::Gender::{F, M};
    matches!((b.p(x).gender, b.p(y).gender), (M, F) | (F, M))
}
pub fn touched(b: &Battle, a: &Args) -> bool {
    a.relay.truthy() && b.m(a.fx.m).flag(mf::CONTACT)
}
/// `effect.secondaries`: the effect is a move that still has secondaries.
pub fn has_secondaries(b: &Battle, a: &Args) -> bool {
    a.fx.m != NOMV && b.m(a.fx.m).secs.is_some()
}
pub fn noguard(b: &Battle, a: &Args) -> bool {
    let me = b.st().target;
    a.source == me || a.target == me
}
pub fn absorb(b: &mut Battle, a: &Args, t: u8) -> Val {
    if a.target == a.source || b.mt(a) != t {
        return Val::U;
    }
    if !b.heal_t(b.base_maxhp(a.target) / 4.0).truthy() {
        add!(b, "|-immune|{}|[from] ability: {}", b.nm(a.target), b.name(b.effect.e));
    }
    Val::Null
}
pub fn log_status(b: &mut Battle, a: &Args, from: &str) -> Val {
    add!(b, "|-status|{}|{}{from}", b.nm(a.target), b.effect.e.slug());
    Val::U
}
/// `[from] ability: X|[of] source` when an ability did it.
pub fn by_ability(b: &Battle, a: &Args) -> String {
    if b.log.is_some() && b.et(a.fx.e) == Et::Ability { format!("|[from] ability: {}|[of] {}", b.name(a.fx.e), b.nm(a.source)) } else { String::new() }
}
pub fn disable_others(b: &mut Battle, p: P, but: u16, by: Fx) {
    for i in 0..b.p(p).slots().len() {
        let id = b.p(p).slots()[i].id;
        if id != but {
            b.disable_move(p, id, false, by);
        }
    }
}
pub fn five_or_eight(b: &Battle, p: P, item: u16) -> Val {
    Val::N(if is_poke(p) && b.has_item(p, item) { 8.0 } else { 5.0 })
}
/// `defender.effectiveWeather()` (Utility Umbrella).
pub fn weather_on(b: &Battle, p: P, w: u16) -> bool {
    let sunny_or_rainy = !matches!(w, cn::SANDSTORM | cn::HAIL);
    b.effective_weather() == w && !(sunny_or_rainy && is_poke(p) && b.has_item(p, it::UTILITYUMBRELLA))
}
pub fn weather_name(b: &Battle) -> &'static str {
    match b.effect.e.id() {
        cn::RAINDANCE => "RainDance",
        cn::SUNNYDAY => "SunnyDay",
        cn::SANDSTORM => "Sandstorm",
        _ => "Hail",
    }
}
impl Battle {
    /// `pokemon.effectiveWeather()`: Utility Umbrella keeps sun and rain off.
    pub fn weather_of(&self, p: P) -> u16 {
        let w = self.effective_weather();
        let shut = matches!(w, cn::SUNNYDAY | cn::RAINDANCE | cn::DESOLATELAND | cn::PRIMORDIALSEA) && self.has_item(p, it::UTILITYUMBRELLA);
        if shut { 0 } else { w }
    }
    /// `checkMoveBypassesProtect(move, attacker, defender)`.
    pub fn bypasses_protect(&mut self, m: Fx, attacker: P, defender: P) -> bool {
        !(self.m(m.m).flag(mf::PROTECT) && self.run_event(ev::HIT_PROTECT, attacker, defender, m, Val::U).truthy())
    }
}
pub fn side_line(b: &mut Battle, a: &Args, head: &str, what: &str) -> Val {
    add!(b, "|{head}|{}|{what}", b.side_nm(a.target - SIDE0));
    Val::U
}

/// The volatile a charging move adds under its own name.
pub fn charge_volatile(b: &mut Battle, id: u16) -> u16 {
    match id {
        mv::BOUNCE => cn::BOUNCE,
        mv::DIG => cn::DIG,
        mv::DIVE => cn::DIVE,
        mv::ELECTROSHOT => cn::ELECTROSHOT,
        mv::FLY => cn::FLY,
        mv::FREEZESHOCK => cn::FREEZESHOCK,
        mv::GEOMANCY => cn::GEOMANCY,
        mv::ICEBURN => cn::ICEBURN,
        mv::METEORBEAM => cn::METEORBEAM,
        mv::PHANTOMFORCE => cn::PHANTOMFORCE,
        mv::RAZORWIND => cn::RAZORWIND,
        mv::SHADOWFORCE => cn::SHADOWFORCE,
        mv::SKULLBASH => cn::SKULLBASH,
        mv::SKYATTACK => cn::SKYATTACK,
        mv::SKYDROP => cn::SKYDROP,
        mv::SOLARBEAM => cn::SOLARBEAM,
        mv::SOLARBLADE => cn::SOLARBLADE,
        _ => {
            b.stop("not ported: condition:twoturnmove.onStart for a move without a volatile here");
            0
        }
    }
}
/// The end of a charging move's `onTryMove(attacker, defender, move)`: this turn is spent charging, unless an item skips that.
pub fn charge(b: &mut Battle, a: &Args) -> Val {
    if !b.run_event(ev::CHARGE_MOVE, a.target, a.source, a.fx, Val::U).truthy() {
        return Val::U;
    }
    b.add_volatile(a.target, cn::TWOTURNMOVE, a.source, Fx::NONE);
    Val::Null
}
/// Status berries: `onUpdate` and `onEat`.
pub fn eat_for_status(b: &mut Battle, a: &Args, l: &[u16]) -> Val {
    if l.contains(&b.p(a.target).status) {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
pub fn cure_of_status(b: &mut Battle, a: &Args, l: &[u16]) -> Val {
    if l.contains(&b.p(a.target).status) {
        b.cure_status(a.target, false);
    }
    Val::U
}
