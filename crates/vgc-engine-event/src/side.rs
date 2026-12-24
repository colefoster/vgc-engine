//! `sim/side.ts`: choices. The typed calls (`choose_move`, `choose_switch`) take no strings and allocate
//! only to describe an error; `choose` parses a player's text.

use crate::battle::Battle;
use crate::ids::{cn, mv};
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
    fn push_choice(&mut self, s: u8, a: Action, original: Option<(u16, i8)>) {
        let c = &mut self.sides[s as usize].choice;
        c.acts[c.n as usize] = Chosen { a, original };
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
            return Ok(());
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
    /// automatically.
    pub fn choose_move(&mut self, s: u8, pick: Option<&dyn Fn(&MoveReq) -> Option<usize>>, loc: i8) -> Result<(), Refused> {
        self.pick_move(s, pick, loc, false)
    }
    /// `by_id`: the player named the move.
    fn pick_move(&mut self, s: u8, pick: Option<&dyn Fn(&MoveReq) -> Option<usize>>, loc: i8, by_id: bool) -> Result<(), Refused> {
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
        let slot = match pick {
            // The caller words the error.
            Some(f) => match f(&r) {
                Some(x) => x,
                None => return no(""),
            },
            // A move the request must not call disabled is passed over all the same.
            None => {
                let slots = self.p(p).slots();
                let shut = |i: usize, id: u16| slots.get(i).is_some_and(|x| x.id == id && (x.disabled != 0 || x.pp == 0));
                r.list().iter().enumerate().position(|(i, m)| !m.disabled && !shut(i, m.id)).unwrap_or(0)
            }
        };
        let m = r.moves[slot];
        // A locked move's request entry has no target type: `undefined` by number, `|| 'normal'` by id.
        let choosable = (!r.locked || by_id) && m.tg.choosable();
        let mut loc = loc;
        if auto {
            loc = 0;
        } else if choosable {
            if loc == 0 && self.per_half >= 2 {
                return no(format!("Can't move: {} needs a target", self.name(Eff::mv(m.id))));
            }
            if !self.valid_target_loc(loc, p, m.tg) {
                return no(format!("Can't move: Invalid target for {}", self.name(Eff::mv(m.id))));
            }
        } else if loc != 0 {
            return no(format!("Can't move: You can't choose a target for {}", self.name(Eff::mv(m.id))));
        }
        let original = Some((m.id, loc));
        let mut a = Action { mv: m.id, target_loc: loc, ..Action::new(Ch::Move, p) };
        let mut lock = self.locked_move(p);
        if lock.is_none() {
            lock = self.semi_locked_move(p, false);
        }
        if let Some(id) = lock {
            a.mv = id;
            // Solar Beam and others have no condition: `twoturnmove` keeps their `targetLoc`.
            let own = if id == mv::NONE { 0 } else { cn::NAMES.iter().position(|n| *n == mv::NAMES[id as usize]).unwrap_or(cn::TWOTURNMOVE as usize) as u16 };
            a.target_loc = self.vol(p, own).filter(|s| own != 0 && s.target_loc != 0).map_or(self.p(p).last_move_target_loc, |s| s.target_loc);
            self.sides[si].choice.cant_undo |= self.p(p).maybe_locked;
            self.push_choice(s, a, original);
            return Ok(());
        }
        // `!moves.length`: no usable move, even if the request could not say so (Imprison).
        if self.get_moves(p, None, false).n == 0 {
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
        let mut source = Eff::NONE;
        let mut open = false;
        for x in self.p(p).slots().iter().filter(|x| x.id == m.id) {
            open |= x.disabled == 0 && x.pp > 0;
            source = if x.disabled_source.is_none() { source } else { x.disabled_source };
        }
        if !open {
            let mut updated = self.update_disabled(s, i, p);
            let q = &mut self.sides[si].move_req[i];
            if let Some(x) = q.moves[..q.n as usize].iter_mut().find(|x| x.id == m.id) {
                updated |= !x.disabled || x.disabled_source != Some(source);
                x.disabled = true;
                x.disabled_source = Some(source);
            }
            return Err(Refused { message: format!("Can't move: {}'s {} is disabled", self.mon_name(p), self.name(Eff::mv(m.id))), update: updated });
        }
        self.push_choice(s, a, None);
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
                if k.slot(m.id).is_some_and(|x| x.disabled != 0) && (self.gen_ >= 4 || m.tg.choosable()) {
                    m.disabled = true;
                    updated = true;
                }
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
        if slot < self.per_half as usize {
            return no("Can't switch: You can't switch to an active Pokémon");
        }
        if side.choice.switch_ins >> slot & 1 != 0 {
            return no(format!("Can't switch: The Pokémon in slot {} can only switch in once", slot + 1));
        }
        let t = side.order[slot];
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
        self.switch_index(s)?;
        let side = &self.sides[s as usize];
        if side.req != Req::Switch {
            return no("Can't switch: You need to select a Pokémon to switch in");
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
    fn picked(&self, s: u8) -> usize {
        let n = self.sides[s as usize].n_pokemon as usize;
        if self.format.picked > 0 { n.min(self.format.picked as usize) } else { n }
    }
    /// `chooseTeam` with 1-based places; the rest follow in order.
    pub fn choose_team(&mut self, s: u8, data: &str) -> Result<(), Refused> {
        if self.sides[s as usize].req != Req::TeamPreview {
            return no("Can't choose for Team Preview: You're not in a Team Preview phase");
        }
        let (n, size) = (self.sides[s as usize].n_pokemon as usize, self.picked(s));
        let mut l: Vec<usize> = if data.contains(',') {
            data.split(',').map(|x| x.trim().parse().unwrap_or(0)).collect()
        } else {
            data.chars().map(|c| c.to_digit(10).unwrap_or(0) as usize).collect()
        };
        l.truncate(size);
        for i in 1..=size {
            if l.len() < size && !l.contains(&i) {
                l.push(i);
            }
        }
        for (i, &x) in l.iter().enumerate() {
            if x == 0 || x > n {
                return no(format!("Can't choose for Team Preview: You do not have a Pokémon in slot {x}"));
            }
            if l[..i].contains(&x) {
                return no(format!("Can't choose for Team Preview: The Pokémon in slot {x} can only switch in once"));
            }
        }
        for (i, &x) in l.iter().enumerate() {
            let p = self.sides[s as usize].order[x - 1];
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
                Req::Move => self.choose_move(s, None, 0)?,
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
        if let Some(data) = input.strip_prefix("team ") {
            return self.choose_team(s, data);
        }
        let n = input.split(',').count();
        if n > self.per_half as usize {
            let kind = if self.per_half == 1 { "singles" } else { "doubles" };
            return no(format!("Can't make choices: You sent choices for {n} Pokémon, but this is a {kind} game!"));
        }
        for part in input.split(',') {
            let (kind, data) = part.trim().split_once(' ').unwrap_or((part.trim(), ""));
            let data = data.trim();
            match kind {
                "move" => self.choose_move_text(s, data)?,
                "switch" if data.is_empty() => self.auto_switch(s)?,
                "switch" => self.choose_switch_text(s, data)?,
                "pass" | "skip" if data.is_empty() => self.choose_pass(s)?,
                "pass" | "skip" => return no(format!("Unrecognized data after \"pass\": {data}")),
                "auto" | "default" => self.auto_choose(s)?,
                _ => return no(format!("Unrecognized choice: {}", part.trim())),
            }
        }
        if !self.choice_done(s) {
            return no(format!("Incomplete choice: {input} - missing other pokemon"));
        }
        Ok(())
    }
    fn choose_move_text(&mut self, s: u8, data: &str) -> Result<(), Refused> {
        const EVENTS: [(&str, &str); 9] = [
            ("mega", "not ported: engine.Mega Evolution"),
            ("megax", "not ported: engine.Mega Evolution"),
            ("megay", "not ported: engine.Mega Evolution"),
            ("ultra", "not ported: engine.Ultra Burst"),
            ("zmove", "not ported: engine.Z-Moves"),
            ("dynamax", "not ported: engine.Dynamax"),
            ("max", "not ported: engine.Dynamax"),
            ("gigantamax", "not ported: engine.Dynamax"),
            ("terastallize", "not ported: engine.Terastallization"),
        ];
        if let Some((_, why)) = data.rsplit(' ').next().and_then(|w| EVENTS.iter().find(|e| e.0 == w)) {
            self.stop(why);
            return Ok(());
        }
        let (mut text, mut loc) = (data, 0i8);
        if let Some((a, b)) = data.rsplit_once(' ') {
            let digits = b.trim_start_matches(['+', '-']);
            if matches!(digits, "1" | "2" | "3") && b.len() - digits.len() <= 1 && vgc_engine_core::ps_teams::to_id(data) != "conversion2" {
                loc = b.trim_start_matches('+').parse().unwrap_or(0);
                text = a.trim();
            }
        }
        if text.is_empty() {
            return self.choose_move(s, None, loc);
        }
        let number = text.bytes().all(|c| c.is_ascii_digit()).then(|| text.parse::<usize>().unwrap_or(usize::MAX));
        let mut id = vgc_engine_core::ps_teams::to_id(text);
        if id.starts_with("hiddenpower") {
            id = "hiddenpower".into();
        }
        let find = |r: &MoveReq| match number {
            Some(n) => n.checked_sub(1).filter(|&i| i < r.n as usize),
            None => r.list().iter().position(|m| if m.id == 0 { id == "recharge" } else { mv::NAMES[m.id as usize] == id }),
        };
        self.pick_move(s, Some(&find), loc, number.is_none()).map_err(|mut e| {
            if e.message.is_empty() {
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
        let digits: String = data.chars().take_while(char::is_ascii_digit).collect();
        if let Some(n) = digits.parse::<usize>().ok().filter(|&n| n > 0) {
            return self.choose_switch(s, n - 1);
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
        let acts = &c.acts[..c.n as usize];
        // Several Team Preview places share one `team`.
        let team = acts.len() > 1 && acts.iter().all(|x| x.a.ch == Ch::Team);
        let l: Vec<String> = acts
            .iter()
            .map(|x| match x.a.ch {
                Ch::Move => {
                    let (id, loc) = x.original.unwrap_or((x.a.mv, x.a.target_loc));
                    let name = if id == 0 { "recharge" } else { mv::NAMES[id as usize] };
                    let at = if loc != 0 && self.per_half > 1 { format!(" {}{loc}", if loc > 0 { "+" } else { "" }) } else { String::new() };
                    format!("move {name}{at}")
                }
                Ch::Switch | Ch::Instaswitch => format!("switch {}", self.p(x.a.target).position + 1),
                Ch::Team => format!("{}{}", if team { "" } else { "team " }, self.p(x.a.pokemon).position + 1),
                _ => "pass".into(),
            })
            .collect();
        format!("{}{}", if team { "team " } else { "" }, l.join(", "))
    }
}
