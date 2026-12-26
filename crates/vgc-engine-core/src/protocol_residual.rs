//! The residual's line order and faint timing.
//!
//! PS runs the end of turn as one `fieldEvent('Residual')`
//! (sim/battle.ts:484-567): it collects every handler of the field, each
//! side and each active, speed-sorts them with `speedSort` (a selection
//! sort that shuffles ties, :429-459) and runs `faintMessages` after each
//! handler, except one that just ended by duration (:515-521). The engine
//! runs the residuals family by family, so the log models PS's handler
//! list here and keys each residual line by its handler's position.
//!
//! Tied handlers (equal order, priority, speed and subOrder) are shuffled
//! by PS's PRNG. The engine does not draw that shuffle; a harness that
//! replays PS can hand the recorded results in through
//! [`Battle::protocol_set_oracle_shuffles`], otherwise ties keep PS's
//! collection order.
//!
//! Only reached while a protocol log is on.

use crate::battle::Battle;
use crate::side::SideRef;
use crate::protocol::{ResEntry, ResId, ResPlan};
use crate::pokemon::Status;

const NONE: i64 = 4_294_967_296;
/// `ResId::Pseudo` id for Fairy Lock, clear of the real subOrders.
const FAIRY_LOCK_RES: u8 = 0xF0;

/// Shuffle kinds handed in by a replaying harness.
pub const SHUFFLE_RESIDUAL: u8 = 0;
/// The weather's `eachEvent('Weather')` inside the residual.
pub const SHUFFLE_WEATHER: u8 = 1;

/// PS `comparePriority` (sim/battle.ts:404-411) on (order, priority,
/// speed, subOrder).
fn cmp(a: (i64, i64, i64, i64), b: (i64, i64, i64, i64)) -> std::cmp::Ordering {
    a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(b.2.cmp(&a.2)).then(a.3.cmp(&b.3))
}

/// PS `speedSort` (sim/battle.ts:429-459). `draw(start, end)` returns the
/// recorded `random(start, end)` of a tie shuffle, or `None` to keep order.
fn speed_sort<T: Copy>(list: &mut [T], key: impl Fn(&T) -> (i64, i64, i64, i64), draw: &mut impl FnMut(u32, u32) -> Option<u32>) {
    let n = list.len();
    let mut sorted = 0;
    let mut next: Vec<usize> = Vec::with_capacity(n);
    while sorted + 1 < n {
        next.clear();
        next.push(sorted);
        for i in sorted + 1..n {
            match cmp(key(&list[next[0]]), key(&list[i])) {
                std::cmp::Ordering::Less => {}
                std::cmp::Ordering::Greater => {
                    next.clear();
                    next.push(i);
                }
                std::cmp::Ordering::Equal => next.push(i),
            }
        }
        for (i, &index) in next.iter().enumerate() {
            if index != sorted + i {
                list.swap(sorted + i, index);
            }
        }
        let len = next.len();
        if len > 1 {
            // PRNG.shuffle (sim/prng.ts:150-158).
            let end = sorted + len;
            for start in sorted..end - 1 {
                if let Some(j) = draw(start as u32, end as u32) {
                    let j = j as usize;
                    if j != start && j < end {
                        list.swap(start, j);
                    }
                }
            }
        }
        sorted += len;
    }
}

/// Low key bits of a handler's lines that follow the faintMessages it ran
/// (`p_res_after_faints`): just past the faints' own 0x7FFF.
const AFTER_FAINTS: u32 = 0x8001;

impl Battle {
    /// A replaying harness's recorded tie shuffles: (turn, kind, a, b,
    /// result) for each `random(a, b)` of a residual `speedSort` shuffle,
    /// kind [`SHUFFLE_RESIDUAL`] or [`SHUFFLE_WEATHER`].
    pub fn protocol_set_oracle_shuffles(&mut self, shuffles: Vec<(u32, u8, u32, u32, u32)>) {
        if let Some(l) = self.protocol.log_mut() {
            l.oracle_shuffles = shuffles;
        }
    }

    /// PS `pokemon.speed` at the residual's updateSpeed: getActionSpeed,
    /// `10000 - speed` under Trick Room (sim/pokemon.ts getActionSpeed).
    pub(crate) fn p_res_speed(&self, side: SideRef, slot: u8) -> i64 {
        let Some(m) = self.side(side).active_mon(slot as usize) else { return 0 };
        let tw = self.side(side).conditions.speed_mods();
        let spe = crate::order::effective_speed(m, tw, self.effective_weather(), self.terrain) as i64;
        if self.trick_room_turns > 0 { 10000 - spe } else { spe }
    }

