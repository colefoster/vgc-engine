//! Formats with custom rules, `gen9ou@@@!Species Clause,+Uber`: Showdown's rule table
//! (`DexFormats.getRuleTable`, sim/dex-formats.ts:863-1059) as far as a battle needs it.
//!
//! `ps_rules.json` (tools/protocol/ps-rules.js) has every rule: what it includes, the line it writes at the start
//! and what else it does in a battle. A custom rule that would change play in a way the engine doesn't model is
//! refused; bans only concern the team validator, which a battle never runs.

use crate::ps_formats::PsFormat;
use crate::ps_teams::to_id;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Rules that change play and that the engine follows, present or not.
const FOLLOWED: &[&str] =
    &["cancelmod", "endlessbattleclause", "hppercentagemod", "obtainableabilities", "openteamsheets", "sleepclausemod", "speciesrevealclause", "teampreview"];

/// Abilities whose ban changes the `maybeTrapped` a request shows (sim/battle.ts:1787).
const TRAPPERS: &[&str] = &["arenatrap", "magnetpull", "shadowtag"];

fn data() -> &'static serde_json::Value {
    static D: OnceLock<serde_json::Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("ps_rules.json")).expect("ps_rules.json"))
}

fn rule_data(mod_id: &str, id: &str) -> Option<&'static serde_json::Value> {
    let rules = &data()["rules"];
    // A format may build on another one.
    rules[mod_id].get(id).or_else(|| rules["gen9"].get(id)).or_else(|| data()["formats"].get(id))
}

/// A rule table: rule ids with their values, in Showdown's order.
#[derive(Debug, Clone, Default, PartialEq)]
struct RuleTable(Vec<(String, Option<String>)>);

impl RuleTable {
    fn get(&self, id: &str) -> Option<&Option<String>> {
        self.0.iter().find(|(k, _)| k == id).map(|(_, v)| v)
    }

    fn has(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    /// JS `Map.set`: a known key keeps its place.
    fn set(&mut self, id: &str, value: Option<String>) {
        match self.0.iter_mut().find(|(k, _)| k == id) {
            Some(e) => e.1 = value,
            None => self.0.push((id.to_string(), value)),
        }
    }
}

/// `repeals`: rule id -> depth, negative once a rule was held back by it.
type Repeals = HashMap<String, i32>;

fn strings(v: &serde_json::Value) -> Vec<&str> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default()
}

/// One rule as `validateRule` reads it: its prefix (`!`, `!!`, `^`, `^!`), id and value.
struct Spec<'a> {
    prefix: &'a str,
    id: String,
    value: Option<String>,
}

fn spec(rule: &str) -> Spec<'_> {
    let prefix = ["^!", "^", "!!", "!"].into_iter().find(|p| rule.starts_with(p)).unwrap_or("");
    let (name, value) = match rule.split_once('=') {
        Some((n, v)) => (n, Some(v.trim().to_string())),
        None => (rule, None),
    };
    Spec { prefix, id: to_id(name), value }
}

fn is_ban(rule: &str) -> bool {
    rule.starts_with(['+', '-', '*'])
}

