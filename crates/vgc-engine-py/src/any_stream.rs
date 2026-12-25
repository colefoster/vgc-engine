//! One stream over the two battle cores. The `>start` line's format picks the core, by the rule `vgc sim` uses
//! (`Dex::gen_of`): `vgc-engine-event` plays gens 1 to 8 and Champions National Dex, `vgc-engine-core` the rest.
//!
//! What the event core's stream would ignore is refused here (`protocol="compact"`, options in `>start`, moves of
//! another generation) or done here (`timestamp`, a random seed when `>start` has none, packed teams in the input log).

use std::collections::hash_map::RandomState;
use std::collections::VecDeque;
use std::hash::{BuildHasher, Hash, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};
use vgc_engine_core::ps_json::Json;
use vgc_engine_core::ps_stream::{BattleStream, StreamOptions};
use vgc_engine_core::{ps_teams, ProtocolMode};
use vgc_engine_event::dex::{Dex, FormatData};
use vgc_engine_event::ids::{ab, it, mv, sp};
use vgc_engine_event::stream::BattleStream as EventStream;

/// `>start` options that change a battle on Showdown (sim/battle.ts BattleOptions) and that the event core doesn't read.
const REFUSED: [&str; 7] = ["rated", "debug", "forceRandomChance", "strictChoices", "deserialized", "p3", "p4"];

enum Core {
    Main(Box<BattleStream>),
    Event(Box<Event>),
}

pub struct AnyStream {
    opts: StreamOptions,
    core: Core,
    /// Messages taken from `core` and not read yet: all of the event core's, and what a core that was swapped out left.
    pending: VecDeque<String>,
}

/// `PRNG.generateSeed()`. The clock and the process id keep forked workers apart: they share `RandomState`'s keys.
fn random_seed() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let half = |k: u8| {
        let mut h = RandomState::new().build_hasher();
        (k, now, std::process::id()).hash(&mut h);
        h.finish()
    };
    format!("sodium,{:016x}{:016x}", half(0), half(1))
}

/// The ability field of each set in a packed team: `name|species|item|ability|...`, 11 bars, then `]`.
fn packed_abilities(mut team: &str) -> Vec<&str> {
    let mut out = Vec::new();
    loop {
        let fields: Vec<&str> = team.splitn(12, '|').collect();
        let [_, _, _, ability, .., last] = fields[..] else { return out };
        out.push(ability);
        let Some((_, next)) = last.split_once(']') else { return out };
        team = next;
    }
}

/// The event core's stream and what it was started with.
struct Event {
    stream: EventStream,
    dex: &'static Dex,
    format: &'static FormatData,
    /// `>player` lines as the core logs them, and as Showdown does: with a team given as a list packed.
    packed: Vec<(String, String)>,
}

impl Event {
    /// The chunk as the event core should get it. Refuses what it would drop without a word or panic on.
    fn prepare(&mut self, chunk: &str) -> Result<String, String> {
        if chunk.split('\n').filter(|l| l.starts_with(">start ")).count() > 1 {
            return Err("one >start in a write, please: each makes a new battle".into());
        }
        let lines: Result<Vec<String>, String> = chunk.split('\n').map(|l| self.prepare_line(l)).collect();
        Ok(lines?.join("\n"))
    }

    fn prepare_line(&mut self, line: &str) -> Result<String, String> {
        if let Some(message) = line.strip_prefix(">start ") {
            let Ok(mut start) = Json::parse(message) else { return Ok(line.into()) };
            match start.get("seed").filter(|s| s.truthy()) {
                None => start.set("seed", Json::Str(random_seed())),
                Some(Json::Str(_)) => {}
                Some(Json::Arr(a)) if !a.is_empty() => {}
                Some(s) => return Err(format!("not a Showdown seed: {}", s.stringify())),
            }
            for id in ["p1", "p2"] {
                if let Some(player) = start.get(id).filter(|p| p.truthy()) {
                    self.check_player(id, player)?;
                }
            }
            return Ok(format!(">start {}", start.stringify()));
        }
        if let Some((slot, text)) = line.strip_prefix(">player ").and_then(|m| m.split_once(' ')) {
            if let Ok(player) = Json::parse(text) {
                self.check_player(slot, &player)?;
            }
        }
        // The core would end the battle in a tie; Showdown does nothing.
        if line.strip_prefix(">forcelose").is_some_and(|m| !matches!(m, " p1" | " p2")) {
            return Err(format!("{line}: who loses? p1 or p2"));
        }
        Ok(line.into())
    }