    /// The same as the residual's sort finds it: updateSpeed skips a fainted mon, which keeps the
    /// bare stat clearVolatile gave it, Trick Room or not. Champions' Trick Room makes the others'
    /// negative, so there it comes first (sim/battle.ts updateSpeed, sim/pokemon.ts setSpecies,
    /// data/mods/champions/scripts.ts getActionSpeed).
    pub(crate) fn p_res_start_speed(&self, side: SideRef, slot: u8) -> i64 {
        match self.side(side).active_mon(slot as usize) {
            Some(m) if !m.is_alive() => {
                let spe = m.transform_base.map_or(m.stats.spe, |b| b.stats.spe) as i64;
                if self.champions && self.trick_room_turns > 0 { 10000 + spe } else { spe }
            }
            _ => self.p_res_speed(side, slot),
        }
    }

    /// Take the next recorded shuffle draw of `kind` for this turn.
    fn p_take_shuffle(&mut self, kind: u8, a: u32, b: u32, ok: &mut bool) -> Option<u32> {
        if !*ok {
            return None;
        }
        let l = self.protocol.log_mut()?;
        let turn = l.cur_turn;
        let i = l.oracle_shuffles.iter().position(|&(t, k, ..)| t == turn && k == kind)?;
        let (_, _, sa, sb, r) = l.oracle_shuffles.remove(i);
        if (sa, sb) != (a, b) {
            // The modelled list disagrees with PS's: stop trusting the draws.
            *ok = false;
            return None;
        }
        Some(r)
    }

