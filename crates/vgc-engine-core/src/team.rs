//! Team loader. Accepts a JSON document and produces a Vec<Pokemon>.
//!
//! Schema (one entry per slot, max 6):
//! ```json
//! {
//!   "species": "garchomp",
//!   "level": 50,
//!   "ability": "roughskin",
//!   "item": "lifeorb",
//!   "nature": "adamant",
//!   "moves": ["earthquake","dragonclaw","protect","ironhead"],
//!   "evs": {"hp":4,"atk":252,"def":0,"spa":0,"spd":0,"spe":252},
//!   "ivs": {"hp":31,"atk":31,"def":31,"spa":31,"spd":31,"spe":31}
//! }
//! ```
//!
//! Unknown / empty optional fields default to competitive sane values
//! (level 50, max IVs, zero EVs, Serious nature, ability/item = none).

use serde::Deserialize;

use crate::pokemon::{
    compute_stats, nature_by_slug, Nature, Pokemon, StatSpread,
};

use vgc_engine_data as data;

#[derive(Debug)]
pub enum TeamLoadError {
    Parse(String),
    UnknownSpecies(String),
    UnknownMove(String),
    UnknownAbility(String),
    UnknownItem(String),
    UnknownNature(String),
    UnknownTeraType(String),
    Empty,
    TooMany(usize),
}

impl std::fmt::Display for TeamLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TeamLoadError::Parse(s) => write!(f, "team json parse error: {s}"),
            TeamLoadError::UnknownSpecies(s) => write!(f, "unknown species: {s}"),
            TeamLoadError::UnknownMove(s) => write!(f, "unknown move: {s}"),
            TeamLoadError::UnknownAbility(s) => write!(f, "unknown ability: {s}"),
            TeamLoadError::UnknownItem(s) => write!(f, "unknown item: {s}"),
            TeamLoadError::UnknownNature(s) => write!(f, "unknown nature: {s}"),
            TeamLoadError::UnknownTeraType(s) => write!(f, "unknown Tera type: {s}"),
            TeamLoadError::Empty => write!(f, "team is empty"),
            TeamLoadError::TooMany(n) => write!(f, "team has {n} members (max 6)"),
        }
    }
}

impl std::error::Error for TeamLoadError {}

#[derive(Debug, Deserialize)]
pub struct TeamMember {
    pub species: String,
    #[serde(default = "default_level")]
    pub level: u8,
    #[serde(default)]
    pub ability: Option<String>,
    #[serde(default)]
    pub item: Option<String>,
    #[serde(default = "default_nature")]
    pub nature: String,
    #[serde(default)]
    pub moves: Vec<String>,
    #[serde(default = "default_ivs")]
    pub ivs: StatSpread,
    #[serde(default)]
    pub evs: StatSpread,
    /// Tera type as a PS type slug ("fire", "water", "stellar", ...).
    /// Optional — when omitted, defaults to the species' first type
    /// (gen-9 set-build convention). Resolved to a type code 0..=17
    /// (Stellar deferred to its own PR). Case-insensitive.
    #[serde(default)]
    pub teratype: Option<String>,
    /// Explicitly-set gender as a PS token: `"M"`, `"F"`, or `"N"`
    /// (case-insensitive; also accepts `"male"`/`"female"`/`"genderless"`).
    /// Populated by the Showdown-export parser from the `(M)` / `(F)`
    /// tag after the species. When `None`, gender falls back to the
    /// species' fixed gender or a roll (PS precedence). PS
    /// `sim/pokemon.ts:340`.
    #[serde(default)]
    pub gender: Option<String>,
    /// PS `set.happiness` (0-255; 255 when absent): Return and Frustration's
    /// power (sim/pokemon.ts:363).
    #[serde(default = "default_happiness")]
    pub happiness: u8,
}

fn default_level() -> u8 { 50 }
fn default_happiness() -> u8 { 255 }
fn default_nature() -> String { "serious".to_string() }
fn default_ivs() -> StatSpread { StatSpread::MAX_IV }

