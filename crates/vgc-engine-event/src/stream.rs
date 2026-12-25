//! `sim/battle-stream.ts` over this core: a thin copy of the engine's `ps_stream`, which is tied to its own
//! `Battle`. `run_simulate_battle` picks the core by the `>start` line's format.

use crate::battle::Battle;
use crate::dex::{Dex, FormatData};
use crate::team;
use crate::val::*;
use std::collections::VecDeque;
use std::io::{Cursor, Read, Write};
use vgc_engine_core::ps_json::{Json, js_number};
use vgc_engine_core::ps_stream::{self, Replay, StreamOptions, extract_channel, text_frame};
use vgc_engine_core::ps_teams;

struct Player {
    name: String,
    avatar: String,
    sets: Vec<Json>,
}

pub struct BattleStream {
    opts: StreamOptions,
    dex: Option<(&'static Dex, &'static FormatData)>,
    seed: String,
    players: [Option<Player>; 2],
    battle: Option<Battle>,
    /// Lines before the battle starts, then the battle's own.
    early: Vec<String>,
    sent: usize,
    input: Vec<String>,
    sent_end: bool,
    closed: bool,
    out: VecDeque<String>,
}

impl BattleStream {
    pub fn new(opts: StreamOptions) -> BattleStream {
        BattleStream {
            opts,
            dex: None,
            seed: String::new(),
            players: [None, None],
            battle: None,
            early: Vec::new(),
            sent: 0,
            input: Vec::new(),
            sent_end: false,
            closed: false,
            out: VecDeque::new(),
        }
    }
    pub fn battle(&self) -> Option<&Battle> {
        self.battle.as_ref()
    }
    pub fn drain(&mut self) -> Vec<String> {
        self.out.drain(..).collect()
    }
    pub fn is_closed(&self) -> bool {
        self.closed && self.out.is_empty()
    }
    /// One chunk: its `>` lines, then one update.
    pub fn write(&mut self, chunk: &str) -> Result<(), String> {
        for line in chunk.split('\n') {
            if let Some(rest) = line.strip_prefix('>') {
                let (ty, message) = rest.split_once(' ').unwrap_or((rest, ""));
                self.write_line(ty, message)?;
            }
        }
        self.send_updates();
        Ok(())
    }
    fn push(&mut self, ty: &str, data: &str) {
        if self.closed {
            return;
        }
        match self.opts.replay {
            Replay::Off => self.out.push_back(format!("{ty}\n{data}")),
            r if ty == "update" => self.out.push_back(extract_channel(data, if r == Replay::Spectator { 0 } else { -1 })),
            _ => {}
        }
        if ty == "end" && !self.opts.keep_alive {
            self.closed = true;
        }
    }
    fn live(&mut self) -> Result<&mut Battle, String> {
        self.battle.as_mut().ok_or_else(|| "Cannot read properties of null (the battle has no players yet)".to_string())
    }
    fn write_line(&mut self, ty: &str, message: &str) -> Result<(), String> {
        match ty {
            "start" => self.start(message)?,
            "player" => {
                let (slot, text) = message.split_once(' ').unwrap_or((message, ""));
                self.player(slot, Json::parse(text)?)?;
            }
            "p1" | "p2" => self.choice(ty.as_bytes()[1] - b'1', message)?,
            "forcewin" | "forcetie" | "forcelose" => {
                let side = match message {
                    "p1" => 0,
                    "p2" => 1,
                    _ => NONE,
                };
                let side = if ty == "forcelose" && side != NONE { side ^ 1 } else { side };
                self.live()?.win(side);
                self.pull();
                self.input.push(if message.is_empty() { format!(">{ty}") } else { format!(">{ty} {message}") });
            }
            "chat" => {
                self.input.push(format!(">chat {message}"));
                self.early_or_log(format!("|chat|{message}"));
            }
            "chat-inputlogonly" => self.input.push(format!(">chat {message}")),
            "requestlog" => {
                let d = self.input.join("\n");
                self.out.push_back(format!("requesteddata\n{d}"));
            }
            "requestexport" => {
                let d = format!("{}\n{}", self.seed, self.input.join("\n"));
                self.out.push_back(format!("requesteddata\n{d}"));
            }
            "requestteam" => {
                let k = match message.trim() {
                    "p1" => 0,
                    "p2" => 1,
                    m => return Err(format!("Team requested for slot {m}, but that slot does not exist.")),
                };
                let t = self.players[k].as_ref().map(|p| ps_teams::pack(&p.sets)).unwrap_or_default();
                self.out.push_back(format!("requesteddata\n{t}"));
            }
            "version" | "version-origin" => {}
            _ => return Err(format!("Unrecognized command \">{ty} {message}\" (this core has no >{ty} yet)")),
        }
        Ok(())
    }
    fn early_or_log(&mut self, line: String) {
        match self.battle.as_mut().and_then(|b| b.log.as_mut()) {
            Some(l) => l.lines.push(line),
            None => self.early.push(line),
        }
    }
    fn choice(&mut self, s: u8, message: &str) -> Result<(), String> {
        let b = self.live()?;
        let (res, mut update) = if message == "undo" {
            match b.undo(s) {
                Ok(u) => (Ok(()), u),
                Err(e) => (Err(e), false),
            }
        } else {
            (b.choose(s, message), false)
        };
        b.verdict()?;
        let lines = b.log.as_mut().map(|l| std::mem::take(&mut l.side_lines)).unwrap_or_default();
        for (s, l) in lines {
            self.push("sideupdate", &format!("p{}\n{l}", s + 1));
        }
        match res {
            Err(e) => {
                update = e.update;
                // The Fight button's test has no message: only the request changes.
                if !e.message.is_empty() {
                    let kind = if e.update { "Unavailable" } else { "Invalid" };
                    self.push("sideupdate", &format!("p{}\n|error|[{kind} choice] {}", s + 1, e.message));
                }
            }
            Ok(()) if message != "undo" => {
                let b = self.live()?;
                if b.all_choices_done() {
                    b.commit_choices()?;
                    self.pull();
                }
            }
            _ => {}
        }
        if update {
            let r = self.live()?.request_json(s, true);
            self.push("sideupdate", &format!("p{}\n|request|{r}", s + 1));
        }
        Ok(())
    }
    /// Copy the committed choices.
    fn pull(&mut self) {
        if let Some(l) = self.battle.as_mut().and_then(|b| b.log.as_mut()) {
            self.input.append(&mut l.input);
        }
    }
    fn start(&mut self, message: &str) -> Result<(), String> {
        let o = Json::parse(message)?;
        let id = o.str_of("formatid");
        let (dex, format) = Dex::format(id).ok_or_else(|| format!("Unidentified format: {id} (custom rules must be a row of tools/allgens/rows.json)"))?;
        self.seed = match o.get("seed") {
            Some(Json::Str(s)) if !s.is_empty() => s.clone(),
            Some(Json::Arr(a)) if !a.is_empty() => {
                a.iter().map(|v| if let Json::Num(n) = v { js_number(*n) } else { v.as_str().unwrap_or("").to_string() }).collect::<Vec<_>>().join(",")
            }
            _ => return Err("give >start a seed".into()),
        };
        self.dex = Some((dex, format));
        let mut i = Json::obj();
        i.set("formatid", Json::Str(id.to_string()));
        i.set("seed", Json::Str(self.seed.clone()));
        self.input.push(format!(">start {}", i.stringify()));
        self.early.push(format!("|t:|{}", crate::log::now()));
        self.early.push(format!("|gametype|{}", if format.doubles { "doubles" } else { "singles" }));
        for id in ["p1", "p2"] {
            if let Some(p) = o.get(id).filter(|p| p.truthy()) {
                self.player(id, p.clone())?;
            }
        }
        Ok(())
    }
    fn player(&mut self, slot: &str, o: Json) -> Result<(), String> {
        if self.dex.is_none() {
            return Err("Cannot read properties of null (reading 'setPlayer')".into());
        }
        let k = match slot {
            "p1" => 0,
            "p2" => 1,
            _ => return Err(format!("vgc-engine plays two-player battles; got {slot}")),
        };
        if self.players[k].is_some() {
            return Err(format!("Player {slot} already has a team!"));
        }
        let mut sets = match o.get("team") {
            Some(Json::Str(t)) => ps_teams::unpack(t).ok_or("the team did not unpack")?,
            Some(Json::Arr(a)) if !a.is_empty() => a.clone(),
            _ => return Err("vgc-engine can't generate random teams; give the player a team".into()),
        };
        let old = self.dex.is_some_and(|(d, _)| d.gen_ <= 2);
        for s in &mut sets {
            ps_teams::normalize_set(s)?;
            // DVs are even IVs, in the set itself, which the records show.
            for stat in ["hp", "atk", "def", "spa", "spd", "spe"] {
                if let Some(ivs) = s.get_mut("ivs").filter(|_| old) {
                    let iv = ivs.get(stat).and_then(Json::as_f64).unwrap_or(31.0);
                    ivs.set(stat, Json::Num((iv as i32 & 30) as f64));
                }
            }
        }
        let text = |key: &str| match o.get(key).filter(|v| v.truthy()) {
            Some(Json::Str(s)) => s.clone(),
            Some(Json::Num(n)) => js_number(*n),
            _ => String::new(),
        };
        let mut name = text("name");
        if name.is_empty() {
            name = format!("Player {}", k + 1);
        }
        // A team given as a list is logged packed, as the battle has it by then.
        let mut logged = o.clone();
        if matches!(o.get("team"), Some(Json::Arr(_))) {
            logged.set("team", Json::Str(ps_teams::pack(&sets)));
        }
        self.input.push(format!(">player {slot} {}", logged.stringify()));
        self.early.push(format!("|player|{slot}|{name}|{}|{}", text("avatar"), text("rating")));
        self.players[k] = Some(Player { name, avatar: text("avatar"), sets });
        if self.players.iter().all(Option::is_some) {
            self.begin()?;
        }
        Ok(())
    }
    fn begin(&mut self) -> Result<(), String> {
        let (dex, format) = self.dex.ok_or("not started")?;
        let teams: Vec<&[Json]> = self.players.iter().flatten().map(|p| &p.sets[..]).collect();
        let names: Vec<&str> = self.players.iter().flatten().map(|p| &p.name[..]).collect();
        let _ = self.players.iter().flatten().map(|p| &p.avatar);
        let mut b = team::battle(dex, format, &self.seed, [teams[0], teams[1]], Some([names[0], names[1]]))?;
        if let Some(l) = b.log.as_mut() {
            l.lines = std::mem::take(&mut self.early);
        }
        b.start();
        b.verdict()?;
        self.battle = Some(b);
        Ok(())
    }
    fn send_updates(&mut self) {
        let lines = self.battle.as_ref().and_then(|b| b.log.as_ref()).map_or(&self.early, |l| &l.lines);
        if self.sent >= lines.len() {
            return;
        }
        let text = lines[self.sent..].join("\n");
        self.sent = lines.len();
        self.push("update", &text);
        let Some(b) = self.battle.as_mut() else { return };
        let ended = b.ended;
        if std::mem::take(&mut b.new_requests) {
            let r = [b.request_json(0, false), b.request_json(1, false)];
            for (i, r) in r.iter().enumerate() {
                self.push("sideupdate", &format!("p{}\n|request|{r}", i + 1));
            }
        }
        if ended && !self.sent_end {
            self.sent_end = true;
            let r = self.end_record();
            self.push("end", &r);
        }
    }
    fn end_record(&self) -> String {
        let (Some(b), Some(p1), Some(p2)) = (&self.battle, &self.players[0], &self.players[1]) else { return String::new() };
        let s = |x: &str| Json::Str(x.to_string());
        let mut r = Json::obj();
        r.set("winner", s(match b.winner {
            0 => &p1.name,
            1 => &p2.name,
            _ => "",
        }));
        r.set("seed", s(&self.seed));
        r.set("turns", Json::Num(b.turn as f64));
        r.set("p1", s(&p1.name));
        r.set("p2", s(&p2.name));
        r.set("p1team", Json::Arr(p1.sets.clone()));
        r.set("p2team", Json::Arr(p2.sets.clone()));
        r.set("score", Json::Arr(b.sides.iter().map(|x| Json::Num(x.pokemon_left as f64)).collect()));
        r.set("inputLog", Json::Arr(self.input.iter().map(|l| s(l)).collect()));
        r.stringify()
    }
}

