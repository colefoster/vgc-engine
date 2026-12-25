//! `sim/side.ts`: choices. The typed calls (`choose_move`, `choose_switch`) take no strings and allocate
//! only to describe an error; `choose` parses a player's text.

use crate::battle::Battle;
use crate::dex::Tg;
use crate::ids::{cn, it, mv};
use crate::state::*;
use crate::val::*;

/// A refused choice. `update`: the request changed, so it is sent again ("Unavailable choice").
#[derive(Debug)]
pub struct Refused {
    pub message: String,
    pub update: bool,
}
fn no<T>(message: impl Into<String>) -> Result<T, Refused> {
    Err(Refused { message: message.into(), update: false })
}

/// What Showdown says when a call fails without words: `choosePass` once every slot has chosen. `choose` adds the choice.
const UNKNOWN: &str = "Unknown error for choice";
/// JavaScript's `parseInt`; `None` is NaN.
fn parse_int(s: &str) -> Option<i64> {
    let s = s.trim_start();
    let (minus, s) = match s.strip_prefix('-') {
        Some(s) => (true, s),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let (radix, s) = match s.strip_prefix("0x").or(s.strip_prefix("0X")) {
        Some(s) => (16, s),
        None => (10, s),
    };
    let mut digits = s.chars().map_while(|c| c.to_digit(radix)).peekable();
    digits.peek()?;
    let n = digits.fold(0i64, |n, d| n.saturating_mul(radix as i64).saturating_add(d as i64));
    Some(if minus { -n } else { n })
}

/// `testfight`, in place of a move's index.
const TESTFIGHT: usize = usize::MAX;

impl Battle {
    fn req_name(&self, s: u8) -> &'static str {
        match self.sides[s as usize].req {
            Req::None => "",
            Req::TeamPreview => "teampreview",
            Req::Move => "move",
            Req::Switch => "switch",
        }
    }
    fn mon_name(&self, p: P) -> &str {
        self.log.as_ref().map_or("", |l| &l.names[p as usize])
    }

    pub fn clear_choice(&mut self, s: u8) {
        let mut c = Choice::default();
        if self.req == Req::Switch {
            let out = self.sides[s as usize].active[..self.per_half as usize].iter().filter(|&&p| p != NONE && self.p(p).switch_flag != SW_NO).count();
            let fit = self.can_switch(s);
            c.forced_switches = out.min(fit) as u8;
            c.forced_passes = (out - out.min(fit)) as u8;
        }
        for a in self.queue.list() {
            if matches!(a.ch, Ch::Switch | Ch::Instaswitch) && self.p(a.pokemon).side == s {
                c.switch_ins |= 1 << self.p(a.target).position;
            }
        }
        self.sides[s as usize].choice = c;
    }
    fn push_choice(&mut self, s: u8, a: Action, original: Option<(u16, i8, Extra)>) {
        let c = &mut self.sides[s as usize].choice;
        c.acts[c.n as usize] = Chosen { a, original, slot: None };
        c.n += 1;
    }
    /// `getChoiceIndex()`: the next active slot that must choose, after passing for those that can't.
    fn choice_index(&mut self, s: u8) -> usize {
        loop {
            let i = self.sides[s as usize].choice.n as usize;
            if i >= self.per_half as usize {
                return i;
            }
            let p = self.sides[s as usize].active[i];
            let pass = match self.sides[s as usize].req {
                Req::Move => self.p(p).fainted || self.has_vol(p, cn::COMMANDING),
                Req::Switch => self.p(p).switch_flag == SW_NO,
                _ => false,
            };
            if !pass {
                return i;
            }
            self.push_choice(s, Action::new(Ch::Pass, NONE), None);
        }
    }
    pub fn choice_done(&mut self, s: u8) -> bool {
        if self.sides[s as usize].req == Req::None {
            return true;
        }
        if self.sides[s as usize].req == Req::TeamPreview {
            return self.sides[s as usize].choice.n as usize >= self.picked(s);
        }
        if self.sides[s as usize].choice.forced_switches > 0 {
            return false;
        }
        self.choice_index(s) >= self.per_half as usize
    }
    pub fn choose_pass(&mut self, s: u8) -> Result<(), Refused> {
        let i = self.sides[s as usize].choice.n as usize;
        if i >= self.per_half as usize {
            return no(UNKNOWN);
        }
        let p = self.sides[s as usize].active[i];
        match self.sides[s as usize].req {
            Req::Switch => {
                if self.p(p).switch_flag != SW_NO {
                    if self.sides[s as usize].choice.forced_passes == 0 {
                        return no(format!("Can't pass: You need to switch in a Pokémon to replace {}", self.mon_name(p)));
                    }
                    self.sides[s as usize].choice.forced_passes -= 1;
                }
            }
            Req::Move => {
                if !self.p(p).fainted && !self.has_vol(p, cn::COMMANDING) {
                    return no(format!("Can't pass: Your {} must make a move (or switch)", self.mon_name(p)));
                }
            }
            _ => return no("Can't pass: Not a move or switch request"),
        }
        self.push_choice(s, Action::new(Ch::Pass, NONE), None);
        Ok(())
    }

    /// `chooseMove`. `pick` maps the current request to (its move index, the id given); `None` chooses
    /// automatically. The third part of `pick`'s answer: the move was named, not numbered.
    pub fn choose_move(&mut self, s: u8, pick: Option<&dyn Fn(&MoveReq) -> Option<(usize, Extra, bool)>>, loc: i8, extra: Extra) -> Result<(), Refused> {
        let si = s as usize;
        if self.sides[si].req != Req::Move {
            return no(format!("Can't move: You need a {} response", self.req_name(s)));
        }
        let i = self.choice_index(s);
        if i >= self.per_half as usize {
            return no("Can't move: You sent more choices than unfainted Pokémon.");
        }
        let p = self.sides[si].active[i];
        let r = self.move_request(p);
        let auto = pick.is_none();
        // `moves`: also what the request must not call disabled.
        let all = self.get_moves(p, None, false);
        let (slot, extra, named) = match pick {
            // The caller words the error.
            Some(f) => match f(&r) {
                Some(x) => x,
                None => return no(""),
            },
            None => {
                let shut = |i: usize, id: u16| all.list().get(i).is_some_and(|x| x.id == id && x.disabled);
                (r.list().iter().enumerate().position(|(i, m)| !m.disabled && !shut(i, m.id)).unwrap_or(0), extra, false)
            }
        };
        // The client's Fight button, tried before the moves are shown.
        let test = slot == TESTFIGHT;
        let m = if test { ReqMove::default() } else { r.moves[slot] };
        let cant = |b: &Battle, what: &str| no(format!("Can't move: {} can't {what}", b.mon_name(p)));
        // What a recharging Pokemon has, and the Fight button, are no moves in the data: their name is their id.
        let name = match m.id {
            0 if test => "testfight",
            0 => "recharge",
            id => self.name(Eff::mv(id)),
        };
        let zmove = if extra == Extra::Z { self.z_move(m.id, p, false) } else { 0 };
        if extra == Extra::Z && zmove == 0 {
            return cant(self, &format!("use {} as a Z-move", name));
        }
        if zmove != 0 && self.sides[si].choice.zmove {
            return no("Can't move: You can't Z-move more than once per battle");
        }
        let on = self.has_vol(p, cn::DYNAMAX);
        let max = if extra == Extra::Dynamax || on { self.max_move(m.id, p) } else { 0 };
        if extra == Extra::Dynamax && max == 0 {
            return cant(self, &format!("use {} as a Max Move", name));
        }
        // A locked move's request entry has no target type, nor has gen 2-4's Mimic; Showdown takes `normal` for it when the move was named.
        let tg = match (max, zmove) {
            // Generations without Max Moves have no data for them.
            (mv::MAXGUARD, _) => Some(Tg::Self_),
            (id, _) if id != 0 && id != mv::STRUGGLE => Some(Tg::AdjacentFoe),
            (0, 0) => m.tg.filter(|_| !r.locked).or(named.then_some(Tg::Normal)),
            (0, id) | (id, _) => Some(self.md(id).tg),
        };
        let choosable = tg.is_some_and(Tg::choosable);
        let mut loc = loc;
        if auto || test {
            loc = 0;
        } else if choosable {
            if loc == 0 && self.per_half >= 2 {
                return no(format!("Can't move: {} needs a target", name));
            }
            if !tg.is_some_and(|t| self.valid_target_loc(loc, p, t)) {
                return no(format!("Can't move: Invalid target for {}", name));
            }
        } else if loc != 0 {
            return no(format!("Can't move: You can't choose a target for {}", name));
        }
        let original = Some((if test { u16::MAX } else { m.id }, loc, extra));
        let mut a = Action { mv: m.id, target_loc: loc, ..Action::new(Ch::Move, p) };
        let mut lock = self.locked_move(p);
        if lock.is_none() {
            lock = self.semi_locked_move(p, false);
        }
        if let Some(id) = lock {
            a.mv = id;
            // Solar Beam and others have no condition: `twoturnmove` keeps their `targetLoc`.
            let own = match crate::handlers::util::charge_cond(id) {
                0 => cn::TWOTURNMOVE,
                c => c,
            };
            a.target_loc = self.vol(p, own).map(|s| s.target_loc).filter(|&l| l != 0).unwrap_or(self.p(p).last_move_target_loc);
            self.sides[si].choice.cant_undo |= self.p(p).maybe_locked;
            self.push_choice(s, a, original);
            return Ok(());
        }
        if self.only_fight(p) {
            a.mv = mv::FIGHT;
            self.sides[si].choice.cant_undo |= self.p(p).maybe_locked;
            self.push_choice(s, a, original);
            return Ok(());
        }
        // `!moves.length`: no usable move, even if the request could not say so (Imprison).
        if all.n == 0 {
            if self.gen_ <= 4 && self.log.is_some() {
                let line = format!("|-activate|{}|move: Struggle", self.nm(p));
                if let Some(l) = self.log.as_mut() {
                    l.side_lines.push((s, line));
                }
            }
            a.mv = mv::STRUGGLE;
            a.target_loc = 0;
            self.sides[si].choice.cant_undo |= self.p(p).maybe_locked;
            self.push_choice(s, a, original);
            return Ok(());
        }
        if test {
            if !self.p(p).maybe_locked {
                return no(format!("Can't move: {}'s Fight button is known to be safe", self.mon_name(p)));
            }
            self.update_disabled(s, i, p);
            return Err(Refused { message: String::new(), update: true });
        }
        if self.gen_ == 1 {
            // Disabled by slot, not by move.
            let x = self.p(p).slots()[slot];
            if x.pp == 0 || x.disabled != 0 {
                return no(format!("Can't move: {}'s {} is disabled", self.mon_name(p), self.name(Eff::mv(m.id))));
            }
        }
        if max != 0 && self.max_move_disabled(m.id, p) {
            return no(format!("Can't move: {}'s {} is disabled", self.mon_name(p), self.name(Eff::mv(max))));
        }
        let mut open = self.gen_ == 1 || max != 0 || zmove != 0;
        for x in self.p(p).slots().iter().filter(|x| x.id == m.id) {
            open |= x.disabled == 0 && x.pp > 0;
        }
        if !open {
            let mut updated = self.update_disabled(s, i, p);
            let q = &mut self.sides[si].move_req[i];
            if let Some(x) = q.moves[..q.n as usize].iter_mut().find(|x| x.id == m.id) {
                updated |= !x.disabled || !x.refused;
                x.disabled = true;
                x.refused = true;
            }
            return Err(Refused { message: format!("Can't move: {}'s {} is disabled", self.mon_name(p), self.name(Eff::mv(m.id))), update: updated });
        }
        let c = self.sides[si].choice;
        let k = self.p(p);
        let mut dynamax = false;
        match extra {
            Extra::Mega if k.can_mega == 0 => return cant(self, "mega evolve"),
            Extra::MegaX => return cant(self, "mega evolve X"),
            Extra::MegaY => return cant(self, "mega evolve Y"),
            Extra::Mega if c.mega => return no("Can't move: You can only mega-evolve once per battle"),
            Extra::Ultra if !k.can_ultra => return cant(self, "ultra burst"),
            Extra::Ultra if c.ultra => return no("Can't move: You can only ultra burst once per battle"),
            Extra::Dynamax if c.dynamax || self.sides[si].move_req[i].can_dynamax != Some(true) => {
                if !on {
                    if self.gen_ != 8 {
                        return no("Can't move: Dynamaxing doesn't outside of Gen 8.");
                    }
                    if !self.sides[si].dynamax_used {
                        return cant(self, "Dynamax now.");
                    }
                    return no("Can't move: You can only Dynamax once per battle.");
                }
            }
            Extra::Dynamax => dynamax = true,
            Extra::Tera => return cant(self, "Terastallize."),
            _ => {}
        }
        a.mega = if matches!(extra, Extra::Mega | Extra::Ultra) { Mega::Yes } else { Mega::No };
        a.zmove = zmove;
        a.max_move = max;
        self.push_choice(s, a, None);
        let c = &mut self.sides[si].choice;
        c.acts[c.n as usize - 1].slot = Some(slot as u8);
        c.mega |= extra == Extra::Mega;
        c.ultra |= extra == Extra::Ultra;
        c.zmove |= zmove != 0;
        c.dynamax |= dynamax;
        if self.p(p).maybe_disabled && (self.per_half == 1 || (self.gen_ <= 3 && !choosable)) {
            self.sides[si].choice.cant_undo = true;
        }
        Ok(())
    }
    /// `updateDisabledRequest`.
    fn update_disabled(&mut self, s: u8, i: usize, p: P) -> bool {
        let mut updated = false;
        if self.p(p).maybe_locked {
            self.pm(p).maybe_locked = false;
            self.sides[s as usize].move_req[i].maybe_locked = false;
            updated = true;
        }
        if self.p(p).maybe_disabled && self.per_half > 1 {
            if self.gen_ >= 4 {
                self.pm(p).maybe_disabled = false;
                self.sides[s as usize].move_req[i].maybe_disabled = false;
                updated = true;
            }
            let k = *self.p(p);
            let q = &mut self.sides[s as usize].move_req[i];
            for m in &mut q.moves[..q.n as usize] {
                if k.slot(m.id).is_some_and(|x| x.disabled != 0) && (self.gen_ >= 4 || m.tg.is_some_and(Tg::choosable)) {
                    m.disabled = true;
                    updated = true;
                }
            }
        }
        let q = &mut self.sides[s as usize].move_req[i];
        if q.list().iter().all(|m| m.disabled || m.id == mv::STRUGGLE) {
            for x in [&mut q.can_mega, &mut q.can_ultra] {
                if *x == Some(true) {
                    *x = Some(false);
                    updated = true;
                }
            }
            updated |= std::mem::take(&mut q.can_z);
            if q.can_dynamax == Some(true) {
                q.can_dynamax = Some(false);
                q.has_max = false;
                updated = true;
            }
        }
        updated
    }

    /// `chooseSwitch` to a party position (0-based).
    pub fn choose_switch(&mut self, s: u8, slot: usize) -> Result<(), Refused> {
        let si = s as usize;
        let i = self.switch_index(s)?;
        let p = self.sides[si].active[i];
        let side = &self.sides[si];
        if slot >= side.n_pokemon as usize {
            return no(format!("Can't switch: You do not have a Pokémon in slot {} to switch to", slot + 1));
        }
        let revives = self.reviving(p);
        if slot < self.per_half as usize && !revives {
            return no("Can't switch: You can't switch to an active Pokémon");
        }
        if side.choice.switch_ins >> slot & 1 != 0 {
            return no(format!("Can't switch: The Pokémon in slot {} can only switch in once", slot + 1));
        }
        let t = side.order[slot];
        if revives {
            if !self.p(t).fainted {
                return no("Can't switch: You have to pass to a fainted Pokémon");
            }
            let c = &mut self.sides[si].choice;
            c.forced_switches = c.forced_switches.saturating_sub(1);
            self.pm(p).switch_flag = SW_NO;
            self.push_choice(s, Action { target: t, ..Action::new(Ch::Revive, p) }, None);
            return Ok(());
        }
        if self.p(t).fainted {
            return no("Can't switch: You can't switch to a fainted Pokémon");
        }
        let forced = self.sides[si].req == Req::Switch;
        if forced {
            self.sides[si].choice.forced_switches = self.sides[si].choice.forced_switches.saturating_sub(1);
        } else if self.p(p).trapped != 0 {
            let q = &mut self.sides[si].move_req[i];
            let update = q.maybe_trapped || !q.trapped;
            q.maybe_trapped = false;
            q.late_trapped |= !q.trapped;
            q.trapped = true;
            return Err(Refused { message: "Can't switch: The active Pokémon is trapped".into(), update });
        } else if self.p(p).maybe_trapped {
            self.sides[si].choice.cant_undo = true;
        }
        self.sides[si].choice.switch_ins |= 1 << slot;
        self.push_choice(s, Action { target: t, ..Action::new(if forced { Ch::Instaswitch } else { Ch::Switch }, p) }, None);
        Ok(())
    }
    fn switch_index(&mut self, s: u8) -> Result<usize, Refused> {
        let r = self.sides[s as usize].req;
        if r != Req::Move && r != Req::Switch {
            return no(format!("Can't switch: You need a {} response", self.req_name(s)));
        }
        let i = self.choice_index(s);
        if i >= self.per_half as usize {
            return no(if r == Req::Switch {
                "Can't switch: You sent more switches than Pokémon that need to switch"
            } else {
                "Can't switch: You sent more choices than unfainted Pokémon"
            });
        }
        Ok(i)
    }
    /// `chooseSwitch()` with no slot: the first Pokemon that can come in.
    fn auto_switch(&mut self, s: u8) -> Result<(), Refused> {
        let i = self.switch_index(s)?;
        let side = &self.sides[s as usize];
        if side.req != Req::Switch {
            return no("Can't switch: You need to select a Pokémon to switch in");
        }
        if self.reviving(side.active[i]) {
            let slot = (0..side.n_pokemon as usize).find(|&k| self.p(side.order[k]).fainted);
            return self.choose_switch(s, slot.unwrap_or(0));
        }
        if side.choice.forced_switches == 0 {
            return self.choose_pass(s);
        }
        let mut slot = self.per_half as usize;
        while side.choice.switch_ins >> slot & 1 != 0 || self.p(side.order[slot]).fainted {
            slot += 1;
        }
        self.choose_switch(s, slot)
    }
    /// `chooseShift`: only triples can.
    fn choose_shift(&mut self, s: u8) -> Result<(), Refused> {
        let i = self.choice_index(s);
        no(if i >= self.per_half as usize {
            format!("Can't shift: You do not have a Pokémon in slot {}", i + 1)
        } else if self.sides[s as usize].req != Req::Move {
            "Can't shift: You can only shift during a move phase".into()
        } else {
            "Can't shift: You can only shift to the center in triples".into()
        })
    }
    fn picked(&self, s: u8) -> usize {
        let n = self.sides[s as usize].n_pokemon as usize;
        if self.format.picked > 0 { n.min(self.format.picked as usize) } else { n }
    }
    /// `chooseTeam` with 1-based places; the rest follow in order.
    pub fn choose_team(&mut self, s: u8, data: &str) -> Result<(), Refused> {
        if self.sides[s as usize].req != Req::TeamPreview {
            return no("Can't choose for Team Preview: You're not in a Team Preview phase");
        }
        let (n, size) = (self.sides[s as usize].n_pokemon as i64, self.picked(s));
        let bracketed = data.starts_with('[') && data.ends_with(']');
        let data = if bracketed { data.get(1..data.len() - 1).unwrap_or("").trim() } else { data };
        // `None` is NaN.
        let mut l: Vec<Option<i64>> = if data.is_empty() {
            (1..=n).map(Some).collect()
        } else if bracketed || data.contains(',') {
            data.split(',').map(parse_int).collect()
        } else {
            data.encode_utf16().map(|c| char::from_u32(c as u32).and_then(|c| c.to_digit(10)).map(|d| d as i64)).collect()
        };
        if !bracketed {
            l.truncate(size);
        }
        for i in 1..=size as i64 {
            if l.len() < size && !l.contains(&Some(i)) {
                l.push(Some(i));
            }
        }
        if l.len() != size {
            return no(format!("Can't choose for Team Preview: You must choose exactly {size} Pokémon"));
        }
        for (i, &x) in l.iter().enumerate() {
            match x {
                None => return no("Can't choose for Team Preview: You do not have a Pokémon in slot NaN"),
                Some(x) if x < 1 || x > n => return no(format!("Can't choose for Team Preview: You do not have a Pokémon in slot {x}")),
                Some(x) if l[..i].contains(&Some(x)) => {
                    return no(format!("Can't choose for Team Preview: The Pokémon in slot {x} can only switch in once"));
                }
                _ => {}
            }
        }
        // "default, team" and "team, team": Showdown takes both, and its battle then has Pokemon twice. Refused here, a known difference.
        if self.sides[s as usize].choice.n > 0 {
            self.clear_choice(s);
            return no("Can't choose for Team Preview: You already chose a team");
        }
        for (i, x) in l.into_iter().flatten().enumerate() {
            let p = self.sides[s as usize].order[x as usize - 1];
            self.push_choice(s, Action { target_loc: i as i8, priority: -(i as f32), ..Action::new(Ch::Team, p) }, None);
        }
        Ok(())
    }
    /// `autoChoose`.
    pub fn auto_choose(&mut self, s: u8) -> Result<(), Refused> {
        for _ in 0..10 {
            if self.choice_done(s) {
                break;
            }
            match self.sides[s as usize].req {
                Req::Switch => self.auto_switch(s)?,
                Req::Move => self.choose_move(s, None, 0, Extra::None)?,
                Req::TeamPreview => self.choose_team(s, "")?,
                _ => break,
            }
        }
        Ok(())
    }

    /// `side.choose(input)`, then `battle.choose`'s completeness check.
    pub fn choose(&mut self, s: u8, input: &str) -> Result<(), Refused> {
        if self.sides[s as usize].req == Req::None {
            return no(if self.ended { "Can't do anything: The game is over" } else { "Can't do anything: It's not your turn" });
        }
        if self.sides[s as usize].choice.cant_undo {
            return no("Can't undo: A trapping/disabling effect would cause undo to leak information");
        }
        self.clear_choice(s);
        let parts: Vec<&str> = if input.starts_with("team ") { vec![input] } else { input.split(',').collect() };
        let n = parts.len();
        if n > self.per_half as usize {
            let kind = if self.per_half == 1 { "singles" } else { "doubles" };
            return no(format!("Can't make choices: You sent choices for {n} Pokémon, but this is a {kind} game!"));
        }
        // A word nobody knows is refused, and then the rest is read all the same.
        let mut refused = false;
        for part in parts {
            let (kind, data) = part.trim().split_once(' ').unwrap_or((part.trim(), ""));
            let data = data.trim();
            let r = match kind {
                "move" => self.choose_move_text(s, data),
                "testfight" => self.choose_move_text(s, kind),
                "switch" if data.is_empty() => self.auto_switch(s),
                "switch" => self.choose_switch_text(s, data),
                "shift" if data.is_empty() => self.choose_shift(s),
                "shift" => no(format!("Unrecognized data after \"shift\": {data}")),
                "team" => self.choose_team(s, data),
                "pass" | "skip" if data.is_empty() => self.choose_pass(s),
                "pass" | "skip" => no(format!("Unrecognized data after \"pass\": {data}")),
                "auto" | "default" => self.auto_choose(s),
                _ => {
                    let message = format!("Unrecognized choice: {part}");
                    let Some(l) = self.log.as_mut() else { return no(message) };
                    l.side_lines.push((s, format!("|error|[Invalid choice] {message}")));
                    refused = true;
                    Ok(())
                }
            };
            match r {
                Err(e) if e.message == UNKNOWN => {
                    return no(if refused {
                        String::new()
                    } else {
                        format!("{UNKNOWN}: {input}. If you're not using a custom client, please report this as a bug.")
                    });
                }
                r => r?,
            }
        }
        if refused {
            return no("");
        }
        if !self.choice_done(s) {
            return no(format!("Incomplete choice: {input} - missing other pokemon"));
        }
        Ok(())
    }
    fn choose_move_text(&mut self, s: u8, data: &str) -> Result<(), Refused> {
        const WORDS: [(&str, Extra); 10] = [
            ("mega", Extra::Mega),
            ("megax", Extra::MegaX),
            ("megay", Extra::MegaY),
            ("zmove", Extra::Z),
            ("ultra", Extra::Ultra),
            ("dynamax", Extra::Dynamax),
            ("gigantamax", Extra::Dynamax),
            ("max", Extra::Dynamax),
            ("terastal", Extra::Tera),
            ("terastallize", Extra::Tera),
        ];
        let conflict = || no(format!("Conflicting arguments for \"move\": {data}"));
        let dex = self.dex;
        let (mut text, mut loc, mut extra) = (data, None, Extra::None);
        while let Some((a, b)) = text.rsplit_once(' ') {
            let digits = b.trim_start_matches(['+', '-']);
            if matches!(digits, "1" | "2" | "3") && b.len() - digits.len() <= 1 && vgc_engine_core::ps_teams::to_id(text) != "conversion2" {
                if loc.is_some() {
                    return conflict();
                }
                loc = Some(b.trim_start_matches('+').parse::<i8>().unwrap_or(0));
                text = a.trim();
            } else if let Some(w) = WORDS.iter().find(|w| w.0 == b) {
                if extra != Extra::None {
                    return conflict();
                }
                extra = w.1;
                text = a;
            } else {
                break;
            }
        }
        let loc = loc.unwrap_or(0);
        if text.is_empty() {
            return self.choose_move(s, None, loc, extra);
        }
        let number = text.bytes().all(|c| c.is_ascii_digit()).then(|| text.parse::<usize>().unwrap_or(usize::MAX));
        let mut id = vgc_engine_core::ps_teams::to_id(text);
        if id.starts_with("hiddenpower") {
            id = "hiddenpower".into();
        }
        let find = |r: &MoveReq| match number {
            Some(n) => n.checked_sub(1).filter(|&i| i < r.n as usize).map(|i| (i, extra, false)),
            None => {
                let named = |x: u16| mv::NAMES[x as usize] == id;
                if let Some(i) = r.list().iter().position(|m| if m.id == 0 { id == "recharge" } else { named(m.id) }) {
                    return Some((i, extra, true));
                }
                // The Max Move's or Z-Move's own name chooses it too.
                if r.has_max && matches!(extra, Extra::None | Extra::Dynamax) {
                    if let Some(i) = (0..r.n as usize).find(|&i| named(r.max[i].0)) {
                        return Some((i, Extra::Dynamax, true));
                    }
                }
                if r.can_z && matches!(extra, Extra::None | Extra::Z) {
                    let own = |x: u16| x != 0 && if dex.moves[x as usize].is(crate::dex::mp::IS_Z) { named(x) } else { id.strip_prefix('z') == Some(mv::NAMES[x as usize]) };
                    if let Some(i) = (0..r.n as usize).find(|&i| own(r.z[i])) {
                        return Some((i, Extra::Z, true));
                    }
                }
                (id == "testfight").then_some((TESTFIGHT, extra, true))
            }
        };
        self.choose_move(s, Some(&find), loc, extra).map_err(|mut e| {
            if e.message.is_empty() && !e.update {
                let i = self.sides[s as usize].choice.n as usize;
                let name = self.mon_name(self.sides[s as usize].active[i]);
                e.message = match number {
                    Some(n) => format!("Can't move: Your {name} doesn't have a move {n}"),
                    None => format!("Can't move: Your {name} doesn't have a move matching {id}"),
                };
            }
            e
        })
    }
    fn choose_switch_text(&mut self, s: u8, data: &str) -> Result<(), Refused> {
        self.switch_index(s)?;
        if let Some(n) = parse_int(data).filter(|&n| n > 0) {
            return self.choose_switch(s, n as usize - 1);
        }
        let id = vgc_engine_core::ps_teams::to_id(data);
        let slot = self.party(s).into_iter().position(|p| {
            self.mon_name(p).to_lowercase() == data.to_lowercase() || crate::ids::sp::NAMES[self.p(p).species as usize] == id
        });
        match slot {
            Some(i) => self.choose_switch(s, i),
            None => no(format!("Can't switch: You do not have a Pokémon named \"{data}\" to switch to")),
        }
    }
    /// `undoChoice`: whether the request changed.
    pub fn undo(&mut self, s: u8) -> Result<bool, Refused> {
        let side = self.sides[s as usize];
        if side.req == Req::None {
            return Ok(false);
        }
        if side.choice.cant_undo {
            return no("Can't undo: A trapping/disabling effect would cause undo to leak information");
        }
        let mut updated = false;
        if side.req == Req::Move {
            for c in &side.choice.acts[..side.choice.n as usize] {
                if c.a.ch == Ch::Move {
                    updated |= self.update_disabled(s, self.p(c.a.pokemon).position as usize, c.a.pokemon);
                }
            }
        }
        self.clear_choice(s);
        Ok(updated)
    }
    pub fn all_choices_done(&mut self) -> bool {
        (0..SIDES as u8).all(|s| self.choice_done(s))
    }

    /// `getChoice()`, for the input log.
    pub fn choice_string(&self, s: u8) -> String {
        let c = &self.sides[s as usize].choice;
        if c.n > 1 && c.acts[..c.n as usize].iter().all(|x| x.a.ch == Ch::Team) {
            let l: Vec<String> = c.acts[..c.n as usize].iter().map(|x| (self.p(x.a.pokemon).position + 1).to_string()).collect();
            return format!("team {}", l.join(", "));
        }
        let l: Vec<String> = c.acts[..c.n as usize]
            .iter()
            .map(|x| match x.a.ch {
                Ch::Move => {
                    let (id, loc, extra) = x.original.unwrap_or_else(|| {
                        let e = match x.a {
                            a if a.mega != Mega::No => if self.p(a.pokemon).item == it::ULTRANECROZIUMZ { Extra::Ultra } else { Extra::Mega },
                            a if a.zmove != 0 => Extra::Z,
                            a if a.max_move != 0 => Extra::Dynamax,
                            _ => Extra::None,
                        };
                        (x.a.mv, x.a.target_loc, e)
                    });
                    let name = match id {
                        0 => "recharge",
                        u16::MAX => "testfight",
                        _ => mv::NAMES[id as usize],
                    };
                    let at = if loc != 0 && self.per_half > 1 { format!(" {}{loc}", if loc > 0 { "+" } else { "" }) } else { String::new() };
                    format!("move {name}{at}{}{}", if extra == Extra::None { "" } else { " " }, extra.word())
                }
                Ch::Switch | Ch::Instaswitch | Ch::Revive => format!("switch {}", self.p(x.a.target).position + 1),
                Ch::Team => format!("team {}", self.p(x.a.pokemon).position + 1),
                _ => "pass".into(),
            })
            .collect();
        l.join(", ")
    }
}
