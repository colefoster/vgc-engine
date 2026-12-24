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
        cn::DESOLATELAND => "DesolateLand",
        cn::PRIMORDIALSEA => "PrimordialSea",
        cn::DELTASTREAM => "DeltaStream",
        cn::SNOWSCAPE => "Snowscape",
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
        self.bypasses(m, attacker, defender, true)
    }
    /// `checkMoveBypassesProtect` with its last argument: whether status moves are blocked too.
    pub fn bypasses(&mut self, m: Fx, attacker: P, defender: P, status: bool) -> bool {
        let k = *self.m(m.m);
        if (k.cat != Cat::Status || status) && k.flag(mf::PROTECT) && self.run_event(ev::HIT_PROTECT, attacker, defender, m, Val::U).truthy() {
            return false;
        }
        if k.z_or_max && !matches!(k.id, mv::GMAXONEBLOW | mv::GMAXRAPIDFLOW) {
            let at = self.slot_ix(defender) as usize;
            self.mm(m.m).hits[at].bypass_protect = true;
        }
        true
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
/// The Fire, Water, Grass, Electric and Normal Gems also leave a `pledgecombo` move alone; check that first.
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
impl Battle {
    /// `checkMoveMakesContact(move, attacker, defender, true)`: says so when Protective Pads stop it.
    pub fn makes_contact_aloud(&mut self, m: u8, attacker: P, defender: P) -> bool {
        if self.m(m).flag(mf::CONTACT) && self.has_item(attacker, it::PROTECTIVEPADS) {
            add!(self, "|-activate|{}|{}", self.nm(defender), self.fullname(self.effect.e));
            add!(self, "|-activate|{}|item: Protective Pads", self.nm(attacker));
            return false;
        }
        self.m(m).flag(mf::CONTACT)
    }
    /// `field.isTerrain(id)`: a Pokemon that is the event's target may be out of its reach.
    pub fn is_terrain(&mut self, id: u16) -> bool {
        self.run_event(ev::TRY_TERRAIN, self.event.target, NONE, Fx::NONE, Val::U).truthy() && self.field.terrain == id
    }
    /// `getBestStat(true, true)`.
    pub fn best_stat(&mut self, p: P) -> usize {
        let (mut best, mut most) = (ATK, 0.0);
        for s in [ATK, DEF, SPA, SPD, SPE] {
            let x = self.get_stat(p, s, true, true);
            if x > most {
                (best, most) = (s, x);
            }
        }
        best
    }
}
/// `effect?.status`: the effect is a move that gives a status, or what Synchronize passes.
pub fn gives_status(b: &Battle, a: &Args) -> bool {
    a.fx.e.synchronized() != 0 || a.fx.e.kind() == Kind::Move && if a.fx.m == NOMV { b.md(a.fx.e.id()).hit.status } else { b.m(a.fx.m).main.status } != 0
}
/// `['sunnyday', 'desolateland'].includes(pokemon.effectiveWeather())`.
pub fn sun_on(b: &Battle, p: P) -> bool {
    weather_on(b, p, cn::SUNNYDAY) || weather_on(b, p, cn::DESOLATELAND)
}
/// An ability named `name` that keeps others from lowering its holder's stats, or just `only`. `octolock`: silent for Octolock.
pub fn stat_guard(b: &mut Battle, a: &Args, only: Option<usize>, octolock: bool, name: &str) -> Val {
    let Val::B(mut x) = a.relay else { return Val::U };
    let lost = |s: usize, v: i8| v < 0 && only.is_none_or(|o| o == s);
    if a.source == a.target || !x.iter().any(|(s, v)| lost(s, v)) {
        return Val::U;
    }
    x.iter().filter(|e| lost(e.0, e.1)).for_each(|(s, _)| x.delete(s));
    if !has_secondaries(b, a) && !(octolock && (a.fx.e == Eff::mv(mv::OCTOLOCK) || a.fx.e == Eff::cn(cn::OCTOLOCK))) {
        let n = b.nm(a.target);
        let stat = only.map_or(String::new(), |s| if b.log.is_some() { format!("|{}", BOOST_NAMES[s]) } else { String::new() });
        add!(b, "|-fail|{n}|unboost{stat}|[from] ability: {name}|[of] {n}");
    }
    Val::B(x)
}
/// Defiant and Competitive: `stat` rises by 2 when a foe lowers any.
pub fn on_foe_drop(b: &mut Battle, a: &Args, stat: usize, web: &'static str) -> Val {
    if !is_poke(a.source) || b.is_ally(a.target, a.source) {
        if a.fx.e.slug() == "stickyweb" && is_poke(a.source) {
            b.hint(web, true, b.p(a.source).side);
        }
        return Val::U;
    }
    if matches!(a.relay, Val::B(x) if x.iter().any(|(_, v)| v < 0)) {
        b.boost(Boosts::of(&[(stat, 2)]), a.target, a.target, Fx::NONE, false, true);
    }
    Val::U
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
/// `pokemon.baseSpecies.num`.
pub fn base_num(b: &Battle, p: P) -> u16 {
    b.dex.species[b.p(p).base_species as usize].num
}
/// `onBasePower` of an item that strengthens two types of its own species' moves (gens 5 and later).
pub fn orb_power(b: &mut Battle, a: &Args, l: [u8; 2]) -> Val {
    if l.contains(&b.mt(a)) { b.chain_modify(4915.0, 4096.0) } else { Val::U }
}
/// `this.boost({stat: 1})`.
pub fn raise(b: &mut Battle, stat: usize) -> Val {
    b.boost(Boosts::of(&[(stat, 1)]), NONE, NONE, Fx::NONE, false, false);
    Val::U
}
/// A terrain seed's `onStart` and `onTerrainChange`.
pub fn seed_start(b: &mut Battle, a: &Args, terrain: u16) -> Val {
    if b.ignoring_item(a.target) { Val::U } else { seed_terrain_change(b, a, terrain) }
}
pub fn seed_terrain_change(b: &mut Battle, a: &Args, terrain: u16) -> Val {
    if b.is_terrain(terrain) {
        b.use_item(a.target, NONE, Fx::NONE);
    }
    Val::U
}
/// Metal Powder and Quick Powder: `species.name === 'Ditto' && !transformed`.
pub fn untransformed_ditto(b: &mut Battle, a: &Args) -> Val {
    let k = b.p(a.target);
    if k.species == crate::ids::sp::DITTO && !k.transformed { b.chain_modify(2.0, 1.0) } else { Val::U }
}
/// `this.damage(source.baseMaxhp / part, source, target, null, true)`: the attacker faints at once.
pub fn hurt_and_faint(b: &mut Battle, a: &Args, part: f64) {
    let mut v = [Val::N(b.base_maxhp(a.source) / part)];
    b.spread_damage(&mut v, &[a.source], a.target, b.effect, true);
}
/// `onDamagingHit` of Jaboca and Rowap Berry (gens 7 and later).
pub fn retaliation_berry(b: &mut Battle, a: &Args, cat: Cat) -> Val {
    let s = a.source;
    let hurts = b.mc(a) == cat && b.p(s).hp != 0 && b.p(s).is_active && !b.has_ability(s, ab::MAGICGUARD);
    if hurts && b.eat_item(a.target, false, NONE, Fx::NONE) {
        let part = if b.has_ability(a.target, ab::RIPEN) { 4.0 } else { 8.0 };
        b.damage(b.base_maxhp(s) / part, s, a.target, Fx::NONE);
    }
    Val::U
}
/// The same in gens 4 to 6.
pub fn retaliation_berry_g6(b: &mut Battle, a: &Args, cat: Cat) -> Val {
    if b.mc(a) == cat && !b.has_ability(a.source, ab::MAGICGUARD) && b.eat_item(a.target, false, NONE, Fx::NONE) {
        hurt_and_faint(b, a, 8.0);
    }
    Val::U
}
/// `takeItem(source)` where a refusal (`false`) and no item to take (`undefined`) differ: `Err` and `Ok(0)`.
pub fn try_take(b: &mut Battle, p: P, source: P) -> Result<u16, ()> {
    if b.gen_ == 4 && (b.p(p).item_knocked_off || b.p(source).item_knocked_off) {
        return Err(());
    }
    if b.p(p).item == 0 {
        return Ok(0);
    }
    match b.take_item(p, source) {
        0 => Err(()),
        i => Ok(i),
    }
}
/// Wide Guard and Quick Guard stopped a move: the line, and a rampage in its last turn ends.
pub fn guarded(b: &mut Battle, a: &Args, name: &str) {
    add!(b, "|-activate|{}|move: {name}", b.nm(a.target));
    if b.vol(a.source, cn::LOCKEDMOVE).is_some_and(|s| s.duration == 2) {
        b.delete_vol(a.source, cn::LOCKEDMOVE);
    }
}
/// `durationCallback` of the effects that Persistent makes two turns longer.
pub fn persistent_duration(b: &mut Battle, p: P, name: &str, turns: f64) -> Val {
    if is_poke(p) && b.has_ability(p, ab::PERSISTENT) {
        add!(b, "|-activate|{}|ability: Persistent|[move] {name}", b.nm(p));
        return Val::N(turns + 2.0);
    }
    Val::N(turns)
}

// ---- the pledge moves: one that finds its partner's in the queue waits for it ----

/// `onPrepareHit`: `a.source` is the user.
pub fn pledge_prepare(b: &mut Battle, a: &Args, partners: [u16; 2]) -> Val {
    for i in 0..b.queue.n as usize {
        let x = b.queue[i];
        if x.ch != Ch::Move || !b.p(x.pokemon).is_active || b.p(x.pokemon).fainted || x.max_move != 0 || x.zmove != 0 {
            continue;
        }
        if b.is_ally(x.pokemon, a.source) && partners.contains(&x.mv) {
            // `queue.prioritizeAction(action, move)`
            b.queue.remove(i);
            let ignores = b.m(a.fx.m).is(mp::IGNORE_ABILITY);
            b.queue.insert(0, Action { order: 3, source_effect: a.fx.e, source_ignores: ignores, ..x });
            add!(b, "|-waiting|{}|{}", b.nm(a.source), b.nm(x.pokemon));
            return Val::Null;
        }
    }
    Val::U
}
/// The type of the combined move: the partner's when the two give a sea of fire or a rainbow.
pub fn pledge_combine(b: &mut Battle, a: &Args, t: u8, cond: u16) {
    static RAINBOW: std::sync::LazyLock<HitFx> = std::sync::LazyLock::new(|| HitFx { side_cond: cn::WATERPLEDGE, ..Default::default() });
    let k = b.mm(a.fx.m);
    k.ty = t;
    k.props |= mp::FORCE_STAB;
    if cond == cn::WATERPLEDGE {
        (k.self_, k.self_chance) = (Some(&*RAINBOW), 0);
    } else {
        k.main.side_cond = cond;
    }
}
/// `basePowerCallback`; `alone` is the power without a partner.
pub fn pledge_power(b: &mut Battle, a: &Args, partners: [u16; 2], alone: f64) -> Val {
    let by = b.m(a.fx.m).source_effect;
    if partners.iter().any(|&m| by == Eff::mv(m)) {
        add!(b, "|-combine");
        return Val::N(150.0);
    }
    Val::N(alone)
}