    /// PS's residual handler list for the current state, in collection
    /// order (fieldEvent, sim/battle.ts:490-506), then speed-sorted.
    fn p_res_plan(&mut self) -> ResPlan {
        use crate::pokemon::VolatileKind as V;
        let mut e: Vec<ResEntry> = Vec::with_capacity(32);
        let push = |e: &mut Vec<ResEntry>, k: (i64, i64, i64, i64), id: ResId, ends: bool, skip: bool| {
            e.push(ResEntry { k, id, flushes: !ends && !skip });
        };
        // Field: pseudo-weathers, weather, terrain (onFieldResidual + duration).
        for (turns, sub) in [(self.trick_room_turns, 1u8), (self.gravity_turns, 2), (self.wonder_room_turns, 5), (self.magic_room_turns, 6)] {
            if turns > 0 {
                push(&mut e, (27, 0, 0, sub as i64), ResId::Pseudo(sub), turns == 1, false);
            }
        }
        // Fairy Lock (no onFieldResidualOrder; silent): its own id, it never
        // starts a handler of its own (`p_res`).
        if self.fairy_lock_turns > 0 {
            push(&mut e, (NONE, 0, 0, 5), ResId::Pseudo(FAIRY_LOCK_RES), self.fairy_lock_turns == 1, false);
        }
        if self.echoed_voice.turns > 0 {
            push(&mut e, (NONE, 0, 0, 5), ResId::Pseudo(FAIRY_LOCK_RES), self.echoed_voice.turns == 1, false);
        }
        if self.weather != crate::weather::Weather::None {
            push(&mut e, (1, 0, 0, 5), ResId::Weather, self.weather_turns == 1, false);
        }
        if self.terrain != crate::terrain::Terrain::None {
            push(&mut e, (27, 0, 0, 7), ResId::Terrain, self.terrain_turns == 1, false);
        }
        let grassy = matches!(self.terrain, crate::terrain::Terrain::Grassy);
        let n_active = self.format().active_count().min(2);
        for side in [SideRef::P1, SideRef::P2] {
            let s = side as u8;
            let c = self.side(side).conditions;
            #[allow(unused_mut)]
            let mut conds = [
                (c.reflect_turns, 1u8),
                (c.light_screen_turns, 2),
                (c.safeguard_turns, 3),
                (c.mist_turns, 4),
                (c.tailwind_turns, 5),
                (c.aurora_veil_turns, 10),
                (c.water_pledge_turns, 7),
                (c.fire_pledge_turns, 8),
                (c.grass_pledge_turns, 9),
            ];
            // In the order they went up (PS sideConditions key order).
            #[cfg(feature = "ps-rng")]
            {
                let mut keyed = [(0u8, 0usize); 9];
                for (i, k) in keyed.iter_mut().enumerate() {
                    *k = (if i < 6 { c.res_order[i] } else { c.pledge_order[i - 6] }, i);
                }
                keyed.sort();
                let base = conds;
                for (dst, &(_, i)) in conds.iter_mut().zip(keyed.iter()) {
                    *dst = base[i];
                }
            }
            for (turns, sub) in conds {
                if turns > 0 {
                    push(&mut e, (26, 0, 0, sub as i64), ResId::Side(s, sub), turns == 1, false);
                }
            }
            for on in [c.wide_guard_this_turn, c.quick_guard_this_turn, c.mat_block_this_turn, c.crafty_shield_this_turn] {
                if on {
                    push(&mut e, (NONE, 0, 0, 4), ResId::Side(s, 255), true, false);
                }
            }
            for slot in 0..n_active as u8 {
                let Some(m) = self.side(side).active_mon(slot as usize) else { continue };
                let spe = self.p_res_start_speed(side, slot);
                let idx = self.side(side).active[slot as usize];
                // A mon whose `|faint|` already printed is `fainted`: its
                // handlers are skipped after the sort (sim/battle.ts:512-514).
                let skip = self.p_faint_logged(side, idx);
                let mon = |order: u8, sub: u8| ResId::Mon(s, slot, order, sub);
                // Its status handler stays on the list until checkFainted sets
                // 'fnt' (sim/battle.js:2066-2073), at the end of the turn's last
                // action: it takes part in the sort, then is skipped.
                #[cfg(feature = "ps-rng")]
                let fnt = !m.is_alive() && (idx as usize) < 8 && self.ps_status_fnt[side as usize] & (1 << idx) != 0;
                #[cfg(not(feature = "ps-rng"))]
                let fnt = skip;
                match m.status {
                    _ if fnt => {}
                    Status::Burn => push(&mut e, (10, 0, spe, 0), mon(10, 0), false, skip),
                    Status::Poison | Status::Toxic => push(&mut e, (9, 0, spe, 0), mon(9, 0), false, skip),
                    _ => {}
                }
                if !skip {
                    let vols = m.volatiles;
                    // The volatiles without an order stand where they were added, as in `ps_residual_ties`:
                    // the sort swaps them out of the way, which moves the others.
                    let recharge_at = if m.must_recharge { m.recharge_after.min(vols.len) } else { u8::MAX };
                    #[allow(unused_mut)]
                    let (mut charges, mut charge_at) = ((m.charging_turns > 0) as u16 + (m.semi_invuln != 0) as u16, vols.len);
                    #[cfg(feature = "ps-rng")]
                    if (idx as usize) < 8 {
                        // A released two-turn move's `twoturnmove` and the duration-1 ones too: no line, same sort.
                        charges += (self.ps_twoturn_release[side as usize] >> idx & 1) as u16 + self.ps_charge_volatiles(side, idx as usize);
                        charge_at = vols.after_residual((self.ps_charge_after[side as usize] >> (4 * idx) & 15) as u8);
                    }
                    for i in 0..=vols.len {
                        if i == charge_at {
                            for _ in 0..charges {
                                push(&mut e, (NONE, 0, spe, 2), mon(255, 2), false, false);
                            }
                        }
                        if i == recharge_at {
                            push(&mut e, (NONE, 0, spe, 2), mon(255, 2), false, false);
                        }
                        if i == vols.len {
                            break;
                        }
                        let v = &vols.items[i as usize];
                        let (order, ends) = match v.kind {
                            V::Stall if v.payload & 0xFF == 0 => continue,
                            V::Taunt => (15, m.taunt_turns() == 1),
                            V::Disable => (17, m.disable_turns() == 1),
                            V::Yawn => (23, v.turns_remaining <= 1),
                            V::HealBlock => (20, m.heal_block_turns() == 1),
                            V::Embargo => (21, v.turns_remaining == 1),
                            V::LeechSeed => (8, false),
                            V::Curse => (12, false),
                            V::Nightmare => (11, false),
                            V::PerishSong => (24, m.perish_turns() <= 1),
                            V::Ingrain => (7, false),
                            V::AquaRing => (6, false),
                            V::MagnetRise => (18, v.turns_remaining == 1),
                            V::Telekinesis => (19, v.turns_remaining == 1),
                            V::Roost => (25, true),
                            V::SyrupBomb => (14, v.turns_remaining == 1),
                            V::SaltCure => (13, false),
                            V::Encore => (16, {
                                let locked = m.encored_move_slot() as usize;
                                m.encore_turns() == 1 || m.pp.get(locked).copied().unwrap_or(0) == 0
                            }),
                            V::ThroatChop => (22, m.throat_chop_turns() == 1),
                            V::PartialTrap => (13, (v.payload & 0xFF) <= 1),
                            V::Octolock => (14, false),
                            // stall: duration 2, refreshed by each use
                            // (data/conditions.ts stall).
                            V::Stall => (NONE, !m.used_stall_this_turn()),
                            V::PowderShield | V::LaserFocus | V::Endure
                            | V::HelpingHand | V::Flinch | V::Protect | V::Redirect
                            | V::BeakBlast => (NONE, true),
                            // Silent durations, Lock-On's 2, Ally Switch's 2 and
                            // Electrify's 1: a handler that doesn't end runs
                            // resolveFaints (data/moves.ts lockon, allyswitch,
                            // electrify; sim/battle.ts fieldEvent).
                            V::LockOn | V::Electrify | V::AllySwitch | V::FuryCutter | V::Rollout => (NONE, v.turns_remaining <= 1),
                            _ => continue,
                        };
                        let order = order as i64;
                        push(&mut e, (order, 0, spe, 2), mon(order.min(255) as u8, 2), ends, false);
                    }
                    // Uproar is a volatile with its own onResidual, not a
                    // lockedmove (data/moves.ts uproar).
                    let uproar = m.volatiles.has(V::Uproar);
                    if uproar {
                        let ends = m.volatiles.get(V::Uproar).is_some_and(|v| v.payload <= 1);
                        push(&mut e, (28, 0, spe, 1), mon(28, 1), ends, false);
                    }
                    // lockedmove's duration runs out at this residual when the
                    // user did not move again (`Battle::locked_move_residual`):
                    // that handler ends, with no faintMessages after it.
                    if m.lockin_turns > 0 && !uproar && !m.volatiles.has(V::Rollout) {
                        push(&mut e, (NONE, 0, spe, 2), mon(255, 2), m.lockin_turns == 1, false);
                    }
                }
                // The ability, a suppressed one too, then the item (sim/battle.ts:1117-1130).
                let ability = match crate::ability::current_ability(m) {
                    vgc_engine_data::ability_id::HEALER | vgc_engine_data::ability_id::HYDRATION | vgc_engine_data::ability_id::SHEDSKIN => Some((5u8, 3u8)),
                    vgc_engine_data::ability_id::BADDREAMS | vgc_engine_data::ability_id::CUDCHEW | vgc_engine_data::ability_id::HARVEST
                    | vgc_engine_data::ability_id::MOODY | vgc_engine_data::ability_id::PICKUP | vgc_engine_data::ability_id::SLOWSTART
                    | vgc_engine_data::ability_id::SPEEDBOOST => Some((28, 2)),
                    vgc_engine_data::ability_id::HUNGERSWITCH | vgc_engine_data::ability_id::OPPORTUNIST | vgc_engine_data::ability_id::ZENMODE
                    | vgc_engine_data::ability_id::SCHOOLING | vgc_engine_data::ability_id::SHIELDSDOWN | vgc_engine_data::ability_id::POWERCONSTRUCT => Some((29, 7)),
                    _ => None,
                };
                if let Some((o, sub)) = ability {
                    push(&mut e, (o as i64, 0, spe, sub as i64), mon(o, sub), false, skip);
                }
                let item = match m.item_id {
                    vgc_engine_data::item_id::LEFTOVERS | vgc_engine_data::item_id::BLACKSLUDGE => Some((5u8, 4u8)),
                    vgc_engine_data::item_id::FLAMEORB | vgc_engine_data::item_id::TOXICORB | vgc_engine_data::item_id::STICKYBARB => Some((28, 3)),
                    vgc_engine_data::item_id::EJECTPACK | vgc_engine_data::item_id::MIRRORHERB | vgc_engine_data::item_id::WHITEHERB => Some((29, 8)),
                    _ => None,
                };
                if let Some((o, sub)) = item {
                    push(&mut e, (o as i64, 0, spe, sub as i64), mon(o, sub), false, skip);
                }
                // Micle Berry's onResidual has no order (data/items.ts micleberry).
                if m.item_id == vgc_engine_data::item_id::MICLEBERRY {
                    push(&mut e, (NONE, 0, spe, 8), mon(255, 8), false, skip);
                }
                if m.micle_next_move && !skip {
                    push(&mut e, (NONE, 0, spe, 2), mon(255, 2), m.micle_turns <= 1, false);
                }
                // Slot conditions (Wish 4, Future Sight 3; subOrder 3) end
                // by duration when they land; never skipped.
                // (A future move's hit loop runs its own faintMessages, data/conditions.ts
                // futuremove onEnd.)
                let wish = self.wish_pending[side as usize][slot as usize];
                let wish_first = self.wish_before_future(side, slot as usize);
                if let Some(w) = wish.filter(|_| wish_first) {
                    push(&mut e, (4, 0, spe, 3), mon(4, 3), w.turns <= 1, false);
                }
                if self.future_pending[side as usize][slot as usize].is_some() {
                    push(&mut e, (3, 0, spe, 3), mon(3, 3), false, false);
                }
                if let Some(w) = wish.filter(|_| !wish_first) {
                    push(&mut e, (4, 0, spe, 3), mon(4, 3), w.turns <= 1, false);
                }
                // The Fire Pledge side condition's per-mon onResidual (5, subOrder 1).
                if c.fire_pledge_turns > 0 {
                    push(&mut e, (5, 0, spe, 1), mon(5, 1), false, skip);
                }
                // Grassy Terrain's per-mon onResidual (5, subOrder 2).
                if grassy {
                    push(&mut e, (5, 0, spe, 2), mon(5, 2), false, skip);
                }
            }
        }
        let mut ok = true;
        let mut list = e;
        {
            // Collect the draws up front to keep the borrow simple.
            let turn = self.protocol.log().map_or(0, |l| l.cur_turn);
            let pending: Vec<(u32, u32, u32)> = self
                .protocol
                .log()
                .map(|l| l.oracle_shuffles.iter().filter(|&&(t, k, ..)| t == turn && k == SHUFFLE_RESIDUAL).map(|&(_, _, a, b, r)| (a, b, r)).collect())
                .unwrap_or_default();
            let mut it = pending.into_iter();
            let mut draw = |a: u32, b: u32| -> Option<u32> {
                if !ok {
                    return None;
                }
                let (sa, sb, r) = it.next()?;
                if (sa, sb) != (a, b) {
                    ok = false;
                    return None;
                }
                Some(r)
            };
            speed_sort(&mut list, |x| x.k, &mut draw);
        }
        // `ps-rng`: the engine runs the residual's per-mon handlers in the
        // order its own sort of PS's list gave (`Battle::ps_residual_ties`);
        // tied handlers print in that same order.
        #[cfg(feature = "ps-rng")]
        if self.rng.is_ps() {
            let seq = self.ps_res_seq;
            let rank = |x: &ResEntry| -> usize {
                match x.id {
                    ResId::Mon(s, sl, o, sub) => {
                        let pos = s * 2 + sl.min(1);
                        seq.e[..seq.n as usize].iter().position(|e| e[1] == pos && e[2] == o && e[3] == sub).unwrap_or(usize::MAX)
                    }
                    ResId::Side(s, sub) if sub != 255 => {
                        seq.e[..seq.n as usize].iter().position(|e| e[1] == s && e[2] == 26 && e[3] == sub).unwrap_or(usize::MAX)
                    }
                    _ => usize::MAX,
                }
            };
            let mut i = 0;
            while i < list.len() {
                let mut j = i + 1;
                while j < list.len() && cmp(list[j].k, list[i].k) == std::cmp::Ordering::Equal {
                    j += 1;
                }
                if j - i > 1 {
                    list[i..j].sort_by_key(|x| rank(x));
                }
                i = j;
            }
        }
        if let Some(l) = self.protocol.log_mut() {
            let turn = l.cur_turn;
            l.oracle_shuffles.retain(|&(t, k, ..)| !(t == turn && k == SHUFFLE_RESIDUAL));
        }
        ResPlan { entries: list, each_rank: [[0; 2]; 2] }
    }

