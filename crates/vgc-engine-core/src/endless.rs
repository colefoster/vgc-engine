//! Endless Battle Clause and the 1,000-turn limit (sim/battle.ts endTurn,
//! maybeTriggerEndlessBattleClause). A battle past turn 100 ends when every side's
//! actives are stale, one of them by a foe's doing, and a side has nobody fresh to send in.
//! Bulbapedia has no page for it: <https://dex.pokemonshowdown.com/articles/battlerules#endlessbattleclause>.

use serde::{Deserialize, Serialize};

use crate::battle::Battle;
use crate::data;
use crate::pokemon::Pokemon;
use crate::side::SideRef;

/// PS `pokemon.staleness` 'internal': it ate a restorative Berry it was given or got back.
pub(crate) const INTERNAL: u8 = 1;
/// PS `pokemon.staleness` 'external': a foe healed it, fed it or ate its Leppa Berry.
pub(crate) const EXTERNAL: u8 = 2;
/// PS `pokemon.volatileStaleness`: a foe's Skill Swap or Entrainment, until it leaves.
pub(crate) const VOLATILE: u8 = 4;
/// PS `pokemon.pendingStaleness`: the held item came through `setItem`. Trick and Switcheroo
/// pass it no source, so it is only ever 'internal' (data/moves.ts trick).
pub(crate) const ITEM_GAINED: u8 = 8;

/// PS `RESTORATIVE_BERRIES` (sim/pokemon.ts).
pub(crate) fn is_restorative(item: u16) -> bool {
    use data::item_id as i;
    matches!(
        item,
        i::LEPPABERRY | i::AGUAVBERRY | i::ENIGMABERRY | i::FIGYBERRY | i::IAPAPABERRY | i::MAGOBERRY | i::SITRUSBERRY | i::WIKIBERRY | i::ORANBERRY
    )
}

/// The clause's battle state: whether the format has it, and which mons' sets hold a
/// restorative Berry or get one back, a bit per team index.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct EndlessClause {
    pub on: bool,
    pub berry: [u8; 2],
    pub cycle: [u8; 2],
}

impl EndlessClause {
    pub(crate) fn new(p1: &[Pokemon], p2: &[Pokemon]) -> Self {
        let mask = |team: &[Pokemon], f: fn(&Pokemon) -> bool| {
            team.iter().take(8).enumerate().fold(0u8, |m, (i, p)| m | (f(p) as u8) << i)
        };
        let berry = |p: &Pokemon| is_restorative(p.item_id);
        let cycle = |p: &Pokemon| {
            matches!(p.ability_id, data::ability_id::HARVEST | data::ability_id::PICKUP) || p.moves.contains(&data::move_id::RECYCLE)
        };
        EndlessClause { on: true, berry: [mask(p1, berry), mask(p2, berry)], cycle: [mask(p1, cycle), mask(p2, cycle)] }
    }
}

impl Pokemon {
    /// `volatileStaleness || staleness`.
    fn staleness(&self) -> u8 {
        if self.stale & (VOLATILE | EXTERNAL) != 0 { EXTERNAL } else { self.stale & INTERNAL }
    }
}

impl Battle {
    /// Read off the format and the sets the battle starts with.
    pub(crate) fn set_endless_clause(&mut self, format_id: &str) {
        self.endless = match crate::ps_formats::lookup(format_id) {
            Some(f) if f.endless_battle_clause => EndlessClause::new(&self.p1.team, &self.p2.team),
            _ => EndlessClause::default(),
        };
    }

    /// Skill Swap frees its user of the volatile kind and gives it to a foe
    /// (sim/battle.ts skillSwap).
    pub(crate) fn skill_swap_staleness(&mut self, user: (SideRef, u8), target: (SideRef, u8)) {
        if let Some(m) = self.side_mut(user.0).active_mon_mut(user.1 as usize) {
            m.stale &= !VOLATILE;
        }
        if user.0 != target.0 {
            if let Some(m) = self.side_mut(target.0).active_mon_mut(target.1 as usize) {
                m.stale |= VOLATILE;
            }
        }
    }

    /// endTurn's maybeTriggerEndlessBattleClause, ahead of `|turn|`. True when it ended
    /// the battle.
    #[inline]
    pub(crate) fn end_turn_clauses(&mut self) -> bool {
        self.turn >= 100 && self.end_turn_clauses_cold()
    }

    #[cold]
    #[inline(never)]
    fn end_turn_clauses_cold(&mut self) -> bool {
        let turn = self.turn + 1;
        if turn > 1000 {
            if self.plog() {
                self.p_push("|message|It is turn 1000. You have hit the turn limit!".to_string());
            }
            return self.end_by_clause(None);
        }
        if self.plog() && ((turn >= 500 && turn % 100 == 0) || (turn >= 900 && turn % 10 == 0) || turn >= 990) {
            let left = 1000 - turn;
            let s = if left == 1 { "" } else { "s" };
            self.p_push(format!("|bigerror|You will auto-tie if the battle doesn't end in {left} turn{s} (on turn 1000)."));
        }
        if !self.endless.on {
            return false;
        }
        let sides = [SideRef::P1, SideRef::P2];
        let n = self.format().active_count();
        let stale = sides.map(|s| {
            (0..n).filter_map(|i| self.side(s).active_mon(i)).filter(|m| m.is_alive()).map(|m| m.staleness()).max().unwrap_or(0)
        });
        if stale.contains(&0) || !stale.contains(&EXTERNAL) {
            return false;
        }
        let can_switch = sides.map(|s| {
            // Fainted actives don't count towards `sideTrapped`.
            let trapped = (0..n).all(|i| !self.side(s).active_mon(i).is_some_and(|m| m.is_alive()) || self.is_trapped(s, i as u8));
            !trapped && self.side(s).team.iter().any(|m| m.is_alive() && m.staleness() == 0)
        });
        if can_switch == [true; 2] {
            return false;
        }
        let loses = sides.map(|s| self.starts_berry_cycling(s));
        let winner = match loses {
            [true, false] => Some(SideRef::P2),
            [false, true] => Some(SideRef::P1),
            _ => None,
        };
        if self.plog() {
            if let Some(w) = winner {
                let name = self.protocol_log().map(|l| l.player_names[w.opposing() as usize].clone()).unwrap_or_default();
                self.p_push(format!("|-message|{name}'s team started with the rudimentary means to perform restorative berry-cycling and thus loses."));
            } else if loses[0] {
                self.p_push("|-message|Each side's team started with the rudimentary means to perform restorative berry-cycling.".to_string());
            }
        }
        self.end_by_clause(winner)
    }

    /// Showdown's walk over `side.pokemon`, in its present order: a mon that gets items
    /// back counts from there on, a Berry only for the mon looked at.
    fn starts_berry_cycling(&self, side: SideRef) -> bool {
        let (berry, cycle) = (self.endless.berry[side as usize], self.endless.cycle[side as usize]);
        let mut cycles = false;
        let s = self.side(side);
        for &i in &s.ps_order[..s.team.len().min(s.ps_order.len())] {
            let bit = 1u8.checked_shl(i as u32).unwrap_or(0);
            cycles |= cycle & bit != 0;
            if cycles && berry & bit != 0 {
                return true;
            }
        }
        false
    }

    fn end_by_clause(&mut self, winner: Option<SideRef>) -> bool {
        if let Some(l) = self.protocol.log_mut() {
            l.clause_turn = self.turn + 1;
        }
        self.protocol_force_win(winner);
        self.ended = Some(winner);
        true
    }
}