pub fn slugify(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn lookup_species(name: &str) -> Result<u16, TeamLoadError> {
    let mut slug = slugify(name);
    // toID drops a precomposed é, and aliases bring Flabébé back (data/aliases.ts).
    if let Some(forme) = slug.strip_prefix("flabb").filter(|f| matches!(*f, "" | "orange" | "yellow" | "blue" | "white")) {
        slug = format!("flabebe{forme}");
    }
    data::SPECIES
        .iter()
        .position(|s| s.slug == slug)
        .map(|i| i as u16)
        // A PS cosmetic forme is its base species (data::cosmetic_base).
        .or_else(|| data::cosmetic_base(&slug))
        .ok_or_else(|| TeamLoadError::UnknownSpecies(name.to_string()))
}

fn lookup_move(name: &str) -> Result<u16, TeamLoadError> {
    let slug = slugify(name);
    data::MOVES
        .iter()
        .position(|m| m.slug == slug)
        .map(|i| i as u16)
        .ok_or_else(|| TeamLoadError::UnknownMove(name.to_string()))
}

fn lookup_ability(name: &str) -> Result<u16, TeamLoadError> {
    let slug = slugify(name);
    data::ABILITIES
        .iter()
        .position(|a| a.slug == slug)
        .map(|i| i as u16)
        .ok_or_else(|| TeamLoadError::UnknownAbility(name.to_string()))
}

fn lookup_item(name: &str) -> Result<u16, TeamLoadError> {
    let slug = slugify(name);
    data::ITEMS
        .iter()
        .position(|i| i.slug == slug)
        .map(|i| i as u16)
        .ok_or_else(|| TeamLoadError::UnknownItem(name.to_string()))
}

fn lookup_nature(name: &str) -> Result<&'static Nature, TeamLoadError> {
    let slug = slugify(name);
    nature_by_slug(&slug).ok_or_else(|| TeamLoadError::UnknownNature(name.to_string()))
}

/// Parse an explicit gender token (`M`/`F`/`N` or the long forms).
/// `None` for unrecognized input — the caller falls back to species
/// gender. PS precedence treats only `M`/`F`/`N` as overrides
/// (`sim/pokemon.ts:339`).
fn parse_gender_token(s: &str) -> Option<data::Gender> {
    match s.trim().to_ascii_lowercase().as_str() {
        "m" | "male" => Some(data::Gender::Male),
        "f" | "female" => Some(data::Gender::Female),
        "n" | "genderless" | "none" => Some(data::Gender::Genderless),
        _ => None,
    }
}

/// Max PP for a move id with the standard +3 PP-Ups (PP Max) applied —
/// the PP a competitively-built mon actually has.
///
/// PS `sim/pokemon.ts:351-373` always builds move slots with `ppUps = 3`
/// (the `set.pp`/`set.ppup` fields are NOT consulted by the simulator; it
/// hard-codes 3 PP-ups for every move that can take them). `sim/battle.ts:
/// 2387 calculatePP`: `noPPBoosts` moves keep their base PP, everything else
/// gets `pp * (5 + 3) / 5 = pp * 8 / 5`. All boostable base PPs are multiples
/// of 5, so the integer division is exact (max result 64, fits u8).
///
/// `noPPBoosts` moves in gen 9 (data/moves.ts): Revival Blessing, Sketch,
/// Struggle. Trump Card is additionally forced to 0 PP-ups by pokemon.ts:361.
/// Bulbapedia: <https://bulbapedia.bulbagarden.net/wiki/PP_Up>.
pub fn boosted_max_pp(move_id: u16) -> u8 {
    if move_id == u16::MAX {
        return 0;
    }
    let mv = &data::MOVES[move_id as usize];
    if matches!(mv.slug, "revivalblessing" | "sketch" | "struggle" | "trumpcard") {
        return mv.pp;
    }
    // pp * 8 / 5 — exact for every multiple-of-5 base PP. Compute in u16 to
    // avoid the intermediate `pp * 8` overflowing u8 (40 * 8 = 320).
    ((mv.pp as u16 * 8) / 5) as u8
}

