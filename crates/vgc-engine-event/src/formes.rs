//! Forme changes and what a trainer can add to a move: Mega Evolution, Ultra Burst, Z-Moves, Dynamax
//! (`sim/pokemon.ts` formeChange, `sim/battle-actions.ts` from getZMove on).

use crate::add;
use crate::battle::Battle;
use crate::dex::{Cat, ZEffect, mp};
use crate::ids::{ab, cn, ev, it, mv, sp};
use crate::state::*;
use crate::val::*;

/// `Z_MOVES` and `MAX_MOVES`, by type index.
const Z_MOVES: [u16; 19] = [
    0, mv::BREAKNECKBLITZ, mv::INFERNOOVERDRIVE, mv::HYDROVORTEX, mv::GIGAVOLTHAVOC, mv::BLOOMDOOM, mv::SUBZEROSLAMMER, mv::ALLOUTPUMMELING,
    mv::ACIDDOWNPOUR, mv::TECTONICRAGE, mv::SUPERSONICSKYSTRIKE, mv::SHATTEREDPSYCHE, mv::SAVAGESPINOUT, mv::CONTINENTALCRUSH,
    mv::NEVERENDINGNIGHTMARE, mv::DEVASTATINGDRAKE, mv::BLACKHOLEECLIPSE, mv::CORKSCREWCRASH, mv::TWINKLETACKLE,
];
const MAX_MOVES: [u16; 19] = [
    0, mv::MAXSTRIKE, mv::MAXFLARE, mv::MAXGEYSER, mv::MAXLIGHTNING, mv::MAXOVERGROWTH, mv::MAXHAILSTORM, mv::MAXKNUCKLE, mv::MAXOOZE,
    mv::MAXQUAKE, mv::MAXAIRSTREAM, mv::MAXMINDSTORM, mv::MAXFLUTTERBY, mv::MAXROCKFALL, mv::MAXPHANTASM, mv::MAXWYRMWIND, mv::MAXDARKNESS,
    mv::MAXSTEELSPIKE, mv::MAXSTARFALL,
];
fn by_type(t: &[u16; 19], ty: u8) -> u16 {
    t.get(ty as usize).copied().unwrap_or(0)
}

/// How the move being used was powered up: `options.zMove`, `options.maxMove`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Power {
    #[default]
    None,
    Z,
    Max,
}

impl Battle {
    // ---- formes ----

