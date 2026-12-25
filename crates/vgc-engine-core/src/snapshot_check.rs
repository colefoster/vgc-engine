//! Bounds checks on a deserialized battle.
//!
//! A corrupted snapshot can still decode: the bytes of an id or an index are
//! free to hold anything. The engine indexes its tables and teams with them, so
//! a loader calls [`Battle::check_snapshot`] first.

use vgc_engine_data as data;

use crate::battle::Battle;
use crate::pokemon::{Pokemon, TransformBase, VolatileKind, BORROWED_EMPTY, METRONOME_GONE};
use crate::side::Side;

fn check(ok: bool, what: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(format!("corrupted battle: bad {what}")) }
}

/// An id of a table with `len` rows, or `u16::MAX` for none.
fn id(v: u16, len: usize) -> bool {
    v == u16::MAX || (v as usize) < len
}

/// A type code, or one of the sentinels (254 typeless, 255 none / Stellar).
fn type_code(t: u8) -> bool {
    t < 18 || t >= 254
}

fn moves(ids: &[u16]) -> bool {
    ids.iter().all(|&m| id(m, data::MOVES.len()))
}

fn check_mon(m: &Pokemon, team: usize) -> Result<(), String> {
    let species = data::SPECIES.len();
    check((m.species_id as usize) < species && id(m.set_species_id, species), "species")?;
    check((1..=100).contains(&m.level), "level")?;
    check(moves(&m.moves) && moves(&[m.last_move_id, m.last_called_move]), "move")?;
    check(m.metronome_move == METRONOME_GONE || moves(&[m.metronome_move]), "move")?;
    check(m.borrowed_slot.0 == BORROWED_EMPTY || moves(&[m.borrowed_slot.0]), "move")?;
    let abilities = [m.ability_id, m.ability_override, m.set_ability_id];
    check(abilities.iter().all(|&a| id(a, data::ABILITIES.len())), "ability")?;
    check([m.item_id, m.consumed_item, m.cud_chew_berry].iter().all(|&i| id(i, data::ITEMS.len())), "item")?;
    check((m.nature_id as usize) < 25, "nature")?;
    check(m.stats.hp > 0 && m.current_hp <= m.stats.hp, "HP")?;
    check(m.boosts.iter().chain(&m.foe_boosts_pending).all(|b| (-12..=12).contains(b)), "stat stage")?;
    let types = [m.type_override[0], m.type_override[1], m.added_type, m.tera_type, m.pledge_type];
    check(types.into_iter().all(type_code), "type")?;
    check(m.mimic.slot < 4 || m.mimic.slot == 255, "Mimic slot")?;
    let slots = [m.last_used_move_slot, m.charging_move_slot, m.lockin_move_slot];
    check(slots.iter().all(|&s| s <= 4 || s == 255), "move slot")?;
    check(m.illusion == 255 || (m.illusion as usize) < team, "Illusion")?;
    if let Some(TransformBase { species_id, ability_id, stats, moves: base, .. }) = &m.transform_base {
        let known = (*species_id as usize) < species && id(*ability_id, data::ABILITIES.len()) && moves(base);
        check(known && stats.hp > 0, "Transform base")?;
    }
    let v = &m.volatiles;
    check(v.len as usize <= v.items.len(), "volatile count")?;
    let held = &v.items[..v.len as usize];
    let present = held.iter().fold(0u64, |p, x| p | 1 << x.kind as u8);
    check(present == v.present && held.iter().all(|x| x.kind != VolatileKind::None), "volatile")
}

fn check_side(s: &Side) -> Result<(), String> {
    check((1..=6).contains(&s.team.len()), "team size")?;
    // A team too short for doubles leaves its second slot pointing past the end.
    check(s.active.iter().enumerate().all(|(k, &a)| a == 255 || (a as usize) < s.team.len() || a as usize == k), "active slot")?;
    let mut order = s.ps_order;
    order.sort_unstable();
    check(order == [0, 1, 2, 3, 4, 5], "team order")?;
    s.team.iter().try_for_each(|m| check_mon(m, s.team.len()))
}

impl Battle {
    /// `Err` when an id, index or count in the battle is out of range, naming the
    /// first one found. A battle that passes can be stepped and queried.
    pub fn check_snapshot(&self) -> Result<(), String> {
        check(self.p1.format == self.config.format && self.p2.format == self.config.format, "format")?;
        check_side(&self.p1)?;
        check_side(&self.p2)?;
        check(moves(&[self.last_move_any, self.last_move_before]), "last move")?;
        for f in self.future_pending.iter().flatten().flatten() {
            let team = if f.source_side == 0 { &self.p1.team } else { &self.p2.team };
            let known = f.source_side < 2 && (f.source_team_idx as usize) < team.len();
            check(known && (f.move_id as usize) < data::MOVES.len(), "Future Sight")?;
        }
        check(self.fling_pending.is_none_or(|(_, slot, item)| slot < 2 && id(item, data::ITEMS.len())), "Fling")
    }
}