fn rule_table(mod_id: &str, ruleset: &[&str], depth: i32, repeals: &mut Repeals) -> Result<RuleTable, String> {
    let mut table = RuleTable::default();
    let specs: Vec<Spec> = ruleset.iter().filter(|r| !is_ban(r)).map(|r| spec(r)).collect();
    for s in &specs {
        if rule_data(mod_id, &s.id).is_none() {
            return Err(format!("Unrecognized rule \"{}\"", s.id));
        }
        if matches!(s.prefix, "!" | "^!") {
            repeals.insert(s.id.clone(), depth);
        }
    }
    for s in &specs {
        if matches!(s.prefix, "!" | "^!") {
            match repeals.get(&s.id) {
                None => return Err(format!("Multiple \"!{}\" rules", s.id)),
                Some(&d) if d == depth && s.prefix == "!" => {
                    return Err(format!("Rule \"!{0}\" did nothing because \"{0}\" is not in effect", s.id));
                }
                Some(&d) if d == -depth => {
                    repeals.remove(&s.id);
                }
                _ => {}
            }
            continue;
        }
        if let Some(d) = repeals.get_mut(&s.id) {
            *d = -d.abs();
            continue;
        }
        let rule = rule_data(mod_id, &s.id).expect("checked");
        let replace = s.prefix == "!!";
        let quiet = s.prefix == "^";
        let old = table.get(&s.id).cloned();
        if let Some(kind) = rule["value"].as_str() {
            let value = s.value.as_ref().ok_or_else(|| format!("Rule \"{}\" should have a value", s.id))?;
            let auto = value == "Auto" && matches!(s.id.as_str(), "pickedteamsize" | "evlimit");
            if !auto && kind != "text" {
                let n: Option<i64> = value.parse().ok().filter(|n: &i64| n.to_string() == *value);
                if n.is_none_or(|n| kind == "positive-integer" && n <= 0) {
                    return Err(format!("In rule \"{}\", \"{value}\" must be a {kind}", s.id));
                }
            }
            let excluded = rule["excludes"].as_str().filter(|x| table.has(x));
            match old.flatten() {
                Some(o) if o == *value && !quiet => return Err(format!("Rule \"{}={value}\" is redundant", s.id)),
                Some(o) if o != *value && !replace => return Err(format!("Rule \"{}={value}\" conflicts with \"{}={o}\"", s.id, s.id)),
                None if replace && excluded.is_none() => return Err(format!("Rule \"{}={value}\" is not replacing anything", s.id)),
                None if replace => table.0.retain(|(k, _)| Some(k.as_str()) != excluded),
                None if excluded.is_some() => return Err(format!("Format can't have both \"{}\" and \"{}\"", s.id, excluded.unwrap_or(""))),
                _ => {}
            }
        } else {
            if s.value.is_some() || replace {
                return Err(format!("Rule \"{}\" takes no value and no \"!!\"", s.id));
            }
            if old.is_some() && !quiet {
                return Err(format!("Rule \"{}\" already exists", s.id));
            }
        }
        table.set(&s.id, s.value.clone());
        let sub = rule_table(mod_id, &strings(&rule["ruleset"]), depth + 1, repeals)?;
        for (id, value) in sub.0 {
            if repeals.contains_key(&id) {
                continue;
            }
            if let (Some(Some(o)), Some(v)) = (table.get(&id), &value) {
                if o != v {
                    return Err(format!("Rule \"{id}={v}\" conflicts with \"{id}={o}\""));
                }
            }
            table.set(&id, value);
        }
    }
    Ok(table)
}

/// The `|rule|` lines of a table, without the `|rule|`.
fn lines(mod_id: &str, table: &RuleTable) -> Vec<String> {
    let mut out = Vec::new();
    for (id, value) in &table.0 {
        let line = rule_data(mod_id, id).and_then(|r| r["line"].as_str()).unwrap_or("");
        for l in line.lines() {
            let l = l.replace("{value}", value.as_deref().unwrap_or(""));
            out.push(l.strip_prefix("|rule|").unwrap_or(&l).to_string());
        }
    }
    out
}