    /// `this.dex.species.get(set.species)`'s data for a Pokemon as it is now.
    pub fn species(&self, p: P) -> &'static crate::dex::SpeciesData {
        &self.dex.species[self.p(p).species as usize]
    }
    /// `pokemon.baseSpecies.baseSpecies`, by id.
    pub fn base_base(&self, p: P) -> u16 {
        self.dex.species[self.p(p).base_species as usize].base_id
    }
    /// `formeChange(species, source, isPermanent, '0', message)`. `source` is never `null` before Terastallization, and
    /// `Fx::NONE` is `this.effect`.
    pub fn forme_change(&mut self, p: P, species: u16, source: Fx, permanent: bool, message: &str) {
        // Champions leaves an unnamed source out.
        let source = if source.is_none() && !self.dex.champions { self.effect } else { source };
        self.set_species(p, species, false);
        self.touch();
        if self.gen_ <= 2 {
            return;
        }
        let d = &self.dex.species[self.p(p).species as usize];
        let ill = self.p(p).illusion;
        let seen = if ill != NONE { self.species(ill).eff.name } else { d.base_name };
        let et = self.et(source.e);
        if !permanent {
            if et == crate::dex::Et::Ability {
                add!(self, "|-formechange|{}|{}|{message}|[from] ability: {}", self.nm(p), d.eff.name, self.name(source.e));
            } else {
                add!(self, "|-formechange|{}|{}|{message}", self.nm(p), if ill != NONE { seen } else { d.eff.name });
            }
            return;
        }
        self.pm(p).base_species = species;
        self.touch_poke(p);
        add!(self, "|detailschange|{}|{}", self.nm(p), self.details(if ill != NONE { ill } else { p }));
        self.update_max_hp(p);
        if source.e.kind() == Kind::Item {
            let i = &self.dex.items[source.e.id() as usize];
            if i.z_crystal {
                add!(self, "|-burst|{}|{seen}|{}", self.nm(p), d.required_item);
                self.pm(p).move_this_turn_result = Tri::T;
            } else if i.primal {
                if ill != NONE {
                    self.pm(p).ability = 0;
                    self.touch_poke(p);
                }
                add!(self, "|-primal|{}|{}", self.nm(if ill != NONE { ill } else { p }), d.required_item);
            } else {
                add!(self, "|-mega|{}|{seen}|{}", self.nm(p), d.required_item);
                self.pm(p).move_this_turn_result = Tri::T;
            }
            self.pm(p).forme_regression = !self.dex.champions;
        } else if et == crate::dex::Et::Status {
            add!(self, "|-formechange|{}|{}|{message}", self.nm(p), d.eff.name);
        }
        if source.e != Eff::ab(ab::DISGUISE) && source.e != Eff::ab(ab::ICEFACE) {
            if ill != NONE {
                self.pm(p).ability = 0;
                self.touch_poke(p);
            }
            let a = d.abilities[0];
            self.set_ability(p, a, NONE, Fx::NONE, true, false);
            self.pm(p).base_ability = a;
        }
    }
    /// `updateMaxHp`.
    pub fn update_max_hp(&mut self, p: P) {
        let new = crate::pokemon::max_hp(self.species(p), self.p(p), self.spread());
        if new == self.p(p).base_maxhp {
            return;
        }
        let max = if self.has_vol(p, cn::DYNAMAX) { 2 * new } else { new };
        let k = self.pm(p);
        k.base_maxhp = new;
        k.hp = if k.hp == 0 { 0 } else { (max as i32 - (k.maxhp as i32 - k.hp as i32)).max(1) as u16 };
        k.maxhp = max;
        if k.hp > 0 {
            self.add_hp("|-heal", p, "|[silent]");
        }
    }
    /// `getUndynamaxedHP()`.
    pub fn undynamaxed_hp(&self, p: P) -> u16 {
        let k = self.p(p);
        if self.has_vol(p, cn::DYNAMAX) { (k.hp as u32 * k.base_maxhp as u32).div_ceil(k.maxhp as u32) as u16 } else { k.hp }
    }
    /// `isSkyDropped`.
    pub fn is_sky_dropped(&self, p: P) -> bool {
        self.has_vol(p, cn::SKYDROP) || self.foes(p, true).into_iter().any(|f| self.vol(f, cn::SKYDROP).is_some_and(|s| s.source == p))
    }

    // ---- Revival Blessing ----

    /// Revival Blessing waits for its user's choice.
    pub fn reviving(&self, p: P) -> bool {
        let k = self.p(p);
        self.gen_ >= 9 && self.sides[k.side as usize].slot_conds[k.position as usize].get(cn::REVIVALBLESSING).is_some()
    }
    /// The action `revivalblessing`.
    pub fn revive(&mut self, p: P, t: P) {
        let k = *self.p(p);
        self.sides[k.side as usize].pokemon_left += 1;
        if self.p(t).position < self.per_half {
            self.stop("not ported: Revival Blessing on an active slot (doubles)");
        }
        let r = self.pm(t);
        r.fainted = false;
        r.faint_queued = false;
        r.sub_fainted = false;
        r.status = 0;
        r.hp = (r.maxhp / 2).max(1);
        self.touch_poke(t);
        self.add_hp("|-heal", t, "|[from] move: Revival Blessing");
        self.remove_slot_condition(k.side, k.position, cn::REVIVALBLESSING);
    }

    // ---- Mega Evolution and Ultra Burst ----

    /// `canMegaEvo`: the forme, or 0. Gen 9's Mega Stones for one forme of a species are not looked at.
    pub fn can_mega_evo(&self, p: P) -> u16 {
        let k = self.p(p);
        let d = &self.dex.species[k.base_species as usize];
        let i = &self.dex.items[k.item as usize];
        let alt = &self.dex.species[d.alt as usize];
        let has = |m: u16| k.base_slots[..k.n_base_slots as usize].iter().any(|s| s.id == m);
        let past = self.gen_ <= 7 || self.dex.champions;
        if past && d.alt != 0 && alt.is_mega && alt.required_move != 0 && has(alt.required_move) && !i.z_crystal {
            return d.alt;
        }
        if self.dex.champions {
            return i.mega.iter().find(|x| x.0 == k.base_species).map_or(0, |x| x.1);
        }
        i.mega.iter().find(|x| x.0 == d.base_id && x.1 != k.base_species).map_or(0, |x| x.1)
    }
    /// `canUltraBurst`.
    pub fn can_ultra_burst(&self, p: P) -> bool {
        let k = self.p(p);
        matches!(k.base_species, sp::NECROZMADAWNWINGS | sp::NECROZMADUSKMANE) && k.item == it::ULTRANECROZIUMZ
    }
    /// `runMegaEvo`.
    pub fn run_mega_evo(&mut self, p: P) {
        let k = *self.p(p);
        if k.can_mega == 0 && !k.can_ultra {
            return;
        }
        let to = if k.can_mega != 0 { k.can_mega } else { sp::NECROZMAULTRA };
        self.forme_change(p, to, Fx::of(Eff::it(k.item)), true, "");
        for q in self.party(k.side) {
            if k.can_mega != 0 {
                self.pm(q).can_mega = 0;
            } else {
                self.pm(q).can_ultra = false;
            }
        }
        if k.can_mega != 0 {
            self.sides[k.side as usize].mega_used = true;
        }
        self.run_event(ev::AFTER_MEGA, p, NONE, Fx::NONE, Val::U);
    }

    // ---- Z-Moves ----

    /// `getZMove(move, pokemon, skipChecks)`: the Z-Move, the move itself for a status move, or 0.
    pub fn z_move(&self, id: u16, p: P, skip: bool) -> u16 {
        let k = self.p(p);
        let i = &self.dex.items[k.item as usize];
        if !skip {
            let open = !self.sides[k.side as usize].z_move_used && i.z_crystal && (i.users.is_empty() || i.users.contains(&k.species));
            if !open || k.slot(id).is_none_or(|s| s.pp == 0) {
                return 0;
            }
        }
        let d = self.md(id);
        if i.z_from != 0 {
            return if id == i.z_from { i.z_move } else { 0 };
        }
        if !i.z_crystal || d.ty != i.z_type {
            0
        } else if d.cat == Cat::Status {
            id
        } else if d.z_bp != 0 {
            by_type(&Z_MOVES, d.ty)
        } else {
            0
        }
    }
    /// `getActiveZMove`. A status move is the same active move, marked.
    pub fn active_z_move(&mut self, m: u8, p: P) -> u8 {
        let k = *self.m(m);
        let i = &self.dex.items[self.p(p).item as usize];
        if i.z_from != 0 && i.z_from == k.id {
            let z = self.new_move(i.z_move);
            self.mm(z).z_or_max = true;
            return z;
        }
        if k.cat == Cat::Status {
            let x = self.mm(m);
            x.props |= mp::IS_Z;
            x.z_or_max = true;
            return m;
        }
        let z = self.new_move(by_type(&Z_MOVES, k.ty));
        let bp = self.md(k.id).z_bp as i32;
        let x = self.mm(z);
        x.bp = bp;
        x.cat = k.cat;
        x.prio = k.prio;
        x.z_or_max = true;
        z
    }
    /// `canZMove`, into the request.
    pub fn can_z_move(&self, p: P, r: &mut MoveReq) {
        let k = self.p(p);
        let i = &self.dex.items[k.item as usize];
        if !i.z_crystal
            || self.sides[k.side as usize].z_move_used
            || (k.transformed && self.species(p).is_burst())
            || !(i.users.is_empty() || i.users.contains(&k.species))
        {
            return;
        }
        let (mut one, mut struggle) = (false, true);
        for (n, s) in k.slots().iter().enumerate() {
            r.z[n] = 0;
            if s.pp == 0 {
                continue;
            }
            struggle &= s.disabled != 0;
            r.z[n] = self.z_move(s.id, p, true);
            // Transform puts the type in the slot's name (sim/pokemon.ts:1333), by which the move is looked up. Mimic does not.
            if s.id == mv::HIDDENPOWER && k.transformed && i.z_from == 0 {
                r.z[n] = if k.hp_type == i.z_type { by_type(&Z_MOVES, k.hp_type) } else { 0 };
            }
            one |= r.z[n] != 0;
        }
        r.can_z = one && !struggle;
    }
    /// `runZPower`.
    pub fn run_z_power(&mut self, m: u8, p: P) {
        let id = self.m(m).id;
        let d = self.md(id);
        let fx = Fx::of(Eff::cn(cn::ZPOWER));
        if self.m(m).cat != Cat::Status {
            self.attr_last_move("[zeffect]");
            return;
        }
        if !d.z_boost.is_empty() {
            self.boost(d.z_boost, p, p, fx, false, false);
            return;
        }
        match d.z_effect {
            ZEffect::None => {}
            ZEffect::Heal => {
                self.heal(self.p(p).maxhp as f64, p, p, fx);
            }
            ZEffect::HealReplacement => {
                self.add_slot_condition(self.p(p).side, self.p(p).position, cn::HEALREPLACEMENT, p, self.mfx(m));
            }
            ZEffect::ClearNegativeBoost => {
                self.pm(p).boosts.iter_mut().for_each(|b| *b = (*b).max(0));
                add!(self, "|-clearnegativeboost|{}|[zeffect]", self.nm(p));
            }
            ZEffect::Redirect => {
                self.add_volatile(p, cn::FOLLOWME, p, fx);
            }
            ZEffect::Crit2 => {
                self.add_volatile(p, cn::FOCUSENERGY, p, fx);
            }
            ZEffect::Curse => {
                if self.has_type(p, ty::GHOST) {
                    self.heal(self.p(p).maxhp as f64, p, p, fx);
                } else {
                    self.boost(Boosts::of(&[(ATK, 1)]), p, p, fx, false, false);
                }
            }
        }
    }

    // ---- Dynamax ----

    /// `getMaxMove`: the Max Move, or 0.
    pub fn max_move(&self, id: u16, p: P) -> u16 {
        // 0: Recharge, which is no move and has no Max Move.
        if id == mv::STRUGGLE || id == 0 {
            return id;
        }
        let (k, d) = (self.p(p), self.md(id));
        if d.cat == Cat::Status {
            return mv::MAXGUARD;
        }
        if k.gigantamax && k.gmax != 0 && self.md(k.gmax).ty == d.ty { k.gmax } else { by_type(&MAX_MOVES, d.ty) }
    }
    /// `getActiveMaxMove`, by the type the active move has now.
    pub fn active_max_move(&mut self, m: u8, p: P) -> u8 {
        let a = *self.m(m);
        if a.id == mv::STRUGGLE {
            return m;
        }
        let k = self.p(p);
        let status = a.cat == Cat::Status;
        let id = if status {
            mv::MAXGUARD
        } else if k.gigantamax && k.gmax != 0 && self.md(k.gmax).ty == a.ty {
            k.gmax
        } else {
            by_type(&MAX_MOVES, a.ty)
        };
        let x = self.new_move(id);
        let bp = self.md(a.id).max_bp as i32;
        let n = self.mm(x);
        if !status {
            if !matches!(id, mv::GMAXDRUMSOLO | mv::GMAXFIREBALL | mv::GMAXHYDROSNIPE) {
                n.bp = bp;
            }
            n.cat = a.cat;
        }
        n.base_move = a.id;
        n.prio = a.prio;
        n.z_or_max = true;
        x
    }
    /// `maxMoveDisabled(baseMove)`.
    pub fn max_move_disabled(&self, id: u16, p: P) -> bool {
        self.p(p).slot(id).is_none_or(|s| s.pp == 0)
            || (self.md(id).cat == Cat::Status && (self.has_item(p, it::ASSAULTVEST) || self.has_vol(p, cn::TAUNT)))
    }
    /// `getDynamaxRequest`: whether it may Dynamax now (unless it has), and the Max Moves.
    pub fn dynamax_request(&self, p: P, r: &mut MoveReq) {
        let k = self.p(p);
        let on = self.has_vol(p, cn::DYNAMAX);
        if self.gen_ != 8 && !on {
            return;
        }
        let d = self.species(p);
        let can = self.gen_ == 8
            && !self.sides[k.side as usize].dynamax_used
            && !d.is_burst()
            && !self.dex.items[k.item as usize].z_crystal
            && k.can_mega == 0
            && !d.cannot_dynamax
            && !(k.illusion != NONE && self.species(k.illusion).cannot_dynamax);
        if !can && !on {
            return;
        }
        let mut one = false;
        let taunted = self.has_item(p, it::ASSAULTVEST) || self.has_vol(p, cn::TAUNT);
        for (n, s) in k.slots().iter().enumerate() {
            // `maxMoveDisabled`, without looking the slot up again.
            r.max[n] = (self.max_move(s.id, p), s.pp == 0 || (taunted && self.md(s.id).cat == Cat::Status));
            one |= !r.max[n].1;
        }
        r.has_max = one;
        r.can_dynamax = (one && can).then_some(true);
    }
}
