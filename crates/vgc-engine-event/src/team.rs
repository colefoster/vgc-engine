//! Building a battle from two teams (`new Pokemon`, sim/pokemon.ts).

use crate::battle::Battle;
use crate::dex::{Dex, FormatData, Gender};
use crate::ids::{ab, it, mv, sp};
use crate::log::Log;
use crate::prng::Prng;
use crate::state::*;
use crate::val::*;
use vgc_engine_core::ps_json::Json;
use vgc_engine_core::ps_teams::{display_name, to_id};

fn find(names: &[&str], id: &str, what: &str) -> Result<u16, String> {
    names.iter().position(|n| *n == id).map(|i| i as u16).ok_or_else(|| format!("Unidentified {what}: {id}"))
}

/// A battle ready to `start()`. Without player names it keeps no log.
pub fn battle(dex: &'static Dex, format: &'static FormatData, seed: &str, teams: [&[Json]; 2], names: Option<[&str; 2]>) -> Result<Battle, String> {
    let mut b = Battle {
        dex,
        format,
        gen_: dex.gen_,
        per_half: if format.doubles { 2 } else { 1 },
        field: Field { weather_state: EffectState { target: NONE, source: NONE, ..Default::default() }, terrain_state: EffectState { target: NONE, source: NONE, ..Default::default() }, ..Default::default() },
        sides: [Side { order: [NONE; PARTY], active: [NONE; 2], fainted_this_turn: NONE, fainted_last_turn: NONE, ..Default::default() }; SIDES],
        pokes: [Pokemon { vols: NONE, illusion: NONE, hurt_this_turn: -1, ..Default::default() }; MONS],
        vols: [Vols::default(); VOL_SETS],
        vols_used: 0,
        queue: Queue::new(),
        faint_queue: [FaintData { target: NONE, source: NONE, fx: Fx::NONE, event_done: false }; MONS],
        n_faint: 0,
        moves: [ActiveMove::blank(); ACTIVE_MOVES],
        next_move: 0,
        prng: Prng::from_seed(seed)?,
        req: Req::None,
        turn: 0,
        switch_requests: 0,
        mid_turn: false,
        started: false,
        ended: false,
        winner: NONE,
        effect: Fx::NONE,
        state: StRef::default(),
        event: Event::NONE,
        depth: 0,
        active_move: NOMV,
        active_pokemon: NONE,
        active_target: NONE,
        last_move: 0,
        last_move_base: 0,
        last_move_z: false,
        last_successful_move: 0,
        effect_order: 0,
        serial: 0,
        speed_order: [0xFF; 4],
        secs: Secs::default(),
        scratch: EffectState { target: NONE, source: NONE, ..Default::default() },
        mask: 0,
        poke_mask: [0; 4],
        poke_other: [0; 4],
        reach: [0; 4],
        mask_dirty: 0xFF,
        field_mask: (0, 0),
        side_on: [0; 2],
        poke_on: [0; 4],
        new_requests: false,
        stop: "",
        held: 0,
        move_no: std::array::from_fn(|i| i as u8),
        quick_claw_roll: false,
        last_damage: 0,
        queued: None,
        power: crate::formes::Power::None,
        log: names.map(|n| {
            Box::new(Log { names: vec![String::new(); MONS], balls: vec![String::new(); MONS], sides: n.map(str::to_string), ..Default::default() })
        }),
    };
    // Showdown initialises the field before the teams join: rules with handlers become pseudo-weathers.
    for &r in &format.rules {
        if !dex.rules[r as usize].h.is_empty() {
            let mut st = b.init_state(crate::battle::RULE0 + r, NONE);
            st.effect_order = 0;
            b.put_pseudo(st);
        }
    }
    if format.no_dynamax {
        b.sides.iter_mut().for_each(|s| s.dynamax_used = true);
    }
    for (s, team) in teams.into_iter().enumerate() {
        if team.len() > PARTY {
            return Err(format!("a team of {} Pokemon: this core holds {PARTY}", team.len()));
        }
        for (i, set) in team.iter().enumerate() {
            let p = (s * PARTY + i) as P;
            mon(&mut b, p, set)?;
            b.sides[s].order[i] = p;
            b.sides[s].n_pokemon += 1;
            b.sides[s].pokemon_left += 1;
        }
    }
    Ok(b)
}