    /// The weather's eachEvent('Weather') order over the living actives
    /// (sim/battle.ts eachEvent -> speedSort).
    fn p_res_weather_order(&mut self) -> [[u8; 2]; 2] {
        let mut actives: Vec<(SideRef, u8, i64)> = Vec::with_capacity(4);
        for side in [SideRef::P1, SideRef::P2] {
            for slot in 0..self.format().active_count().min(2) as u8 {
                // (One Revival Blessing brought back this turn is among them.)
                if self.revive_waiting & (1 << (side as u8 * 2 + slot)) != 0 || self.side(side).active_mon(slot as usize).is_some_and(|m| m.is_alive()) {
                    actives.push((side, slot, self.p_res_speed(side, slot)));
                }
            }
        }
        let mut ok = true;
        let mut draws: Vec<(u32, u32)> = Vec::new();
        // Pre-sort to learn which draws the sort needs, then fetch them in order.
        {
            let mut probe = actives.clone();
            speed_sort(&mut probe, |x| (0, 0, x.2, 0), &mut |a, b| {
                draws.push((a, b));
                None
            });
        }
        let mut got: Vec<Option<u32>> = Vec::with_capacity(draws.len());
        for &(a, b) in &draws {
            got.push(self.p_take_shuffle(SHUFFLE_WEATHER, a, b, &mut ok));
        }
        let mut gi = got.into_iter();
        speed_sort(&mut actives, |x| (0, 0, x.2, 0), &mut |_, _| gi.next().flatten());
        let mut rank = [[0u8; 2]; 2];
        for (i, &(s, sl, _)) in actives.iter().enumerate() {
            rank[s as usize][sl as usize] = i as u8;
        }
        rank
    }