/// Max PP in a Champions battle. PS `data/mods/champions/scripts.ts`
/// `calculatePP`: `(pp / 5 + 1) * 4` on the Champions base PP (already capped
/// at 20 by the mod's `init`), or the base PP for `noPPBoosts` moves.
pub fn champions_max_pp(move_id: u16) -> u8 {
    if move_id == u16::MAX {
        return 0;
    }
    let mv = &data::MOVES_CHAMPIONS[move_id as usize];
    if matches!(mv.slug, "revivalblessing" | "sketch" | "struggle") {
        return mv.pp;
    }
    (mv.pp / 5 + 1) * 4
}

/// Build a single Pokémon for a format: `champions` (the format's Champions
/// rule, `format_rules::champions_for_format_arg`) sets the Champions PP;
/// otherwise this is [`build_member`].
pub fn build_member_in(m: &TeamMember, champions: bool) -> Result<Pokemon, TeamLoadError> {
    let mut mon = build_member(m)?;
    // Champions statModify ignores the level (data/mods/champions/scripts.ts).
    if champions && mon.level != 50 {
        mon.stats_at_50 = true;
        mon.stats = compute_stats(mon.species(), 50, &mon.ivs, &mon.evs, crate::pokemon::nature_by_id(mon.nature_id));
        mon.current_hp = mon.stats.hp;
    }
    if champions {
        for slot in 0..4 {
            if mon.moves[slot] != u16::MAX {
                let max = champions_max_pp(mon.moves[slot]);
                mon.max_pp_override[slot] = max;
                mon.pp[slot] = max;
            }
        }
    }
    Ok(mon)
}

/// Build a single Pokémon from a team-member spec, with standard gen 9 PP.
pub fn build_member(m: &TeamMember) -> Result<Pokemon, TeamLoadError> {
    let species_id = lookup_species(&m.species)?;
    let species = &data::SPECIES[species_id as usize];
    let nature = lookup_nature(&m.nature)?;
    // `nature.slug` is guaranteed to be in NATURES (it came from there).
    let nature_id = crate::pokemon::nature_id_by_slug(nature.slug)
        .expect("nature from NATURES has a table id");
    let stats = compute_stats(species, m.level, &m.ivs, &m.evs, nature);

    let mut moves = [u16::MAX; 4];
    let mut pp = [0u8; 4];
    for (i, mv) in m.moves.iter().take(4).enumerate() {
        let id = lookup_move(mv)?;
        moves[i] = id;
        // Competitive sets are PP-maxed (PS sim always builds with +3 PP-Ups);
        // current PP starts at the boosted max. See `boosted_max_pp`.
        pp[i] = boosted_max_pp(id);
    }

    // Tera type: PS type names → typechart index (0..=17). Stellar is
    // gen-9 special (effective only on first hit per type) and isn't
    // in our 18-type chart — represented as 255 for now and consumers
    // gate on the sentinel until the Stellar PR lands.
    let tera_type = match m.teratype.as_deref() {
        None | Some("") => species.types[0],
        Some(s) => {
            let lower = s.to_ascii_lowercase();
            if lower == "stellar" {
                255
            } else {
                data::TYPE_NAMES
                    .iter()
                    .position(|n| n.eq_ignore_ascii_case(&lower))
                    .map(|i| i as u8)
                    .ok_or_else(|| TeamLoadError::UnknownTeraType(s.to_string()))?
            }
        }
    };

    let ability_id = m
        .ability
        .as_deref()
        .map(lookup_ability)
        .transpose()?
        .unwrap_or(u16::MAX);
    let item_id = m
        .item
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(lookup_item)
        .transpose()?
        .unwrap_or(u16::MAX);

    // Gender precedence (PS `sim/pokemon.ts:340`):
    //   explicit set gender → species fixed gender → ratio'd (rolled).
    // A `Random` species inherits `Random` here; the battle constructor
    // resolves it to Male/Female at `>player` time. An explicit gender on
    // a ratio'd species locks it (no roll).
    let gender = m
        .gender
        .as_deref()
        .and_then(parse_gender_token)
        .unwrap_or(species.gender);

    let mut mon = Pokemon::with_identity(
        species_id,
        m.level,
        gender,
        moves,
        pp,
        ability_id,
        item_id,
        stats,
        stats.hp,
        m.ivs,
        m.evs,
        nature_id,
        tera_type,
    );
    mon.happiness = m.happiness;
    Ok(mon)
}