fn mon(b: &mut Battle, p: P, set: &Json) -> Result<(), String> {
    let name = |k: &str| to_id(set.str_of(k));
    let key = if set.str_of("species").is_empty() { name("name") } else { name("species") };
    let species = find(&sp::NAMES, &key, "species")?;
    let d = &b.dex.species[species as usize];
    if !d.eff.exists {
        return Err(format!("{key} does not exist in gen {}", b.gen_));
    }
    let gender = match set.str_of("gender") {
        "M" => Gender::M,
        "F" => Gender::F,
        "N" => Gender::None,
        _ => match d.gender {
            Some(g) => g,
            None => [Gender::M, Gender::F][b.prng.random(2) as usize],
        },
    };
    let table = |k: &str, unset: f64, max: f64| -> [u8; 6] {
        ["hp", "atk", "def", "spa", "spd", "spe"].map(|s| set.get(k).and_then(|e| e.get(s)).and_then(Json::as_f64).unwrap_or(unset).clamp(0.0, max) as u8)
    };
    let nature = crate::pokemon::NATURES.iter().position(|n| *n == name("nature")).unwrap_or(12) as u8;
    let ability = find(&ab::NAMES, &name("ability"), "ability")?;
    let item = find(&it::NAMES, &name("item"), "item")?;
    let gen_ = b.gen_;
    let b_no_ray = b.format.no_mega_rayquaza;
    let pp_of: Vec<u8> = (0..b.dex.moves.len() as u16).map(|m| b.full_pp(m)).collect();
    let pps = |id: u16| pp_of[id as usize];
    let dex = b.dex;
    let k = &mut b.pokes[p as usize];
    k.side = p / PARTY as u8;
    k.position = p % PARTY as u8;
    k.level = set.get("level").and_then(Json::as_f64).unwrap_or(100.0).clamp(1.0, 255.0) as u8;
    k.gender = gender;
    k.shiny = set.get("shiny").is_some_and(Json::truthy);
    k.nature = nature;
    k.evs = table("evs", 0.0, 255.0);
    k.ivs = table("ivs", 31.0, 31.0).map(|x| if gen_ <= 2 { x & 30 } else { x });
    k.base_hp = crate::pokemon::hidden_power(gen_, &k.ivs);
    if let t @ 1.. = ty::id(set.str_of("hpType")) {
        k.base_hp.0 = t;
    }
    k.happiness = set.get("happiness").and_then(Json::as_f64).unwrap_or(255.0).clamp(0.0, 255.0) as u8;
    k.species = species;
    k.base_species = species;
    k.ability = ability;
    k.base_ability = ability;
    k.item = item;
    k.known_type = true;
    k.set_species = species;
    k.set_ability = ability;
    k.set_item = item;
    k.gigantamax = set.get("gigantamax").is_some_and(Json::truthy);
    k.gmax = d.gmax;
    k.dynamax_level = set.get("dynamaxLevel").and_then(Json::as_f64).unwrap_or(10.0).clamp(0.0, 10.0) as u8;
    if let Some(Json::Arr(l)) = set.get("moves") {
        for m in l.iter().filter_map(Json::as_str).take(4) {
            let mut id = to_id(m);
            if let Some(t) = id.strip_prefix("hiddenpower") {
                // `hiddenpowerfire70`: the type, unless the set names one.
                let t = ty::NAMES.iter().position(|n| !n.is_empty() && t.trim_end_matches(|c: char| c.is_ascii_digit()) == n.to_lowercase());
                if let Some(t) = t.filter(|_| set.str_of("hpType").is_empty()) {
                    k.base_hp.0 = t as u8;
                }
                id = "hiddenpower".into();
            }
            let id = find(&mv::NAMES, &id, "move")?;
            let (pp, tg) = (pps(id), Some(dex.moves[id as usize].tg));
            k.base_slots[k.n_base_slots as usize] = MoveSlot { id, pp, maxpp: pp, tg, ..Default::default() };
            k.n_base_slots += 1;
        }
    }
    let mega = b.can_mega_evo(p);
    let ultra = b.can_ultra_burst(p);
    let k = b.pm(p);
    k.can_mega = if b_no_ray && species == sp::RAYQUAZA { 0 } else { mega };
    k.can_ultra = ultra;
    let st = b.init_state(ability, p);
    b.pm(p).ability_state = st;
    let st = b.init_state(item, p);
    b.pm(p).item_state = st;
    let st = b.init_state(0, NONE);
    b.pm(p).status_state = st;
    b.clear_volatile(p, true);
    if let Some(l) = b.log.as_mut() {
        l.names[p as usize] = display_name(set);
        let ball = to_id(set.str_of("pokeball"));
        l.balls[p as usize] = if ball.is_empty() { "pokeball".into() } else { ball };
    }
    Ok(())
}
