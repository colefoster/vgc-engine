//! One stream over the two battle cores. The `>start` line's format picks the core, by the rule `vgc sim` uses
//! (`Dex::gen_of`): `vgc-engine-event` plays gens 1 to 8 and Champions National Dex, `vgc-engine-core` the rest.
//!
//! What the event core's stream would ignore is refused here (`protocol="compact"`, options in `>start`) or done here
//! (`timestamp`, a random seed when `>start` has none).

use std::borrow::Cow;
use std::collections::hash_map::RandomState;
use std::collections::VecDeque;
use std::hash::{BuildHasher, Hasher};
use vgc_engine_core::ps_json::Json;
use vgc_engine_core::ps_stream::{BattleStream, StreamOptions};
use vgc_engine_core::ProtocolMode;
use vgc_engine_event::dex::Dex;
use vgc_engine_event::stream::BattleStream as EventStream;

/// `>start` options that change a battle on Showdown (sim/battle.ts BattleOptions) and that the event core doesn't read.
const REFUSED: [&str; 7] = ["rated", "debug", "forceRandomChance", "strictChoices", "deserialized", "p3", "p4"];

enum Core {
    Main(Box<BattleStream>),
    Event(Box<EventStream>),
}

pub struct AnyStream {
    opts: StreamOptions,
    core: Core,
    /// Messages taken from `core` and not read yet: all of the event core's, and what a core that was swapped out left.
    pending: VecDeque<String>,
}

/// The chunk with a random seed in its `>start` line, if that has none.
fn with_seed(chunk: &str) -> Cow<'_, str> {
    let Some(message) = chunk.split('\n').find_map(|l| l.strip_prefix(">start ")) else { return chunk.into() };
    match Json::parse(message) {
        Ok(mut start) if !start.get("seed").is_some_and(Json::truthy) => {
            let half = |_| RandomState::new().build_hasher().finish();
            start.set("seed", Json::Str(format!("sodium,{:016x}{:016x}", half(0), half(1))));
            chunk.replacen(message, &start.stringify(), 1).into()
        }
        _ => chunk.into(),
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
            Core::Event(s) => {
                let result = s.write(&with_seed(chunk));
                self.take_event_messages();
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
                Core::Event(s) => s.is_closed(),
            }
    }

    pub fn input_log(&mut self) -> Vec<String> {
        match &mut self.core {
            Core::Main(s) => s.input_log().to_vec(),
            // The event stream has no getter. `>requestlog` puts the lines last in its queue.
            Core::Event(s) => {
                let asked = s.write(">requestlog");
                let mut messages = s.drain();
                let answer = messages.pop().filter(|_| asked.is_ok()).unwrap_or_default();
                self.queue(messages);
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
            Core::Event(s) => (true, s.battle().is_some()),
        };
        if !event && !on_event {
            return Ok(());
        }
        if playing {
            return Err(format!("this stream already has a battle; make a new BattleStream for {id}"));
        }
        if event {
            if Dex::format(id).is_none() {
                let rules = if id.contains("@@@") { " (gens 1 to 8 take custom rules only in the combinations the engine was built with)" } else { "" };
                return Err(format!("Unidentified format: {id}{rules}"));
            }
            if self.opts.mode != ProtocolMode::Ps {
                return Err(format!("{id} is played with protocol=\"ps\" only"));
            }
            if let Some(k) = REFUSED.iter().find(|k| start.get(k).is_some_and(Json::truthy)) {
                return Err(format!("`{k}` in >start is not supported for {id}"));
            }
        }
        self.pending = self.drain().into();
        self.core = if event {
            Core::Event(Box::new(EventStream::new(self.opts.clone())))
        } else {
            Core::Main(Box::new(BattleStream::new(self.opts.clone())))
        };
        Ok(())
    }

    fn take_event_messages(&mut self) {
        if let Core::Event(s) = &mut self.core {
            let messages = s.drain();
            self.queue(messages);
        }
    }

    /// Queue the event core's messages, with `timestamp` in their `|t:|` lines.
    fn queue(&mut self, messages: Vec<String>) {
        let Some(t) = self.opts.timestamp else {
            self.pending.extend(messages);
            return;
        };
        let stamp = |l: &str| if l.starts_with("|t:|") { format!("|t:|{t}") } else { l.to_string() };
        self.pending.extend(messages.iter().map(|m| m.split('\n').map(stamp).collect::<Vec<_>>().join("\n")));
    }
}
