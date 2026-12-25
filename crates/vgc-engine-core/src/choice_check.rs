//! Checks on a side's choices before `Battle::step` plays them.
//!
//! `step` trusts its caller: it plays every entry it is given, so one slot's
//! attack listed twice attacks twice. [`Battle::check_choices`] rejects lists
//! that can't be a turn at all and costs a few comparisons.
//! [`Battle::check_choices_strict`] also asks `legal_choices` about each entry.

use crate::battle::Battle;
use crate::choice::{Choice, STRUGGLE_MOVE_SLOT};
use crate::side::SideRef;

/// The mid-turn picks one side can append in a turn (`Battle::mid_turn_picks_used`
/// has a bit for each).
const MAX_PICKS: usize = 8;

impl Battle {
    /// Whether `choices` has the shape of one side's turn: at most one action per
    /// active slot, on slots, moves and team members that exist. Any later entry
    /// for a slot must be a mid-turn pick as `mid_turn_picks` describes: a switch, or a pass
    /// after Revival Blessing.
    /// A slot may be left out, and an action can still be illegal.
    pub fn check_choices(&self, side: SideRef, choices: &[Choice]) -> Result<(), String> {
        let n = self.format().active_count();
        let s = self.side(side);
        let mut acted = [false; 2];
        let mut picks = 0;
        for c in choices {
            let slot = c.actor_slot() as usize;
            if slot >= n {
                return Err(format!("no active slot {slot}: this format has {n}"));
            }
            if std::mem::replace(&mut acted[slot], true) {
                let passes = matches!(c, Choice::Pass { .. }) && self.asks_for_a_revive(side, choices, slot);
                if !passes && !matches!(c, Choice::Switch { .. }) {
                    return Err(format!("more than one action for slot {slot}"));
                }
                picks += 1;
                if picks > MAX_PICKS {
                    return Err(format!("more than {MAX_PICKS} mid-turn switches"));
                }
            }
            match *c {
                Choice::Move { move_slot, target, .. }
                | Choice::Terastallize { move_slot, target, .. }
                | Choice::MegaEvolve { move_slot, target, .. } => {
                    let known = move_slot == STRUGGLE_MOVE_SLOT
                        || s.active_mon(slot).map_or(move_slot < STRUGGLE_MOVE_SLOT, |m| {
                            m.moves.get(move_slot as usize).is_some_and(|&id| id != u16::MAX)
                        });
                    if !known {
                        return Err(format!("the mon in slot {slot} has no move {move_slot}"));
                    }
                    if let Some(t) = target.filter(|t| t.slot as usize >= n) {
                        return Err(format!("no target slot {}: this format has {n}", t.slot));
                    }
                }
                Choice::Switch { team_index, .. } => {
                    if team_index as usize >= s.team.len() {
                        return Err(format!("no team member {team_index}: the team has {}", s.team.len()));
                    }
                }
                Choice::Pass { .. } => {}
            }
        }
        Ok(())
    }

    /// Whether `slot`'s own action is Revival Blessing, whose pick may be passed.
    fn asks_for_a_revive(&self, side: SideRef, choices: &[Choice], slot: usize) -> bool {
        match choices.iter().find(|c| c.actor_slot() as usize == slot) {
            Some(
                Choice::Move { move_slot, .. } | Choice::Terastallize { move_slot, .. } | Choice::MegaEvolve { move_slot, .. },
            ) => self
                .side(side)
                .active_mon(slot)
                .is_some_and(|m| m.moves.get(*move_slot as usize) == Some(&crate::data::move_id::REVIVALBLESSING)),
            _ => false,
        }
    }

    /// [`Battle::check_choices`], and every action must be one `legal_choices`
    /// offers, for every slot that has something to choose; the two slots can't
    /// switch to the same mon, Terastallize or Mega Evolve together. A mid-turn
    /// pick must be on offer for the move, or a living mon on the bench (an Eject
    /// Button can't be known before the turn).
    pub fn check_choices_strict(&self, side: SideRef, choices: &[Choice]) -> Result<(), String> {
        self.check_choices(side, choices)?;
        let s = self.side(side);
        let n = self.format().active_count();
        let mut actions: [Option<Choice>; 2] = [None; 2];
        for &c in choices {
            let slot = c.actor_slot() as usize;
            let Some(first) = actions[slot] else {
                actions[slot] = Some(c);
                continue;
            };
            let Choice::Switch { team_index, .. } = c else {
                if !self.mid_turn_picks(side, first).contains(&c) {
                    return Err(format!("slot {slot} can't pass during the turn"));
                }
                continue;
            };
            let benched = s.team[team_index as usize].is_alive() && !s.active[..n].contains(&team_index);
            // A partner that switches or pivots away is on the bench by then.
            let partner_left = n == 2
                && s.active[slot ^ 1] == team_index
                && s.team[team_index as usize].is_alive()
                && choices.iter().find(|p| p.actor_slot() as usize == slot ^ 1).is_some_and(|&p| {
                    matches!(p, Choice::Switch { .. })
                        || self.mid_turn_picks(side, p).iter().any(|q| {
                            matches!(q, Choice::Switch { team_index, .. } if s.team[*team_index as usize].is_alive())
                        })
                });
            if !benched && !partner_left && !self.mid_turn_picks(side, first).contains(&c) {
                return Err(format!("team member {team_index} can't come in during the turn for slot {slot}"));
            }
        }
        for (slot, action) in actions.iter().enumerate().take(n) {
            let legal = self.legal_choices(side, slot as u8);
            // Both mons down and one left to send: the other slot takes it, so this one
            // has nothing, though `legal_choices` lists slot by slot.
            let taken = match actions[slot ^ 1] {
                Some(Choice::Switch { team_index, .. }) => Some(team_index),
                _ => None,
            };
            if matches!(action, None | Some(Choice::Pass { .. }))
                && taken.is_some()
                && legal.iter().all(|c| matches!(c, Choice::Switch { team_index, .. } if Some(*team_index) == taken))
            {
                continue;
            }
            match action {
                Some(c) if !legal.contains(c) => return Err(format!("not a legal choice for slot {slot}: {c:?}")),
                None if legal.iter().any(|c| !matches!(c, Choice::Pass { .. })) => {
                    return Err(format!("no choice for slot {slot}"));
                }
                _ => {}
            }
        }
        match (actions[0], actions[1]) {
            (Some(Choice::Switch { team_index: a, .. }), Some(Choice::Switch { team_index: b, .. })) if a == b => {
                Err(format!("both slots switch to team member {a}"))
            }
            (Some(Choice::Terastallize { .. }), Some(Choice::Terastallize { .. })) => Err("both slots Terastallize".into()),
            (Some(Choice::MegaEvolve { .. }), Some(Choice::MegaEvolve { .. })) => Err("both slots Mega Evolve".into()),
            _ => Ok(()),
        }
    }
}
