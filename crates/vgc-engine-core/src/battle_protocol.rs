//! Protocol-log emission helpers on [`Battle`]. Every helper is a no-op
//! (one branch, no formatting, no allocation) unless the battle was built
//! with a [`ProtocolOptions`]; see `crate::protocol`.

use crate::battle::Battle;
use crate::data;
use crate::protocol::{health, BoostFx, ProtocolLog, ProtocolOptions, ProtocolView, SyncKind};
use crate::ps_request::RequestKind;

pub(crate) const BOOST_NAMES: [&str; 7] = ["atk", "def", "spa", "spd", "spe", "accuracy", "evasion"];
use crate::side::SideRef;

/// The source slot of a delayed move whose user has left the field.
pub(crate) const OFF_FIELD: u8 = 255;

/// `p1a` / `p2b` slot letters (PS `getSlot`, sim/pokemon.ts:520).
pub(crate) fn slot_tag(side: SideRef, slot: u8) -> [u8; 3] {
    [b'p', b'1' + side as u8, b'a' + slot]
}

/// PS `Pokemon.status` id.
pub(crate) fn status_id(s: crate::pokemon::Status) -> &'static str {
    use crate::pokemon::Status;
    match s {
        Status::None => "",
        Status::Sleep => "slp",
        Status::Freeze => "frz",
        Status::Paralysis => "par",
        Status::Burn => "brn",
        Status::Poison => "psn",
        Status::Toxic => "tox",
    }
}

pub(crate) fn move_name(id: u16) -> &'static str {
    data::MOVES.get(id as usize).map(|m| m.name).unwrap_or("")
}

pub(crate) fn item_name(id: u16) -> &'static str {
    data::ITEMS.get(id as usize).map(|m| m.name).unwrap_or("")
}

pub(crate) fn ability_name(id: u16) -> &'static str {
    data::ABILITIES.get(id as usize).map(|m| m.name).unwrap_or("")
}

/// The weather's PS condition name (`-weather|RainDance`).
pub(crate) fn weather_id(w: crate::weather::Weather) -> &'static str {
    use crate::weather::Weather;
    match w {
        Weather::None => "none",
        Weather::Rain => "RainDance",
        Weather::Sun => "SunnyDay",
        Weather::Sand => "Sandstorm",
        Weather::Snow => "Snowscape",
        Weather::DeltaStream => "DeltaStream",
    }
}

/// `move: Electric Terrain` etc. (`-fieldstart` / `-fieldend`).
/// A terrain's onFieldEnd label: Misty Terrain's lacks the `move:` prefix
/// (data/moves.ts mistyterrain onFieldEnd).
pub(crate) fn terrain_end_name(t: crate::terrain::Terrain) -> &'static str {
    match t {
        crate::terrain::Terrain::Misty => "Misty Terrain",
        other => terrain_name(other),
    }
}

pub(crate) fn terrain_name(t: crate::terrain::Terrain) -> &'static str {
    use crate::terrain::Terrain;
    match t {
        Terrain::None => "",
        Terrain::Electric => "move: Electric Terrain",
        Terrain::Grassy => "move: Grassy Terrain",
        Terrain::Psychic => "move: Psychic Terrain",
        Terrain::Misty => "move: Misty Terrain",
    }
}

pub(crate) fn type_name(t: u8) -> &'static str {
    data::TYPE_NAMES.get(t as usize).copied().unwrap_or("???")
}

/// A Tera type's name: `type_name`, with the 255 sentinel for Stellar.
pub(crate) fn tera_name(t: u8) -> &'static str {
    if t == 255 { "Stellar" } else { type_name(t) }
}

/// PS `species.baseSpecies`: the shortest-named species sharing the dex
/// number (Indeedee-F -> Indeedee, Charizard-Mega-X -> Charizard).
pub(crate) fn base_species_name(species_id: u16) -> &'static str {
    let Some(s) = data::SPECIES.get(species_id as usize) else { return "" };
    data::SPECIES
        .iter()
        .filter(|o| o.num == s.num)
        .map(|o| o.name)
        .min_by_key(|n| n.len())
        .unwrap_or(s.name)
}

impl Battle {
    /// True when protocol lines should be produced.
    #[inline(always)]
    pub(crate) fn plog(&self) -> bool {
        self.protocol.on()
    }

    /// The protocol log, if this battle keeps one.
    pub fn protocol_log(&self) -> Option<&ProtocolLog> {
        self.protocol.log()
    }

    /// Render the protocol log for one channel. `None` when the battle was
    /// built without a protocol log.
    pub fn protocol_view(&self, view: ProtocolView) -> Option<Vec<String>> {
        self.protocol.log().map(|l| l.view(view))
    }

    /// PS `>forcetie` (sim/battle.ts:1510): end the log with a tie.
    pub fn protocol_force_tie(&mut self) {
        if self.plog() {
            self.p_push(String::new() + "|");
            self.p_push("|tie".to_string());
            if let Some(l) = self.protocol.log_mut() {
                l.ended = true;
            }
        }
    }

    /// PS `battle.win(side)` (sim/battle.ts:1520-1543) for `>forcewin` /
    /// `>forcelose` / `>tiebreak`: `|`, then `|win|<name>` (`|tie` for
    /// `None`); the log ends.
    pub fn protocol_force_win(&mut self, side: Option<SideRef>) {
        let Some(side) = side else { return self.protocol_force_tie() };
        if self.plog() {
            let name = self.protocol.log().map(|l| l.player_names[side as usize].clone()).unwrap_or_default();
            self.p_push(String::new() + "|");
            self.p_push(format!("|win|{name}"));
            if let Some(l) = self.protocol.log_mut() {
                l.ended = true;
            }
        }
    }

    /// Cut the log back to its first `n` raw lines (a session ending the
    /// battle at a stop the battle was played past).
    pub fn protocol_truncate(&mut self, n: usize) {
        if let Some(l) = self.protocol.log_mut() {
            if l.lines.len() > n {
                l.lines.truncate(n);
                l.ended = false;
            }
        }
    }

    /// Append lines to the log as they are (PS `battle.add` from outside
    /// the simulation, e.g. `>tiebreak`'s messages).
    pub fn protocol_add_lines(&mut self, lines: &[String]) {
        if self.plog() {
            for l in lines {
                self.p_push(l.clone());
            }
        }
    }

    pub(crate) fn p_push(&mut self, line: String) {
        self.protocol.add(line);
    }

    pub(crate) fn p_name(&self, side: SideRef, team_idx: u8) -> &str {
        self.protocol
            .log()
            .and_then(|l| l.names[side as usize].get(team_idx as usize))
            .map(String::as_str)
            .unwrap_or("")
    }

    pub(crate) fn p_faint_logged(&self, side: SideRef, idx: u8) -> bool {
        idx < 8 && self.protocol.log().is_some_and(|l| l.fainted_logged & (1 << (side as u16 * 8 + idx as u16)) != 0)
    }

    /// PS `Pokemon.toString()` for the mon in active `slot`: `p1a: Name`
    /// (`p1: Name` once its `|faint|` printed: no longer `isActive`).
    /// An ident captured earlier, as it reads now: a mon no longer in that slot
    /// prints without its position (sim/pokemon.ts toString).
    pub(crate) fn p_current_ident(&self, ident: &str) -> String {
        // Already without a position.
        if ident.as_bytes().get(2) == Some(&b':') {
            return ident.to_string();
        }
        let (Some(pos), Some(name)) = (ident.get(..3), ident.get(5..)) else { return ident.to_string() };
        let side = if pos.starts_with("p1") { SideRef::P1 } else { SideRef::P2 };
        let slot = pos.as_bytes()[2].wrapping_sub(b'a');
        let here = |s: u8| {
            self.side(side).active_mon(s as usize).is_some_and(|m| m.is_alive()) && self.p_ident(side, s).get(5..) == Some(name)
        };
        if here(slot) {
            return ident.to_string();
        }
        // It moved to another slot (Ally Switch, a later switch-in).
        for s in 0..self.format().active_count() as u8 {
            if s != slot && here(s) {
                return self.p_ident(side, s);
            }
        }
        format!("{}: {name}", &pos[..2])
    }

    /// Magic Room's source as it stands now: another mon of its name is not it.
    pub(crate) fn p_magic_room_source(&self) -> String {
        let Some(l) = self.protocol.log() else { return String::new() };
        let Some((s, idx)) = l.magic_room_holder else { return self.p_current_ident(&l.magic_room_source) };
        let side = if s == 0 { SideRef::P1 } else { SideRef::P2 };
        match self.side(side).active.iter().position(|&i| i == idx) {
            // One an earlier residual took down has had its faintMessages already.
            Some(slot) if !self.in_residual || self.side(side).active_mon(slot).is_some_and(|m| m.is_alive()) => self.p_ident(side, slot as u8),
            _ => format!("p{}: {}", s + 1, l.magic_room_source.get(5..).unwrap_or_default()),
        }
    }

    pub(crate) fn p_ident(&self, side: SideRef, slot: u8) -> String {
        // The user of a Future Sight that is off the field: `p2: Malamar`, without a slot
        // (sim/pokemon.ts toString).
        if slot == OFF_FIELD {
            return self.p_ident_idx(side, self.protocol.log().map_or(0, |l| l.future_src));
        }
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        // (A gas's End gives a queued faint its ability back: up again for that long.)
        if self.p_faint_logged(side, idx) && !self.protocol.log().is_some_and(|l| l.start_at_zero == Some((side as u8, slot))) {
            return format!("p{}: {}", side as u8 + 1, self.p_name(side, idx));
        }
        let tag = slot_tag(side, slot);
        format!("{}: {}", std::str::from_utf8(&tag).unwrap_or("p1a"), self.p_name(side, self.p_disguise(side, idx)))
    }

    /// The team index whose name / details `idx` shows: its Illusion
    /// disguise while it has one (sim/pokemon.ts:531-534). faintMessages
    /// clears it after the `|faint|` line (sim/battle.ts:2565).
    fn p_disguise(&self, side: SideRef, idx: u8) -> u8 {
        match self.side(side).team.get(idx as usize).map(|m| m.illusion) {
            Some(d) if d != 255 && !self.p_faint_logged(side, idx) => d,
            _ => idx,
        }
    }

    /// `!side.foePokemonLeft()`: every foe's `|faint|` printed, so boost()
    /// does nothing (sim/battle.ts boost).
    pub(crate) fn p_no_foes_left(&self, side: SideRef) -> bool {
        let foe = side.opposing();
        let n = self.side(foe).team.len().min(8);
        // The faint whose Faint event this is counts, though a residual one's line comes later.
        let of = self.protocol.log().and_then(|l| l.faint_event_of);
        // Perish Song's faints print only after `|upkeep|`: count the ones whose event is still to come.
        if of.is_some() && self.faints_to_come >> (foe as u8 * 2) & 3 == 0 && self.side(foe).is_defeated() {
            return true;
        }
        (0..n as u8).all(|i| self.p_faint_logged(foe, i) || of == Some((foe as u8, i))) && !self.p_faint_event_before_last(foe)
            && self.faints_to_come >> (foe as u8 * 2) & 3 == 0
    }

    /// The Faint event running now belongs to a faint of `foe`'s printed before its
    /// last one: PS had not counted that one yet (sim/battle.ts faintMessages).
    fn p_faint_event_before_last(&self, foe: SideRef) -> bool {
        let Some(l) = self.protocol.log() else { return false };
        let Some((s, idx)) = l.faint_event_of.filter(|e| e.0 == foe as u8) else { return false };
        if !self.p_faint_logged(foe, idx) {
            return false;
        }
        let p = format!("|faint|p{}", s + 1);
        let open = l.window.as_deref().and_then(|w| {
            w.entries.iter().rev().find_map(|(_, e)| match e {
                crate::protocol::WinEntry::Line(x) if x.starts_with(&p) => Some(x),
                _ => None,
            })
        });
        let last = open.or_else(|| l.lines.iter().rev().find(|x| x.starts_with(&p)));
        let Some(slot) = self.side(foe).active.iter().position(|&a| a == idx) else { return false };
        let tag = slot_tag(foe, slot as u8);
        last.is_some_and(|x| !x["|faint|".len()..].as_bytes().starts_with(&tag))
    }

    /// switchIn's position swap (sim/battle-actions.ts:125-144). Illusion's
    /// onBeforeSwitchIn is state (`Battle::illusion_before_switch_in`).
    fn p_switch_positions(&mut self, side: SideRef, slot: u8, idx: u8) {
        let s = side as usize;
        let n = self.side(side).team.len().min(6);
        let Some(l) = self.protocol.log_mut() else { return };
        let pos = &mut l.pos[s];
        if let Some(p_in) = pos[..n].iter().position(|&t| t == idx) {
            let slot = slot as usize;
            if slot < n && p_in != slot {
                pos.swap(p_in, slot);
            }
        }
    }

    /// Illusion's End (a damaging hit, an ability change, ...): the
    /// disguise ends, then `replace` + `-end` (data/abilities.ts:2071-2087).
    #[inline(always)]
    pub(crate) fn p_illusion_break(&mut self, side: SideRef, slot: u8) {
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        let Some(m) = self.side_mut(side).team.get_mut(idx as usize) else { return };
        if m.illusion == 255 {
            return;
        }
        let shown = std::mem::replace(&mut m.illusion, 255);
        if self.plog() && shown != idx && !self.p_faint_logged(side, idx) {
            self.p_illusion_break_cold(side, slot);
        }
    }

