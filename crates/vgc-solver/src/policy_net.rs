//! Policy head on the frozen value-net trunk (docs/solver/policy-net.md).
//!
//! Per side and active slot, every `legal_choices` entry is a candidate with
//! five small-int features ([`candidates`]); a joint action's logit is the
//! sum of its two slots' scores. The torch twin is
//! `tools/value-net/pnet.py`; both must agree exactly.

use vgc_engine_core::{data, Battle, Choice, SideRef};

use crate::value_net::MONS_PER_SIDE;

/// Candidates kept per slot (more are truncated).
pub const MAXC: usize = 32;
pub const N_KIND: usize = 5;
pub const N_TGT: usize = 4;
/// Bytes of one `.pol` record (`POL_DTYPE` in pnet.py).
pub const POL_RECORD: usize = 4 + 4 + 2 * MAXC * 5 * 2 + 2 * (MAXC * MAXC / 8);

pub const KIND_MOVE: i16 = 0;
pub const KIND_MEGA: i16 = 1;
pub const KIND_TERA: i16 = 2;
pub const KIND_SWITCH: i16 = 3;
pub const KIND_PASS: i16 = 4;

/// One candidate: `[kind, move_row, target_code, rel_tok, move_slot]`.
pub type Cand = [i16; 5];

/// The Pass candidate an empty slot gets.
pub const PASS_CAND: Cand = [KIND_PASS, 0, 0, -1, 4];

#[inline]
fn side_ix(s: SideRef) -> usize {
    if s == SideRef::P1 { 0 } else { 1 }
}

/// Value-net token (0..12) of each team member of `side`, as
/// `value_net::encode_side` lays them out: active slot k at token k (when
/// alive), then the living bench in team order from token 2. `-1` = no token.
pub fn team_tokens(b: &Battle, side: SideRef) -> Vec<i16> {
    let s = b.side(side);
    let base = (side_ix(side) * MONS_PER_SIDE) as i16;
    let n_active = b.format().active_count();
    let mut tok = vec![-1i16; s.team.len()];
    let mut used = [false; 8];
    for slot in 0..n_active {
        let idx = s.active[slot] as usize;
        if idx < s.team.len() {
            used[idx] = true;
            if s.team[idx].is_alive() {
                tok[idx] = base + slot as i16;
            }
        }
    }
    let mut t = 2usize;
    for (i, m) in s.team.iter().enumerate() {
        if t >= MONS_PER_SIDE {
            break;
        }
        if i < used.len() && used[i] || !m.is_alive() {
            continue;
        }
        tok[i] = base + t as i16;
        t += 1;
    }
    tok
}

#[inline]
fn move_row(id: u16) -> i16 {
    if id == u16::MAX { 0 } else { (id as i32 + 1) as i16 }
}

/// The candidate features of `side`'s slot `slot` choices, one per entry of
/// `choices` (normally `battle.legal_choices(side, slot)`).
pub fn candidates(b: &Battle, side: SideRef, slot: u8, choices: &[Choice]) -> Vec<Cand> {
    let own = b.side(side);
    let foe_ref = if side == SideRef::P1 { SideRef::P2 } else { SideRef::P1 };
    let own_tok = team_tokens(b, side);
    let foe_tok = team_tokens(b, foe_ref);
    let pos_tok = |s: SideRef, k: u8| -> i16 {
        let (sd, toks) = if s == side { (own, &own_tok) } else { (b.side(foe_ref), &foe_tok) };
        match sd.active.get(k as usize) {
            Some(&i) if (k as usize) < b.format().active_count() => toks.get(i as usize).copied().unwrap_or(-1),
            _ => -1,
        }
    };
    choices
        .iter()
        .map(|c| match *c {
            Choice::Move { move_slot, target, .. } | Choice::MegaEvolve { move_slot, target, .. } | Choice::Terastallize { move_slot, target, .. } => {
                let kind = match c {
                    Choice::MegaEvolve { .. } => KIND_MEGA,
                    Choice::Terastallize { .. } => KIND_TERA,
                    _ => KIND_MOVE,
                };
                let id = if move_slot == vgc_engine_core::STRUGGLE_MOVE_SLOT {
                    data::move_id::STRUGGLE
                } else {
                    own.active_mon(slot as usize).and_then(|m| m.moves.get(move_slot as usize).copied()).unwrap_or(u16::MAX)
                };
                let (code, rel) = match target {
                    Some(t) if t.side != side => (1 + t.slot as i16, pos_tok(t.side, t.slot)),
                    Some(t) if t.slot != slot => (3, pos_tok(t.side, t.slot)),
                    _ => (0, -1),
                };
                let ms = if move_slot <= 3 { move_slot as i16 } else { 4 };
                [kind, move_row(id), code, rel, ms]
            }
            Choice::Switch { team_index, .. } => [KIND_SWITCH, 0, 0, own_tok.get(team_index as usize).copied().unwrap_or(-1), 4],
            Choice::Pass { .. } => PASS_CAND,
        })
        .collect()
}

/// Per-slot choice lists of `side` as the policy sees them: slot k's
/// `legal_choices` (an empty list becomes one Pass), slot b a lone Pass in
/// singles.
pub fn slot_choices(b: &Battle, side: SideRef) -> [Vec<Choice>; 2] {
    let n_active = b.format().active_count();
    let get = |k: u8| -> Vec<Choice> {
        let v = if (k as usize) < n_active { b.legal_choices(side, k) } else { Vec::new() };
        if v.is_empty() { vec![Choice::Pass { actor_slot: k }] } else { v }
    };
    [get(0), get(1)]
}

/// Indices `(ia, ib)` of a joint action's first two entries in the slot
/// lists (`None` when an entry is not in the list). A one-entry joint maps
/// slot b to index 0.
pub fn joint_index(joint: &[Choice], ca: &[Choice], cb: &[Choice]) -> Option<(usize, usize)> {
    let ia = ca.iter().position(|c| Some(c) == joint.first())?;
    let ib = match joint.get(1).filter(|j| j.actor_slot() == 1) {
        Some(j) => cb.iter().position(|c| c == j)?,
        None => 0,
    };
    Some((ia, ib))
}
