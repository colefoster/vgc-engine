//! What several handler files share. Add a helper here only when a second file needs it.

use super::prelude::*;

impl Battle {
    /// Pursuit: the attacker's queued Mega Evolution comes first.
    pub fn forme_before_pursuit(&mut self, p: P) {
        if let Some(i) = self.queue.list().iter().position(|a| a.pokemon == p && a.ch == Ch::MegaEvo) {
            let a = self.queue.remove(i);
            self.run_forme(a);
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
        cn::DESOLATELAND => "DesolateLand",
        cn::PRIMORDIALSEA => "PrimordialSea",
        cn::DELTASTREAM => "DeltaStream",
        _ => "Hail",
    }
}
impl Battle {
    /// `checkMoveBypassesProtect(move, attacker, defender)`.
    pub fn bypasses_protect(&mut self, m: Fx, attacker: P, defender: P) -> bool {
        !(self.m(m.m).flag(mf::PROTECT) && self.run_event(ev::HIT_PROTECT, attacker, defender, m, Val::U).truthy())
    }
}
pub fn side_line(b: &mut Battle, a: &Args, head: &str, what: &str) -> Val {
    add!(b, "|{head}|{}|{what}", b.side_nm(a.target - SIDE0));
    Val::U
}
/// The condition a two-turn move adds under its own id; 0 for a move without one (Solar Beam).
pub fn charge_cond(id: u16) -> u16 {
    match id {
        mv::BOUNCE => cn::BOUNCE,
        mv::DIG => cn::DIG,
        mv::DIVE => cn::DIVE,
        mv::FLY => cn::FLY,
        mv::PHANTOMFORCE => cn::PHANTOMFORCE,
        mv::SHADOWFORCE => cn::SHADOWFORCE,
        mv::SKYDROP => cn::SKYDROP,
        _ => 0,
    }
}
impl Battle {
    /// `attacker.removeVolatile(move.id)` in a two-turn move's `onTryMove`: true on the second turn. Showdown adds a
    /// volatile with the move's id even if the move has no condition; `twoturnmove` stands in for those.
    pub fn end_charge(&mut self, p: P, id: u16) -> bool {
        let own = charge_cond(id);
        if own != 0 {
            return self.remove_volatile(p, own);
        }
        if self.p(p).hp == 0 {
            return false;
        }
        match self.vol_mut(p, cn::TWOTURNMOVE).filter(|s| s.mv == id && s.d[0] == 1) {
            Some(s) => {
                s.d[0] = 0;
                s.target_loc = 0;
                true
            }
            None => false,
        }
    }
}
impl Battle {
    /// `pokemon.hp <= maxhp / 4`, or half with Gluttony switched on (`abilityState.gluttony`, `d[0]`).
    pub fn pinch_berry(&self, p: P) -> bool {
        let k = self.p(p);
        let (hp, max) = (k.hp as f64, k.maxhp as f64);
        hp <= max / 4.0 || (hp <= max / 2.0 && self.has_ability(p, ab::GLUTTONY) && k.ability_state.d[0] != 0)
    }
    /// `pokemon.getNature().minus === stat`; a neutral nature has no `minus`.
    pub fn nature_lowers(&self, p: P, stat: usize) -> bool {
        let n = self.p(p).nature as usize;
        n / 5 != n % 5 && [ATK, DEF, SPE, SPA, SPD][n % 5] == stat
    }
}
/// A type's item in `onBasePower` (gens 4 and later).
pub fn typed_item(b: &mut Battle, a: &Args, t: u8) -> Val {
    if a.fx.m != NOMV && b.mt(a) == t { b.chain_modify(4915.0, 4096.0) } else { Val::U }
}
/// The same in `onModifyAtk` or `onModifySpA` (gen 3).
pub fn typed_item_g3(b: &mut Battle, a: &Args, t: u8) -> Val {
    if a.fx.m != NOMV && b.mt(a) == t { b.chain_modify(1.1, 1.0) } else { Val::U }
}
/// A Gem's `onSourceTryPrimaryHit(target, source, move)`.
pub fn use_gem(b: &mut Battle, a: &Args, t: u8) -> Val {
    let p = a.source;
    if a.target != p && b.mc(a) != Cat::Status && b.mt(a) == t && b.use_item(p, NONE, Fx::NONE) {
        b.add_volatile(p, cn::GEM, NONE, Fx::NONE);
    }
    Val::U
}
/// `onSourceModifyDamage(damage, source, target, move)` of a Berry that weakens type `t`: `a.source` holds it.
pub fn resist_berry(b: &mut Battle, a: &Args, t: u8) -> Val {
    if b.mt(a) != t || b.hit_data(a, a.source).type_mod <= 0 { Val::U } else { weaken(b, a) }
}
/// The rest of it, and of Chilan Berry.
pub fn weaken(b: &mut Battle, a: &Args) -> Val {
    let t = a.source;
    let k = b.m(a.fx.m);
    if b.has_vol(t, cn::SUBSTITUTE) && !k.flag(mf::BYPASSSUB) && !(k.infiltrates && b.gen_ >= 6) {
        return Val::U;
    }
    if !b.eat_item(t, false, NONE, Fx::NONE) {
        return Val::U;
    }
    add!(b, "|-enditem|{}|{}|[weaken]", b.nm(t), b.name(b.effect.e));
    b.chain_modify(0.5, 1.0)
}
/// `onTakeItem(item, pokemon, source)`: the item stays with, and away from, the species it changes.
pub fn bound_to(b: &Battle, a: &Args, num: u16) -> Val {
    let is = |p: P| is_poke(p) && b.dex.species[b.p(p).base_species as usize].num == num;
    Val::b(!is(a.source) && !is(a.target))
}
/// `if (pokemon.status === status) pokemon.eatItem()`.
pub fn eat_for(b: &mut Battle, a: &Args, status: u16) -> Val {
    if b.p(a.target).status == status {
        b.eat_item(a.target, false, NONE, Fx::NONE);
    }
    Val::U
}
/// `if (pokemon.status === status) pokemon.cureStatus()`.
pub fn cure_if(b: &mut Battle, a: &Args, status: u16) -> Val {
    if b.p(a.target).status == status {
        b.cure_status(a.target, false);
    }
    Val::U
}
/// `if (move.type === type) target.useItem()`.
pub fn use_when_hit(b: &mut Battle, a: &Args, t: u8) -> Val {
    if b.mt(a) == t {
        b.use_item(a.target, NONE, Fx::NONE);
    }
    Val::U
}
/// `onEat` of a Berry that confuses a Pokemon whose nature lowers `stat`: heals `1 / part`.
pub fn flavor_berry(b: &mut Battle, a: &Args, part: f64, stat: usize) -> Val {
    b.heal_t(b.base_maxhp(a.target) / part);
    if b.nature_lowers(a.target, stat) {
        b.add_volatile(a.target, cn::CONFUSION, NONE, Fx::NONE);
    }
    Val::U
}