    /// illusion onDamagingHit: a holder that Mega Evolved in disguise has another
    /// ability, and keeps the disguise (sim/pokemon.ts formeChange).
    #[inline(always)]
    pub(crate) fn p_illusion_hit(&mut self, side: SideRef, slot: u8) {
        if self.side(side).active_mon(slot as usize).is_some_and(|m| m.illusion != 255 && m.ability_id == crate::data::ability_id::ILLUSION) {
            self.p_illusion_break(side, slot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_illusion_break_cold(&mut self, side: SideRef, slot: u8) {
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        let id = self.p_ident(side, slot);
        // getUpdatedDetails(): no `, tera:` suffix (data/abilities.ts illusion onEnd).
        let mut det = self.p_details(side, idx);
        if let Some(i) = det.find(", tera:") {
            det.truncate(i);
        }
        self.p_push(format!("|replace|{id}|{det}"));
        self.p_push(format!("|-end|{id}|Illusion"));
    }

    /// `-mustrecharge` in selfDrops, before the DamagingHit that can end the user's
    /// Illusion (Mummy): the name is the one its `|move|` line gave.
    #[cold]
    #[inline(never)]
    pub(crate) fn p_must_recharge(&mut self, side: SideRef, slot: u8) {
        let tag = slot_tag(side, slot);
        let tag = std::str::from_utf8(&tag).unwrap_or("p1a");
        let named = self.protocol.log().and_then(|l| {
            let id = l.lines.get(l.last_move_line?)?.strip_prefix("|move|")?.split('|').next()?;
            id.starts_with(tag).then(|| id.to_string())
        });
        let id = named.unwrap_or_else(|| self.p_ident(side, slot));
        self.p_push(format!("|-mustrecharge|{id}"));
    }

    /// `|tag|<ident>{rest}` for the mon in active `slot`.
    #[inline(always)]
    pub(crate) fn p_mon(&mut self, tag: &str, side: SideRef, slot: u8, rest: &str) {
        if self.plog() {
            self.p_mon_cold(tag, side, slot, rest);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_mon_cold(&mut self, tag: &str, side: SideRef, slot: u8, rest: &str) {
        let id = self.p_ident(side, slot);
        self.p_push(format!("|{tag}|{id}{rest}"));
    }

    /// PS `Pokemon.toString()` for a team member: the slot form when it is
    /// active, `p1: Name` otherwise.
    pub(crate) fn p_ident_idx(&self, side: SideRef, team_idx: u8) -> String {
        if let Some(slot) = self.side(side).active.iter().position(|&a| a == team_idx) {
            if slot < self.format().active_count() {
                return self.p_ident(side, slot as u8);
            }
        }
        format!("p{}: {}", side as u8 + 1, self.p_name(side, team_idx))
    }

    /// PS `pokemon.details` (+ `, tera:Type` once Terastallized,
    /// sim/pokemon.ts:536-552).
    pub(crate) fn p_details(&self, side: SideRef, team_idx: u8) -> String {
        let Some(m) = self.side(side).team.get(team_idx as usize) else { return String::new() };
        // Illusion shows the disguise's details at the holder's level (sim/pokemon.ts:544-551).
        let shown = self.p_disguise(side, team_idx);
        let d = self.side(side).team.get(shown as usize).unwrap_or(m);
        // The disguise's details are read live, a Hangry Morpeko's forme included
        // (sim/pokemon.ts getDetails: illusion.getUpdatedDetails).
        let species = self
            .protocol
            .log()
            .filter(|_| shown == team_idx)
            .and_then(|l| l.details_species[side as usize].get(shown as usize).copied())
            .unwrap_or(d.species_id);
        let mut s = self.p_details_of(side, shown, species, m.level, d.gender);
        if m.terastallized {
            s.push_str(", tera:");
            s.push_str(tera_name(m.tera_type));
        }
        s
    }

    /// PS `getUpdatedDetails` (sim/pokemon.ts:557-563) for the team member whose set is `idx`, as `species`.
    pub(crate) fn p_details_of(&self, side: SideRef, idx: u8, species: u16, level: u8, gender: data::Gender) -> String {
        let mut s = String::with_capacity(40);
        s.push_str(self.p_species_name(side, idx, species));
        if level != 100 {
            s.push_str(", L");
            s.push_str(&level.to_string());
        }
        match gender {
            data::Gender::Male => s.push_str(", M"),
            data::Gender::Female => s.push_str(", F"),
            _ => {}
        }
        if self.p_look(side, idx).is_some_and(|l| l.shiny) {
            s.push_str(", shiny");
        }
        s
    }

    fn p_look(&self, side: SideRef, idx: u8) -> Option<&crate::protocol::Look> {
        self.protocol.log()?.looks[side as usize].get(idx as usize)
    }

    /// The name PS shows for `species` on team member `idx`: its set's cosmetic forme (Flabébé-Orange), which the
    /// engine keeps as the base species, or [`details_species_name`].
    pub(crate) fn p_species_name(&self, side: SideRef, idx: u8, species: u16) -> &str {
        match self.p_look(side, idx).and_then(|l| l.cosmetic.as_ref()) {
            Some((base, name)) if *base == species => name,
            _ => details_species_name(species),
        }
    }

    /// PS `getHealth` for a team member: (secret, shared).
    pub(crate) fn p_health_idx(&self, side: SideRef, team_idx: u8) -> (String, String) {
        let Some(m) = self.side(side).team.get(team_idx as usize) else {
            return (String::new(), String::new());
        };
        let hp = if m.fainted { 0 } else { m.current_hp };
        let (secret, shared) = health(hp, m.stats.hp, status_id(m.status), self.protocol_champions());
        if self.protocol.log().is_some_and(|l| l.exact_hp) {
            return (secret.clone(), secret);
        }
        (secret, shared)
    }

    fn protocol_champions(&self) -> bool {
        // A caller may switch Champions rules on after construction.
        self.champions || self.protocol.log().is_some_and(|l| l.champions_hp)
    }

    /// A line carrying a health field: `|tag|<ident>|<hp>{suffix}` as a
    /// `|split|` pair (secret exact HP, public percentage). `ident` is
    /// rendered from the active slot.
    #[inline(always)]
    pub(crate) fn p_hp(&mut self, tag: &str, side: SideRef, slot: u8, suffix: &str) {
        if self.plog() {
            self.p_hp_cold(tag, side, slot, suffix);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_hp_cold(&mut self, tag: &str, side: SideRef, slot: u8, suffix: &str) {
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        self.p_hp_idx(tag, side, idx, suffix);
    }

    #[inline(always)]
    pub(crate) fn p_hp_idx(&mut self, tag: &str, side: SideRef, team_idx: u8, suffix: &str) {
        if self.plog() {
            self.p_hp_idx_cold(tag, side, team_idx, suffix);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_hp_idx_cold(&mut self, tag: &str, side: SideRef, team_idx: u8, suffix: &str) {
        let id = self.p_ident_idx(side, team_idx);
        let (sec, shr) = self.p_health_idx(side, team_idx);
        let secret = format!("|{tag}|{id}|{sec}{suffix}");
        let shared = format!("|{tag}|{id}|{shr}{suffix}");
        if let Some(l) = self.protocol.log_mut() {
            l.push_split(side as u8, secret, Some(shared));
        }
    }

    /// heal(..., 'drain') for the mon in `slot`, already applied: `heal` is
    /// the amount before the max-HP cap, `hp_before` its HP before it. A
    /// full-HP user prints nothing (sim/battle.ts heal).
    #[inline(always)]
    pub(crate) fn p_drain_heal(&mut self, side: SideRef, slot: u8, heal: u16, hp_before: u16, suffix: &str) {
        if self.plog() {
            self.p_drain_heal_cold(side, slot, heal, hp_before, suffix);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_drain_heal_cold(&mut self, side: SideRef, slot: u8, heal: u16, hp_before: u16, suffix: &str) {
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        let Some(m) = self.side(side).team.get(idx as usize) else { return };
        let (maxhp, status, now) = (m.stats.hp, status_id(m.status), m.current_hp);
        let head = format!("|-heal|{}|", self.p_ident_idx(side, idx));
        let (mut sec, mut shr) = self.p_health_idx(side, idx);
        // Every target's drain comes before the first reaction to the hit (sim/battle.ts
        // spreadDamage), so a burn from Spicy Spray is not in these lines yet.
        let status = match self.protocol.log().and_then(|l| l.window.as_deref()).and_then(|w| w.drains.iter().find(|d| d.key >> 16 == w.key >> 16)) {
            Some(first) if first.side == side as u8 && first.status != status => {
                for text in [&mut sec, &mut shr] {
                    if let Some(hp) = text.split(' ').next().map(str::to_string) {
                        *text = if first.status.is_empty() { hp } else { format!("{hp} {}", first.status) };
                    }
                }
                first.status
            }
            _ => status,
        };
        let written = (hp_before < now).then(|| format!("{head}{sec}{suffix}"));
        let shared = written.is_some().then(|| format!("{head}{shr}{suffix}"));
        let champions = self.protocol_champions();
        if let Some(l) = self.protocol.log_mut() {
            l.push_drain(
                crate::protocol::DrainLine {
                    key: 0,
                    side: side as u8,
                    heal,
                    hp_before,
                    maxhp,
                    status,
                    champions,
                    head,
                    tail: suffix.to_string(),
                    written,
                    ooze: false,
                },
                shared,
            );
        }
    }

    /// Liquid Ooze's `-damage` on a drain user: its HP follows the drain heals
    /// a spread move's reorder window moves past it (see `push_drain`).
    pub(crate) fn p_ooze_damage(&mut self, side: SideRef, slot: u8, dmg: u16, hp_before: u16, suffix: &str) {
        self.p_damage(side, slot, suffix);
        if !self.plog() {
            return;
        }
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        let Some(m) = self.side(side).team.get(idx as usize) else { return };
        let (maxhp, status) = (m.stats.hp, status_id(m.status));
        let head = format!("|-damage|{}|", self.p_ident_idx(side, idx));
        let (sec, _) = self.p_health_idx(side, idx);
        let champions = self.protocol_champions();
        if let Some(l) = self.protocol.log_mut() {
            l.push_drain(
                crate::protocol::DrainLine {
                    key: 0,
                    side: side as u8,
                    heal: dmg,
                    hp_before,
                    maxhp,
                    status,
                    champions,
                    written: Some(format!("{head}{sec}{suffix}")),
                    head,
                    tail: suffix.to_string(),
                    ooze: true,
                },
                None,
            );
        }
    }

    /// `-damage` from directDamage (Substitute, Belly Drum, Struggle's recoil ...),
    /// which runs no Damage event (no Focus Band roll) and doesn't set hurtThisTurn
    /// (sim/battle.ts:2224 directDamage).
    pub(crate) fn p_direct_damage(&mut self, side: SideRef, slot: u8, suffix: &str) {
        if self.plog() {
            self.p_damage_cold(side, slot, suffix);
        }
    }

    /// A hit whose Damage event left 0: the line, without hurtThisTurn (sim/battle.ts spreadDamage).
    pub(crate) fn p_zero_damage(&mut self, side: SideRef, slot: u8) {
        if let Some(m) = self.side_mut(side).active_mon_mut(slot as usize) {
            m.gluttony_off = false;
        }
        if self.plog() {
            self.p_damage_cold(side, slot, "");
        }
    }

    /// `|-damage|`, queueing a faint when the HP hit 0 (PS `damage` ->
    /// `faintQueue`, sim/battle.ts:2108-2142).
    #[inline(always)]
    pub(crate) fn p_damage(&mut self, side: SideRef, slot: u8, suffix: &str) {
        if suffix.is_empty() {
            self.note_hurt(side, slot);
        } else {
            self.note_fx_damage(side, slot);
        }
        if self.plog() {
            self.p_damage_cold(side, slot, suffix);
        }
    }

    /// spreadDamage's hurtThisTurn, set by any damage (sim/battle.ts spreadDamage).
    #[inline(always)]
    pub(crate) fn note_hurt(&mut self, side: SideRef, slot: u8) {
        if let Some(m) = self.side_mut(side).active_mon_mut(slot as usize) {
            m.hurt_this_turn = m.current_hp > 0;
            m.gluttony_off = false;
            if m.current_hp == 0 {
                self.note_down_as(side, slot, None);
            }
        }
    }

    /// What damage from anything but a move hit does besides the HP: hurtThisTurn,
    /// then Focus Band's onDamage, which rolls on every damage event and only then
    /// checks for a lethal move hit (data/items.ts focusband). Move hits roll in
    /// item::on_before_damage. A caller that builds its `-damage` suffix only while
    /// logging calls this otherwise, so nothing depends on the log.
    #[inline(always)]
    pub(crate) fn note_fx_damage(&mut self, side: SideRef, slot: u8) {
        self.note_hurt(side, slot);
        #[cfg(feature = "ps-rng")]
        if self.rng.is_ps()
            && (self.side(side).active_mon(slot as usize).is_some_and(|m| m.effective_item_id() == vgc_engine_data::item_id::FOCUSBAND)
                // A flung one is held until the next Update (data/moves.ts fling).
                || self.fling_pending == Some((side, slot, vgc_engine_data::item_id::FOCUSBAND)))
        {
            let _ = self.rng.ps_random_range("focusband_fx", 0, 10);
        }
    }

    /// [`Battle::note_fx_damage`] on an rng the caller has moved out of the battle.
    #[inline(always)]
    pub(crate) fn note_fx_damage_with(&mut self, rng: &mut crate::rng::Rng, side: SideRef, slot: u8) {
        std::mem::swap(&mut self.rng, rng);
        self.note_fx_damage(side, slot);
        std::mem::swap(&mut self.rng, rng);
    }

    #[cold]
    #[inline(never)]
    fn p_damage_cold(&mut self, side: SideRef, slot: u8, suffix: &str) {
        // spreadDamage skips a target already at 0 HP (sim/battle.ts:2105).
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        if self.p_faint_logged(side, idx) || self.protocol.log().is_some_and(|l| l.faint_queue.contains(&(side as u8, idx))) {
            return;
        }
        self.p_hp("-damage", side, slot, suffix);
        self.p_queue_faint_if_down(side, slot);
    }

    #[inline(always)]
    pub(crate) fn p_heal(&mut self, side: SideRef, slot: u8, suffix: &str) {
        self.p_hp("-heal", side, slot, suffix);
    }

    /// Queue the mon in `slot` for `|faint|` if it is down and not queued.
    #[inline(always)]
    pub(crate) fn p_queue_faint_if_down(&mut self, side: SideRef, slot: u8) {
        if self.side(side).active_mon(slot as usize).is_some_and(|m| m.current_hp == 0) {
            self.note_down_as(side, slot, None);
        }
        if self.plog() {
            self.p_queue_faint_if_down_cold(side, slot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_queue_faint_if_down_cold(&mut self, side: SideRef, slot: u8) {
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        let down = self.side(side).team.get(idx as usize).is_some_and(|m| m.current_hp == 0 || m.fainted);
        if down {
            self.p_queue_faint_idx(side, idx);
        }
    }

    #[inline]
    pub(crate) fn p_queue_faint_idx(&mut self, side: SideRef, idx: u8) {
        if let Some(l) = self.protocol.log_mut() {
            let bit = 1u16 << (side as u16 * 8 + idx as u16);
            if l.fainted_logged & bit == 0 && !l.faint_queue.contains(&(side as u8, idx)) {
                l.faint_queue.push((side as u8, idx));
                let key = l.window.as_deref().map_or(0, |w| w.key);
                l.faint_keys.push(key);
            }
        }
    }

    /// eachEvent('Update') still reaches a mon at 0 HP until faintMessages
    /// marks it fainted: its ability's onUpdate announces itself, and the
    /// cureStatus / removeVolatile that follows does nothing without HP
    /// (data/abilities.ts waterbubble, limber, owntempo ...; sim/pokemon.ts
    /// cureStatus, removeVolatile). Log only.
    #[cold]
    #[inline(never)]
    pub(crate) fn p_downed_ability_update(&mut self, side: SideRef, slot: u8) {
        use crate::pokemon::{Status, VolatileKind as VK};
        use data::ability_id as A;
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        let Some(m) = self.side(side).active_mon(slot as usize) else { return };
        if m.current_hp != 0 || self.p_faint_logged(side, idx) {
            return;
        }
        let ability = self.unbroken_ability(side, slot);
        let fires = match ability {
            A::IMMUNITY | A::PASTELVEIL => matches!(m.status, Status::Poison | Status::Toxic),
            A::INSOMNIA | A::VITALSPIRIT => m.status == Status::Sleep,
            A::LIMBER => m.status == Status::Paralysis,
            A::MAGMAARMOR => m.status == Status::Freeze,
            A::THERMALEXCHANGE | A::WATERBUBBLE | A::WATERVEIL => m.status == Status::Burn,
            A::OWNTEMPO => m.volatiles.has(VK::Confusion),
            // Its own `-end` for the Attract; Taunt's never comes at 0 HP (sim/pokemon.ts removeVolatile).
            A::OBLIVIOUS => {
                if m.volatiles.has(VK::Attract) {
                    pmon!(self, "-activate", side, slot, "|ability: Oblivious");
                    pmon!(self, "-end", side, slot, "|move: Attract|[from] ability: Oblivious");
                }
                self.side(side).active_mon(slot as usize).is_some_and(|m| m.volatiles.has(VK::Taunt))
            }
            _ => false,
        };
        if fires {
            pmon!(self, "-activate", side, slot, "|ability: {}", ability_name(ability));
        }
    }

    /// Where the log stands before a Faint event's handlers print:
    /// (raw lines, open window's entries).
    pub(crate) fn p_faint_event_mark(&self) -> (usize, usize) {
        self.protocol.log().map_or((0, 0), |l| (l.lines.len(), l.window.as_deref().map_or(0, |w| w.entries.len())))
    }

    /// `pokemon.speed` while its Faint event runs: clearVolatile, which resets it, comes after.
    fn faint_event_speed(&self, side: SideRef, slot: u8) -> i64 {
        #[cfg(feature = "ps-rng")]
        if self.rng.is_ps() {
            let idx = self.side(side).active.get(slot as usize).map_or(usize::MAX, |&i| i as usize);
            return self.ps_speed_cache[side as usize].get(idx).copied().unwrap_or(0);
        }
        self.p_res_speed(side, slot)
    }

    /// faintMessages runs `runEvent('Faint')` right after each `|faint|` line
    /// (sim/battle.ts:2555); the engine runs it once the batch of faints has
    /// printed. Move the lines written since `mark` up behind the mon's line.
    #[cold]
    #[inline(never)]
    pub(crate) fn p_faint_event_place(&mut self, mark: (usize, usize), side: SideRef, slot: u8) {
        if self.protocol.log().is_none() {
            return;
        }
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        let tag = slot_tag(side, slot);
        let who = format!("{}: {}", std::str::from_utf8(&tag).unwrap_or("p1a"), self.p_name(side, idx));
        let faint = format!("|faint|{who}");
        // Destiny Bond's onFaint sorts with the ally's onAllyFaint (Receiver) by Speed, and
        // ahead of it on a tie: a volatile's subOrder (sim/battle.ts resolvePriority;
        // data/moves.ts destinybond; data/abilities.ts receiver).
        // Soul-Heart's onAnyFaint has priority 1 (data/abilities.ts soulheart).
        let first = self.protocol.log().and_then(|l| match l.window.as_deref() {
            Some(w) => w.entries.get(mark.1).and_then(|(_, e)| match e {
                crate::protocol::WinEntry::Line(x) => Some(x.as_str()),
                _ => None,
            }),
            None => l.lines.get(mark.0).map(String::as_str),
        });
        let heart = first.is_some_and(|x| x.starts_with("|-ability|") && x.contains("|Soul-Heart|"));
        // The ability's End comes after the whole Faint event.
        let gas = first.is_some_and(|x| x.starts_with("|-end|") && x.ends_with("|ability: Neutralizing Gas"));
        let bond = if gas || !heart && self.faint_event_speed(side, slot) >= self.faint_event_speed(side, 1 - slot.min(1)) {
            format!("|-activate|{who}|move: Destiny Bond")
        } else {
            String::new()
        };
        let Some(l) = self.protocol.log_mut() else { return };
        if let Some(w) = l.window.as_deref_mut() {
            let from = mark.1.min(w.entries.len());
            let Some(mut at) = w.entries[..from].iter().rposition(|(_, e)| matches!(e, crate::protocol::WinEntry::Line(x) if *x == faint)) else {
                // A residual faint still queued (Perish Song's count ran out with
                // no resolveFaints after it): its Faint event's lines follow its
                // `|faint|` whenever that prints.
                let me = (side as u8, idx);
                if l.res_plan.is_some()
                    && l.faint_queue.contains(&me)
                    && from < w.entries.len()
                    && w.entries[from..].iter().all(|(_, e)| matches!(e, crate::protocol::WinEntry::Line(_)))
                {
                    for (_, e) in w.entries.drain(from..) {
                        if let crate::protocol::WinEntry::Line(x) = e {
                            l.faint_chain.push((me, (255, 255), x));
                        }
                    }
                }
                return;
            };
            if at + 1 < from && matches!(&w.entries[at + 1].1, crate::protocol::WinEntry::Line(x) if *x == bond) {
                at += 1;
            }
            if from == w.entries.len() || at + 1 == from {
                let key = w.entries[at].0;
                for e in &mut w.entries[from..] {
                    e.0 = key;
                }
                return;
            }
            let key = w.entries[at].0;
            let moved: Vec<_> = w.entries.drain(from..).map(|(_, e)| (key, e)).collect();
            w.entries.splice(at + 1..at + 1, moved);
            return;
        }
        let from = mark.0.min(l.lines.len());
        let n = l.lines.len() - from;
        let Some(mut at) = l.lines[..from].iter().rposition(|x| *x == faint) else {
            // Perish Song's faint waits for the faintMessages after `|upkeep|`.
            let me = (side as u8, idx);
            if l.res_hold_faints && l.faint_queue.contains(&me) && !l.sync.last().is_some_and(|sp| sp.line > from) {
                for x in l.lines.drain(from..) {
                    l.faint_chain.push((me, (255, 255), x));
                }
            }
            return;
        };
        if at + 1 < from && l.lines[at + 1] == bond {
            at += 1;
        }
        // Never across an input stop.
        if n == 0 || at + 1 == from || l.sync.last().is_some_and(|sp| sp.line > at) || l.cuts.last().is_some_and(|&c| c > at) {
            return;
        }
        let moved: Vec<String> = l.lines.drain(from..).collect();
        l.lines.splice(at + 1..at + 1, moved);
        if let Some(m) = l.last_move_line.as_mut() {
            if *m > at {
                *m += n;
            }
        }
    }

    /// PS `faintMessages` (sim/battle.ts:2535): `|faint|` for every queued
    /// mon, then the win check.
    pub(crate) fn p_faint_messages(&mut self) {
        self.p_faint_messages_win(true);
    }

    /// `faintMessages(..., checkWin)`: the hit loop's end passes
    /// `!pokemon.hp` (data/mods/champions/scripts.ts:547), so a KO by a
    /// surviving attacker only wins after its recoil / Life Orb.
    #[inline(always)]
    pub(crate) fn p_faint_messages_win(&mut self, check_win: bool) {
        if self.plog() {
            self.p_faint_messages_win_cold(check_win);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_faint_messages_win_cold(&mut self, check_win: bool) {
        // The residual flushes its own faints (protocol_residual.rs).
        if self.protocol.log().is_some_and(|l| l.res_plan.is_some() || l.res_hold_faints) {
            return;
        }
        // Any active mon that went down without a queued line (a direct
        // faint) joins in slot order.
        for side in [SideRef::P1, SideRef::P2] {
            for slot in 0..self.format().active_count() as u8 {
                self.p_queue_faint_if_down(side, slot);
            }
        }
        self.p_faint_print(check_win, check_win);
    }

    /// The mon waits behind the one faintMessages is printing now.
    pub(crate) fn p_faint_to_print(&self, side: SideRef, slot: u8) -> bool {
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        self.protocol.log().is_some_and(|l| l.faint_rest.contains(&(side as u8, idx)))
    }

    /// Print the queued `|faint|` lines in queue-key order, then (with
    /// `check_win`) the win check. `win_next`: that check comes now, here or in the caller.
    pub(crate) fn p_faint_print(&mut self, check_win: bool, win_next: bool) {
        let queue = match self.protocol.log_mut() {
            Some(l) => {
                let keys = std::mem::take(&mut l.faint_keys);
                let mut q: Vec<_> = keys.into_iter().zip(std::mem::take(&mut l.faint_queue)).collect();
                q.sort_by_key(|&(k, _)| k);
                let mut q: Vec<_> = q.into_iter().map(|(_, e)| e).collect();
                for &(_, taken, _) in &l.faint_chain {
                    if let Some(i) = q.iter().position(|&e| e == taken) {
                        let e = q.remove(i);
                        q.push(e);
                    }
                }
                q
            }
            None => return,
        };
        if queue.is_empty() {
            return;
        }
        let mut last = None;
        for (at, &(s, idx)) in queue.iter().enumerate() {
            let side = if s == 0 { SideRef::P1 } else { SideRef::P2 };
            let pre: Vec<String> = match self.protocol.log_mut() {
                Some(l) => {
                    let (hit, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut l.faint_prefix).into_iter().partition(|(ps, pi, _)| *ps == s && *pi == idx);
                    l.faint_prefix = keep;
                    hit.into_iter().map(|(_, _, line)| line).collect()
                }
                None => Vec::new(),
            };
            for line in pre {
                self.p_push(line);
            }
            let id = self.p_ident_idx(side, idx);
            self.p_push(format!("|faint|{id}"));
            let chained: Vec<String> = match self.protocol.log_mut() {
                Some(l) => {
                    let (hit, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut l.faint_chain).into_iter().partition(|&(h, _, _)| h == (s, idx));
                    l.faint_chain = keep;
                    hit.into_iter().map(|(_, _, line)| line).collect()
                }
                None => Vec::new(),
            };
            for line in chained {
                self.p_push(line);
            }
            // faintMessages runs the ability's End while still active.
            if let Some(slot) = self.side(side).active.iter().position(|&a| a == idx).filter(|&s| s < self.format().active_count()) {
                // The last KO's End comes before the win: no later sweep runs it.
                if self.p1.is_defeated() || self.p2.is_defeated() {
                    if let Some(l) = self.protocol.log_mut() {
                        l.faint_rest = queue[at + 1..].to_vec();
                    }
                    // For the lines only: without a log these don't run here, and the
                    // battle must be the same.
                    let mut before = self.clone();
                    self.last_gas_end(side, slot as u8);
                    if let Some(l) = self.protocol.log_mut() {
                        l.faint_rest.clear();
                    }
                    // So does Cloud Nine and Air Lock's: the weather is back
                    // (data/abilities.ts airlock onEnd). With no win yet (the user still up at its loop's end)
                    // the real End follows and prints it (`suppressor_down_at_loop_end`).
                    if win_next && self.side(side).active_mon(slot).is_some_and(|m| {
                        matches!(m.effective_ability_id(), data::ability_id::CLOUDNINE | data::ability_id::AIRLOCK)
                    }) {
                        self.sync_weather_terrain_cache();
                        self.refresh_weather_formes(false);
                    }
                    let ended = self.gas_ended & !before.gas_ended;
                    let fallen = |b: &Self| [(SideRef::P1, 0), (SideRef::P1, 1), (SideRef::P2, 0), (SideRef::P2, 1)]
                        .map(|(s, sl)| b.side(s).active_mon(sl).map_or(u8::MAX, |m| m.supreme_overlord_fallen));
                    let started = fallen(self);
                    std::mem::swap(&mut before.protocol, &mut self.protocol);
                    *self = before;
                    let had = fallen(self);
                    if let Some(l) = self.protocol.log_mut() {
                        l.gas_end_printed |= ended;
                        for (i, n) in started.into_iter().enumerate().filter(|&(i, n)| n != had[i]) {
                            l.faint_fallen[i] = n;
                        }
                    }
                }
                // A Receiver's lines wait in the window already, under the Faint event:
                // the ability ends after them (sim/battle.ts faintMessages).
                let of = format!("|[of] {id}");
                let after = self.protocol.log().and_then(|l| l.window.as_deref()).and_then(|w| {
                    w.entries.iter().rev().find(|(_, e)| {
                        matches!(e, crate::protocol::WinEntry::Line(x) if x.starts_with("|-ability|") && x.ends_with(&of)
                            && (x.contains("|[from] ability: Receiver|") || x.contains("|[from] ability: Power of Alchemy|")))
                    }).map(|&(k, _)| (k, w.hit))
                });
                let saved = self.p_key_save();
                if after.is_some() {
                    self.p_key_restore(after);
                }
                self.p_ability_end_lines(side, slot as u8, true);
                self.p_key_restore(saved);
            }
            // A formeRegression forme returns to the set species, shown on the
            // now inactive mon unless it wore an Illusion (sim/battle.ts
            // faintMessages).
            let owed = self.protocol.log_mut().is_some_and(|l| {
                let bit = 1u16 << (s as u16 * 8 + idx as u16);
                let owed = l.faint_regressed & bit != 0;
                l.faint_regressed &= !bit;
                owed
            });
            let origin = self.side(side).team.get(idx as usize).and_then(|m| {
                m.forme_regression_origin().or_else(|| owed.then_some(m.species_id))
            });
            let disguised = self.p_disguise(side, idx) != idx;
            if let (Some(origin), false) = (origin, disguised) {
                let m = &self.side(side).team[idx as usize];
                let det = self.p_details_of(side, idx, origin, m.level, m.gender);
                let name = self.p_name(side, idx).to_string();
                self.p_push(format!("|detailschange|p{}: {name}|{det}|[silent]", s + 1));
                if let Some(d) = self.protocol.log_mut().and_then(|l| l.details_species[s as usize].get_mut(idx as usize)) {
                    *d = origin;
                }
            }
            if let Some(l) = self.protocol.log_mut() {
                // faintMessages clears the disguise (sim/battle.ts:2565):
                // `p_disguise` ends with the `|faint|` line.
                l.fainted_logged |= 1u16 << (s as u16 * 8 + idx as u16);
            }
            last = Some(side);
        }
        if let Some(l) = self.protocol.log_mut() {
            l.last_faint = last.map(|s| s as u8);
        }
        if check_win {
            self.p_check_win(last);
        }
    }

    /// runMove's closing `faintMessages(); checkWin();` (sim/battle-actions.ts:347-348).
    #[inline(always)]
    pub(crate) fn p_move_end_win_check(&mut self) {
        self.flush_fling_item();
        if self.plog() {
            self.p_move_end_win_check_cold();
        }
    }

    #[cold]
    #[inline(never)]
    fn p_move_end_win_check_cold(&mut self) {
        self.p_faint_messages();
        let last = self.protocol.log().and_then(|l| l.last_faint).map(|s| if s == 0 { SideRef::P1 } else { SideRef::P2 });
        self.p_check_win(last);
        if self.protocol.log_mut().is_some_and(|l| std::mem::take(&mut l.status_loop) && l.ended) {
            self.attract_update_past_end();
        }
    }

    /// PS `checkWin` (sim/battle.ts:2611): a side with nothing left loses;
    /// both out -> the side of the last faint wins (gen 5+).
    #[inline(always)]
    pub(crate) fn p_check_win(&mut self, last_faint: Option<SideRef>) {
        if self.plog() {
            self.p_check_win_cold(last_faint);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_check_win_cold(&mut self, last_faint: Option<SideRef>) {
        let winner = self.p_winner(last_faint);
        self.p_print_win(winner);
    }

    /// PS `side.pokemonLeft`: the team less the faints already printed. A mon a
    /// later residual handler downed after the battle ended still counts.
    pub(crate) fn p_pokemon_left(&self, s: SideRef) -> usize {
        let bit_base = s as u16 * 8;
        let logged = self.protocol.log().map(|l| l.fainted_logged).unwrap_or(0);
        self.side(s)
            .team
            .iter()
            .enumerate()
            .filter(|(i, m)| !(m.fainted && logged & (1 << (bit_base + *i as u16)) != 0))
            .count()
            + self.side(s).conditions.revive_waits as usize
    }

    /// PS `checkWin` by the faints already printed (`pokemonLeft`):
    /// `Some(winner)` (`Some(None)` a tie) once a side has none left.
    pub(crate) fn p_winner(&self, last_faint: Option<SideRef>) -> Option<Option<SideRef>> {
        let (l1, l2) = (self.p_pokemon_left(SideRef::P1), self.p_pokemon_left(SideRef::P2));
        match (l1, l2) {
            (0, 0) => Some(last_faint),
            (0, _) => Some(Some(SideRef::P2)),
            (_, 0) => Some(Some(SideRef::P1)),
            _ => None,
        }
    }

    fn p_print_win(&mut self, winner: Option<Option<SideRef>>) {
        if let Some(w) = winner {
            // The win ends the log: it sorts after everything an open
            // window holds, and the window flushes now.
            // At the hit loop's resolveFaints the lines of the steps after it
            // (AfterMoveSecondary's Eject Button) still follow the win: `add`
            // has no ended check (data/mods/champions/scripts.ts hitStepMoveHitLoop).
            if let Some(win) = self.protocol.log_mut().and_then(|l| l.window.as_deref_mut()) {
                if win.key >> 8 != (255 << 8 | crate::protocol::step::LOOP_FAINT as u32) {
                    win.key = u32::MAX;
                }
            }
            self.p_push("|".to_string());
            match w {
                Some(s) => {
                    let name = self.protocol.log().map(|l| l.player_names[s as usize].clone()).unwrap_or_default();
                    self.p_push(format!("|win|{name}"));
                }
                None => self.p_push("|tie".to_string()),
            }
            // A user down at the hit loop's resolveFaints ends the battle before
            // useMoveInner's `[spread]`, which attrLastMove still writes
            // (sim/battle.ts attrLastMove has no ended check).
            self.p_close_move_window_cold();
            if let Some(l) = self.protocol.log_mut() {
                l.ended = true;
            }
        }
    }

    /// Set the effect of the next `apply_boosts` call.
    #[inline]
    pub(crate) fn p_boost_fx(&mut self, fx: BoostFx) {
        if let Some(l) = self.protocol.log_mut() {
            l.boost_fx = fx;
        }
    }

    #[inline]
    pub(crate) fn p_take_boost_fx(&mut self) -> BoostFx {
        match self.protocol.log_mut() {
            Some(l) => std::mem::take(&mut l.boost_fx),
            None => BoostFx::Move,
        }
    }

    /// The per-stat lines of one `boost` call (sim/battle.ts:2038-2082).
    #[inline(always)]
    pub(crate) fn p_boost_lines(&mut self, side: SideRef, slot: u8, deltas: &[(u8, i8)], before: [i8; 7], fx: BoostFx) {
        if self.plog() {
            self.p_boost_lines_cold(side, slot, deltas, before, fx);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_boost_lines_cold(&mut self, side: SideRef, slot: u8, deltas: &[(u8, i8)], before: [i8; 7], fx: BoostFx) {
        if fx == BoostFx::Silent || self.p_no_foes_left(side) {
            return;
        }
        let Some(after) = self.side(side).active_mon(slot as usize).map(|m| m.boosts) else { return };
        let mut announced = matches!(fx, BoostFx::AbilitySecondary(_));
        for &(idx, delta) in deltas {
            let i = idx as usize;
            if i >= 7 {
                continue;
            }
            let by = (after[i] - before[i]).abs();
            let msg = if delta < 0 || after[i] == -6 { "-unboost" } else { "-boost" };
            let stat = BOOST_NAMES[i];
            if by != 0 {
                match fx {
                    BoostFx::Item(id) => {
                        pmon!(self, msg, side, slot, "|{stat}|{by}|[from] item: {}", item_name(id));
                    }
                    BoostFx::Ability(id) | BoostFx::AbilitySecondary(id) | BoostFx::AbilitySelf(id) => {
                        if !announced {
                            pmon!(self, "-ability", side, slot, "|{}|boost", ability_name(id));
                            announced = true;
                        }
                        pmon!(self, msg, side, slot, "|{stat}|{by}");
                    }
                    _ => pmon!(self, msg, side, slot, "|{stat}|{by}"),
                }
            } else {
                let show = match fx {
                    BoostFx::Ability(_) => false,
                    BoostFx::AbilitySecondary(_) | BoostFx::AbilitySelf(_) => true,
                    BoostFx::Move | BoostFx::Item(_) => true,
                    BoostFx::MoveSecondary | BoostFx::MoveSelf | BoostFx::Silent => false,
                };
                if show {
                    pmon!(self, msg, side, slot, "|{stat}|0");
                }
            }
        }
    }

    /// A move's per-hit modifyDamage lines: effectiveness, then crit
    /// (data/mods/champions/scripts.ts:266-285; sim/battle-actions.ts:1796-1814).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn p_hit_messages(
        &mut self,
        a_side: SideRef,
        a_slot: u8,
        t_side: SideRef,
        t_slot: u8,
        move_id: u16,
        attacker: &crate::pokemon::Pokemon,
        defender: &crate::pokemon::Pokemon,
        crit: bool,
        first_hit: bool,
    ) {
        use crate::damage::TypeEff;
        // risingvoltage basePowerCallback's hint (data/moves.ts:15141-15143).
        if move_id == data::move_id::RISINGVOLTAGE
            && matches!(self.terrain, crate::terrain::Terrain::Electric)
            && defender.is_grounded_against(attacker.breaks_mold_of(defender))
            && a_side != t_side
        {
            self.p_push("|-hint|Rising Voltage's BP doubled on grounded target.".to_string());
        }
        let ctx = crate::damage::DamageContext {
            weather: self.effective_weather(),
            terrain: self.terrain,
            champions: self.champions,
            ..crate::damage::DamageContext::default()
        };
        let move_type = crate::damage::move_type_in_ctx(attacker, move_id, &ctx);
        // A Stellar move is super effective on a Terastallized target
        // (sim/pokemon.ts runEffectiveness).
        let mut eff = if move_type < 18 || move_type == 255 {
            crate::damage::effectiveness_for_attack(attacker, move_id, move_type, defender)
        } else {
            TypeEff::Neutral
        };
        if eff != TypeEff::Immune && crate::damage::delta_stream_applies(ctx.weather, ctx.champions, move_id, move_type, defender) {
            self.p_push("|-fieldactivate|Delta Stream".to_string());
            eff = eff.step_down();
        }
        // basePowerCallback of a combined Pledge (data/moves.ts firepledge).
        if self.pledge_combo != 0 && crate::battle::is_pledge(move_id) {
            self.p_push("|-combine".to_string());
        }
        // An intact Disguise makes the hit neutral and never a crit
        // (data/abilities.ts:979-1001; breakable).
        let mut crit = crit;
        let breaks_mold = attacker.breaks_mold_of(defender);
        if !breaks_mold
            && defender.intact_shield_forme(self.hit_category(a_side, a_slot, move_id))
            // hitSub: a Substitute stops it unless the move bypasses or
            // infiltrates (data/abilities.ts disguise onEffectiveness).
            && (defender.substitute_hp() == 0
                || crate::battle::is_sound_move_def(&self.moves()[move_id as usize])
                || matches!(move_id, data::move_id::HYPERSPACEFURY | data::move_id::HYPERSPACEHOLE)
                || self.bypasses_sub_by_ability(a_side, a_slot))
            && eff != TypeEff::Immune
        {
            eff = TypeEff::Neutral;
            crit = false;
        }
        // Tera Shell (sim/pokemon.ts runEffectiveness): a full-HP
        // Terapagos-Terastal announces it and takes a hit it doesn't resist
        // and isn't immune to as resisted; the later hits of that move stay
        // resisted, unannounced (`abilityState.resisted`). Breakable.
        // `defender` is the snapshot from before the move.
        if !breaks_mold
            && defender.species_id == data::species_id::TERAPAGOSTERASTAL
            && defender.effective_ability_id() == data::ability_id::TERASHELL
            && defender.current_hp >= defender.stats.hp
            && move_id != data::move_id::STRUGGLE
            && !matches!(eff, TypeEff::Immune | TypeEff::HalfX | TypeEff::QuarterX | TypeEff::EighthX)
        {
            if first_hit {
                pmon!(self, "-activate", t_side, t_slot, "|ability: Tera Shell");
                // Their onBasePower has asked for the effectiveness too (data/moves.ts collisioncourse).
                if matches!(move_id, data::move_id::COLLISIONCOURSE | data::move_id::ELECTRODRIFT) {
                    pmon!(self, "-activate", t_side, t_slot, "|ability: Tera Shell");
                }
            }
            eff = TypeEff::HalfX;
        }
        let champ = self.protocol.log().is_some_and(|l| l.champions_hp);
        match eff {
            TypeEff::DoubleX | TypeEff::QuadrupleX | TypeEff::OctupleX => {
                if champ {
                    let n = if matches!(eff, TypeEff::QuadrupleX | TypeEff::OctupleX) { 2 } else { 1 };
                    pmon!(self, "-supereffective", t_side, t_slot, "|{n}");
                } else {
                    pmon!(self, "-supereffective", t_side, t_slot);
                }
            }
            TypeEff::HalfX | TypeEff::QuarterX | TypeEff::EighthX => {
                if champ {
                    let n = if matches!(eff, TypeEff::QuarterX | TypeEff::EighthX) { 2 } else { 1 };
                    pmon!(self, "-resisted", t_side, t_slot, "|{n}");
                } else {
                    pmon!(self, "-resisted", t_side, t_slot);
                }
            }
            _ => {}
        }
        if crit {
            pmon!(self, "-crit", t_side, t_slot);
        }
    }

    /// `-start|typechange|<types>` for the mon in `slot`.
    #[inline(always)]
    pub(crate) fn p_typechange(&mut self, side: SideRef, slot: u8, suffix: &str) {
        if self.plog() {
            self.p_typechange_cold(side, slot, suffix);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_typechange_cold(&mut self, side: SideRef, slot: u8, suffix: &str) {
        let Some(m) = self.side(side).active_mon(slot as usize) else { return };
        let (types, n) = m.effective_types();
        let names: Vec<&str> = types[..n as usize].iter().map(|&t| type_name(t)).collect();
        let joined = if names.is_empty() { "???".to_string() } else { names.join("/") };
        pmon!(self, "-start", side, slot, "|typechange|{joined}{suffix}");
    }

    /// Lines after the window's hit loop: tagged `hit` 255.
    pub(crate) fn p_set_hit_after_loop(&mut self) {
        self.p_set_hit(255);
    }

    /// The hit loop's end, once per move: faintMessages, then `-hitcount`
    /// (data/mods/champions/scripts.ts:547-551).
    #[inline(always)]
    pub(crate) fn p_loop_end(&mut self) {
        if self.plog() {
            self.p_loop_end_cold();
        } else {
            self.flush_fling_item();
        }
    }

    /// The hit loop's `-hitcount` line.
    #[inline(never)]
    pub(crate) fn p_loop_hitcount(&mut self, count: Option<(u8, u8, u8)>) {
        self.p_tag_step(crate::protocol::step::HITCOUNT);
        if let Some((s, sl, n)) = count {
            let side = if s == 0 { SideRef::P1 } else { SideRef::P2 };
            if self.protocol.log().is_some_and(|l| l.ended) {
                // The loop's resolveFaints just ended the battle (the user went
                // down too): PS still adds the `-hitcount`, after `|win|`
                // (data/mods/champions/scripts.ts hitStepMoveHitLoop; `add` has no
                // ended check).
                let id = self.p_ident(side, sl);
                if let Some(l) = self.protocol.log_mut() {
                    l.push_past_end(format!("|-hitcount|{id}|{n}"));
                }
            } else {
                pmon!(self, "-hitcount", side, sl, "|{n}");
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn p_loop_end_cold(&mut self) {
        if self.protocol.log().is_some_and(|l| l.loop_ended) {
            return;
        }
        if let Some(l) = self.protocol.log_mut() {
            l.loop_ended = true;
        }
        self.p_set_hit(255);
        self.flush_fling_item();
        self.p_tag_step(crate::protocol::step::LOOP_FAINT);
        let user_down = self
            .protocol
            .log()
            .and_then(|l| l.cur_user)
            .is_some_and(|(s, sl)| !self.side(if s == 0 { SideRef::P1 } else { SideRef::P2 }).active_mon(sl as usize).is_some_and(|m| m.is_alive()));
        self.p_faint_messages_win(user_down);
        let count = self.protocol.log_mut().and_then(|l| l.hitcount.take());
        self.p_loop_hitcount(count);
        // `if (move.ohko && !targets[0].hp) this.battle.add('-ohko')`, after the
        // loop's resolveFaints, `-hitcount` and recoil; `add` has no ended check
        // (sim/battle-actions.ts hitStepMoveHitLoop).
        if self.protocol.log_mut().is_some_and(|l| std::mem::take(&mut l.ohko_pending)) {
            if self.protocol.log().is_some_and(|l| l.ended) {
                if let Some(l) = self.protocol.log_mut() {
                    l.push_past_end("|-ohko".to_string());
                }
            } else {
                let saved = self.p_key_save();
                self.p_tag_step(crate::protocol::step::RECOIL);
                self.p_sub(15);
                self.p_push("|-ohko".to_string());
                self.p_key_restore(saved);
            }
        }
        // A move that hit nobody (Self-Destruct on Ghosts) never reached the loop's Update.
        #[cfg(feature = "ps-rng")]
        let looped = !self.rng.is_ps() || self.ps_loop_hits > 0;
        #[cfg(not(feature = "ps-rng"))]
        let looped = true;
        if looped && self.protocol.log().is_some_and(|l| l.ended) {
            self.attract_update_past_end();
        }
    }

    /// `|-activate|..|ability: Emergency Exit|` once per action
    /// (data/mods/champions/abilities.ts emergencyexit).
    #[inline]
    pub(crate) fn p_emergency_exit(&mut self, side: SideRef, slot: u8) {
        let bit = 1u8 << (side as u8 * 2 + slot);
        let Some(l) = self.protocol.log_mut() else { return };
        if l.ee_announced & bit != 0 {
            return;
        }
        l.ee_announced |= bit;
        if l.ended {
            // The hit loop's resolveFaints ended the battle (the user went down):
            // its EmergencyExit still runs and `add` has no ended check.
            let id = self.p_ident(side, slot);
            if let Some(l) = self.protocol.log_mut() {
                l.push_past_end(format!("|-activate|{id}|ability: Emergency Exit"));
            }
            return;
        }
        // The hit loop's Update comes first (data/mods/champions/scripts.ts).
        self.attract_update();
        pmon!(self, "-activate", side, slot, "|ability: Emergency Exit");
    }

    /// The user's Emergency Exit where its recoil or Life Orb strikes.
    #[inline(never)]
    pub(crate) fn p_emergency_exit_here(&mut self, side: SideRef, slot: u8) {
        let bit = 1u8 << (side as u8 * 2 + slot);
        let Some(l) = self.protocol.log_mut() else { return };
        if l.ee_announced & bit == 0 {
            l.ee_announced |= bit;
            pmon!(self, "-activate", side, slot, "|ability: Emergency Exit");
        }
    }

    /// The user's own Emergency Exit inside spreadMoveHit, after the hit's
    /// DamagingHit and ahead of its Update (data/mods/champions/scripts.ts:419).
    pub(crate) fn p_emergency_exit_user(&mut self, side: SideRef, slot: u8) {
        let bit = 1u8 << (side as u8 * 2 + slot);
        let Some(l) = self.protocol.log_mut() else { return };
        if l.ee_announced & bit != 0 {
            return;
        }
        l.ee_announced |= bit;
        if let Some(w) = l.window.as_deref_mut() {
            if !self.in_residual {
                w.key = (w.hit as u32) << 16 | (crate::protocol::step::AFTER_HIT as u32) << 8 | 0xFF;
            }
        }
        pmon!(self, "-activate", side, slot, "|ability: Emergency Exit");
    }

    /// The hit loop's EmergencyExit for the move's targets, after
    /// afterMoveSecondaryEvent (data/mods/champions/scripts.ts:578-589).
    #[inline(always)]
    pub(crate) fn p_emergency_exit_targets(&mut self, actor_side: SideRef, actor_slot: u8, move_id: u16) {
        if self.plog() {
            self.p_emergency_exit_targets_cold(actor_side, actor_slot, move_id);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_emergency_exit_targets_cold(&mut self, actor_side: SideRef, actor_slot: u8, move_id: u16) {
        let Some((snap, true)) = self.hp_before_action else { return };
        // spreadMoveHit's forceSwitch step has already raised forceSwitchFlag on a
        // Dragon Tail or Circle Throw target, and onEmergencyExit returns on it
        // (sim/battle-actions.ts spreadMoveHit, data/mods/champions/abilities.ts).
        let drags = matches!(move_id, data::move_id::DRAGONTAIL | data::move_id::CIRCLETHROW)
            && self.side(actor_side).active_mon(actor_slot as usize).is_some_and(|a| a.is_alive());
        self.p_tag_step(crate::protocol::step::EMERGENCY_EXIT);
        // getMoveTargets lists the user's ally ahead of its foes.
        for side in [actor_side, actor_side.opposing()] {
            let si = side as usize;
            for slot in 0..self.format().active_count().min(2) {
                if side == actor_side && slot as u8 == actor_slot {
                    continue;
                }
                let (team_idx, before) = snap[si][slot];
                let fires = self.side(side).active[slot] == team_idx
                    && self.side(side).active_mon(slot).is_some_and(|m| {
                        let half = m.stats.hp / 2;
                        m.is_alive()
                            && m.effective_ability_id() == data::ability_id::EMERGENCYEXIT
                            && before > half
                            && m.current_hp <= half
                            && !m.pending_self_switch()
                    })
                    && !self.force_switch_flags[si][slot]
                    && !(drags && self.has_eligible_bench(side) && self.can_be_dragged_out(side, slot as u8))
                    && self.first_bench_index(side).is_some();
                if fires {
                    self.p_emergency_exit(side, slot as u8);
                }
            }
        }
    }

    /// Close a damaging move's window: the `[spread]` attr when it had
    /// several targets.
    #[inline(always)]
    pub(crate) fn p_close_move_window(&mut self) {
        if self.plog() {
            self.p_close_move_window_cold();
        }
    }

    #[cold]
    #[inline(never)]
    fn p_close_move_window_cold(&mut self) {
        // smartTarget is not spreadHit (sim/battle-actions.ts:551).
        let spread = self.protocol.log().is_some_and(|l| l.active_move != data::move_id::DRAGONDARTS && l.window.as_deref().is_some_and(|w| w.n_ranks > 1));
        self.p_window_close(spread);
        if let Some(l) = self.protocol.log_mut() {
            l.loop_ended = false;
        }
    }

    /// A permanent forme change (`formeChange(..., isPermanent)`): the new
    /// `details` and its `detailschange` line.
    #[inline(always)]
    pub(crate) fn p_permanent_forme(&mut self, side: SideRef, slot: u8, species: u16) {
        if self.plog() {
            self.p_permanent_forme_cold(side, slot, species);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_permanent_forme_cold(&mut self, side: SideRef, slot: u8, species: u16) {
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        if let Some(l) = self.protocol.log_mut() {
            if let Some(d) = l.details_species[side as usize].get_mut(idx as usize) {
                *d = species;
            }
        }
        let det = self.p_details(side, idx);
        pmon!(self, "detailschange", side, slot, "|{det}");
    }

    /// setAbility's `-ability|<mon>|New|Old|[from] move: X[|[of] source]`
    /// (sim/pokemon.ts:1926-1939).
    pub(crate) fn p_ability_change(&mut self, side: SideRef, slot: u8, new: u16, old: u16, move_id: u16, of: Option<(SideRef, u8)>) {
        if !self.plog() {
            return;
        }
        let of = of.map(|(s, sl)| format!("|[of] {}", self.p_ident(s, sl))).unwrap_or_default();
        pmon!(self, "-ability", side, slot, "|{}|{}|[from] move: {}{of}", ability_name(new), ability_name(old), move_name(move_id));
    }

    /// Team preview comes before onBattleStart crowns a Zacian or Zamazenta
    /// (data/conditions.ts zacian): `det` with the forme its set names.
    pub(crate) fn p_preview_forme(&self, side: SideRef, idx: u8, det: String) -> String {
        match self.side(side).team.get(idx as usize).map(|m| m.set_species_id) {
            Some(data::species_id::ZACIAN | data::species_id::ZAMAZENTA) => det.replacen("-Crowned", "", 1),
            _ => det,
        }
    }

    /// neutralizinggas onEnd's line for a fainting holder, still in its slot when
    /// faintMessages runs it (data/abilities.ts neutralizinggas).
    pub(crate) fn p_gas_end_line(&mut self, side: SideRef, slot: u8) {
        if self.plog() {
            let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
            let tag = slot_tag(side, slot);
            let id = format!("{}: {}", std::str::from_utf8(&tag).unwrap_or("p1a"), self.p_name(side, idx));
            self.p_push(format!("|-end|{id}|ability: Neutralizing Gas"));
        }
    }

    /// Silent `-end` lines an ability's End prints when its holder leaves
    /// (switch-out or faint): Flash Fire's boost, Supreme Overlord's count
    /// (data/abilities.ts flashfire onEnd, supremeoverlord onEnd).
    pub(crate) fn p_ability_end_lines(&mut self, side: SideRef, slot: u8, fainting: bool) {
        if !self.plog() {
            return;
        }
        // Its volatiles may be cleared by now: the ability it went down with.
        let had = match self.protocol.log_mut() {
            Some(l) if fainting => std::mem::replace(&mut l.faint_ability[side as usize * 2 + (slot as usize).min(1)], u16::MAX),
            _ => u16::MAX,
        };
        let Some(m) = self.side(side).active_mon(slot as usize) else { return };
        let (current, effective) = if had == u16::MAX {
            (crate::ability::current_ability(m), m.effective_ability_id())
        } else {
            (had, had)
        };
        // singleEvent('End') doesn't ask ignoringAbility: Neutralizing Gas doesn't stop these.
        let flash_fire = current == data::ability_id::FLASHFIRE;
        match effective {
            // (Not on a faint: PS prints nothing there.)
            // Champions 1.3.0's Flash Fire has no End (`FLASH_FIRE_PERMANENT`).
            _ if flash_fire
                    && !fainting
                    && m.volatiles.get(crate::pokemon::VolatileKind::FlashFire).is_some_and(|v| v.payload != crate::pokemon::FLASH_FIRE_PERMANENT) =>
            {
                pmon!(self, "-end", side, slot, "|ability: Flash Fire|[silent]");
            }
            // slowstart onEnd: `[silent]` while counting, not on a switch-out
            // (`beingCalledBack`, data/abilities.ts).
            // Gastro Acid stops the count, not the state: the faint still ends it.
            id if fainting
                && m.slow_start_active_turns > 0
                && (id == data::ability_id::SLOWSTART || (m.ability_suppressed && current == data::ability_id::SLOWSTART)) =>
            {
                pmon!(self, "-end", side, slot, "|Slow Start|[silent]");
            }
            // protosynthesis / quarkdrive onEnd: always a silent -end
            // (data/abilities.ts), a suppressed one too: singleEvent('End') doesn't
            // ask ignoringAbility (sim/battle.ts singleEvent).
            _ if matches!(current, data::ability_id::PROTOSYNTHESIS | data::ability_id::QUARKDRIVE) => {
                let name = ability_name(current);
                pmon!(self, "-end", side, slot, "|{name}|[silent]");
            }
            // A switch-out sets beingCalledBack, which skips the line
            // (sim/battle-actions.ts switchIn).
            // A suppressed one too: singleEvent('End') doesn't ask ignoringAbility.
            _ if fainting && current == data::ability_id::SUPREMEOVERLORD => {
                // No line without fallen allies (data/abilities.ts supremeoverlord
                // onEnd, PS d39cea805).
                let given = self.protocol.log().map_or(u8::MAX, |l| l.faint_fallen[side as usize * 2 + (slot as usize).min(1)]);
                let n = if given != u8::MAX { given } else { m.supreme_overlord_fallen };
                if n != 0 && n != u8::MAX {
                    pmon!(self, "-end", side, slot, "|fallen{n}|[silent]");
                }
            }
            _ => {}
        }
    }

    /// Unnerve's onSwitchInPriority 1: in a batch of switch-ins its
    /// announcement precedes every priority-0 ability (data/abilities.ts
    /// unnerve; sim/battle-actions.ts runSwitch fieldEvent('SwitchIn')).
    pub(crate) fn p_pre_announce(&mut self, order: &[(SideRef, u8)]) {
        if !self.plog() {
            return;
        }
        for &(s, sl) in order {
            let ability = self.side(s).active_mon(sl as usize).filter(|m| m.is_alive()).map_or(u16::MAX, |m| m.effective_ability_id());
            if crate::ability::unnerves(ability) {
                // As One's onStart prints both names (data/abilities.ts asoneglastrier).
                if ability != data::ability_id::UNNERVE {
                    pmon!(self, "-ability", s, sl, "|As One");
                }
                pmon!(self, "-ability", s, sl, "|Unnerve");
                if let Some(l) = self.protocol.log_mut() {
                    l.pre_announced |= 1 << (s as u8 * 2 + sl.min(1));
                }
            }
        }
    }

    /// One entering mon's Unnerve, unless already announced for its batch.
    pub(crate) fn p_pre_announce_once(&mut self, side: SideRef, slot: u8) {
        let bit = 1 << (side as u8 * 2 + slot.min(1));
        if self.protocol.log().is_some_and(|l| l.pre_announced & bit == 0) {
            self.p_pre_announce(&[(side, slot)]);
        }
    }

    /// PS `Side.toString()`: `p1: <player name>`.
    pub(crate) fn p_side_ident(&self, side: SideRef) -> String {
        let name = self.protocol.log().map(|l| l.player_names[side as usize].as_str()).unwrap_or("");
        format!("p{}: {name}", side as u8 + 1)
    }

    /// A side condition move: `-sidestart|<side>|<label>` when it lands,
    /// else the move did nothing (`-fail`, `[still]`).
    #[inline(always)]
    pub(crate) fn p_side_start(&mut self, side: SideRef, lands: bool, label: &str, user_slot: u8) {
        if self.plog() {
            self.p_side_start_cold(side, lands, label, user_slot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_side_start_cold(&mut self, side: SideRef, lands: bool, label: &str, user_slot: u8) {
        if lands {
            let s = self.p_side_ident(side);
            self.p_push(format!("|-sidestart|{s}|{label}"));
        } else {
            // The running move's user: a bounced move's is the Magic Bounce holder.
            let us = match self.protocol.log().and_then(|l| l.status_ctx) {
                Some((s, _, _)) => if s == 0 { SideRef::P1 } else { SideRef::P2 },
                None => self.p_user_side(),
            };
            self.p_try_fail(us, user_slot);
        }
    }

    /// The side of the mon whose move is running.
    fn p_user_side(&self) -> SideRef {
        match self.protocol.log().and_then(|l| l.cur_user) {
            Some((1, _)) => SideRef::P2,
            _ => SideRef::P1,
        }
    }

    /// A status move's missed accuracy roll (`-miss`, `[miss]`).
    pub(crate) fn p_status_miss(&mut self) {
        if self.status_spread_rolls {
            if let Some((us, usl, ts, tsl)) = self.status_acc_pair() {
                self.p_miss(us, usl, ts, tsl);
            }
            return;
        }
        let Some((us, usl, Some((ts, tsl)))) = self.protocol.log().and_then(|l| l.status_ctx) else { return };
        let side = |s: u8| if s == 0 { SideRef::P1 } else { SideRef::P2 };
        self.p_miss(side(us), usl, side(ts), tsl);
    }

    /// The generic failed-status-move lines, unless something was printed
    /// for the move already.
    #[inline]
    pub(crate) fn p_status_fail_fallback(&mut self, side: SideRef, slot: u8) {
        // Protean's type change from onPrepareHit doesn't explain anything, nor does
        // the Micle Berry its accuracy check used up (data/items.ts micleberry
        // condition onSourceAccuracy).
        let explained = self.protocol.log().is_some_and(|l| {
            let n = l.since_move as usize;
            n > 2
                || n > l.lines.len()
                || l.lines[l.lines.len() - n..].iter().any(|x| {
                    !(x.contains("|typechange|") && x.contains("[from] ability: "))
                        && !(x.starts_with("|-enditem|") && x.ends_with("|Micle Berry"))
                })
        });
        if !self.plog() || explained {
            return;
        }
        self.p_try_fail(side, slot);
    }

    /// Heal Bell / Aromatherapy: `-curestatus` for every statused team
    /// member in PS team order, before the engine clears them.
    #[inline(always)]
    pub(crate) fn p_cure_team_lines(&mut self, side: SideRef, user_slot: u8, heal_bell: bool) {
        if self.plog() {
            self.p_cure_team_lines_cold(side, user_slot, heal_bell);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_cure_team_lines_cold(&mut self, side: SideRef, user_slot: u8, heal_bell: bool) {
        let order = self.side(side).ps_order;
        let n = self.side(side).team.len().min(6);
        for &i in order.iter().take(n) {
            let Some(mon) = self.side(side).team.get(i as usize) else { continue };
            if !mon.is_alive() {
                continue;
            }
            // hasAbility is false off the field (sim/pokemon.ts ignoringAbility).
            if let Some(ability) = self.team_cure_block(side, user_slot, i, heal_bell) {
                if ability != u16::MAX {
                    let id = self.p_ident_idx(side, i);
                    self.p_push(format!("|-immune|{id}|[from] ability: {}", ability_name(ability)));
                }
                continue;
            }
            let st = status_id(mon.status);
            if !st.is_empty() {
                let id = self.p_ident_idx(side, i);
                self.p_push(format!("|-curestatus|{id}|{st}|[msg]"));
            }
        }
    }

    /// A powder move's immunity (sim/battle-actions.ts:669-672; Overcoat,
    /// Safety Goggles).
    #[inline(always)]
    pub(crate) fn p_powder_immune(&mut self, side: SideRef, slot: u8, move_name: &str) {
        if self.plog() {
            self.p_powder_immune_cold(side, slot, move_name);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_powder_immune_cold(&mut self, side: SideRef, slot: u8, move_name: &str) {
        let Some(m) = self.side(side).active_mon(slot as usize) else { return };
        let grass = {
            let (t, n) = m.effective_types();
            t[..n as usize].contains(&4) || m.added_type == 4
        };
        if grass {
            pmon!(self, "-immune", side, slot);
        } else if self.unbroken_ability(side, slot) == data::ability_id::OVERCOAT {
            pmon!(self, "-immune", side, slot, "|[from] ability: Overcoat");
        } else if m.effective_item_id() == data::item_id::SAFETYGOGGLES {
            pmon!(self, "-activate", side, slot, "|item: Safety Goggles|{move_name}");
        }
    }

    /// A status move's setStatus outcome when it did not land
    /// (sim/pokemon.ts setStatus; data/moves.ts safeguard, terrains;
    /// data/abilities.ts limber et al.).
    #[inline(always)]
    pub(crate) fn p_status_move_outcome(&mut self, side: SideRef, slot: u8, status: crate::pokemon::Status, before: Option<crate::pokemon::Status>) {
        if self.plog() {
            self.p_status_move_outcome_cold(side, slot, status, before);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_status_move_outcome_cold(&mut self, side: SideRef, slot: u8, status: crate::pokemon::Status, before: Option<crate::pokemon::Status>) {
        use crate::pokemon::Status;
        let Some(m) = self.side(side).active_mon(slot as usize) else { return };
        if !m.is_alive() || (m.status == status && before == Some(Status::None)) {
            return;
        }
        let user = self.protocol.log().and_then(|l| l.status_ctx).map(|(s, sl, _)| (if s == 0 { SideRef::P1 } else { SideRef::P2 }, sl));
        let prior = before.unwrap_or(Status::None);
        if prior != Status::None {
            if prior == status {
                pmon!(self, "-fail", side, slot, "|{}", status_id(status));
            } else if let Some((us, usl)) = user {
                self.p_try_fail(us, usl);
            }
            return;
        }
        let (types, nt) = m.effective_types();
        let has = |t: u8| types[..nt as usize].contains(&t);
        let type_immune = match status {
            Status::Paralysis => has(3),
            Status::Burn => has(1),
            // setStatus skips runStatusImmunity for a Corrosion source's poison
            // (sim/pokemon.ts setStatus): the later vetoes print instead.
            Status::Poison | Status::Toxic => {
                (has(7) || has(16))
                    && !user.is_some_and(|(us, usl)| self.side(us).active_mon(usl as usize).is_some_and(|u| u.effective_ability_id() == data::ability_id::CORROSION))
            }
            Status::Freeze => has(5),
            _ => false,
        };
        if type_immune {
            pmon!(self, "-immune", side, slot);
            return;
        }
        // Champions' Trick Room makes every mon's action speed negative
        // (data/mods/champions/scripts.ts getActionSpeed), so the terrain's and
        // Safeguard's speedless handlers sort ahead of the mons' own.
        if self.champions && self.trick_room_turns > 0 && self.p_status_field_veto(side, slot, status, user) {
            return;
        }
        let Some(m) = self.side(side).active_mon(slot as usize) else { return };
        // The active move may ignore the breakable vetoes (all but Comatose and
        // Shields Down; sim/battle.ts suppressingAbility).
        let mold = self.suppressed(side, slot);
        let ab = m.effective_ability_id();
        use data::ability_id as a;
        let blocks = !mold && match status {
            Status::Burn => matches!(ab, a::WATERVEIL | a::WATERBUBBLE | a::THERMALEXCHANGE),
            Status::Paralysis => ab == a::LIMBER,
            Status::Sleep => matches!(ab, a::INSOMNIA | a::VITALSPIRIT),
            Status::Poison | Status::Toxic => matches!(ab, a::IMMUNITY | a::PASTELVEIL),
            Status::Freeze => ab == a::MAGMAARMOR,
            Status::None => false,
        } || (!mold && ab == a::PURIFYINGSALT) || ab == a::COMATOSE;
        // leafguard, shieldsdown onSetStatus (data/abilities.ts).
        let weather_block = (!mold && ab == a::LEAFGUARD && matches!(self.effective_weather_for(side, slot), crate::weather::Weather::Sun))
            || Self::shields_down_shielded(m);
        let own_block = blocks || weather_block;
        let grass = {
            let (t, n) = m.effective_types();
            t[..n as usize].contains(&4) || m.added_type == 4
        };
        // The target's own handler and an ally's veil sort by their holders'
        // Speed (sim/battle.ts comparePriority); a tie keeps the veil first.
        // Under ps-rng the SetStatus sort's own order, ties shuffled
        // (try_set_status_from_src).
        let (rec, nrec) = self.ps_set_status_order;
        let rec = &rec[..nrec as usize];
        let pos = |e: u8| rec.iter().position(|&x| x == e);
        let own_first = |b: &Self, h: u8| {
            own_block
                && h != slot
                && match (pos(slot), pos(1 << 4 | h)) {
                    (Some(o), Some(v)) => o < v,
                    _ => b.handler_speed(side, slot) > b.handler_speed(side, h),
                }
        };
        // The first ally-veil handler of `ability` in that order, else the fastest.
        let veil_holder = |b: &Self, ability: u16| {
            rec.iter()
                .filter(|&&x| x >> 4 == 1)
                .map(|&x| x & 0xF)
                .find(|&h| b.side(side).active_mon(h as usize).is_some_and(|m| m.is_alive() && m.effective_ability_id() == ability) && !b.suppressed(side, h))
        };
        // sweetveil / pastelveil onAllySetStatus: `-block`, naming the holder
        // (data/abilities.ts).
        let veil = match status {
            Status::Sleep => Some((data::ability_id::SWEETVEIL, "Sweet Veil")),
            Status::Poison | Status::Toxic => Some((data::ability_id::PASTELVEIL, "Pastel Veil")),
            _ => None,
        };
        // Uproar's onAnySetStatus ran first and printed its own `-fail`
        // (try_set_status_from_src): a slower Sweet Veil never sees the event.
        if status == Status::Sleep
            && self.any_uproar()
            && self.uproar_ahead_of_veil(side, grass && user.is_some_and(|u| u != (side, slot)))
            && !self.own_block_ahead_of_uproar(side, slot)
        {
            return;
        }
        if let Some((veil, name)) = veil {
            let holder = veil_holder(self, veil).or_else(|| self.fastest_ally_holder(side, veil));
            if let Some(h) = holder.filter(|&h| !(h == slot && veil == data::ability_id::PASTELVEIL)) {
                if !own_first(self, h) {
                    let of = self.p_ident(side, h);
                    pmon!(self, "-block", side, slot, "|ability: {name}|[of] {of}");
                    return;
                }
            }
        }
        // flowerveil onAllySetStatus: a move's own status prints it, a secondary's doesn't
        // (data/abilities.ts flowerveil).
        if user.is_some() && grass {
            let holder = veil_holder(self, data::ability_id::FLOWERVEIL).or_else(|| {
                (0..self.format().active_count() as u8).find(|&sl| {
                    self.side(side).active_mon(sl as usize).is_some_and(|h| h.is_alive() && h.effective_ability_id() == data::ability_id::FLOWERVEIL)
                        && !self.suppressed(side, sl)
                })
            });
            if let Some(h) = holder {
                if !own_first(self, h) {
                    let of = self.p_ident(side, h);
                    pmon!(self, "-block", side, slot, "|ability: Flower Veil|[of] {of}");
                    return;
                }
            }
        }
        if own_block {
            pmon!(self, "-immune", side, slot, "|[from] ability: {}", ability_name(ab));
            return;
        }
        // The holder's handlers sort by its speed, ahead of the side's and field's,
        // which have none (sim/battle.ts resolvePriority).
        self.p_status_field_veto(side, slot, status, user);
    }

    /// The terrain's and Safeguard's SetStatus vetoes, which have no speed.
    /// A terrain's state has no `target`, so its handler keeps a plain
    /// condition's subOrder 2 and runs ahead of Safeguard's side condition (4).
    fn p_status_field_veto(&mut self, side: SideRef, slot: u8, status: crate::pokemon::Status, user: Option<(SideRef, u8)>) -> bool {
        use crate::pokemon::Status;
        let Some(m) = self.side(side).active_mon(slot as usize) else { return false };
        if m.is_grounded_against(self.suppressed(side, slot)) && m.semi_invuln == 0 {
            if matches!(self.terrain, crate::terrain::Terrain::Misty) {
                pmon!(self, "-activate", side, slot, "|move: Misty Terrain");
                return true;
            }
            if matches!(self.terrain, crate::terrain::Terrain::Electric) && status == Status::Sleep {
                pmon!(self, "-activate", side, slot, "|move: Electric Terrain");
                return true;
            }
        }
        if user.is_some_and(|u| self.safeguard_stops((side, slot), u)) {
            pmon!(self, "-activate", side, slot, "|move: Safeguard");
            return true;
        }
        false
    }

    /// Grassy Terrain's per-mon residual heal (data/moves.ts grassyterrain
    /// onResidual): printed when HP moved.
    #[inline(always)]
    pub(crate) fn p_grassy_heal(&mut self, side: SideRef, slot: u8) {
        if self.plog() {
            self.p_grassy_heal_cold(side, slot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_grassy_heal_cold(&mut self, side: SideRef, slot: u8) {
        let before = self.protocol.log().map(|l| l.res_hp_before).unwrap_or(0);
        if self.side(side).active_mon(slot as usize).is_some_and(|m| m.current_hp != before) {
            self.p_heal(side, slot, "|[from] Grassy Terrain");
        }
    }

    /// The partial-trapping move holding the mon in `slot`.
    pub(crate) fn p_trap_move(&self, side: SideRef, slot: u8) -> u16 {
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        self.protocol.log().and_then(|l| l.trap_move[side as usize].get(idx as usize).copied()).unwrap_or(u16::MAX)
    }

    /// partiallytrapped's end (data/conditions.ts:238-247).
    #[inline(always)]
    pub(crate) fn p_trap_end(&mut self, side: SideRef, slot: u8, suffix: &str) {
        if self.plog() {
            self.p_trap_end_cold(side, slot, suffix);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_trap_end_cold(&mut self, side: SideRef, slot: u8, suffix: &str) {
        let mv = self.p_trap_move(side, slot);
        pmon!(self, "-end", side, slot, "|{}|[partiallytrapped]{suffix}", move_name(mv));
    }

    /// Durations that run out in this residual, printed at their PS
    /// order: volatiles (taunt 15, encore 16, disable 17, heal block 20,
    /// throat chop 22), side conditions (26) and field effects (27). The
    /// engine decrements these after the residuals, silently.
    #[inline(always)]
    pub(crate) fn p_residual_timer_ends(&mut self) {
        if self.plog() {
            self.p_residual_timer_ends_cold();
        }
    }

    #[cold]
    #[inline(never)]
    fn p_residual_timer_ends_cold(&mut self) {
        for side in [SideRef::P1, SideRef::P2] {
            for slot in 0..self.format().active_count().min(2) as u8 {
                let Some(m) = self.side(side).active_mon(slot as usize).filter(|m| m.is_alive()) else { continue };
                let taunt = m.taunt_turns() == 1;
                let encore = m.encore_turns() > 0 && {
                    let locked = m.encored_move_slot() as usize;
                    m.encore_turns() == 1 || m.pp.get(locked).copied().unwrap_or(0) == 0
                };
                let disable = m.disabled_move_slot() != 255 && m.disable_turns() == 1;
                let heal_block = m.heal_block_turns() == 1;
                let throat_chop = m.throat_chop_turns() == 1;
                if taunt {
                    self.p_res(15, 0, Some((side, slot)));
                    pmon!(self, "-end", side, slot, "|move: Taunt");
                }
                if encore {
                    self.p_res(16, 0, Some((side, slot)));
                    pmon!(self, "-end", side, slot, "|Encore");
                }
                if disable {
                    self.p_res(17, 0, Some((side, slot)));
                    pmon!(self, "-end", side, slot, "|Disable");
                }
                if heal_block {
                    self.p_res(20, 0, Some((side, slot)));
                    pmon!(self, "-end", side, slot, "|move: Heal Block");
                }
                if throat_chop {
                    self.p_res(22, 0, Some((side, slot)));
                    pmon!(self, "-end", side, slot, "|Throat Chop|[silent]");
                }
            }
        }
        for side in [SideRef::P1, SideRef::P2] {
            let c = self.side(side).conditions;
            let sid = self.p_side_ident(side);
            for (turns, sub, label) in [
                (c.reflect_turns, 1u8, "Reflect"),
                (c.light_screen_turns, 2, "move: Light Screen"),
                (c.safeguard_turns, 3, "Safeguard"),
                (c.mist_turns, 4, "Mist"),
                (c.tailwind_turns, 5, "move: Tailwind"),
                (c.aurora_veil_turns, 10, "move: Aurora Veil"),
                (c.water_pledge_turns, 7, "Water Pledge"),
                (c.fire_pledge_turns, 8, "Fire Pledge"),
                (c.grass_pledge_turns, 9, "Grass Pledge"),
            ] {
                if turns == 1 {
                    self.p_res_side(side, sub);
                    self.p_push(format!("|-sideend|{sid}|{label}"));
                }
            }
        }
        if self.trick_room_turns == 1 {
            self.p_res(27, 1, None);
            self.p_push("|-fieldend|move: Trick Room".to_string());
        }
        if self.gravity_turns == 1 {
            self.p_res(27, 2, None);
            self.p_push("|-fieldend|move: Gravity".to_string());
        }
        if self.wonder_room_turns == 1 {
            self.p_res(27, 5, None);
            self.p_push("|-fieldend|move: Wonder Room".to_string());
        }
        if self.magic_room_turns == 1 {
            self.p_res(27, 6, None);
            let src = self.p_magic_room_source();
            self.p_push(format!("|-fieldend|move: Magic Room|[of] {src}"));
        }
        if self.terrain_turns == 1 && self.terrain != crate::terrain::Terrain::None {
            self.p_res(27, 7, None);
            let t = terrain_end_name(self.terrain);
            self.p_push(format!("|-fieldend|{t}"));
            // clearTerrain's TerrainChange (Mimicry, Quark Drive) follows in `eot_terrain`.
        }
    }

    /// Announce-only ability onStart lines (data/abilities.ts).
    #[inline(always)]
    pub(crate) fn p_ability_announce(&mut self, side: SideRef, slot: u8, ability: u16) {
        if self.plog() {
            self.p_ability_announce_cold(side, slot, ability);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_ability_announce_cold(&mut self, side: SideRef, slot: u8, ability: u16) {
        use data::ability_id as a;
        let bit = 1u8 << (side as u8 * 2 + slot.min(1));
        if crate::ability::unnerves(ability)
            && self.protocol.log_mut().is_some_and(|l| {
                let was = l.pre_announced & bit != 0;
                l.pre_announced &= !bit;
                was
            })
        {
            return;
        }
        if matches!(ability, a::ASONEGLASTRIER | a::ASONESPECTRIER) {
            pmon!(self, "-ability", side, slot, "|As One");
            pmon!(self, "-ability", side, slot, "|Unnerve");
        }
        let announce = matches!(
            ability,
            a::MOLDBREAKER
                | a::TERAVOLT
                | a::TURBOBLAZE
                | a::PRESSURE
                | a::UNNERVE
                | a::FAIRYAURA
                | a::DARKAURA
                | a::AURABREAK
                | a::COMATOSE
                | a::NEUTRALIZINGGAS
                | a::BEADSOFRUIN
                | a::SWORDOFRUIN
                | a::TABLETSOFRUIN
                | a::VESSELOFRUIN
        );
        // The auras' and Ruin abilities' onStart return under
        // suppressingAbility: a Mold Breaker phazer's drag (data/abilities.ts
        // fairyaura; sim/battle.ts suppressingAbility).
        // Aura Break's only does as a switch-in (singleEvent: it is breakable).
        let suppressed = match ability {
            a::FAIRYAURA | a::DARKAURA | a::BEADSOFRUIN | a::SWORDOFRUIN | a::TABLETSOFRUIN | a::VESSELOFRUIN => self.suppressed(side, slot),
            a::AURABREAK => self.start_suppressed(side, slot),
            _ => false,
        };
        if announce && !suppressed {
            pmon!(self, "-ability", side, slot, "|{}", ability_name(ability));
        }
        // frisk onStart (data/abilities.ts frisk): each foe's item.
        if ability == a::FRISK {
            let foe = side.opposing();
            for s in 0..self.format().active_count().min(2) as u8 {
                let item = self.side(foe).active_mon(s as usize).filter(|m| m.is_alive()).map_or(u16::MAX, |m| m.item_id);
                if item != u16::MAX {
                    let of = self.p_ident(side, slot);
                    pmon!(self, "-item", foe, s, "|{}|[from] ability: Frisk|[of] {of}", item_name(item));
                }
            }
        }
    }

    /// Air Balloon's onStart (data/items.ts airballoon): announced with
    /// the holder's own switch-in (same priority as abilities, next by
    /// subOrder).
    pub(crate) fn p_air_balloon(&mut self, side: SideRef, slot: u8) {
        if !self.plog() || self.gravity_turns > 0 {
            return;
        }
        if self.side(side).active_mon(slot as usize).is_some_and(|m| m.is_alive() && m.effective_item_id() == data::item_id::AIRBALLOON) {
            pmon!(self, "-item", side, slot, "|Air Balloon");
        }
    }

    /// A switch-in's Air Balloon announced at its Speed's place among the batch's
    /// priority-0 SwitchIn handlers, ahead of a slower mon's ability; its own
    /// ability (priority -1 / -2) runs later (sim/battle.ts fieldEvent's sort).
    pub(crate) fn p_air_balloon_early(&mut self, side: SideRef, slot: u8) {
        let bit = 1u8 << (side as u8 * 2 + slot.min(1));
        if self.protocol.log().is_none_or(|l| l.balloon_announced & bit != 0) {
            return;
        }
        self.p_air_balloon(side, slot);
        if let Some(l) = self.protocol.log_mut() {
            l.balloon_announced |= bit;
        }
    }

    /// The Air Balloon of a mon whose late ability is about to run, unless its
    /// batch announced it already.
    pub(crate) fn p_air_balloon_late(&mut self, side: SideRef, slot: u8) {
        let bit = 1u8 << (side as u8 * 2 + slot.min(1));
        let was = self.protocol.log_mut().is_some_and(|l| {
            let was = l.balloon_announced & bit != 0;
            l.balloon_announced &= !bit;
            was
        });
        if !was {
            self.p_air_balloon(side, slot);
        }
    }

    /// Protosynthesis / Quark Drive's volatile onStart (data/abilities.ts
    /// protosynthesis condition).
    #[inline(always)]
    pub(crate) fn p_paradox_start(&mut self, side: SideRef, slot: u8, ability: u16, stat: u8, from_item: bool) {
        if self.plog() {
            self.p_paradox_start_cold(side, slot, ability, stat, from_item);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_paradox_start_cold(&mut self, side: SideRef, slot: u8, ability: u16, stat: u8, from_item: bool) {
        let name = ability_name(ability);
        let id = if ability == data::ability_id::QUARKDRIVE { "quarkdrive" } else { "protosynthesis" };
        let stat = BOOST_NAMES.get(stat as usize).copied().unwrap_or("atk");
        pmon!(self, "-activate", side, slot, "|ability: {name}{}", if from_item { "|[fromitem]" } else { "" });
        pmon!(self, "-start", side, slot, "|{id}{stat}");
    }

    /// The `-fail|unboost` a blocking ability prints (data/abilities.ts
    /// clearbody / hypercutter / innerfocus ...). `stat` is the blocked stat.
    #[inline(always)]
    pub(crate) fn p_unboost_fail(&mut self, side: SideRef, slot: u8, ability: u16, stat: u8) {
        if self.plog() {
            self.p_unboost_fail_cold(side, slot, ability, stat);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_unboost_fail_cold(&mut self, side: SideRef, slot: u8, ability: u16, stat: u8) {
        use data::ability_id as a;
        let name = ability_name(ability);
        let of = self.p_ident(side, slot);
        let stat_part = match ability {
            a::CLEARBODY | a::WHITESMOKE | a::FULLMETALBODY => String::new(),
            _ => format!("|{}", BOOST_NAMES.get(stat as usize).copied().unwrap_or("atk")),
        };
        pmon!(self, "-fail", side, slot, "|unboost{stat_part}|[from] ability: {name}|[of] {of}");
    }

    /// A non-secondary opposing drop of `stats` that the target's
    /// ability / Clear Amulet vetoed: Clear Body et al. print one
    /// `-fail|unboost`, Hyper Cutter / Big Pecks / Keen Eye one per stat
    /// (data/abilities.ts clearbody, hypercutter; data/items.ts clearamulet).
    pub(crate) fn p_drop_blocked(&mut self, side: SideRef, slot: u8, stats: &[u8]) {
        if !self.plog() {
            return;
        }
        let Some(m) = self.side(side).active_mon(slot as usize) else { return };
        let ab = self.unbroken_ability(side, slot);
        let amulet = m.effective_item_id() == data::item_id::CLEARAMULET;
        let mut blocked = [false; 8];
        for (b, &st) in blocked.iter_mut().zip(stats) {
            *b = crate::ability::blocks_move_stat_drop(m, self.suppressed(side, slot), st);
        }
        if !blocked.contains(&true) {
        } else if amulet {
            // clearamulet onTryBoostPriority 1: ahead of the ability (data/items.ts).
            let of = self.p_ident(side, slot);
            pmon!(self, "-fail", side, slot, "|unboost|[from] item: Clear Amulet|[of] {of}");
        } else if matches!(ab, data::ability_id::CLEARBODY | data::ability_id::WHITESMOKE | data::ability_id::FULLMETALBODY) {
            self.p_unboost_fail(side, slot, ab, 0);
        } else {
            for (&b, &st) in blocked.iter().zip(stats) {
                if b {
                    self.p_unboost_fail(side, slot, ab, st);
                }
            }
        }
    }

    /// `|tag|<ident>|<Item Name>{suffix}`.
    #[inline(always)]
    pub(crate) fn p_item_line(&mut self, tag: &str, side: SideRef, slot: u8, item: u16, suffix: &str) {
        if self.plog() && item != u16::MAX {
            self.p_item_line_cold(tag, side, slot, item, suffix);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_item_line_cold(&mut self, tag: &str, side: SideRef, slot: u8, item: u16, suffix: &str) {
        // ripen onTryEatItem announces itself before the berry goes (data/abilities.ts).
        if suffix == "|[eat]" && self.side(side).active_mon(slot as usize).is_some_and(|m| m.effective_ability_id() == data::ability_id::RIPEN) {
            pmon!(self, "-activate", side, slot, "|ability: Ripen");
        }
        pmon!(self, tag, side, slot, "|{}{suffix}", item_name(item));
    }

    /// An HP berry: `-enditem|[eat]`, then its heal if HP moved
    /// (sim/pokemon.ts:1783, data/items.ts sitrusberry onEat).
    #[inline(always)]
    pub(crate) fn p_berry_heal(&mut self, side: SideRef, slot: u8, item: u16, hp_before: u16) {
        if self.plog() {
            self.p_berry_heal_cold(side, slot, item, hp_before);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_berry_heal_cold(&mut self, side: SideRef, slot: u8, item: u16, hp_before: u16) {
        self.p_item_line("-enditem", side, slot, item, "|[eat]");
        if self.side(side).active_mon(slot as usize).is_some_and(|m| m.current_hp != hp_before) {
            let suffix = format!("|[from] item: {}", item_name(item));
            self.p_heal(side, slot, &suffix);
        }
    }

    /// Set the effect of the next status infliction.
    #[inline]
    pub(crate) fn p_status_fx(&mut self, fx: crate::protocol::StatusFx) {
        if let Some(l) = self.protocol.log_mut() {
            l.status_fx = fx;
        }
    }

    /// `-status` for a status that just landed, suffixed per its effect.
    #[inline(always)]
    pub(crate) fn p_status_line(&mut self, side: SideRef, slot: u8, status: crate::pokemon::Status, fx: crate::protocol::StatusFx) {
        if self.plog() {
            self.p_status_line_cold(side, slot, status, fx);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_status_line_cold(&mut self, side: SideRef, slot: u8, status: crate::pokemon::Status, fx: crate::protocol::StatusFx) {
        use crate::protocol::StatusFx;
        let st = status_id(status);
        let fx = match fx {
            StatusFx::Plain if status == crate::pokemon::Status::Sleep => {
                match self.protocol.log().map(|l| l.active_move).unwrap_or(u16::MAX) {
                    u16::MAX => StatusFx::Plain,
                    mv => StatusFx::Move(mv),
                }
            }
            other => other,
        };
        match fx {
            StatusFx::Plain | StatusFx::Bare => pmon!(self, "-status", side, slot, "|{st}"),
            StatusFx::Move(mv) => {
                if status == crate::pokemon::Status::Sleep {
                    pmon!(self, "-status", side, slot, "|{st}|[from] move: {}", move_name(mv));
                } else {
                    pmon!(self, "-status", side, slot, "|{st}");
                }
            }
            StatusFx::Item(id) => pmon!(self, "-status", side, slot, "|{st}|[from] item: {}", item_name(id)),
            StatusFx::Ability(id, s, sl) => {
                let src = if s == 0 { SideRef::P1 } else { SideRef::P2 };
                let of = self.p_ident(src, sl);
                pmon!(self, "-status", side, slot, "|{st}|[from] ability: {}|[of] {of}", ability_name(id));
            }
        }
    }

    /// PS `getTarget` + `getRandomTarget` (sim/battle.ts): the mon the
    /// `|move|` line names. Random foe picks PS draws but the engine does
    /// not are read from the keyed oracle (`Rng::log_pick`).
    pub(crate) fn p_display_target(&mut self, side: SideRef, slot: u8, move_id: u16, chosen: Option<crate::choice::Target>) -> Option<(SideRef, u8)> {
        let n_active = self.format().active_count() as u8;
        let tcode = self.moves()[move_id as usize].target;
        let alive = |b: &Battle, s: SideRef, sl: u8| b.side(s).active_mon(sl as usize).is_some_and(|m| m.is_alive());
        match tcode {
            1 | 7 | 8 | 9 | 12 => return Some((side, slot)),
            3 if chosen.is_none_or(|t| t.side == side && t.slot == slot) => return Some((side, slot)),
            _ => {}
        }
        // Champions getTarget retargets a move aimed at a commanding foe
        // (data/mods/champions/scripts.ts getTarget / getRandomTarget).
        let champions = self.champions;
        let commanding = |b: &Battle, s: SideRef, sl: u8| champions && b.side(s).active_mon(sl as usize).is_some_and(|m| m.commanding);
        if matches!(tcode, 0 | 2 | 3 | 4 | 10) {
            if let Some(t) = chosen {
                // futuremove at its own slot after an Ally Switch (sim/battle.ts getTarget).
                if t.side == side && t.slot == slot && matches!(move_id, data::move_id::FUTURESIGHT | data::move_id::DOOMDESIRE) {
                    return Some((side, slot));
                }
                if t.slot < n_active && !(t.side == side && t.slot == slot) {
                    if alive(self, t.side, t.slot) && !((t.side != side || tcode == 3) && commanding(self, t.side, t.slot)) {
                        return Some((t.side, t.slot));
                    }
                    // Dragon Darts picks a foe instead (getTarget's smartTarget branch).
                    if t.side == side && move_id != data::move_id::DRAGONDARTS {
                        // sim/battle.ts getTarget: adjacentAllyOrSelf falls back to
                        // the user when the ally fainted.
                        return Some(if tcode == 3 { (side, slot) } else { (t.side, t.slot) });
                    }
                }
            }
        }
        if tcode == 2 {
            let ally = slot ^ 1;
            return (n_active > 1 && alive(self, side, ally)).then_some((side, ally));
        }
        let foe = side.opposing();
        if n_active == 1 {
            return Some((foe, 0));
        }
        let mut live = [0u8; 2];
        let mut n = 0usize;
        for s in 0..n_active.min(2) {
            if alive(self, foe, s) && !commanding(self, foe, s) {
                live[n] = s;
                n += 1;
            }
        }
        if n == 0 {
            return Some((foe, 0));
        }
        // Under PS's PRNG the engine drew runMove's getTarget pick itself
        // (sim/battle.ts getTarget -> getRandomTarget -> side.randomFoe).
        #[cfg(feature = "ps-rng")]
        if self.rng.is_ps() {
            if let Some(p) = self.protocol.log_mut().and_then(|l| l.ps_target_pick.take()) {
                // A Stalwart lock a calling move started aims at the user's
                // own location (sim/battle.ts getTarget's originalTarget).
                if (p.0 == foe || p.0 == side) && alive(self, p.0, p.1) {
                    return Some(p);
                }
            }
        }
        let actor = (match side { SideRef::P1 => 0u8, SideRef::P2 => 2 }) + slot;
        let key = crate::rng::RngKey { turn: self.turn + 1, actor, target: crate::rng::NO_SLOT, move_id, decision: crate::rng::RngDecision::Range };
        let keyed = self.rng.log_pick(key, n as u32);
        let pick = keyed.unwrap_or(0) as usize;
        if tcode == 13 && chosen.is_none() {
            let rp = keyed.map(|_| (foe, live[pick.min(n - 1)]));
            if let Some(l) = self.protocol.log_mut() {
                l.random_pick = rp;
            }
        }
        Some((foe, live[pick.min(n - 1)]))
    }

    /// Hold the `|move|` line for the action now running (see
    /// `ProtocolLog::pending_move`).
    #[inline(always)]
    pub(crate) fn p_move_announce(&mut self, side: SideRef, slot: u8, move_id: u16, attacker: &crate::pokemon::Pokemon, chosen: Option<crate::choice::Target>) {
        if self.plog() {
            self.p_move_announce_cold(side, slot, move_id, attacker, chosen);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_move_announce_cold(&mut self, side: SideRef, slot: u8, move_id: u16, attacker: &crate::pokemon::Pokemon, chosen: Option<crate::choice::Target>) {
        // getTarget's null for a location that is now the user's own.
        let own_loc = self.target_is_own_loc(side, slot, &self.moves()[move_id as usize], attacker, chosen);
        let mut display = if own_loc { None } else { self.p_display_target(side, slot, move_id, chosen) };
        // getMoveTargets' RedirectTarget (Follow Me, Rage Powder, Lightning
        // Rod; sim/pokemon.ts:829-831), after the `|move|` line, which is
        // then retargeted. Lightning Rod / Storm Drain announce themselves.
        let mut rod: Option<(SideRef, u8, u16)> = None;
        if let Some(t) = display {
            let m = &self.moves()[move_id as usize];
            if matches!(m.target, 0 | 4 | 10 | 13) {
                let r = self.resolve_targets(side, slot, move_id, attacker, m, crate::battle::TargetBuf::single(t));
                if r.len() == 1 {
                    if r[0] != t {
                        // A Follow Me user drew it for that, whatever its ability. (Not from its ally: onFoeRedirectTarget.)
                        let ab = self.side(r[0].0).active_mon(r[0].1 as usize).filter(|x| r[0].0 == side || !x.redirecting_this_turn()).map_or(0, |x| x.effective_ability_id());
                        if matches!(ab, data::ability_id::LIGHTNINGROD | data::ability_id::STORMDRAIN) {
                            rod = Some((r[0].0, r[0].1, ab));
                        }
                    }
                    display = Some(r[0]);
                }
            }
        }
        // A spread move whose shown target isn't among getMoveTargets' targets
        // shows the last of them: the ally after both foes fainted
        // (sim/pokemon.ts getMoveTargets retargetLastMove).
        let tcode = self.moves()[move_id as usize].target;
        if matches!(tcode, 5 | 6) && self.format().active_count() > 1 {
            let on = |b: &Battle, s: SideRef, sl: u8| b.listed_target(s, sl);
            let mut list = [(side, slot); 3];
            let mut n = 0;
            if tcode == 5 && on(self, side, slot ^ 1) {
                list[n] = (side, slot ^ 1);
                n += 1;
            }
            for s in 0..2u8 {
                if on(self, side.opposing(), s) {
                    list[n] = (side.opposing(), s);
                    n += 1;
                }
            }
            if n > 0 && !display.is_some_and(|d| list[..n].contains(&d)) {
                display = Some(list[n - 1]);
            }
        }
        // frz onModifyMove: a defrost move thaws its user before `|move|`
        // (data/conditions.ts frz).
        if self.protocol.log_mut().is_some_and(|l| std::mem::take(&mut l.defrost_pending)) {
            pmon!(self, "-curestatus", side, slot, "|frz|[from] move: {}", move_name(move_id));
        }
        // Curse from a non-Ghost targets itself (data/moves.ts curse onModifyMove).
        // So does one queued before its user became a Ghost (sim/battle-queue.ts resolveAction).
        if move_id == data::move_id::CURSE
            && ((!attacker.effective_types().0[..attacker.effective_types().1 as usize].contains(&13) && attacker.added_type != 13)
                || self.curse_pinned_self(side, slot))
        {
            display = Some((side, slot));
        }
        // wonderroom onModifyMove (data/moves.ts) on a move with overrideOffensiveStat.
        if move_id == data::move_id::BODYPRESS && self.wonder_room_turns > 0 {
            self.p_push("|-hint|Body Press uses Def boosts when Wonder Room is active.".to_string());
        }
        // struggle onModifyMove, before the `|move|` line (data/moves.ts:18226).
        if move_id == data::move_id::STRUGGLE && !self.protocol.log_mut().is_some_and(|l| std::mem::take(&mut l.struggle_announced)) {
            pmon!(self, "-activate", side, slot, "|move: Struggle");
        }
        // Expanding Force in Psychic Terrain re-picks its target after each
        // ModifyMove (sim/battle-actions.ts:432-443).
        if move_id == data::move_id::EXPANDINGFORCE
            && matches!(self.terrain, crate::terrain::Terrain::Psychic)
            && attacker.is_grounded()
            && self.format().active_count() > 1
        {
            let foe = side.opposing();
            let live: Vec<u8> = (0..2u8).filter(|&s| self.listed_target(foe, s)).collect();
            if !live.is_empty() {
                let actor = (match side { SideRef::P1 => 0u8, SideRef::P2 => 2 }) + slot;
                let key = crate::rng::RngKey { turn: self.turn + 1, actor, target: crate::rng::NO_SLOT, move_id, decision: crate::rng::RngDecision::Range };
                // Two re-picks; the drained queue's last one is shown.
                if let Some(pick) = self.rng.log_pick(key, live.len() as u32) {
                    display = Some((foe, live[(pick as usize).min(live.len() - 1)]));
                }
            }
        }
        let id = self.p_ident(side, slot);
        // getRandomTarget's null for an adjacentAlly move with no ally reaches
        // addMove as `null` (sim/battle.ts getRandomTarget, addMove).
        let tgt = match display {
            Some((s, sl)) => self.p_ident(s, sl),
            None if own_loc || self.moves()[move_id as usize].target == 2 => "null".to_string(),
            None => String::new(),
        };
        let locked = attacker.lockin_turns > 0 || attacker.charging_turns > 0;
        let from = if self.dancing {
            "|[from] ability: Dancer".to_string()
        } else if self.called_from != u16::MAX {
            format!("|[from] move: {}", move_name(self.called_from))
        } else if locked {
            "|[from] lockedmove".to_string()
        } else if move_id == data::move_id::ROUND && self.round_chain[side as usize][(slot as usize).min(1)] {
            "|[from] move: Round".to_string()
        } else if self.pledge_chain[side as usize][(slot as usize).min(1)] != 0 && crate::battle::is_pledge(move_id) {
            format!("|[from] move: {}", move_name(self.pledge_chain[side as usize][(slot as usize).min(1)]))
        } else {
            String::new()
        };
        let line = format!("|move|{id}|{}|{tgt}{from}", move_name(move_id));
        if let Some(l) = self.protocol.log_mut() {
            l.flush_pending_move();
            l.pending_move = Some(line);
            l.move_target = display.map(|(s, sl)| (s as u8, sl));
            l.last_target = None;
            l.since_move = 0;
            // One a status that never landed left behind.
            l.status_fx = crate::protocol::StatusFx::Plain;
            l.cur_user = Some((side as u8, slot));
            l.active_move = move_id;
            l.last_move[side as usize][(slot as usize).min(1)] = move_id;
        }
        if let Some((rs, rsl, ab)) = rod {
            pmon!(self, "-activate", rs, rsl, "|ability: {}", ability_name(ab));
        }
    }

    /// Drop a held `|move|` line (the move was stopped before PS prints it).
    pub(crate) fn p_move_cancel(&mut self) {
        if let Some(l) = self.protocol.log_mut() {
            l.pending_move = None;
            l.struggle_announced = false;
        }
    }

    /// The end of a move action: write any held `|move|` line.
    #[inline(always)]
    pub(crate) fn p_action_end(&mut self) {
        if self.protocol.log().is_some() {
            self.p_action_end_cold();
        }
    }

    /// An Unnerve user its own Life Orb took down faints before the Update that eats
    /// the Berry it held back (sim/battle-actions.ts runMove's faintMessages).
    #[cold]
    #[inline(never)]
    pub(crate) fn p_unnerve_user_down(&mut self) {
        let down = [SideRef::P1, SideRef::P2].into_iter().any(|s| {
            (0..self.format().active_count()).any(|sl| {
                self.side(s).active_mon(sl).is_some_and(|m| m.current_hp == 0 && crate::ability::unnerves(m.effective_ability_id()))
            })
        });
        if down {
            self.p_action_end();
        }
    }

    #[cold]
    #[inline(never)]
    fn p_action_end_cold(&mut self) {
        // Anything still held (a switch-in that never ran its abilities).
        if let Some(l) = self.protocol.log_mut() {
            l.release_held(None);
        }
        let was_move = self.protocol.log().is_some_and(|l| l.active_move != u16::MAX || l.pending_move.is_some());
        if let Some(l) = self.protocol.log_mut() {
            l.flush_pending_move();
            l.window_close();
            l.active_move = u16::MAX;
            l.cur_user = None;
        }
        if was_move {
            self.p_move_end_win_check();
        }
    }

    /// PS `attrLastMove`.
    #[inline]
    pub(crate) fn p_attr(&mut self, attr: &str) {
        if let Some(l) = self.protocol.log_mut() {
            if !l.ended {
                l.attr_last_move(attr);
            }
        }
    }

    /// PS `retargetLastMove` to the mon in `slot`.
    #[inline(always)]
    pub(crate) fn p_retarget(&mut self, side: SideRef, slot: u8) {
        if self.plog() {
            self.p_retarget_cold(side, slot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_retarget_cold(&mut self, side: SideRef, slot: u8) {
        let id = self.p_ident(side, slot);
        if let Some(l) = self.protocol.log_mut() {
            l.retarget_last_move(&id);
        }
    }

    /// A move's onTry / PrepareHit returned false: `-fail` and `[still]`
    /// (sim/battle-actions.ts:593-598).
    #[inline(always)]
    pub(crate) fn p_try_fail(&mut self, side: SideRef, slot: u8) {
        if self.plog() {
            self.p_try_fail_cold(side, slot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_try_fail_cold(&mut self, side: SideRef, slot: u8) {
        pmon!(self, "-fail", side, slot);
        self.p_attr("[still]");
    }

    /// A charge move skipping its charge turn (sun / rain / Power Herb):
    /// `[still]`, then the `-anim` that becomes the last move line.
    #[inline(always)]
    pub(crate) fn p_charge_skip(&mut self, side: SideRef, slot: u8, move_id: u16, target: Option<crate::choice::Target>) {
        if self.plog() {
            self.p_charge_skip_cold(side, slot, move_id, target);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_charge_skip_cold(&mut self, side: SideRef, slot: u8, move_id: u16, target: Option<crate::choice::Target>) {
        let name = move_name(move_id);
        self.p_attr("[still]");
        let id = self.p_ident(side, slot);
        // effectiveWeather(..., message) under Mega Sol (sim/pokemon.ts:2193-2196).
        if move_id != data::move_id::ELECTROSHOT
            && self.effective_weather() != crate::weather::Weather::Sun
            && self.side(side).active_mon(slot as usize).is_some_and(|m| m.effective_ability_id() == data::ability_id::MEGASOL)
        {
            self.p_push(format!("|-activate|{id}|ability: Mega Sol"));
        }
        // onTryMove's `defender` is the retargeted target (sim/battle-actions.ts getRandomTarget).
        // The `|move|` line's (redirected / retargeted) target.
        let _ = target;
        let tgt = self
            .protocol
            .log()
            .and_then(|l| l.move_target)
            .map(|(s, sl)| self.p_ident(if s == 0 { SideRef::P1 } else { SideRef::P2 }, sl))
            .unwrap_or_default();
        if let Some(l) = self.protocol.log_mut() {
            l.push_move(format!("|-anim|{id}|{name}|{tgt}"));
        }
    }

    /// Open a spread move's reorder window over `targets` (PS target order
    /// = rank).
    #[inline(always)]
    pub(crate) fn p_window_open(&mut self, targets: &[(SideRef, u8)]) {
        if self.plog() {
            self.p_window_open_cold(targets);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_window_open_cold(&mut self, targets: &[(SideRef, u8)]) {
        let mut slots = [[0u8; 3]; 4];
        for (i, &(s, sl)) in targets.iter().take(4).enumerate() {
            slots[i] = slot_tag(s, sl);
        }
        let last = targets.last().map(|&(s, sl)| (s as u8, sl));
        if let Some(l) = self.protocol.log_mut() {
            l.last_target = last;
            l.window_open();
            if let Some(w) = l.window.as_deref_mut() {
                w.rank_slots = slots;
                w.n_ranks = targets.len().min(4) as u8;
            }
        }
    }

    /// The window rank of a target slot.
    fn p_rank(&self, side: SideRef, slot: u8) -> u8 {
        let tag = slot_tag(side, slot);
        self.protocol
            .log()
            .and_then(|l| l.window.as_deref())
            .and_then(|w| w.rank_slots[..w.n_ranks as usize].iter().position(|&t| t == tag))
            .unwrap_or(0) as u8
    }

    /// The hit the following window lines belong to.
    #[inline]
    pub(crate) fn p_set_hit(&mut self, hit: u8) {
        if let Some(w) = self.protocol.log_mut().and_then(|l| l.window.as_deref_mut()) {
            w.hit = hit;
        }
    }

    /// Tag the lines that follow with `step` for the target in `slot`.
    #[inline(always)]
    pub(crate) fn p_tag(&mut self, step: u8, side: SideRef, slot: u8) {
        if self.plog() {
            self.p_tag_cold(step, side, slot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_tag_cold(&mut self, step: u8, side: SideRef, slot: u8) {
        // The residual's window is keyed by handler (protocol_residual.rs): a
        // future move landing there keeps its handler's place.
        if self.in_residual {
            return;
        }
        let rank = self.p_rank(side, slot);
        if let Some(w) = self.protocol.log_mut().and_then(|l| l.window.as_deref_mut()) {
            // runEvent('TryHit') sorts every target's handlers by priority
            // first: the priority class is the major nibble, then the rank.
            w.key = if step == crate::protocol::step::TRYHIT {
                (w.hit as u32) << 16 | (step as u32) << 8 | 3 << 4 | rank as u32
            } else if step == crate::protocol::step::DAMAGING_HIT {
                // runEvent('DamagingHit', targets) sorts every target's handlers by
                // onDamagingHitOrder before the target's index (sim/battle.ts
                // compareLeftToRightOrder): the order class (`p_sub`: 1, Rocky
                // Helmet's 2, 3 for the rest) is the major nibble, then the rank.
                (w.hit as u32) << 16 | (step as u32) << 8 | 3 << 4 | rank as u32
            } else {
                (w.hit as u32) << 16 | (step as u32) << 8 | (rank as u32) << 4
            };
            if step == crate::protocol::step::CALC {
                w.hit_ranks |= 1 << rank;
            }
        }
    }

    /// Tag the lines that follow with `step` at an explicit rank: an Update
    /// handler's place in eachEvent's Speed order, whichever target's pass runs it.
    #[inline(always)]
    pub(crate) fn p_tag_rank(&mut self, step: u8, rank: u8) {
        if self.plog() && !self.in_residual {
            if let Some(w) = self.protocol.log_mut().and_then(|l| l.window.as_deref_mut()) {
                w.key = (w.hit as u32) << 16 | (step as u32) << 8 | (rank as u32) << 4;
            }
        }
    }

    /// Berserk's and Anger Shell's lines were tagged by target as the hits landed: AfterMoveSecondary
    /// runs in its holders' Speed order (sim/battle.ts runEvent), `order` of `after_secondary_pending`.
    /// Ranks count from 1: 0 is for the Eject Buttons, whose priority puts them ahead of every holder.
    pub(crate) fn p_rerank_after_secondary(&mut self, order: &[u8; 3]) {
        if !self.plog() {
            return;
        }
        let mut ranks: [u32; 16] = std::array::from_fn(|i| i as u32);
        for (new, &i) in order.iter().enumerate() {
            if let Some((s, sl, ..)) = self.after_secondary_pending.get(i as usize).copied().flatten() {
                ranks[self.p_rank(s, sl) as usize & 15] = new as u32 + 1;
            }
        }
        let step = 255 << 8 | crate::protocol::step::AFTER_SECONDARY as u32;
        if let Some(w) = self.protocol.log_mut().and_then(|l| l.window.as_deref_mut()) {
            for (key, _) in &mut w.entries {
                if *key >> 8 == step {
                    *key = *key & !0xF0 | ranks[(*key >> 4 & 15) as usize] << 4;
                }
            }
        }
    }

    /// A TryHit line from a handler with `onTryHitPriority` (class 0 =
    /// Psychic Terrain's 4, 1 = Protect's 3, 2 = Sap Sipper's 1; default handlers are class 3).
    #[inline(always)]
    pub(crate) fn p_tag_tryhit(&mut self, class: u8, side: SideRef, slot: u8) {
        if self.plog() {
            self.p_tag_tryhit_cold(class, side, slot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_tag_tryhit_cold(&mut self, class: u8, side: SideRef, slot: u8) {
        if self.in_residual {
            return;
        }
        let rank = self.p_rank(side, slot);
        if let Some(w) = self.protocol.log_mut().and_then(|l| l.window.as_deref_mut()) {
            w.key = (w.hit as u32) << 16 | (crate::protocol::step::TRYHIT as u32) << 8 | (class as u32) << 4 | rank as u32;
        }
    }

    /// The open window's (key, hit), to put back after a detour.
    #[inline]
    pub(crate) fn p_key_save(&self) -> Option<(u32, u8)> {
        self.protocol.log().and_then(|l| l.window.as_deref()).map(|w| (w.key, w.hit))
    }

    #[inline]
    pub(crate) fn p_key_restore(&mut self, saved: Option<(u32, u8)>) {
        if let (Some((key, hit)), Some(w)) = (saved, self.protocol.log_mut().and_then(|l| l.window.as_deref_mut())) {
            w.key = key;
            w.hit = hit;
        }
    }

    /// Sub-order within the current step/target (handler `...Order`), 0-15.
    #[inline]
    pub(crate) fn p_sub(&mut self, sub: u8) {
        if self.in_residual {
            return;
        }
        if let Some(w) = self.protocol.log_mut().and_then(|l| l.window.as_deref_mut()) {
            // DamagingHit keeps the target's rank in the low nibble (`p_tag`).
            w.key = if (w.key >> 8) & 0xFF == crate::protocol::step::DAMAGING_HIT as u32 {
                (w.key & !0xF0) | (sub as u32 & 0xF) << 4
            } else {
                (w.key & !0xF) | (sub as u32 & 0xF)
            };
        }
    }

    /// The lines that follow come last in the recoil step, if the log is there.
    pub(crate) fn p_sub_behind_recoil(&mut self) {
        let at = self.protocol.log().and_then(|l| l.window.as_deref()).map(|w| (w.key >> 8) & 0xFF);
        if at == Some(crate::protocol::step::RECOIL as u32) {
            self.p_sub(15);
        }
    }

    /// Tag the lines that follow with a target-less step.
    #[inline]
    pub(crate) fn p_tag_step(&mut self, step: u8) {
        if self.in_residual {
            return;
        }
        if let Some(w) = self.protocol.log_mut().and_then(|l| l.window.as_deref_mut()) {
            w.key = (w.hit as u32) << 16 | (step as u32) << 8;
        }
    }

    /// `-miss` (and `[miss]` on a single-target move's line), PS
    /// hitStepAccuracy / hitStepInvulnerabilityEvent.
    #[inline(always)]
    pub(crate) fn p_miss(&mut self, side: SideRef, slot: u8, tside: SideRef, tslot: u8) {
        if self.plog() {
            self.p_miss_cold(side, slot, tside, tslot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_miss_cold(&mut self, side: SideRef, slot: u8, tside: SideRef, tslot: u8) {
        // (Dragon Darts at two foes is no `spreadHit`.)
        let spread = self.status_spread_rolls
            || self.protocol.log().is_some_and(|l| l.active_move != data::move_id::DRAGONDARTS && l.window.as_deref().is_some_and(|w| w.n_ranks > 1));
        if !spread {
            self.p_attr("[miss]");
        }
        let t = self.p_ident(tside, tslot);
        pmon!(self, "-miss", side, slot, "|{t}");
    }

    /// Blunder Policy goes at the first target missed. The engine takes those behind a Substitute
    /// first: a miss that prints ahead of the one that used it up has its lines behind it
    /// (sim/battle-actions.ts hitStepAccuracy).
    #[inline(always)]
    pub(crate) fn p_blunder_at_first_miss(&mut self, side: SideRef, slot: u8) {
        if self.plog() {
            self.p_blunder_at_first_miss_cold(side, slot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_blunder_at_first_miss_cold(&mut self, side: SideRef, slot: u8) {
        let line = format!("|-enditem|{}|Blunder Policy", self.p_ident(side, slot));
        let Some(w) = self.protocol.log_mut().and_then(|l| l.window.as_deref_mut()) else { return };
        let Some(i) = w.entries.iter().position(|(_, e)| matches!(e, crate::protocol::WinEntry::Line(x) if *x == line)) else { return };
        let (was, now) = (w.entries[i].0 & !0xF, w.key & !0xF);
        if was >> 8 != now >> 8 || was <= now {
            return;
        }
        let (moved, kept): (Vec<_>, Vec<_>) = w.entries.drain(i..).partition(|(k, _)| k & !0xF == was);
        w.entries.extend(kept);
        w.entries.extend(moved.into_iter().map(|(k, e)| (now | (k & 0xF), e)));
    }

    /// The End lines of `old`, an ability just swapped away.
    pub(crate) fn p_swap_end_lines(&mut self, side: SideRef, slot: u8, old: u16) {
        let Some(m) = self.side(side).active_mon(slot as usize) else { return };
        if old == data::ability_id::FLASHFIRE
            && m.volatiles.get(crate::pokemon::VolatileKind::FlashFire).is_some_and(|v| v.payload != crate::pokemon::FLASH_FIRE_PERMANENT)
        {
            if let Some(m) = self.side_mut(side).active_mon_mut(slot as usize) {
                m.volatiles.remove(crate::pokemon::VolatileKind::FlashFire);
            }
            pmon!(self, "-end", side, slot, "|ability: Flash Fire|[silent]");
        } else if matches!(old, data::ability_id::PROTOSYNTHESIS | data::ability_id::QUARKDRIVE) {
            // protosynthesis / quarkdrive onEnd: the booster ends, `-end` always
            // prints `[silent]` (data/abilities.ts).
            if let Some(m) = self.side_mut(side).active_mon_mut(slot as usize) {
                m.boosted_stat = 255;
                m.booster_locked = false;
            }
            let name = ability_name(old);
            pmon!(self, "-end", side, slot, "|{name}|[silent]");
        } else if old == data::ability_id::SLOWSTART && m.slow_start_active_turns > 0 {
            if let Some(m) = self.side_mut(side).active_mon_mut(slot as usize) {
                m.slow_start_active_turns = 0;
            }
            pmon!(self, "-end", side, slot, "|Slow Start|[silent]");
        } else if old == data::ability_id::SUPREMEOVERLORD && m.supreme_overlord_fallen != 0 && m.supreme_overlord_fallen != u8::MAX {
            let n = m.supreme_overlord_fallen;
            pmon!(self, "-end", side, slot, "|fallen{n}|[silent]");
        }
    }

    /// A future move's miss: its source may be off the field.
    pub(crate) fn p_future_miss(&mut self, side: SideRef, idx: u8, tside: SideRef, tslot: u8) {
        if !self.plog() {
            return;
        }
        self.p_attr("[miss]");
        // A source an earlier residual handler knocked out had its `|faint|`
        // flushed by that handler's resolveFaints, so it is no longer
        // isActive (sim/battle.ts fieldEvent, sim/pokemon.ts toString), even
        // if the residual window prints that line later.
        let down = self.side(side).team.get(idx as usize).is_some_and(|m| m.current_hp == 0);
        let src = if down { format!("p{}: {}", side as u8 + 1, self.p_name(side, idx)) } else { self.p_ident_idx(side, idx) };
        let t = self.p_ident(tside, tslot);
        self.p_push(format!("|-miss|{src}|{t}"));
    }

    /// An absorbing ability's boost (Lightning Rod, Storm Drain, Motor
    /// Drive, Sap Sipper, Wind Rider, Well-Baked Body): the ability boost,
    /// or `-immune` when the stat is capped.
    #[inline(always)]
    pub(crate) fn p_absorb_boost_fx(&mut self, side: SideRef, slot: u8, ability: u16, stat: u8, amount: i8) {
        if self.plog() {
            self.p_absorb_boost_fx_cold(side, slot, ability, stat, amount);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_absorb_boost_fx_cold(&mut self, side: SideRef, slot: u8, ability: u16, stat: u8, amount: i8) {
        let capped = self.side(side).active_mon(slot as usize).is_some_and(|m| {
            let b = m.boosts[stat as usize];
            if amount > 0 { b >= 6 } else { b <= -6 }
        });
        if capped {
            pmon!(self, "-immune", side, slot, "|[from] ability: {}", ability_name(ability));
            self.p_boost_fx(BoostFx::Silent);
        } else {
            self.p_boost_fx(BoostFx::Ability(ability));
        }
    }

    /// An absorbing ability's heal (Volt / Water Absorb, Dry Skin, Earth
    /// Eater): `-heal [from] ability: X|[of] attacker`, or `-immune`.
    #[inline(always)]
    pub(crate) fn p_absorb_heal(&mut self, side: SideRef, slot: u8, ability: u16, before: u16, src_side: SideRef, src_slot: u8) {
        if self.plog() {
            self.p_absorb_heal_cold(side, slot, ability, before, src_side, src_slot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_absorb_heal_cold(&mut self, side: SideRef, slot: u8, ability: u16, before: u16, src_side: SideRef, src_slot: u8) {
        let healed = self.side(side).active_mon(slot as usize).is_some_and(|m| m.current_hp != before);
        if healed {
            let of = self.p_ident(src_side, src_slot);
            self.p_heal(side, slot, &format!("|[from] ability: {}|[of] {of}", ability_name(ability)));
        } else {
            pmon!(self, "-immune", side, slot, "|[from] ability: {}", ability_name(ability));
        }
    }

    /// Close the window, then (a spread hit) `[spread] <hit slots>`
    /// (sim/battle-actions.ts:617-618).
    pub(crate) fn p_window_close(&mut self, spread: bool) {
        let Some(l) = self.protocol.log_mut() else { return };
        let Some(w) = l.window.as_deref() else { return };
        let mut attr = String::from("[spread] ");
        let mut first = true;
        for r in 0..w.n_ranks as usize {
            if w.hit_ranks & (1 << r) != 0 {
                if !first {
                    attr.push(',');
                }
                first = false;
                attr.push_str(std::str::from_utf8(&w.rank_slots[r]).unwrap_or(""));
            }
        }
        l.window_close();
        if spread && !l.ended {
            l.attr_last_move(&attr);
        }
    }

    /// PS turnLoop entry (sim/battle.ts:2939-2940).
    #[inline(always)]
    pub(crate) fn p_turn_loop_start(&mut self) {
        if self.plog() {
            self.p_turn_loop_start_cold();
        }
    }

    #[cold]
    #[inline(never)]
    fn p_turn_loop_start_cold(&mut self) {
        let t = self.protocol.log().map(|l| l.now()).unwrap_or(0);
        self.p_push("|".to_string());
        self.p_push(format!("|t:|{t}"));
    }

    /// Tag the next `do_switch` line: `drag`, or `switch` with a `[from]`.
    pub(crate) fn p_set_switch_ctx(&mut self, tag: &'static str, suffix: String) {
        if let Some(l) = self.protocol.log_mut() {
            l.switch_ctx = Some((tag, suffix));
        }
    }

    /// The switch-in line for the mon `do_switch` just put in `slot`.
    #[inline(always)]
    pub(crate) fn p_switch_in(&mut self, side: SideRef, slot: u8) {
        if self.plog() {
            self.p_switch_in_cold(side, slot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_switch_in_cold(&mut self, side: SideRef, slot: u8) {
        // A mon gone before its own Start leaves its early announcement unspent.
        if let Some(l) = self.protocol.log_mut() {
            l.pre_announced &= !(1 << (side as u8 * 2 + slot.min(1)));
        }
        let (tag, suffix) = self
            .protocol
            .log_mut()
            .and_then(|l| l.switch_ctx.take())
            .unwrap_or(("switch", String::new()));
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        self.p_switch_positions(side, slot, idx);
        if let Some(l) = self.protocol.log_mut() {
            l.fainted_logged &= !(1u16 << (side as u16 * 8 + idx as u16));
            l.last_move[side as usize][(slot as usize).min(1)] = u16::MAX;
        }
        let id = self.p_ident(side, slot);
        let det = self.p_details(side, idx);
        let (sec, shr) = self.p_health_idx(side, idx);
        if let Some(l) = self.protocol.log_mut() {
            l.push_split(side as u8, format!("|{tag}|{id}|{det}|{sec}{suffix}"), Some(format!("|{tag}|{id}|{det}|{shr}{suffix}")));
        }
    }

    /// `|switch|` / `|drag|` / `|replace|` for the mon now in `slot`.
    #[inline(always)]
    pub(crate) fn p_switch_line(&mut self, tag: &str, side: SideRef, slot: u8) {
        if self.plog() {
            self.p_switch_line_cold(tag, side, slot);
        }
    }

    #[cold]
    #[inline(never)]
    fn p_switch_line_cold(&mut self, tag: &str, side: SideRef, slot: u8) {
        let idx = self.side(side).active.get(slot as usize).copied().unwrap_or(255);
        let id = self.p_ident(side, slot);
        let det = self.p_details(side, idx);
        let (sec, shr) = self.p_health_idx(side, idx);
        if let Some(l) = self.protocol.log_mut() {
            l.push_split(side as u8, format!("|{tag}|{id}|{det}|{sec}"), Some(format!("|{tag}|{id}|{det}|{shr}")));
        }
    }

    /// Build the log and print PS's preamble up to `|teampreview|` (or, with
    /// no preview, nothing past `|tier|` / `|rule|`). Teams are complete.
    pub(crate) fn p_init(&mut self, opts: &ProtocolOptions, format_id: &str) {
        self.ps_no_maybe_trap = crate::format_rules::lacks_obtainable_abilities(format_id);
        let mut log = ProtocolLog::new(opts);
        log.reseeds = crate::protocol::take_build_reseeds();
        log.champions_hp = crate::format_rules::is_champions_format(format_id) || self.champions;
        for side in [SideRef::P1, SideRef::P2] {
            let s = side as usize;
            for (i, m) in self.side(side).team.iter().enumerate() {
                let nick = opts.nicknames[s].get(i).cloned().flatten();
                let mut name = nick.unwrap_or_else(|| base_species_name(m.species_id).to_string());
                name.truncate(name.char_indices().nth(20).map(|(b, _)| b).unwrap_or(name.len()));
                log.names[s].push(name);
                log.details_species[s].push(m.species_id);
                log.looks[s].push(opts.looks[s].get(i).cloned().unwrap_or_default());
            }
        }
        self.protocol.0 = Some(Box::new(log));
        let doubles = self.format().active_count() == 2;
        let pre = crate::protocol::format_preamble(format_id, doubles);
        let t = self.protocol.log().map(|l| l.now()).unwrap_or(0);
        self.p_push(format!("|t:|{t}"));
        self.p_push(format!("|gametype|{}", if doubles { "doubles" } else { "singles" }));
        for side in 0..2 {
            // `>start` and `>player p1` each end in their own sendUpdates.
            if let Some(l) = self.protocol.log_mut() {
                let n = l.len();
                l.cuts.push(n);
            }
            let name = self.protocol.log().map(|l| l.player_names[side].clone()).unwrap_or_default();
            self.p_push(format!("|player|p{}|{name}||", side + 1));
        }
        self.p_push("|gen|9".to_string());
        self.p_push(format!("|tier|{}", pre.tier));
        for r in pre.rules {
            self.p_push(format!("|rule|{r}"));
        }
        if let Some(raw) = pre.custom_rules {
            self.p_push(format!("|raw|{raw}"));
        }
        if pre.team_preview {
            self.p_push("|clearpoke".to_string());
            let champions = crate::format_rules::is_champions_format(format_id) || self.champions;
            let reveal = pre.rules.iter().any(|r| r.starts_with("Species Reveal Clause"));
            for side in [SideRef::P1, SideRef::P2] {
                for i in 0..self.side(side).team.len() as u8 {
                    let det = preview_details(&self.p_preview_forme(side, i, self.p_details(side, i)), champions, reveal);
                    self.p_push(format!("|poke|p{}|{det}|", side as u8 + 1));
                }
            }
            if pre.picked_team_size > 0 {
                self.p_push(format!("|teampreview|{}", pre.picked_team_size));
            } else {
                self.p_push("|teampreview".to_string());
            }
            if pre.open_team_sheets {
                const OTS: &str = "|uhtml|otsrequest|<button name=\"send\" value=\"/acceptopenteamsheets\" class=\"button\" style=\"margin-right: 10px;\"><strong>Accept Open Team Sheets</strong></button><button name=\"send\" value=\"/rejectopenteamsheets\" class=\"button\" style=\"margin-top: 10px\"><strong>Deny Open Team Sheets</strong></button>";
                for s in 0..2u8 {
                    if let Some(l) = self.protocol.log_mut() {
                        l.push_split(s, OTS.to_string(), None);
                    }
                }
            }
        }
        if let Some(l) = self.protocol.log_mut() {
            l.ots = pre.open_team_sheets && pre.team_preview;
            l.picked_team_size = if pre.team_preview { pre.picked_team_size } else { 0 };
            l.exact_hp = pre.exact_hp;
        }
        if pre.team_preview {
            self.p_sync_cold(SyncKind::TeamPreview);
        }
    }

    /// A clone that keeps the protocol log (`Clone` drops it, so search
    /// clones stay cheap). For the PS session's turn replays.
    pub fn clone_with_log(&self) -> Battle {
        let mut b = self.clone();
        b.protocol.0 = self.protocol.0.clone();
        b
    }

    /// Record an input stop (PS makeRequest + sendUpdates) with both
    /// sides' requests.
    #[inline(always)]
    pub(crate) fn p_sync(&mut self, kind: SyncKind) {
        if self.plog() {
            self.p_sync_cold(kind);
        }
    }

    #[cold]
    #[inline(never)]
    pub(crate) fn p_sync_cold(&mut self, kind: SyncKind) {
        let rk = match kind {
            SyncKind::TeamPreview => RequestKind::TeamPreview,
            SyncKind::Move => RequestKind::Move,
            SyncKind::MidTurn(f) | SyncKind::Replace(f) => RequestKind::Switch(f),
        };
        // onBattleStart crowns Zacian and Zamazenta after the preview
        // (data/conditions.ts zacian): its request shows the set as brought.
        let mut crowned = Vec::new();
        let mut details = Vec::new();
        if matches!(kind, SyncKind::TeamPreview) {
            for side in [SideRef::P1, SideRef::P2] {
                let brought: Vec<u8> = self.protocol.log().map_or(Vec::new(), |l| l.looks[side as usize].iter().map(|k| k.behemoth).collect());
                for (i, m) in self.side_mut(side).team.iter_mut().enumerate() {
                    let own = brought.get(i).copied().unwrap_or(0);
                    let set = m.set_species_id;
                    if m.species_id != set && matches!(set, data::species_id::ZACIAN | data::species_id::ZAMAZENTA) {
                        crowned.push((side, i, m.clone()));
                        details.push((side, i, set));
                        m.change_forme(set, true);
                        if let Some(k) = (0..4).find(|&k| own & 1 << k == 0 && matches!(m.moves[k], data::move_id::BEHEMOTHBLADE | data::move_id::BEHEMOTHBASH)) {
                            m.moves[k] = data::move_id::IRONHEAD;
                            m.pp[k] = crate::team::boosted_max_pp(data::move_id::IRONHEAD);
                        }
                    }
                }
            }
        }
        let mut swap_details = |b: &mut Self| {
            if let Some(l) = b.protocol.log_mut() {
                for (side, i, sp) in &mut details {
                    if let Some(d) = l.details_species[*side as usize].get_mut(*i) {
                        std::mem::swap(d, sp);
                    }
                }
            }
        };
        swap_details(self);
        let reqs = self.ps_requests(rk);
        swap_details(self);
        for (side, i, m) in crowned {
            self.side_mut(side).team[i] = m;
        }
        let mut reseed = None;
        if let Some(l) = self.protocol.log_mut() {
            l.add_sync(kind, reqs);
            let at = l.sync.len() - 1;
            if let Some(k) = l.reseeds.iter().position(|(i, _)| *i == at) {
                reseed = Some(l.reseeds.swap_remove(k).1);
            }
        }
        if let Some(rng) = reseed {
            self.rng = rng;
        }
    }

    /// The stop after a `step` (sim/battle.ts:2900-2912, 1800): a switch
    /// request for faint replacements / a residual Emergency Exit, else
    /// the next turn's move request; none once the battle is over.
    #[inline(always)]
    pub(crate) fn p_step_sync(&mut self, r: crate::battle::StepResult) {
        if self.plog() && matches!(r, crate::battle::StepResult::Continue) {
            self.p_step_sync_cold();
        }
    }

    #[cold]
    #[inline(never)]
    fn p_step_sync_cold(&mut self) {
        if self.decision_phases && self.needs_replacements() {
            let f = self.ps_replacement_flags();
            self.p_sync_cold(SyncKind::Replace(f));
        } else {
            self.p_sync_cold(SyncKind::Move);
        }
    }

    /// A mid-turn switch request before `apply_self_switches` resolves the
    /// pending switches (sim/battle.ts:2881-2912).
    #[inline(always)]
    pub(crate) fn p_mid_turn_sync(&mut self) {
        if self.plog() {
            self.p_mid_turn_sync_cold();
        }
    }

    #[cold]
    #[inline(never)]
    fn p_mid_turn_sync_cold(&mut self) {
        let pending = [SideRef::P1, SideRef::P2].into_iter().any(|side| {
            (0..self.format().active_count()).any(|slot| self.side(side).active_mon(slot).is_some_and(|m| m.pending_self_switch()))
        });
        if pending {
            let f = self.ps_mid_turn_flags();
            self.p_sync_cold(SyncKind::MidTurn(f));
        }
    }

    /// The `start` action (sim/battle.ts:2668-2700): `|teamsize|`,
    /// `|start|`, the OTS clear, and the leads' `|switch|` lines.
    #[inline(always)]
    pub(crate) fn p_start(&mut self) {
        if self.plog() {
            self.p_start_cold();
        }
    }

    #[cold]
    #[inline(never)]
    fn p_start_cold(&mut self) {
        self.p_turn_loop_start();
        for side in [SideRef::P1, SideRef::P2] {
            let n = self.side(side).team.len();
            self.p_push(format!("|teamsize|p{}|{n}", side as u8 + 1));
        }
        self.p_push("|start".to_string());
        if self.protocol.log().is_some_and(|l| l.ots) {
            for s in 0..2u8 {
                if let Some(l) = self.protocol.log_mut() {
                    l.push_split(s, "|uhtmlchange|otsrequest|".to_string(), None);
                }
            }
        }
        // Team indices may have been re-picked: refresh the per-index
        // tables to the brought order.
        for side in [SideRef::P1, SideRef::P2] {
            for slot in 0..self.format().active_count() as u8 {
                if self.side(side).active_mon(slot as usize).is_some() {
                    // The leads' switchIn runs Illusion's onBeforeSwitchIn too
                    // (sim/battle-actions.ts:125-144).
                    let idx = self.side(side).active[slot as usize];
                    self.p_switch_positions(side, slot, idx);
                    self.p_switch_line("switch", side, slot);
                }
            }
        }
    }

    /// Apply team-preview picks (PS `side.chooseTeam` + the `team` actions,
    /// sim/side.ts:1031-1095): the picked mons, in pick order, become the
    /// whole team. Protocol name tables follow.
    pub(crate) fn p_apply_team_picks(&mut self, picks: &[Vec<u8>; 2]) {
        for side in [SideRef::P1, SideRef::P2] {
            let order = &picks[side as usize];
            if order.is_empty() {
                continue;
            }
            let old = std::mem::take(&mut self.side_mut(side).team);
            let mut team = Vec::with_capacity(order.len());
            for &i in order {
                if let Some(m) = old.get(i as usize) {
                    team.push(m.clone());
                }
            }
            if team.len() < self.format().active_count() {
                self.side_mut(side).team = old;
                continue;
            }
            self.side_mut(side).team = team;
            if let Some(l) = self.protocol.log_mut() {
                let s = side as usize;
                let names = std::mem::take(&mut l.names[s]);
                let det = std::mem::take(&mut l.details_species[s]);
                let looks = std::mem::take(&mut l.looks[s]);
                for &i in order {
                    l.names[s].push(names.get(i as usize).cloned().unwrap_or_default());
                    l.details_species[s].push(det.get(i as usize).copied().unwrap_or(0));
                    l.looks[s].push(looks.get(i as usize).cloned().unwrap_or_default());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::battle::{Battle, BattleConfig, StepResult};
    use crate::choice::Choice;
    use crate::format::Format;
    use crate::protocol::{ProtocolMode, ProtocolOptions, ProtocolView};
    use crate::rng::Rng;
    use crate::side::SideRef;
    use crate::team::TeamBuilder;

    const P1: &str = r#"[{"species":"garchomp","level":50,"item":"lifeorb","ability":"roughskin","moves":["earthquake","dragonclaw","protect","rockslide"]},
        {"species":"incineroar","level":50,"item":"sitrusberry","ability":"intimidate","moves":["fakeout","flareblitz","partingshot","knockoff"]},
        {"species":"rillaboom","level":50,"item":"miracleseed","ability":"grassysurge","moves":["woodhammer","fakeout","uturn","grassyglide"]}]"#;
    const P2: &str = r#"[{"species":"tyranitar","level":50,"item":"leftovers","ability":"sandstream","moves":["rockslide","crunch","protect","lowkick"]},
        {"species":"amoonguss","level":50,"item":"rockyhelmet","ability":"regenerator","moves":["spore","ragepowder","pollenpuff","protect"]},
        {"species":"dragapult","level":50,"item":"choicespecs","ability":"clearbody","moves":["shadowball","dracometeor","uturn","flamethrower"]}]"#;

    /// Play the same seeded random battle with and without a log.
    fn play(proto: Option<ProtocolMode>) -> Battle {
        let cfg = BattleConfig { format: Format::Doubles, seed: 11 };
        let (p1, p2) = (TeamBuilder::from_json(P1).unwrap(), TeamBuilder::from_json(P2).unwrap());
        let mut b = match proto {
            None => Battle::new(cfg, p1, p2),
            Some(mode) => {
                let opts = ProtocolOptions { timestamp: Some(1), ..ProtocolOptions::new(mode) };
                Battle::with_protocol(cfg, Rng::new(11), p1, p2, &opts, "doubles", None)
            }
        };
        let mut picker = Rng::new(5);
        let mut lc: Vec<Choice> = Vec::new();
        for _ in 0..30 {
            let mut pick = |side, b: &Battle| -> Vec<Choice> {
                (0..2)
                    .map(|slot| {
                        b.legal_choices_into(side, slot, &mut lc);
                        lc[picker.range(lc.len() as u32) as usize]
                    })
                    .collect()
            };
            let (c1, c2) = (pick(SideRef::P1, &b), pick(SideRef::P2, &b));
            if matches!(b.step(&c1, &c2), StepResult::Ended { .. }) {
                break;
            }
        }
        b
    }

    #[test]
    fn logging_does_not_change_the_battle_or_its_snapshots() {
        let plain = play(None);
        let logged = play(Some(ProtocolMode::Ps));
        assert!(logged.protocol_log().is_some_and(|l| l.raw_lines().len() > 20));
        // The log is `#[serde(skip)]`: snapshots are byte-identical.
        assert_eq!(serde_json::to_string(&plain).unwrap(), serde_json::to_string(&logged).unwrap());
        // Clones (search, solver) never carry it.
        assert!(logged.clone().protocol_log().is_none());
        assert!(plain.protocol_log().is_none());
    }

    #[test]
    fn compact_drops_only_cosmetic_lines() {
        let ps = play(Some(ProtocolMode::Ps)).protocol_view(ProtocolView::Omniscient).unwrap();
        let compact = play(Some(ProtocolMode::Compact)).protocol_view(ProtocolView::Omniscient).unwrap();
        let kept: Vec<&String> = ps.iter().filter(|l| !crate::protocol::is_cosmetic(l)).collect();
        assert_eq!(compact.iter().collect::<Vec<_>>(), kept);
        assert!(compact.iter().all(|l| !l.starts_with("|t:|") && l != "|" && !l.starts_with("|player|")));
        assert!(compact.iter().any(|l| l.starts_with("|move|")));
    }

    #[test]
    fn side_views_show_exact_hp_only_to_its_side() {
        let b = play(Some(ProtocolMode::Ps));
        let spectator = b.protocol_view(ProtocolView::Spectator).unwrap();
        let p1 = b.protocol_view(ProtocolView::P1).unwrap();
        assert!(spectator.iter().all(|l| !l.starts_with("|split|")));
        // An exact `hp/maxhp` (not a `/100` percentage) on a side's mon.
        let exact = |l: &str, side: &str| {
            l.starts_with("|switch|")
                && l.contains(&format!("|{side}"))
                && l.split('|').nth(4).is_some_and(|h| h.contains('/') && !h.contains("/100"))
        };
        assert!(p1.iter().any(|l| exact(l, "p1")));
        assert!(!p1.iter().any(|l| exact(l, "p2")));
        assert!(!spectator.iter().any(|l| exact(l, "p1") || exact(l, "p2")));
    }
}

/// Team Preview hides formes that change at battle start or that the
/// species would give away: data/rulesets.ts:643-653 (`Zacian` /
/// `Zamazenta` unless Crowned, then Greninja, Gourgeist, Pumpkaboo,
/// Xerneas, Silvally, Urshifu, Dudunsparce formes unless Species Reveal
/// Clause), data/mods/champions/rulesets.ts:36-41 (Xerneas, Zacian,
/// Zamazenta and their formes).
/// The species name in `pokemon.details`: getUpdatedDetails shows
/// Greninja-Bond and Rockruff-Dusk as their base species (sim/pokemon.ts).
pub(crate) fn details_species_name(species: u16) -> &'static str {
    match data::SPECIES.get(species as usize).map(|x| (x.slug, x.name)) {
        Some(("greninjabond", _)) => "Greninja",
        Some(("rockruffdusk", _)) => "Rockruff",
        Some((_, n)) => n,
        None => "",
    }
}

pub(crate) fn preview_details(details: &str, champions: bool, reveal: bool) -> String {
    // `(Name)(-[a-zA-Z?-]+)?` -> `$1-*` at the start of the details.
    let mask = |d: &str, names: &[&str]| -> Option<String> {
        let name = names.iter().find(|n| d.starts_with(**n))?;
        let rest = &d[name.len()..];
        let rest = match rest.strip_prefix('-') {
            Some(r) if r.starts_with(|c: char| c.is_ascii_alphabetic() || c == '?' || c == '-') => {
                let n = r.find(|c: char| !(c.is_ascii_alphabetic() || c == '?' || c == '-')).unwrap_or(r.len());
                &r[n..]
            }
            _ => rest,
        };
        Some(format!("{name}-*{rest}"))
    };
    if champions {
        return mask(details, &["Xerneas", "Zacian", "Zamazenta"]).unwrap_or_else(|| details.to_string());
    }
    let mut d = details.replacen(", shiny", "", 1);
    for n in ["Zacian", "Zamazenta"] {
        if d.starts_with(n) && !d[n.len()..].starts_with("-Crowned") {
            d = format!("{n}-*{}", &d[n.len()..]);
        }
    }
    if !reveal {
        if let Some(m) = mask(&d, &["Greninja", "Gourgeist", "Pumpkaboo", "Xerneas", "Silvally", "Urshifu", "Dudunsparce"]) {
            d = m;
        }
    }
    d
}