    /// Recompute the weather's eachEvent order once its draws are known
    /// (`ps-rng`: the engine draws them after the residual window opened).
    pub(crate) fn p_res_refresh_weather_order(&mut self) {
        if !self.plog() || self.protocol.log().is_none_or(|l| l.res_plan.is_none()) {
            return;
        }
        let rank = self.p_res_weather_order();
        if let Some(plan) = self.protocol.log_mut().and_then(|l| l.res_plan.as_deref_mut()) {
            plan.each_rank = rank;
        }
    }

    /// Open the residual window and model PS's handler order.
    #[inline(always)]
    pub(crate) fn p_res_open(&mut self) {
        if self.plog() {
            self.p_res_open_cold();
        }
    }

    #[cold]
    #[inline(never)]
    fn p_res_open_cold(&mut self) {
        let mut plan = self.p_res_plan();
        if self.weather != crate::weather::Weather::None && self.weather_turns != 1 {
            plan.each_rank = self.p_res_weather_order();
        }
        if let Some(l) = self.protocol.log_mut() {
            l.window_open();
            l.res_plan = Some(Box::new(plan));
        }
    }

    /// The plan position of a handler, or a position between handlers for
    /// one the plan does not list.
    fn p_res_pos(&self, id: ResId, k: (i64, i64, i64, i64)) -> u32 {
        let Some(plan) = self.protocol.log().and_then(|l| l.res_plan.as_deref()) else { return 0 };
        let found = plan.entries.iter().position(|x| match (x.id, id) {
            (ResId::Mon(s1, sl1, o1, sub1), ResId::Mon(s2, sl2, o2, sub2)) => {
                s1 == s2 && sl1 == sl2 && o1 == o2 && (sub2 == 0 || sub1 == sub2)
            }
            (a, b) => a == b,
        });
        match found {
            Some(p) => ((p as u32) + 1) << 16,
            None => {
                let p = plan.entries.iter().position(|x| cmp(x.k, k) == std::cmp::Ordering::Greater).unwrap_or(plan.entries.len());
                ((p as u32) << 16) | 0x8000
            }
        }
    }