/// `simulate-battle`: this core for the formats it has, the engine's for the rest.
pub fn run_simulate_battle(opts: StreamOptions, mut input: impl Read, mut output: impl Write) -> Result<(), String> {
    let mut pending: Vec<u8> = Vec::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut first = true;
    let mut s = BattleStream::new(opts.clone());
    loop {
        let n = match input.read(&mut buf) {
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.to_string()),
        };
        if first {
            pending.extend_from_slice(&buf[..n]);
            if n > 0 && !pending.contains(&b'\n') {
                continue;
            }
            first = false;
            let line = String::from_utf8_lossy(&pending).lines().next().unwrap_or("").to_string();
            let ours = line.strip_prefix(">start ").and_then(|j| Json::parse(j).ok()).is_some_and(|j| Dex::gen_of(j.str_of("formatid")).is_some());
            if !ours {
                return ps_stream::run_simulate_battle(opts, Cursor::new(pending).chain(input), output);
            }
        } else if !s.is_closed() {
            pending.extend_from_slice(&buf[..n]);
        }
        if n == 0 {
            return Ok(());
        }
        let Some(i) = pending.iter().rposition(|&b| b == b'\n') else { continue };
        let chunk: Vec<u8> = pending.drain(..=i).collect();
        let res = s.write(&String::from_utf8_lossy(&chunk[..chunk.len() - 1]));
        for m in s.drain() {
            output.write_all(text_frame(&m).as_bytes()).map_err(|e| e.to_string())?;
        }
        output.flush().map_err(|e| e.to_string())?;
        res?;
    }
}