/// Convenience: parse a team JSON document (array of TeamMember) into a
/// ready-to-use Vec<Pokemon>.
pub struct TeamBuilder;

impl TeamBuilder {
    /// Apply a move-PP data overlay before Battle::new (never in step()).
    pub fn apply_pp_overlay(team: &mut [Pokemon], pp: &std::collections::HashMap<String, u8>) -> Result<(), TeamLoadError> {
        for (slug, value) in pp {
            lookup_move(slug)?;
            if *value == 0 { return Err(TeamLoadError::Parse("PP maximum must be positive".into())); }
        }
        for mon in team {
            for slot in 0..4 {
                if mon.moves[slot] == u16::MAX { continue; }
                if let Some(max) = pp.get(data::MOVES[mon.moves[slot] as usize].slug) {
                    mon.max_pp_override[slot] = *max;
                    mon.pp[slot] = *max;
                }
            }
        }
        Ok(())
    }

    pub fn from_json(s: &str) -> Result<Vec<Pokemon>, TeamLoadError> {
        Self::from_json_in(s, false)
    }

    /// [`from_json`](Self::from_json) for a format: `champions` builds with
    /// Champions PP (see [`build_member_in`]).
    pub fn from_json_in(s: &str, champions: bool) -> Result<Vec<Pokemon>, TeamLoadError> {
        let specs: Vec<TeamMember> =
            serde_json::from_str(s).map_err(|e| TeamLoadError::Parse(e.to_string()))?;
        Self::finalize(specs, champions)
    }

    /// Parse a Showdown export blob (`Mon @ Item` / `Ability:` / `EVs:` /
    /// `<Nature> Nature` / `- Move` ...) — the same format Pokepaste hands out.
    pub fn from_showdown_text(s: &str) -> Result<Vec<Pokemon>, TeamLoadError> {
        Self::from_showdown_text_in(s, false)
    }

    /// [`from_showdown_text`](Self::from_showdown_text) for a format.
    pub fn from_showdown_text_in(s: &str, champions: bool) -> Result<Vec<Pokemon>, TeamLoadError> {
        let specs = crate::team_export::parse_showdown_export(s)?;
        Self::finalize(specs, champions)
    }

    fn finalize(specs: Vec<TeamMember>, champions: bool) -> Result<Vec<Pokemon>, TeamLoadError> {
        if specs.is_empty() {
            return Err(TeamLoadError::Empty);
        }
        if specs.len() > 6 {
            return Err(TeamLoadError::TooMany(specs.len()));
        }
        specs.iter().map(|m| build_member_in(m, champions)).collect()
    }
}

#[cfg(test)]
mod gender_tests {
    use super::*;
    use crate::battle::{Battle, BattleConfig};
    use crate::format::Format;
    use crate::rng::Rng;

    fn member(species: &str, gender: Option<&str>) -> TeamMember {
        TeamMember {
            species: species.into(),
            level: 50,
            ability: None,
            item: None,
            nature: "serious".into(),
            moves: vec!["tackle".into()],
            ivs: StatSpread::MAX_IV,
            evs: StatSpread::default(),
            teratype: None,
            gender: gender.map(|g| g.to_string()),
            happiness: 255,
        }
    }