/// A ban or unban: only the team validator reads it, but for the few a battle asks about.
fn check_ban(rule: &str) -> Result<(), String> {
    let refuse = || Err(format!("vgc-engine does not support the custom rule \"{rule}\""));
    let sign = &rule[..1];
    // `validateNumericRule` and complex bans (`A + B > 1`): the validator's alone.
    let body = &rule[1..];
    if body.contains(['>', '<', '=']) {
        return Ok(());
    }
    for part in body.split('+').filter(|p| !p.trim().is_empty()) {
        let id = to_id(part.rsplit(':').next().unwrap_or(part));
        // `+Past` and `+Future` bring Mega Evolution and Z-Moves back (sim/battle-actions.ts:1932).
        if (sign == "+" && matches!(id.as_str(), "past" | "future" | "hackmons")) || TRAPPERS.contains(&id.as_str()) {
            return refuse();
        }
        let tag = strings(&data()["tags"]).contains(&id.as_str())
            || matches!(id.as_str(), "unreleased" | "noitem" | "allpokemon" | "allitems" | "allmoves" | "allabilities" | "allnatures");
        let species = id.strip_suffix("base").unwrap_or(&id);
        if !tag && !crate::ps_teams::is_dex_name(&id) && !crate::ps_teams::is_dex_name(species) {
            return Err(format!("Nothing matches \"{part}\""));
        }
    }
    Ok(())
}

/// `base` with the comma-separated `custom` rules.
fn build(base: &'static PsFormat, custom: &str) -> Result<PsFormat, String> {
    let refuse = |id: &str| format!("vgc-engine does not support the custom rule \"{id}\" in {}", base.id);
    let f = data()["formats"].get(base.id).ok_or_else(|| format!("vgc-engine takes no custom rules on {}", base.id))?;
    if f["begin"].as_bool() == Some(true) {
        return Err(format!("vgc-engine takes no custom rules on {}", base.id));
    }
    let own = strings(&f["ruleset"]);
    let rules: Vec<&str> = custom.split(',').collect();
    let before = rule_table(base.mod_id, &own, 1, &mut Repeals::new())?;
    for r in rules.iter().filter(|r| is_ban(r)) {
        check_ban(r)?;
    }
    let mut all = own;
    all.extend(&rules);
    let table = rule_table(base.mod_id, &all, 1, &mut Repeals::new())?;
    let changed = table.0.iter().filter(|(id, v)| before.get(id) != Some(v)).chain(before.0.iter().filter(|(id, _)| !table.has(id)));
    for (id, value) in changed {
        let plays = rule_data(base.mod_id, id).is_some_and(|r| !r["play"].is_null());
        // The engine's sides hold six Pokemon of four moves.
        let too_big = |max: i64| value.as_ref().and_then(|v| v.parse::<i64>().ok()).is_some_and(|n| n > max);
        let big = (id == "maxteamsize" && too_big(6)) || (id == "maxmovecount" && too_big(4));
        if big || (plays && !FOLLOWED.contains(&id.as_str())) {
            return Err(refuse(id));
        }
    }
    let picked = match table.get("pickedteamsize").cloned().flatten().as_deref() {
        // `resolveNumbers` (sim/dex-formats.ts:314).
        Some("Auto") => if base.doubles { 4 } else { 3 },
        Some(n) => n.parse().map_err(|_| refuse("pickedteamsize"))?,
        None => 0,
    };
    // sim/dex-formats.ts getRuleTable's gameTypeMinTeamSize.
    if picked == 1 && base.doubles {
        return Err("Chosen team size 1 must be at least 2 for a doubles game.".to_string());
    }
    if picked > 0 && !table.has("teampreview") {
        // runPickTeam's private preview (sim/battle.ts:2025).
        return Err(refuse("!teampreview"));
    }
    let leak = |s: &str| -> &'static str { Box::leak(s.to_string().into_boxed_str()) };
    let n = rules.len();
    let raw = format!(
        "<div class=\"infobox\"><details class=\"readmore\"{}><summary><strong>{n} custom rule{}:</strong></summary> {}</details></div>",
        if n <= 5 { " open" } else { "" },
        if n == 1 { "" } else { "s" },
        rules.join(", "),
    );
    Ok(PsFormat {
        id: leak(&format!("{}@@@{custom}", base.id)),
        rules: Box::leak(lines(base.mod_id, &table).iter().map(|l| leak(l)).collect::<Vec<_>>().into_boxed_slice()),
        team_preview: table.has("teampreview"),
        picked_team_size: picked,
        open_team_sheets: table.has("openteamsheets"),
        support_cancel: table.has("cancelmod"),
        endless_battle_clause: table.has("endlessbattleclause"),
        sleep_clause_mod: table.has("sleepclausemod"),
        obtainable_abilities: table.has("obtainableabilities"),
        custom_rules: Some(leak(&raw)),
        ..base.clone()
    })
}