    fn p_res_set_key(&mut self, key: u32) {
        if let Some(w) = self.protocol.log_mut().and_then(|l| l.window.as_deref_mut()) {
            w.key = key;
        }
    }

    /// Start a residual handler of a field effect (`mon` None) or a mon.
    #[inline(always)]
    pub(crate) fn p_res(&mut self, order: u8, sub: u8, mon: Option<(SideRef, u8)>) {
        if self.plog() {
            self.p_res_cold(order, sub, mon);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_res_cold(&mut self, order: u8, sub: u8, mon: Option<(SideRef, u8)>) {
        let (id, k) = match mon {
            Some((s, sl)) => (ResId::Mon(s as u8, sl, order, sub), (order as i64, 0, self.p_res_speed(s, sl), sub as i64)),
            None => match (order, sub) {
                (1, _) => (ResId::Weather, (1, 0, 0, 5)),
                (27, 7) => (ResId::Terrain, (27, 0, 0, 7)),
                (27, s) => (ResId::Pseudo(s), (27, 0, 0, s as i64)),
                (o, s) => (ResId::Pseudo(s), (o as i64, 0, 0, s as i64)),
            },
        };
        let key = self.p_res_pos(id, k);
        self.p_res_set_key(key);
    }

    /// The rest of a mon's residual handler, after the faintMessages its hit ran
    /// (a future move's hit loop): Life Orb's recoil follows the target's `|faint|`.
    pub(crate) fn p_res_after_faints(&mut self, order: u8, sub: u8, side: SideRef, slot: u8) {
        if self.plog() {
            let k = (order as i64, 0, self.p_res_speed(side, slot), sub as i64);
            let key = self.p_res_pos(ResId::Mon(side as u8, slot, order, sub), k);
            if key & 0x8000 == 0 {
                // The faints print under the first flushing entry from this one on
                // (`p_res_close`): stay right behind them.
                let pos = (key >> 16) as usize - 1;
                let q = self.protocol.log().and_then(|l| l.res_plan.as_deref())
                    .and_then(|plan| plan.entries.get(pos..).and_then(|e| e.iter().position(|x| x.flushes)))
                    .map_or(pos, |i| pos + i);
                self.p_res_set_key(((q as u32 + 1) << 16) | AFTER_FAINTS);
            }
        }
    }

    /// Key the lines of a handler's resolveFaints Faint event (Receiver,
    /// Soul-Heart) right behind the faints `p_res_close` prints for that
    /// handler. Returns the handler's own key, to restore afterwards.
    pub(crate) fn p_res_faint_event_key(&mut self) -> Option<u32> {
        if !self.plog() {
            return None;
        }
        let l = self.protocol.log()?;
        let plan = l.res_plan.as_deref()?;
        let key = l.window.as_deref()?.key;
        let pos = (key >> 16) as usize;
        let from = if key & 0x8000 != 0 && key & 0xF000 != 0xF000 { pos } else { pos.saturating_sub(1) };
        let flush = (from..plan.entries.len()).find(|&i| plan.entries[i].flushes)?;
        self.p_res_set_key(((flush as u32 + 1) << 16) | 0x8000);
        Some(key)
    }

    pub(crate) fn p_res_restore_key(&mut self, key: Option<u32>) {
        if let Some(k) = key {
            self.p_res_set_key(k);
        }
    }

    /// Whether the mon in `slot`, taken to 0 HP earlier in this residual, still
    /// runs its handler `(order, sub)`. fieldEvent skips a handler only once its
    /// holder is `fainted`, which faintMessages sets, and a duration that runs
    /// out (Perish Song's count) is followed by none (sim/battle.ts fieldEvent:
    /// `continue` after `handler.end`). True while no handler between the one
    /// that queued the faint and this one runs faintMessages. Log-only: what
    /// such a handler does to a mon about to faint leaves no state behind.
    pub(crate) fn p_res_faint_pending(&self, side: SideRef, slot: u8, order: u8, sub: u8) -> bool {
        let Some(l) = self.protocol.log() else { return false };
        let Some(plan) = l.res_plan.as_deref() else { return false };
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        let Some(qi) = l.faint_queue.iter().position(|&q| q == (side as u8, idx)) else { return false };
        let k = l.faint_keys.get(qi).copied().unwrap_or(0);
        let pos = (k >> 16) as usize;
        // As in `p_res_close`: handler `pos - 1`, or the one after a line between handlers.
        let from = if k & 0x8000 != 0 && k & 0xF000 != 0xF000 { pos } else { pos.saturating_sub(1) };
        let here = plan.entries.iter().position(|x| {
            matches!(x.id, ResId::Mon(s, sl, o, sb) if s == side as u8 && sl == slot && o == order && sb == sub)
        });
        match here {
            Some(here) if here >= from => !plan.entries[from..here].iter().any(|e| e.flushes),
            _ => false,
        }
    }

    /// Start a side condition's residual handler (onSideResidualOrder 26).
    #[inline(always)]
    pub(crate) fn p_res_side(&mut self, side: SideRef, sub: u8) {
        if self.plog() {
            self.p_res_side_cold(side, sub);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_res_side_cold(&mut self, side: SideRef, sub: u8) {
        let key = self.p_res_pos(ResId::Side(side as u8, sub), (26, 0, 0, sub as i64));
        self.p_res_set_key(key);
    }

    /// A per-mon line of the weather's eachEvent('Weather'), in that
    /// event's speed order, inside the weather handler.
    #[inline(always)]
    pub(crate) fn p_res_each(&mut self, _order: u8, _sub: u8, side: SideRef, slot: u8) {
        if self.plog() {
            self.p_res_each_cold(_order, _sub, side, slot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_res_each_cold(&mut self, _order: u8, _sub: u8, side: SideRef, slot: u8) {
        let base = self.p_res_pos(ResId::Weather, (1, 0, 0, 5));
        let rank = self.protocol.log().and_then(|l| l.res_plan.as_deref()).map_or(0, |p| p.each_rank[side as usize][(slot as usize).min(1)]);
        self.p_res_set_key(base | ((rank as u32 + 1) << 8));
    }

    /// The weather handler's trailing Update (berries).
    #[inline(always)]
    pub(crate) fn p_res_update(&mut self, _order: u8) {
        if self.plog() {
            self.p_res_update_cold(_order);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_res_update_cold(&mut self, _order: u8) {
        let base = self.p_res_pos(ResId::Weather, (1, 0, 0, 5));
        // Below the handler's faints (`0x7FFF`): eachEvent('Weather') runs its
        // Update before fieldEvent's faintMessages (sim/battle.ts eachEvent, fieldEvent).
        self.p_res_set_key(base | 0x7000);
    }

    /// Close the residual: each faint prints after the first handler at or
    /// after its own that runs faintMessages; one with none left waits
    /// for the faintMessages after `|upkeep|`.
    #[inline(always)]
    pub(crate) fn p_res_close(&mut self) {
        if self.plog() {
            self.p_res_close_cold();
        }
    }

    #[cold]
    #[inline(never)]
    fn p_res_close_cold(&mut self) {
        for side in [SideRef::P1, SideRef::P2] {
            for slot in 0..self.format().active_count() as u8 {
                self.p_queue_faint_if_down(side, slot);
            }
        }
        let Some(plan) = self.protocol.log_mut().and_then(|l| l.res_plan.take()) else {
            self.p_faint_messages();
            if let Some(l) = self.protocol.log_mut() {
                l.window_close();
            }
            return;
        };
        let (queue, keys) = match self.protocol.log_mut() {
            Some(l) => (std::mem::take(&mut l.faint_queue), std::mem::take(&mut l.faint_keys)),
            None => return,
        };
        // Handler `pos - 1` (keys are position + 1); a line between
        // handlers belongs to the one after it.
        let froms: Vec<usize> = keys
            .iter()
            .map(|&k| {
                let pos = (k >> 16) as usize;
                // A handler's own lines after the faintMessages its hit ran
                // (`p_res_after_faints`) still belong to it.
                if k & 0x8000 != 0 && k & 0xF000 != 0xF000 && k & 0xFFFF != AFTER_FAINTS { pos } else { pos.saturating_sub(1) }
            })
            .collect();
        // (flush position, faint key, entry)
        let mut groups: Vec<(Option<usize>, u32, (u8, u8))> = queue.into_iter().zip(keys).map(|(q, k)| (None, k, q)).collect();
        // Walk the handlers in order: one flushes every faint queued at or
        // before it, unless its holder already fainted at an earlier flush
        // (fieldEvent skips a `fainted` holder's handler, sim/battle.ts:517).
        let mut fainted: Vec<(u8, u8)> = Vec::new();
        for (i, e) in plan.entries.iter().enumerate() {
            if !e.flushes {
                continue;
            }
            if let ResId::Mon(s, sl, ..) = e.id {
                let idx = self.side(if s == 0 { SideRef::P1 } else { SideRef::P2 }).active.get(sl as usize).copied().unwrap_or(255);
                if fainted.contains(&(s, idx)) {
                    continue;
                }
            }
            for (g, &from) in groups.iter_mut().zip(froms.iter()) {
                if g.0.is_none() && from <= i {
                    g.0 = Some(i);
                    fainted.push(g.2);
                }
            }
        }
        groups.sort_by_key(|&(f, k, _)| (f.map_or(usize::MAX, |f| f), k));
        let mut later: Vec<(u32, (u8, u8))> = Vec::new();
        let mut i = 0;
        while i < groups.len() {
            let Some(q) = groups[i].0 else {
                later.extend(groups[i..].iter().map(|&(_, k, e)| (k, e)));
                break;
            };
            let mut j = i;
            // A faint queued after the handler's own inner faintMessages prints
            // at the handler's end, behind those lines (Life Orb's recoil
            // after a future move's hit).
            let late = |g: &(Option<usize>, u32, (u8, u8))| g.1 >> 16 == q as u32 + 1 && g.1 & 0xFFFF == AFTER_FAINTS;
            let is_late = late(&groups[i]);
            // Below a line between this handler and the next (`p_res_pos`).
            let key = ((q as u32 + 1) << 16) | if is_late { AFTER_FAINTS + 1 } else { 0x7FFF };
            self.p_res_set_key(key);
            if let Some(l) = self.protocol.log_mut() {
                while j < groups.len() && groups[j].0 == Some(q) && late(&groups[j]) == is_late {
                    l.faint_queue.push(groups[j].2);
                    l.faint_keys.push(groups[j].1);
                    j += 1;
                }
            }
            self.p_faint_print(false, true);
            // Magic Room's end (27) names its setter as it is after these faints
            // (data/moves.ts magicroom onFieldEnd, sim/pokemon.ts toString).
            let setter = self.protocol.log().and_then(|l| l.magic_room_holder);
            if groups[i..j].iter().any(|g| Some(g.2) == setter) {
                let of = self.p_magic_room_source();
                for (k, e) in self.protocol.log_mut().and_then(|l| l.window.as_deref_mut()).into_iter().flat_map(|w| w.entries.iter_mut()) {
                    if let crate::protocol::WinEntry::Line(x) = e {
                        if *k > key && x.starts_with("|-fieldend|move: Magic Room|") {
                            *x = format!("|-fieldend|move: Magic Room|[of] {of}");
                        }
                    }
                }
            }
            // faintMessages' checkWin: the battle ends here, and nothing a
            // later handler did prints.
            let last = self.protocol.log().and_then(|l| l.last_faint).map(|s| if s == 0 { SideRef::P1 } else { SideRef::P2 });
            if self.p_winner(last).is_some() {
                if let Some(w) = self.protocol.log_mut().and_then(|l| l.window.as_deref_mut()) {
                    // The handler's own lines after its faintMessages still print:
                    // futuremove's checkWin comes last (data/conditions.ts).
                    w.entries.retain(|(k, _)| *k <= key || *k == (key & !0xFFFF) | AFTER_FAINTS);
                }
                let mut late = Vec::new();
                if let Some(l) = self.protocol.log_mut().filter(|l| l.future_win_first) {
                    if let Some(w) = l.window.as_deref_mut() {
                        w.entries.retain(|e| {
                            let crate::protocol::WinEntry::Line(x) = &e.1 else { return true };
                            let update = x.starts_with("|-end|") && x.ends_with("|[silent]") && e.0 == (key & !0xFFFF) | AFTER_FAINTS;
                            if update {
                                late.push(x.clone());
                            }
                            !update
                        });
                    }
                }
                self.p_check_win(last);
                // (The win closed the window.)
                if let Some(l) = self.protocol.log_mut() {
                    for x in late {
                        l.push_past_end(x);
                    }
                }
                return;
            }
            i = j;
        }
        if let Some(l) = self.protocol.log_mut() {
            l.window_close();
            for (k, e) in later {
                l.faint_queue.push(e);
                l.faint_keys.push(k);
            }
            l.res_hold_faints = !l.faint_queue.is_empty();
        }
    }

    /// `|upkeep|`, then the faintMessages the residual left for after it.
    #[inline(always)]
    pub(crate) fn p_upkeep(&mut self) {
        if self.plog() {
            self.p_upkeep_cold();
        }
    }

    #[cold]
    #[inline(never)]
    fn p_upkeep_cold(&mut self) {
        self.p_push("|upkeep".to_string());
        if let Some(l) = self.protocol.log_mut() {
            l.res_hold_faints = false;
        }
        self.p_faint_messages();
    }
}