    fn check_player(&mut self, slot: &str, player: &Json) -> Result<(), String> {
        let mut sets = match player.get("team") {
            Some(Json::Str(t)) => {
                let mut sets = ps_teams::unpack(t).unwrap_or_default();
                // Unpacking fills a blank ability with today's, which nobody asked for.
                let packed = match Json::parse(t) {
                    Ok(Json::Arr(a)) => ps_teams::pack(&a),
                    _ => t.clone(),
                };
                for (set, written) in sets.iter_mut().zip(packed_abilities(&packed)) {
                    if matches!(written, "" | "0") {
                        set.set("ability", Json::Str(String::new()));
                    }
                }
                sets
            }
            Some(Json::Arr(a)) => a.clone(),
            _ => return Ok(()),
        };
        if sets.is_empty() {
            return Ok(()); // the core's own error
        }
        for set in &mut sets {
            ps_teams::normalize_set(set)?;
            self.check_set(set)?;
        }
        if self.format.doubles && sets.len() < 2 {
            return Err(format!("{}: a doubles team needs two Pokemon", self.format.id));
        }
        if let Some(Json::Arr(_)) = player.get("team") {
            let line = |p: &Json| format!(">player {slot} {}", p.stringify());
            let mut logged = player.clone();
            logged.set("team", Json::Str(ps_teams::pack(&sets)));
            self.packed.push((line(player), line(&logged)));
        }
        Ok(())
    }

    /// The core has one list of names for all generations, and leaves a move, ability or item of another one empty.
    /// Gens 1 and 2 may name abilities, as teams made with today's tools do: the core plays them without any.
    fn check_set(&self, set: &Json) -> Result<(), String> {
        let key = if set.str_of("species").is_empty() { "name" } else { "species" };
        let missing = |kind: &str, name: &str| Err(format!("{}: {} has the {kind} {name}, which {} does not have", self.format.id, set.str_of("name"), self.format.id));
        let known = |names: &[&str], id: &str, exists: &dyn Fn(usize) -> bool| names.iter().position(|n| *n == id).is_none_or(exists);
        if !known(&sp::NAMES, &ps_teams::to_id(set.str_of(key)), &|i| self.dex.species[i].eff.exists) {
            return Err(format!("{} does not have {}", self.format.id, set.str_of(key)));
        }
        let ability = ps_teams::to_id(set.str_of("ability"));
        if self.format.gen_ > 2 && !matches!(ability.as_str(), "" | "noability") && !known(&ab::NAMES, &ability, &|i| self.dex.abilities[i].exists) {
            return missing("ability", set.str_of("ability"));
        }
        let item = ps_teams::to_id(set.str_of("item"));
        if !item.is_empty() && !known(&it::NAMES, &item, &|i| self.dex.items[i].eff.exists) {
            return missing("item", set.str_of("item"));
        }
        let Some(Json::Arr(moves)) = set.get("moves") else { return Ok(()) };
        if moves.len() > 4 {
            return Err(format!("{}: {} has more than four moves", self.format.id, set.str_of("name")));
        }
        for name in moves.iter().filter_map(Json::as_str) {
            let id = ps_teams::to_id(name);
            let id = if id.starts_with("hiddenpower") { "hiddenpower" } else { &id };
            if !known(&mv::NAMES, id, &|i| self.dex.moves[i].hit.eff.exists) {
                return missing("move", name);
            }
        }
        Ok(())
    }