/// The format `name@@@rules` names. Each one asked for is kept for the life of the process.
pub fn lookup(name: &str) -> Result<&'static PsFormat, String> {
    static KNOWN: OnceLock<Mutex<HashMap<String, &'static PsFormat>>> = OnceLock::new();
    let (format, custom) = name.split_once("@@@").unwrap_or((name, ""));
    let base = crate::ps_formats::lookup(format)
        .ok_or_else(|| format!("Unidentified format: {format} (vgc-engine knows gen 9 and Champions formats)"))?;
    if custom.is_empty() {
        return Ok(base);
    }
    let mut known = KNOWN.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if let Some(f) = known.get(name) {
        return Ok(f);
    }
    let built: &'static PsFormat = Box::leak(Box::new(build(base, custom)?));
    known.insert(name.to_string(), built);
    known.insert(built.id.to_string(), built);
    Ok(built)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table worked out from the rulesets writes the lines Showdown wrote for every format in ps_formats.json.
    #[test]
    fn rule_lines_match_showdowns() {
        let mut checked = 0;
        for id in crate::ps_formats::ids() {
            let f = crate::ps_formats::lookup(id).unwrap();
            let Some(own) = data()["formats"].get(id) else { continue };
            // Its own onBegin, or a rule whose line the dump could not take.
            if own["begin"].as_bool() == Some(true) {
                continue;
            }
            let table = rule_table(f.mod_id, &strings(&own["ruleset"]), 1, &mut Repeals::new()).unwrap();
            if ["dynamaxclause", "megarayquazaclause", "natdexmod", "teratypepreview"].iter().any(|r| table.has(r)) || f.rules.iter().any(|r| r.starts_with("Mega Rayquaza")) {
                continue;
            }
            assert_eq!(lines(f.mod_id, &table), f.rules, "{id}");
            assert_eq!(table.has("cancelmod"), f.support_cancel, "{id}");
            checked += 1;
        }
        assert!(checked > 80, "{checked}");
    }

    #[test]
    fn repeals_drop_rules_and_their_lines() {
        let id = "gen9doublesubers@@@!Species Clause,!Nickname Clause,!OHKO Clause,!Evasion Moves Clause";
        let f = lookup(id).unwrap();
        assert_eq!(f.name, "[Gen 9] Doubles Ubers");
        assert_eq!(f.rules, &["HP Percentage Mod: HP is shown in percentages", "Endless Battle Clause: Forcing endless battles is banned"]);
        assert!(f.custom_rules.unwrap().contains("<strong>4 custom rules:</strong></summary> !Species Clause, !Nickname Clause"));
        assert!(std::ptr::eq(f, lookup(id).unwrap()));
        // A nested rule set, a value and a new rule.
        let f = lookup("gen9ou@@@!Sleep Moves Clause,Picked Team Size = 3,Item Clause = 2").unwrap();
        assert_eq!(f.picked_team_size, 3);
        assert_eq!(f.rules.last(), Some(&"Item Clause: Limit 2 of each item"));
    }

    #[test]
    fn refuses_what_it_cannot_follow() {
        for rules in ["Inverse Mod", "Sleep Clause Mod", "Terastal Clause", "+Past", "Max Team Size = 24", "-Arena Trap", "!Species Clause,!Species Clause", "!Item Clause", "Nonsense", "-Nonsense"] {
            assert!(lookup(&format!("gen9ubers@@@{rules}")).is_err(), "{rules}");
        }
        assert!(lookup("gen9ubers@@@-Koraidon,+Moody").is_ok());
    }
}
