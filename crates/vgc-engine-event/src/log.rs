//! The battle log. A battle without one formats nothing.

use crate::battle::Battle;
use crate::val::*;

#[derive(Clone, Debug, Default)]
pub struct Log {
    pub lines: Vec<String>,
    /// `lastMoveLine`.
    pub last_move_line: Option<usize>,
    /// Pokemon names, by [`P`].
    pub names: Vec<String>,
    pub balls: Vec<String>,
    pub sides: [String; SIDES],
    pub rated: Option<String>,
    /// Committed choices, for the input log.
    pub input: Vec<String>,
    /// Hints given with `once`.
    pub hints: Vec<&'static str>,
    /// `|error|` and other lines for one side.
    pub side_lines: Vec<(u8, String)>,
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Battle {
    /// `${pokemon}`: `p1a: Name`, or `p1: Name` off the field.
    pub fn nm(&self, p: P) -> String {
        let Some(l) = self.log.as_ref() else { return String::new() };
        if p == NONE {
            return "null".into();
        }
        let k = self.p(p);
        let name = &l.names[if k.illusion != NONE { k.illusion } else { p } as usize];
        if k.is_active { format!("p{}{}: {name}", k.side + 1, (b'a' + k.position) as char) } else { format!("p{}: {name}", k.side + 1) }
    }
    /// `pokemon.name`.
    pub fn nick(&self, p: P) -> &str {
        self.log.as_ref().map_or("", |l| &l.names[p as usize])
    }
    /// `${side}`.
    pub fn side_nm(&self, s: u8) -> String {
        self.log.as_ref().map_or(String::new(), |l| format!("p{}: {}", s + 1, l.sides[s as usize]))
    }
    /// `getHealth`: (secret, shared).
    pub fn health(&self, p: P) -> (String, String) {
        let k = self.p(p);
        if k.hp == 0 {
            return ("0 fnt".into(), "0 fnt".into());
        }
        let (hp, max) = (k.hp as u32, k.maxhp as u32);
        let mut secret = format!("{hp}/{max}");
        let mut shared = if self.format.debug {
            secret.clone()
        } else if self.dex.champions {
            let pct = (100 * hp / max).max(1);
            let color = match pct {
                20 => if hp * 5 > max { "y" } else { "r" },
                50 => if hp * 2 > max { "g" } else { "y" },
                _ => "",
            };
            format!("{pct}/100{color}")
        } else if self.format.percentages || self.gen_ >= 7 {
            let mut pct = (100 * hp).div_ceil(max);
            if pct == 100 && hp < max {
                pct = 99;
            }
            format!("{pct}/100")
        } else {
            let px = (48 * hp / max).max(1);
            let color = match px {
                9 if self.gen_ >= 5 => if hp * 5 > max { "y" } else { "r" },
                24 if self.gen_ >= 5 => if hp * 2 > max { "g" } else { "y" },
                _ => "",
            };
            format!("{px}/48{color}")
        };
        if k.status != 0 {
            let s = format!(" {}", crate::ids::cn::NAMES[k.status as usize]);
            secret += &s;
            shared += &s;
        }
        (secret, shared)
    }
    /// `pokemon.details`: set at the last permanent forme change.
    pub fn details(&self, p: P) -> String {
        self.details_as(p, self.p(p).base_species, self.p(p).level)
    }
    /// `getUpdatedDetails(level)`: the forme it has now.
    pub fn updated_details(&self, p: P, level: u8) -> String {
        self.details_as(p, self.p(p).species, level)
    }
    fn details_as(&self, p: P, species: u16, level: u8) -> String {
        let k = self.p(p);
        let d = &self.dex.species[species as usize];
        let mut s = if matches!(d.eff.name, "Greninja-Bond" | "Rockruff-Dusk") { d.base_name } else { d.eff.name }.to_string();
        if level != 100 {
            s += &format!(", L{level}");
        }
        match k.gender {
            crate::dex::Gender::M => s += ", M",
            crate::dex::Gender::F => s += ", F",
            _ => {}
        }
        if k.shiny {
            s += ", shiny";
        }
        s
    }
    /// The details Team Preview shows: some formes stay hidden.
    pub fn preview_details(&self, p: P) -> String {
        let own = self.details(p);
        let d = if self.dex.champions { own } else { own.replace(", shiny", "") };
        let (name, rest) = d.split_at(d.find(',').unwrap_or(d.len()));
        let base = name.split('-').next().unwrap_or("");
        if self.dex.champions {
            // data/mods/champions/rulesets.ts teampreview
            return if matches!(base, "Xerneas" | "Zacian" | "Zamazenta") { format!("{base}-*{rest}") } else { d };
        }
        let hidden = matches!(base, "Greninja" | "Gourgeist" | "Pumpkaboo" | "Xerneas" | "Silvally" | "Urshifu" | "Dudunsparce")
            || (base == "Arceus" && self.gen_ <= 8)
            || (base == "Genesect" && self.gen_ <= 7)
            || (matches!(base, "Zacian" | "Zamazenta") && !name.ends_with("-Crowned"));
        if hidden && !(name == "Greninja-Ash" && self.gen_ <= 7) { format!("{base}-*{rest}") } else { d }
    }
    /// `addSplit`. An empty `shared` is Showdown's missing one.
    pub fn split(&mut self, side: u8, secret: String, shared: String) {
        if let Some(l) = self.log.as_mut() {
            l.lines.push(format!("|split|p{}", side + 1));
            l.lines.push(secret);
            l.lines.push(shared);
        }
    }
    /// `add(head, pokemon, pokemon.getHealth, ...tail)`.
    pub fn add_hp(&mut self, head: &str, p: P, tail: &str) {
        if self.log.is_some() {
            let (a, b) = self.health(p);
            let n = self.nm(p);
            self.split(self.p(p).side, format!("{head}|{n}|{a}{tail}"), format!("{head}|{n}|{b}{tail}"));
        }
    }
    /// `add('switch' | 'drag', pokemon, pokemon.getFullDetails, ...tail)`.
    pub fn add_switch(&mut self, head: &str, p: P, tail: &str) {
        if self.log.is_some() {
            let (a, b) = self.health(p);
            let ill = self.p(p).illusion;
            // Without the Illusion Level Mod the disguise has the holder's level.
            let level = self.p(if self.format.illusion_level && ill != NONE { ill } else { p }).level;
            let (n, d) = (self.nm(p), if ill != NONE { self.updated_details(ill, level) } else { self.details(p) });
            self.split(self.p(p).side, format!("{head}|{n}|{d}|{a}{tail}"), format!("{head}|{n}|{d}|{b}{tail}"));
        }
    }
    /// `hint(text, once, side)`.
    pub fn hint(&mut self, text: &'static str, once: bool, side: u8) {
        let Some(l) = self.log.as_mut() else { return };
        if l.hints.contains(&text) {
            return;
        }
        if side == NONE {
            l.lines.push(format!("|-hint|{text}"));
        } else {
            self.split(side, format!("|-hint|{text}"), String::new());
        }
        if once {
            if let Some(l) = self.log.as_mut() {
                l.hints.push(text);
            }
        }
    }
    /// `addMove`.
    pub fn add_move(&mut self, line: String) {
        if let Some(l) = self.log.as_mut() {
            l.last_move_line = Some(l.lines.len());
            l.lines.push(line);
        }
    }
    /// `attrLastMove`.
    pub fn attr_last_move(&mut self, attr: &str) {
        let Some(l) = self.log.as_mut() else { return };
        let Some(i) = l.last_move_line else { return };
        if attr == "[still]" {
            if l.lines[i].starts_with("|-anim|") {
                l.lines.remove(i);
                l.last_move_line = None;
                return;
            }
            let mut parts: Vec<&str> = l.lines[i].split('|').collect();
            if parts.len() <= 4 {
                parts.push("");
            }
            parts[4] = "";
            l.lines[i] = parts.join("|");
        }
        l.lines[i].push('|');
        l.lines[i].push_str(attr);
    }
    /// `retargetLastMove`.
    pub fn retarget_last_move(&mut self, p: P) {
        if self.log.is_none() {
            return;
        }
        let n = self.nm(p);
        let Some(l) = self.log.as_mut() else { return };
        let Some(i) = l.last_move_line else { return };
        let mut parts: Vec<&str> = l.lines[i].split('|').collect();
        if parts.len() > 4 {
            parts[4] = &n;
        }
        l.lines[i] = parts.join("|");
    }
}