    /// The core's new messages as Showdown writes them, with `timestamp` in their `|t:|` lines.
    fn drain(&mut self, timestamp: Option<u64>) -> Vec<String> {
        let mut messages = self.stream.drain();
        for m in &mut messages {
            if m.starts_with("requesteddata\n") || m.starts_with("end\n") {
                let quoted = |l: &str| Json::Str(l.into()).stringify();
                let end = m.starts_with("end\n");
                for (logged, packed) in &self.packed {
                    *m = if end { m.replace(&quoted(logged), &quoted(packed)) } else { m.replace(logged, packed) };
                }
            } else if let Some(t) = timestamp {
                let stamp = |l: &str| if l.starts_with("|t:|") { format!("|t:|{t}") } else { l.to_string() };
                *m = m.split('\n').map(stamp).collect::<Vec<_>>().join("\n");
            }
        }
        messages
    }
}

impl AnyStream {
    pub fn new(opts: StreamOptions) -> Self {
        Self { core: Core::Main(Box::new(BattleStream::new(opts.clone()))), opts, pending: VecDeque::new() }
    }

    pub fn write(&mut self, chunk: &str) -> Result<(), String> {
        if let Some(message) = chunk.split('\n').find_map(|l| l.strip_prefix(">start ")) {
            self.pick_core(message)?;
        }
        match &mut self.core {
            Core::Main(s) => s.write(chunk),
            Core::Event(e) => {
                let chunk = e.prepare(chunk)?;
                let result = e.stream.write(&chunk);
                self.pending.extend(e.drain(self.opts.timestamp));
                result
            }
        }
    }

    pub fn read(&mut self) -> Option<String> {
        self.pending.pop_front().or_else(|| match &mut self.core {
            Core::Main(s) => s.read(),
            Core::Event(_) => None,
        })
    }

    pub fn drain(&mut self) -> Vec<String> {
        std::iter::from_fn(|| self.read()).collect()
    }

    pub fn is_closed(&self) -> bool {
        self.pending.is_empty()
            && match &self.core {
                Core::Main(s) => s.is_closed(),
                Core::Event(e) => e.stream.is_closed(),
            }
    }

    pub fn input_log(&mut self) -> Vec<String> {
        match &mut self.core {
            Core::Main(s) => s.input_log().to_vec(),
            // The event stream has no getter. Its queue is empty between writes, so the answer to `>requestlog` comes
            // first. Lines can follow it, if the last write raised before it sent them.
            Core::Event(e) => {
                let asked = e.stream.write(">requestlog");
                debug_assert!(asked.is_ok());
                let mut messages = e.drain(self.opts.timestamp).into_iter();
                let answer = messages.next().unwrap_or_default();
                self.pending.extend(messages);
                let lines = answer.strip_prefix("requesteddata\n").unwrap_or_default();
                lines.split('\n').filter(|l| !l.is_empty()).map(String::from).collect()
            }
        }
    }

    fn pick_core(&mut self, message: &str) -> Result<(), String> {
        // Not JSON: the core in place says so.
        let Ok(start) = Json::parse(message) else { return Ok(()) };
        let id = start.str_of("formatid");
        let event = Dex::gen_of(id).is_some();
        let (on_event, playing) = match &self.core {
            Core::Main(s) => (false, s.session().is_some()),
            Core::Event(e) => (true, e.stream.battle().is_some()),
        };
        if !event && !on_event {
            return Ok(());
        }
        if playing {
            return Err(format!("this stream already has a battle; make a new BattleStream for {id}"));
        }
        let core = if event {
            let Some((dex, format)) = Dex::format(id) else {
                let rules = if id.contains("@@@") { " (gens 1 to 8 take custom rules only in the combinations the engine was built with)" } else { "" };
                return Err(format!("Unidentified format: {id}{rules}"));
            };
            if self.opts.mode != ProtocolMode::Ps {
                return Err(format!("{id} is played with protocol=\"ps\" only"));
            }
            if let Some(k) = REFUSED.iter().find(|k| start.get(k).is_some_and(Json::truthy)) {
                return Err(format!("`{k}` in >start is not supported for {id}"));
            }
            Core::Event(Box::new(Event { stream: EventStream::new(self.opts.clone()), dex, format, packed: Vec::new() }))
        } else {
            Core::Main(Box::new(BattleStream::new(self.opts.clone())))
        };
        self.pending = self.drain().into();
        self.core = core;
        Ok(())
    }
}