    #[test]
    fn boosted_max_pp_applies_three_pp_ups() {
        let id = |slug: &str| data::MOVES.iter().position(|m| m.slug == slug).unwrap() as u16;
        // pp * 8 / 5 for boostable moves (exact for multiples of 5).
        assert_eq!(boosted_max_pp(id("closecombat")), 8, "base 5 → 8");
        assert_eq!(boosted_max_pp(id("earthquake")), 16, "base 10 → 16");
        assert_eq!(boosted_max_pp(id("bravebird")), 24, "base 15 → 24");
        assert_eq!(boosted_max_pp(id("protect")), 16, "base 10 → 16");
        assert_eq!(boosted_max_pp(id("scratch")), 56, "base 35 → 56");
        // noPPBoosts moves keep their base PP.
        assert_eq!(boosted_max_pp(id("struggle")), data::MOVES[id("struggle") as usize].pp,
                   "Struggle takes no PP boost");
        assert_eq!(boosted_max_pp(id("sketch")), data::MOVES[id("sketch") as usize].pp,
                   "Sketch takes no PP boost");
    }

    #[test]
    fn build_member_starts_with_pp_maxed_moves() {
        // Competitive sets are PP-maxed; the engine builds current PP at the
        // boosted max (PS sim always uses +3 PP-Ups). Earthquake base 10 → 16.
        let mut m = member("Garchomp", None);
        m.moves = vec!["earthquake".into(), "closecombat".into(), "protect".into()];
        let mon = build_member(&m).unwrap();
        assert_eq!(mon.pp[0], 16, "Earthquake PP-maxed to 16");
        assert_eq!(mon.pp[1], 8, "Close Combat PP-maxed to 8");
        assert_eq!(mon.pp[2], 16, "Protect PP-maxed to 16");
    }

    #[test]
    fn champions_team_pp_follows_the_champions_table() {
        // PS data/mods/champions/scripts.ts: init() caps base PP at 20, the mod
        // sets Protect's base PP to 5 (moves.ts protect), and calculatePP is
        // `(pp / 5 + 1) * 4`, or the base PP for noPPBoosts moves.
        let mut m = member("Garchomp", None);
        m.moves = vec!["earthquake".into(), "closecombat".into(), "protect".into(), "scratch".into()];
        let mon = build_member_in(&m, true).unwrap();
        assert_eq!(mon.pp, [12, 8, 8, 20], "EQ 10→12, CC 5→8, Protect 5→8, Scratch 35→20→20");
        assert_eq!((0..4).map(|i| mon.max_pp(i)).collect::<Vec<_>>(), vec![12, 8, 8, 20]);
        let mut rb = member("Pawmot", None);
        rb.moves = vec!["revivalblessing".into()];
        assert_eq!(build_member_in(&rb, true).unwrap().pp[0], 1, "noPPBoosts keeps base PP");
    }

    #[test]
    fn standard_team_pp_keeps_three_pp_ups() {
        let mut m = member("Garchomp", None);
        m.moves = vec!["earthquake".into(), "protect".into(), "scratch".into()];
        let mon = build_member_in(&m, false).unwrap();
        assert_eq!(&mon.pp[..3], &[16, 16, 56]);
        assert_eq!(mon.max_pp(1), 16);
    }

    #[test]
    fn build_member_gender_precedence() {
        // Genderless species → Genderless (PS species.gender = "N").
        assert_eq!(
            build_member(&member("Magnemite", None)).unwrap().gender,
            data::Gender::Genderless
        );
        // Always-male / always-female species.
        assert_eq!(build_member(&member("Tauros", None)).unwrap().gender, data::Gender::Male);
        assert_eq!(
            build_member(&member("Nidoqueen", None)).unwrap().gender,
            data::Gender::Female
        );
        // Ratio'd species, gender unspecified → Random (rolled later at
        // battle construction, NOT in build_member which has no RNG).
        assert_eq!(build_member(&member("Garchomp", None)).unwrap().gender, data::Gender::Random);
        // Explicit set gender overrides everything, including a ratio'd
        // species — no roll happens for it.
        assert_eq!(build_member(&member("Garchomp", Some("F"))).unwrap().gender, data::Gender::Female);
        assert_eq!(build_member(&member("Garchomp", Some("M"))).unwrap().gender, data::Gender::Male);
    }

    #[test]
    fn showdown_export_gender_tag_is_parsed() {
        // PS export gender tag `(F)` after the species locks the gender.
        let team = TeamBuilder::from_showdown_text(
            "Garchomp (F) @ Life Orb\nAbility: Rough Skin\n- Earthquake\n",
        )
        .unwrap();
        assert_eq!(team[0].gender, data::Gender::Female);
    }

    #[test]
    fn gender_rolled_at_construction_psgen5_matches_ps() {
        // PsGen5 mirrors PS's LCG: on seed [1,2,3,4] a `gen9customgame`
        // battle rolls the first ratio'd mon (p1 slot 0) male and the
        // second (p2 slot 0) female — verified against the PS sim. Fixed
        // and genderless mons in between consume NO draw, so a genderless
        // mon ahead of a ratio'd one on the same side does not shift the
        // ratio'd mon's roll.
        let p1 = TeamBuilder::from_json(
            r#"[{"species":"magnemite","moves":["tackle"]},
                {"species":"garchomp","moves":["tackle"]}]"#,
        )
        .unwrap();
        let p2 = TeamBuilder::from_json(r#"[{"species":"amoonguss","moves":["tackle"]}]"#).unwrap();
        let cfg = BattleConfig { format: Format::Singles, seed: 0 };
        let battle = Battle::with_rng(cfg, Rng::ps_gen5([1, 2, 3, 4]), p1, p2);

        // Magnemite: genderless, no draw.
        assert_eq!(battle.p1.team[0].gender, data::Gender::Genderless);
        // Garchomp consumes the FIRST gender draw (random(2)=0 → male).
        assert_eq!(battle.p1.team[1].gender, data::Gender::Male);
        // Amoonguss (p2) consumes the SECOND gender draw (random(2)=1 → female).
        assert_eq!(battle.p2.team[0].gender, data::Gender::Female);
    }

    #[test]
    fn ratio_gender_defaults_male_without_psgen5() {
        // Splitmix battles draw no gender at construction (to keep
        // seed-pinned tests stable); ratio'd mons default to male.
        let p1 = TeamBuilder::from_json(r#"[{"species":"garchomp","moves":["tackle"]}]"#).unwrap();
        let p2 = TeamBuilder::from_json(r#"[{"species":"amoonguss","moves":["tackle"]}]"#).unwrap();
        let cfg = BattleConfig { format: Format::Singles, seed: 42 };
        let battle = Battle::new(cfg, p1, p2);
        assert_eq!(battle.p1.team[0].gender, data::Gender::Male);
        assert_eq!(battle.p2.team[0].gender, data::Gender::Male);
    }
}

#[cfg(test)]
mod cosmetic_forme_tests {
    //! PS cosmetic formes with no Pokedex entry of their own resolve to their
    //! base species with its data copied unchanged (sim/dex-species.ts
    //! 452-481: `...species` spread, `isCosmeticForme: true`). Florges
    //! (data/pokedex.ts:12619) and Furfrou (:12684) list theirs in
    //! `cosmeticFormes`. Bulbapedia:
    //! <https://bulbapedia.bulbagarden.net/wiki/Florges_(Pok%C3%A9mon)#Forms>,
    //! <https://bulbapedia.bulbagarden.net/wiki/Furfrou_(Pok%C3%A9mon)#Forms>.
    use super::*;

    const FLORGES: [&str; 4] = ["Florges-Blue", "Florges-Orange", "Florges-White", "Florges-Yellow"];
    const FURFROU: [&str; 9] = [
        "Furfrou-Dandy", "Furfrou-Debutante", "Furfrou-Diamond", "Furfrou-Heart", "Furfrou-Kabuki",
        "Furfrou-La Reine", "Furfrou-Matron", "Furfrou-Pharaoh", "Furfrou-Star",
    ];

    fn one(species: &str, ability: &str, mv: &str) -> Result<Vec<Pokemon>, TeamLoadError> {
        TeamBuilder::from_json(&format!(r#"[{{"species":"{species}","ability":"{ability}","moves":["{mv}"]}}]"#))
    }

    #[test]
    fn cosmetic_formes_load_as_their_base_species() {
        for (base, ability, mv, formes) in
            [("Florges", "flowerveil", "moonblast", &FLORGES[..]), ("Furfrou", "furcoat", "bodyslam", &FURFROU[..])]
        {
            let b = &one(base, ability, mv).expect(base)[0];
            for forme in formes {
                let m = &one(forme, ability, mv).unwrap_or_else(|e| panic!("{forme}: {e}"))[0];
                assert_eq!(m.species_id, b.species_id, "{forme} is {base}");
                assert_eq!(m.stats, b.stats, "{forme} stats");
                assert_eq!(m.effective_types(), b.effective_types(), "{forme} types");
                assert_eq!(m.ability_id, b.ability_id, "{forme} ability");
            }
        }
        // Showdown export shape the PS driver writes: nickname, then species.
        let t = TeamBuilder::from_showdown_text("Florges (Florges-Yellow) @ Leftovers\nAbility: Flower Veil\n- Moonblast\n")
            .expect("export with a cosmetic forme");
        assert_eq!(t[0].species_id, one("Florges", "flowerveil", "moonblast").unwrap()[0].species_id);
    }

    #[test]
    fn functional_formes_stay_distinct() {
        for (forme, base, ability, mv) in [
            ("Rotom-Wash", "Rotom", "levitate", "thunderbolt"),
            ("Ogerpon-Wellspring", "Ogerpon", "waterabsorb", "ivycudgel"),
            ("Tauros-Paldea-Aqua", "Tauros", "intimidate", "wavecrash"),
        ] {
            let f = &one(forme, ability, mv).unwrap_or_else(|e| panic!("{forme}: {e}"))[0];
            let b = &one(base, ability, mv).expect(base)[0];
            assert_ne!(f.species_id, b.species_id, "{forme} keeps its own row");
            assert_eq!(data::SPECIES[f.species_id as usize].slug, slugify(forme));
        }
    }

    /// Every PS `cosmeticFormes` family with a kept base (data/pokedex.ts
    /// :4222-16777; the Pokestar families at :20846-21052 are `Pokestar` rows
    /// the table drops). Names as PS spells them, Flabébé decomposed
    /// (:12551). Split by the local dex dump: `rowless` formes have no entry
    /// of their own and fold into the base; `own` formes do have one, which
    /// wins unfolded (Burmy-Sandy is row 149, Burmy 148) with the base's stats
    /// (Minior's cores included; only functional Minior-Meteor differs).
    struct Family {
        base: &'static str,
        rowless: &'static [&'static str],
        own: &'static [&'static str],
    }
    const FAMILIES: &[Family] = &[
        Family { base: "Unown", rowless: &["Unown-B", "Unown-Z", "Unown-Exclamation", "Unown-Question"], own: &[] },
        Family { base: "Burmy", rowless: &[], own: &["Burmy-Sandy", "Burmy-Trash"] },
        Family { base: "Shellos", rowless: &[], own: &["Shellos-East"] },
        Family { base: "Gastrodon", rowless: &[], own: &["Gastrodon-East"] },
        Family { base: "Deerling", rowless: &[], own: &["Deerling-Summer", "Deerling-Autumn", "Deerling-Winter"] },
        Family { base: "Sawsbuck", rowless: &["Sawsbuck-Summer", "Sawsbuck-Autumn", "Sawsbuck-Winter"], own: &[] },
        Family {
            base: "Vivillon",
            rowless: &[],
            own: &["Vivillon-Archipelago", "Vivillon-High Plains", "Vivillon-Icy Snow", "Vivillon-Tundra"],
        },
        Family {
            base: "Flabe\u{301}be\u{301}",
            rowless: &["Flabe\u{301}be\u{301}-Blue", "Flabe\u{301}be\u{301}-Orange", "Flabe\u{301}be\u{301}-White", "Flabe\u{301}be\u{301}-Yellow"],
            own: &[],
        },
        Family { base: "Floette", rowless: &["Floette-Blue", "Floette-Orange", "Floette-White", "Floette-Yellow"], own: &[] },
        Family { base: "Florges", rowless: &FLORGES, own: &[] },
        Family { base: "Furfrou", rowless: &FURFROU, own: &[] },
        Family {
            base: "Minior",
            rowless: &[],
            own: &["Minior-Orange", "Minior-Yellow", "Minior-Green", "Minior-Blue", "Minior-Indigo", "Minior-Violet"],
        },
        Family {
            base: "Alcremie",
            rowless: &["Alcremie-Salted-Cream"],
            own: &["Alcremie-Ruby-Cream", "Alcremie-Caramel-Swirl", "Alcremie-Rainbow-Swirl"],
        },
    ];

    #[test]
    fn every_cosmetic_family_with_a_kept_base_resolves_to_it() {
        let id = |name: &str| lookup_species(name);
        for fam in FAMILIES {
            let b = id(fam.base).unwrap_or_else(|e| panic!("{}: {e}", fam.base));
            for forme in fam.rowless {
                assert_eq!(id(forme).unwrap_or_else(|e| panic!("{forme}: {e}")), b, "{forme} is {}", fam.base);
                assert_eq!(data::cosmetic_base(&slugify(forme)), Some(b), "{forme} table entry");
            }
            for forme in fam.own {
                let i = id(forme).unwrap_or_else(|e| panic!("{forme}: {e}"));
                assert_ne!(i, b, "{forme} keeps its own row");
                assert_eq!(data::SPECIES[i as usize].slug, slugify(forme), "{forme} keeps its own row");
                assert_eq!(data::cosmetic_base(&slugify(forme)), None, "{forme} not in the cosmetic table");
                assert_eq!(data::SPECIES[i as usize].base_stats, data::SPECIES[b as usize].base_stats, "{forme} stats");
            }
        }
        // Functional formes are never in the table.
        for f in ["rotomwash", "ogerponwellspring", "miniormeteor", "charizardmegax", "taurospaldeaaqua"] {
            assert_eq!(data::cosmetic_base(f), None, "{f}");
        }
    }

    #[test]
    fn unknown_formes_are_still_rejected() {
        for bad in ["Florges-Purple", "Furfrou-Spiky", "Rotom-Plasma", "Florgesyellowx", "Pokestar Giant-2"] {
            assert!(
                matches!(one(bad, "flowerveil", "moonblast"), Err(TeamLoadError::UnknownSpecies(_))),
                "{bad} must stay unknown"
            );
        }
    }
}

#[cfg(test)]
mod pp_overlay_tests {
    use super::*;
    #[test]
    fn overlay_survives_clone_and_leppa_respects_its_maximum() {
        let mut team = TeamBuilder::from_json(r#"[{"species":"rillaboom","item":"leppaberry","moves":["protect"]}]"#).unwrap();
        TeamBuilder::apply_pp_overlay(&mut team, &std::collections::HashMap::from([("protect".into(), 8)])).unwrap();
        assert_eq!(team[0].pp[0], 8);
        let foe = team.clone();
        let mut b = crate::Battle::new(crate::BattleConfig::default(), team, foe);
        b.p1.team[0].pp[0] = 0;
        crate::item::on_pp_depleted(&mut b, crate::SideRef::P1, 0);
        assert_eq!(b.p1.team[0].pp[0], 8);
        assert_eq!(b.p1.team[0].item_id, u16::MAX);
        assert_eq!(b.clone().p1.team[0].max_pp(0), 8);
    }
}
