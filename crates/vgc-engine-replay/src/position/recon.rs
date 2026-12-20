//! [`reconstruct`]: the log up to the stop -> a battle, a prefix and a report.

use super::build::{board_mon, field_elapsed, mon_report, request_mon, resolve_set, stats_for, SetPick};
use super::*;

fn format_from_tier(tier: &str) -> Option<String> {
    let id = slug(tier.trim());
    vgc_engine_core::ps_formats::lookup(&id).map(|f| f.id.to_string()).or_else(|| {
        [
            "gen9championsvgc2026regmc",
            "gen9championsvgc2026regmb",
            "gen9championsvgc2026regma",
            "gen9vgc2025regi",
            "gen9vgc2024regg",
            "gen9vgc2025regj",
            "gen9vgc2024regh",
            "gen9championsbssregmc",
        ]
        .into_iter()
        .find(|f| vgc_engine_core::ps_formats::lookup(f).is_some_and(|x| slug(x.name) == id))
        .map(str::to_string)
    })
}

/// Rebuild the battle at the stop. `lines` is the log (any [`InputKind`]).
pub fn reconstruct(lines: &[String], opts: &ReconOptions, prior: &Prior) -> Result<Reconstruction, ReconError> {
    let kind = opts.kind.unwrap_or_else(|| detect_kind(lines));
    if let (InputKind::PerSide(own), Some(v)) = (kind, opts.viewer) {
        if own != v {
            return Err(err("viewer", format!("a {} stream cannot be viewed as {}", side_key(own), side_key(v))));
        }
    }
    let cut = cut_index(lines, opts.turn, opts.stop)?;
    let head = &lines[..cut];
    let tier = head.iter().find_map(|l| l.strip_prefix("|tier|")).map(str::to_string);
    let fid = match &opts.format {
        Some(f) => f.to_ascii_lowercase(),
        None => tier.as_deref().and_then(format_from_tier).unwrap_or_else(|| "gen9championsvgc2026regmc".into()),
    };
    let fmt = vgc_engine_core::ps_formats::lookup(&fid).ok_or_else(|| err("format", format!("unknown format {fid}")))?;
    let prior = prior.for_format(&fid);
    let champions = fmt.champions();
    let n_active = if fmt.doubles { 2 } else { 1 };

    // Two slots a side at most: a third would be dropped without a word.
    if let Some(l) = head.iter().find(|l| matches!(l.strip_prefix("|gametype|"), Some(g) if g != "singles" && g != "doubles") || l.starts_with("|switch|p1c") || l.starts_with("|switch|p2c")) {
        return Err(err("unsupported: gametype", l.clone()));
    }

    // The lines the state is read from: the viewer's channel of a raw log
    // (the omniscient one without a viewer), else the input as is.
    let (view, exact_side) = channel_view(head, kind, opts.viewer);
    // Illusion: the stints the log shows as the disguise but the evidence
    // (up to the stop, or the whole log with lookahead) names the holder.
    let full_view = opts.lookahead.then(|| channel_view(lines, kind, opts.viewer));
    let decoded = super::illusion::decode(&view, full_view.as_ref().map(|f| f.0.as_slice()).unwrap_or(&view));
    let view = decoded.lines;
    let mut tr = Tracker::new(champions);
    tr.feed(&view, exact_side);
    tr.apply_illusion(&decoded.stints);
    let mut requests = opts.requests.clone();
    if let InputKind::PerSide(own) = kind {
        if requests[own as usize].is_none() {
            requests[own as usize] = embedded_request(lines, cut);
        }
    }
    let know = |s: usize| opts.viewer.is_none_or(|v| v as usize == s);
    // A request names the real actives: an Illusion the log has not
    // revealed yet is one.
    for side in 0..2 {
        let Some(r) = requests[side].as_ref().filter(|_| know(side)) else { continue };
        let list: Vec<Value> = r.pointer("/side/pokemon").and_then(Value::as_array).cloned().unwrap_or_default();
        for k in 0..n_active {
            let Some(rm) = list.get(k).filter(|x| x.get("active").and_then(Value::as_bool) == Some(true)) else { continue };
            let name = rm.get("ident").and_then(Value::as_str).and_then(|x| x.split_once(": ")).map(|x| x.1.to_string()).unwrap_or_default();
            let det = rm.get("details").and_then(Value::as_str).unwrap_or("").to_string();
            let Some(cur) = tr.slots[side][k] else { continue };
            let c = &tr.mons[side][cur];
            if c.name.as_deref() == Some(name.as_str()) && same_family(&c.preview, &parse_details(&det).0) {
                continue;
            }
            let real = tr.illusion_target(side, &name, &det, usize::MAX);
            tr.illusion_swap(side, k, real);
        }
    }
    let later = full_view.map(|(full_view, ex)| {
        let d2 = super::illusion::decode(&full_view, &full_view);
        let mut t2 = Tracker::new(champions);
        t2.feed(&d2.lines, ex);
        t2
    });

    // Mechanics the reconstruction does not carry, live at the stop.
    let mut unsupported: Vec<String> = tr.unsupported.clone();
    for side in 0..2 {
        for m in &tr.mons[side] {
            if m.active.is_some() && !m.fainted {
                unsupported.extend(m.unsupported.iter().cloned());
                // Locked into a move another one called (Copycat, Sleep
                // Talk): it is not in the mon's set, so the position could
                // only drop the lock.
                let own = |mv: &str| m.transformed.is_some() || m.moves.iter().any(|x| slug(x) == slug(mv));
                if m.charging.as_deref().is_some_and(|mv| !own(mv)) {
                    unsupported.push("volatile twoturnmove (called)".into());
                }
                // The last move is no stand-in for the move a lock names.
                for v in m.vols.iter().filter(|v| matches!(v.name.as_str(), "DISABLE" | "ENCORE")) {
                    let id = v.name.to_ascii_lowercase();
                    if v.arg.is_empty() {
                        unsupported.push(format!("volatile {id} (the log does not name the move)"));
                    } else if !own(&v.arg) {
                        unsupported.push(format!("volatile {id} (a move it is not known to have)"));
                    }
                }
                if m.called_rampage && m.status != "slp" {
                    unsupported.push("volatile lockedmove (called)".into());
                }
            }
        }
    }
    for fx in &tr.pseudo {
        if !matches!(fx.name.as_str(), "Trick Room" | "Gravity" | "Magic Room" | "Wonder Room") {
            unsupported.push(format!("field {}", fx.name));
        }
    }
    if let Some(w) = &tr.weather {
        if !matches!(w.name.as_str(), "SunnyDay" | "RainDance" | "Sandstorm" | "Snowscape" | "Snow") {
            unsupported.push(format!("weather {}", w.name));
        }
    }
    for side in 0..2 {
        if n_active == 2 && tr.slots[side][0].is_some() && tr.slots[side][0] == tr.slots[side][1] {
            unsupported.push("illusion (ambiguous)".into());
        }
    }
    if let Some(u) = unsupported.first() {
        return Err(err(&format!("unsupported: {u}"), unsupported.join(", ")));
    }

    let mut team_orders: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    let mut picks: [Vec<SetPick>; 2] = [Vec::new(), Vec::new()];
    let mut team_src = [Src::Exact; 2];
    let mut order_src = [Src::Exact; 2];
    let mut brought_src: [Vec<(Src, Option<f64>)>; 2] = [Vec::new(), Vec::new()];

    for side in 0..2 {
        let req = if know(side) { requests[side].as_ref() } else { None };
        let user_sets = if know(side) { opts.sets[side].as_ref() } else { None };
        let size = tr.teamsize[side].unwrap_or(if fmt.picked_team_size > 0 { fmt.picked_team_size as usize } else { 6 }).min(6);
        // Which mons were brought.
        let mut brought: Vec<usize> = Vec::new();
        let mut bsrc: Vec<(Src, Option<f64>)> = Vec::new();
        if let Some(r) = req {
            for rm in r.pointer("/side/pokemon").and_then(Value::as_array).into_iter().flatten() {
                let (sp, lvl, g) = parse_details(rm.get("details").and_then(Value::as_str).unwrap_or(""));
                let ident_name = rm.get("ident").and_then(Value::as_str).and_then(|x| x.split_once(": ")).map(|x| x.1.to_string());
                let is_named = |m: &Mon| m.name.is_some() && m.name == ident_name;
                let named = (0..tr.mons[side].len())
                    .find(|&i| !brought.contains(&i) && is_named(&tr.mons[side][i]) && [&tr.mons[side][i].species, &tr.mons[side][i].set_species, &tr.mons[side][i].preview].iter().any(|x| slug(x) == slug(&sp)))
                    .or_else(|| (0..tr.mons[side].len()).find(|&i| !brought.contains(&i) && is_named(&tr.mons[side][i]) && same_family(&tr.mons[side][i].preview, &sp)));
                let i = match named {
                    Some(i) => i,
                    None => match (0..tr.mons[side].len()).find(|&i| !brought.contains(&i) && tr.mons[side][i].name.is_none() && same_family(&tr.mons[side][i].preview, &sp)) {
                        Some(i) => i,
                        None => {
                            tr.mons[side].push(Mon { preview: sp.clone(), species: sp.clone(), set_species: sp.clone(), level: lvl, gender: g, ..Default::default() });
                            tr.mons[side].len() - 1
                        }
                    },
                };
                if tr.mons[side][i].name.is_none() {
                    tr.mons[side][i].name = ident_name;
                }
                if !brought.contains(&i) {
                    brought.push(i);
                    bsrc.push((Src::Exact, None));
                }
            }
        }
        if brought.is_empty() {
            for (i, m) in tr.mons[side].iter().enumerate() {
                if m.seen {
                    brought.push(i);
                    bsrc.push((Src::Exact, None));
                } else if m.disguise_target {
                    // An Illusion disguise is a party member (data/abilities.ts
                    // illusion onBeforeSwitchIn picks from side.pokemon).
                    brought.push(i);
                    bsrc.push((Src::Inferred, None));
                }
            }
            let mut rest: Vec<usize> = (0..tr.mons[side].len()).filter(|i| !brought.contains(i)).collect();
            if let Some(us) = user_sets.filter(|u| u.len() == size) {
                for i in rest.clone() {
                    if brought.len() >= size {
                        break;
                    }
                    if us.iter().any(|m| same_family(&m.species, &tr.mons[side][i].preview)) {
                        brought.push(i);
                        bsrc.push((Src::Exact, None));
                        rest.retain(|&x| x != i);
                    }
                }
            }
            if let Some(t2) = &later {
                for i in rest.clone() {
                    if brought.len() >= size {
                        break;
                    }
                    let pv = tr.mons[side][i].preview.clone();
                    if t2.mons[side].iter().any(|m| m.seen && slug(&m.preview) == slug(&pv)) {
                        brought.push(i);
                        bsrc.push((Src::Exact, None));
                        rest.retain(|&x| x != i);
                    }
                }
            }
            // The rest: the most used of the unseen preview mons.
            let usage = |i: usize| -> f64 { prior.keys_for(tr.mons[side][i].preview.trim_end_matches("-*")).iter().map(|k| k.1).sum::<f64>().max(1e-6) };
            rest.sort_by(|&a, &b| usage(b).total_cmp(&usage(a)).then(a.cmp(&b)));
            let need = size.saturating_sub(brought.len());
            let total: f64 = rest.iter().map(|&i| usage(i)).sum();
            for &i in rest.iter().take(need) {
                brought.push(i);
                let p = (need as f64 * usage(i) / total.max(1e-9)).min(1.0);
                bsrc.push((if prior.is_empty() { Src::Default } else { Src::Prior }, Some(p)));
            }
            if bsrc.iter().any(|b| matches!(b.0, Src::Prior | Src::Default)) {
                team_src[side] = Src::Prior;
            }
        }
        if brought.len() < n_active {
            return Err(err("team", format!("{}: {} mons known", side_key(side_ref(side)), brought.len())));
        }
        // Team (pick) order: the leads, then the rest by first sight.
        let leads: Vec<usize> = (0..n_active).filter_map(|k| tr.leads[side][k]).collect();
        if leads.len() != n_active {
            return Err(err("parse", format!("{}: no leads in the log", side_key(side_ref(side)))));
        }
        for &l in &leads {
            if !brought.contains(&l) {
                brought.push(l);
                bsrc.push((Src::Exact, None));
            }
        }
        let mut rest: Vec<usize> = brought.iter().copied().filter(|i| !leads.contains(i)).collect();
        rest.sort_by_key(|&i| (tr.mons[side][i].first_seen.unwrap_or(usize::MAX), i));
        let mut order: Vec<usize> = leads.iter().copied().chain(rest.iter().copied()).collect();
        if req.is_some() {
            // The bench order whose switch history ends in the request's order.
            let mut found = false;
            for p in permutations(&rest) {
                let o: Vec<usize> = leads.iter().copied().chain(p.iter().copied()).collect();
                if ps_positions(&tr, side, &o) == brought {
                    order = o;
                    found = true;
                    break;
                }
            }
            if !found {
                order_src[side] = Src::Inferred;
            }
        } else if rest.len() > 1 {
            order_src[side] = Src::Inferred;
        }
        let mut used_items: HashSet<String> = order.iter().filter_map(|&i| tr.mons[side][i].item_orig.clone()).map(|x| slug(&x)).collect();
        // Mons with exact items claim them before the prior picks.
        let mut ordered_for_prior: Vec<usize> = order.clone();
        ordered_for_prior.sort_by_key(|&i| tr.mons[side][i].item_orig.is_none());
        let mut by_mon: Vec<Option<SetPick>> = vec![None; tr.mons[side].len()];
        for &i in &ordered_for_prior {
            let mut sampler = opts.prior_sample_seed.map(|seed| PriorSampler::for_mon(seed, side, i));
            by_mon[i] = Some(resolve_set(&tr, side, i, req, user_sets, later.as_ref(), prior, champions, &mut used_items, sampler.as_mut())?);
        }
        picks[side] = order.iter().map(|&i| by_mon[i].clone().unwrap()).collect();
        brought_src[side] = order.iter().map(|i| bsrc[brought.iter().position(|b| b == i).unwrap()]).collect();
        team_orders[side] = order;
    }

    // HP, now that max HP is known.
    let mut hps: [Vec<(Value, Src, Option<(u16, u16)>)>; 2] = [Vec::new(), Vec::new()];
    for side in 0..2 {
        let req = if know(side) { requests[side].as_ref() } else { None };
        for (k, &i) in team_orders[side].iter().enumerate() {
            let m = &tr.mons[side][i];
            let sp = &picks[side][k];
            let (_, sdef) = species_def(&sp.species).ok_or_else(|| err("unknown species", sp.species.clone()))?;
            let max = stats_for(sdef, sp.level, &sp.nature.v, sp.spread.v, sp.sp, sp.ivs)[0];
            let req_hp = req.and_then(|r| request_mon(r, m)).and_then(|rm| rm.get("condition").and_then(Value::as_str).and_then(parse_hp));
            let h = match (req_hp, m.hp) {
                (Some((_, _, _, _, true)), _) => (json!(0.0), Src::Exact, None),
                (Some((n, d, _, _, false)), _) => (json!(n as f64 / d.max(1) as f64), Src::Exact, Some((n, n))),
                (None, _) if m.fainted => (json!(0.0), Src::Exact, None),
                (None, Some(HpObs::Exact(n, d))) => (json!(n as f64 / d.max(1) as f64), Src::Exact, Some((n, n))),
                (None, Some(HpObs::Pct(p, band))) => {
                    let (lo, hi) = pct_interval(p, band, max, champions);
                    let mid = lo + (hi - lo) / 2;
                    let src = if lo == hi && sp.spread.src == Src::Exact { Src::Exact } else { Src::Inferred };
                    (json!(mid as f64 / max as f64), src, Some((lo, hi)))
                }
                (None, _) => (json!(1.0), Src::Exact, Some((max, max))),
            };
            hps[side].push(h);
        }
    }

    // The board.
    let mb = champions && vgc_engine_core::format_rules::is_champions_mb_format(&fid);
    let mut board = json!({});
    let mut sets_out = json!({});
    let mut board_orders: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    let mut board_pp: [Vec<Value>; 2] = [vec![Value::Null; team_orders[0].len()], vec![Value::Null; team_orders[1].len()]];
    let mut field = json!({"turn": opts.turn as i64});
    let setter_item = |s: usize, i: usize| -> Option<String> {
        let m = &tr.mons[s][i];
        if let Some(Some(x)) = &m.item_now {
            return Some(x.clone());
        }
        if let Some(x) = &m.item_orig {
            return Some(x.clone());
        }
        let k = team_orders[s].iter().position(|&x| x == i)?;
        picks[s][k].item.v.clone()
    };
    for side in 0..2 {
        let key = if side == 0 { "own" } else { "opp" };
        let req = if know(side) { requests[side].as_ref() } else { None };
        let order = &team_orders[side];
        let mut bidx: Vec<usize> = Vec::new();
        for slot in 0..n_active {
            let i = tr.slots[side][slot].ok_or_else(|| err("parse", "an empty active slot"))?;
            bidx.push(order.iter().position(|&x| x == i).ok_or_else(|| err("team", "an active mon is not in the team"))?);
        }
        for k in 0..order.len() {
            if !bidx.contains(&k) {
                bidx.push(k);
            }
        }
        let (mut act, mut ben, mut sact, mut sben) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (bpos, &k) in bidx.iter().enumerate() {
            let mut m = tr.mons[side][order[k]].clone();
            if let Some(n) = m.ability_now.as_deref().and_then(|a| a.strip_prefix('@')).and_then(|n| n.parse::<usize>().ok()) {
                m.ability_now = order.iter().position(|&x| x == n).and_then(|j| picks[side][j].ability.v.clone());
            }
            let m = &m;
            let (mut bm, set) = board_mon(&view, side, m, &picks[side][k], &hps[side][k], bpos < n_active, req, champions, mb);
            if let Some(j) = m.sub_from.filter(|_| m.sub && bpos < n_active).and_then(|(_, n)| order.iter().position(|&x| x == n)) {
                let max_hp = |p: &SetPick| species_def(&p.species).map_or(0, |(_, d)| stats_for(d, p.level, &p.nature.v, p.spread.v, p.sp, p.ivs)[0]);
                let (doll, own) = (max_hp(&picks[side][j]) / 4, max_hp(&picks[side][k]) / 4);
                bm["substitute_hp_frac"] = json!((doll.max(1) as f64 / own.max(1) as f64).min(4.0));
            }
            board_pp[side][k] = bm["move_pp"].clone();
            if mb {
                // The board builder knows the current rules only; the real PP
                // is put in afterwards.
                for v in bm["move_pp"].as_array_mut().into_iter().flatten() {
                    if v.as_u64().is_some_and(|x| x > 8) && picks[side][k].moves.iter().any(|x| super::build::mb_pp(&x.v)) {
                        *v = Value::Null;
                    }
                }
            }
            if bpos < n_active {
                act.push(bm);
                sact.push(set);
            } else {
                ben.push(bm);
                sben.push(set);
            }
        }
        board[format!("{key}_active")] = json!(act);
        board[format!("{key}_bench")] = json!(ben);
        sets_out[format!("{key}_active")] = json!(sact);
        sets_out[format!("{key}_bench")] = json!(sben);
        board_orders[side] = bidx;
        field[format!("tera_used_{key}")] = json!(tr.tera_used[side]);
        field[format!("mega_used_{key}")] = json!(tr.mega_used[side]);
        let mut hazards = json!({"stealth_rock": 0, "spikes": 0, "toxic_spikes": 0, "sticky_web": 0, "safeguard": 0, "mist": 0});
        let mut screens = [false; 3];
        for fx in &tr.side_fx[side] {
            let e = field_elapsed(&view, fx.line);
            match fx.name.as_str() {
                "Tailwind" => {
                    field[format!("tailwind_{key}")] = json!(true);
                    field[format!("tailwind_{key}_elapsed")] = json!(e);
                }
                "Light Screen" | "Reflect" | "Aurora Veil" => {
                    let (k2, n) = match fx.name.as_str() {
                        "Light Screen" => (0, "light_screen"),
                        "Reflect" => (1, "reflect"),
                        _ => (2, "aurora_veil"),
                    };
                    screens[k2] = true;
                    let ext = fx.setter.and_then(|(s, i)| setter_item(s, i)).is_some_and(|x| slug(&x) == "lightclay");
                    field[format!("{n}_{key}_elapsed")] = json!(e);
                    field[format!("{n}_{key}_duration")] = json!(if ext { 8 } else { 5 });
                }
                "Stealth Rock" => hazards["stealth_rock"] = json!(1),
                "Sticky Web" => hazards["sticky_web"] = json!(1),
                "Spikes" => hazards["spikes"] = json!((hazards["spikes"].as_i64().unwrap_or(0) + 1).min(3)),
                "Toxic Spikes" => hazards["toxic_spikes"] = json!((hazards["toxic_spikes"].as_i64().unwrap_or(0) + 1).min(2)),
                "Safeguard" => hazards["safeguard"] = json!(1),
                "Mist" => hazards["mist"] = json!(1),
                other => return Err(err(&format!("unsupported: side {other}"), other.to_string())),
            }
        }
        field[format!("screens_{key}")] = json!(screens);
        field[format!("hazards_{key}")] = hazards;
    }
    if let Some(w) = &tr.weather {
        let name = if w.name == "Snow" { "Snowscape".to_string() } else { w.name.clone() };
        let rock = match name.as_str() {
            "SunnyDay" => "heatrock",
            "RainDance" => "damprock",
            "Sandstorm" => "smoothrock",
            _ => "icyrock",
        };
        let ext = w.setter.and_then(|(s, i)| setter_item(s, i)).is_some_and(|x| slug(&x) == rock);
        field["weather"] = json!(name);
        field["weather_elapsed"] = json!(field_elapsed(&view, w.line));
        field["weather_duration"] = json!(if ext { 8 } else { 5 });
    }
    if let Some(t) = &tr.terrain {
        let ext = t.setter.and_then(|(s, i)| setter_item(s, i)).is_some_and(|x| slug(&x) == "terrainextender");
        field["terrain"] = json!(t.name.trim_end_matches(" Terrain"));
        field["terrain_elapsed"] = json!(field_elapsed(&view, t.line));
        field["terrain_duration"] = json!(if ext { 8 } else { 5 });
    }
    for fx in &tr.pseudo {
        if fx.name == "Trick Room" {
            field["trick_room"] = json!(true);
            field["trick_room_elapsed"] = json!(field_elapsed(&view, fx.line));
        }
    }
    board["field"] = field;

    let mut b = vgc_engine_core::ps_board::position_from_board(&board, &sets_out, &fid, SideRef::P1).map_err(|e| err("board", e))?;

    // What a board does not carry.
    // Reg M-B keeps the older Champions rules (data/mods/championsregmb).
    b.champions_mb = mb;
    let v13 = b.champions_v13();
    let receiver = [&b.p1, &b.p2].iter().any(|sd| sd.team.iter().any(|m| matches!(data::ABILITIES.get(m.ability_id as usize).map(|a| a.slug), Some("receiver" | "powerofalchemy"))));
    let foe_alive: [Vec<u8>; 2] = [0, 1].map(|side: usize| {
        let foe = if side == 0 { &b.p2 } else { &b.p1 };
        (0..n_active).filter(|&s| foe.team.get(foe.active[s] as usize).is_some_and(|m| m.is_alive())).map(|s| ((1 - side) * 2 + s) as u8).collect()
    });
    for side in 0..2 {
        let order = &team_orders[side];
        let bidx = &board_orders[side];
        let sd = if side == 0 { &mut b.p1 } else { &mut b.p2 };
        let built = std::mem::take(&mut sd.team);
        sd.team = (0..order.len()).map(|k| built[bidx.iter().position(|&x| x == k).unwrap()].clone()).collect();
        for slot in 0..n_active {
            sd.active[slot] = bidx[slot] as u8;
        }
        // Faint events are recorded only while Receiver / Power of Alchemy
        // could act on them (battle.rs receiver_possible).
        let mut handled = 0u8;
        for (k, m) in sd.team.iter().enumerate() {
            if m.fainted && k < 8 {
                handled |= 1 << k;
            }
        }
        sd.conditions.faint_handled = if receiver { handled } else { 0 };
        let pos = ps_positions(&tr, side, order);
        let mut ps = [0u8, 1, 2, 3, 4, 5];
        for (p, i) in pos.iter().enumerate().take(6) {
            ps[p] = order.iter().position(|x| x == i).unwrap_or(p) as u8;
        }
        let mut seen = [false; 6];
        let perm = ps[..order.len().min(6)].iter().all(|&x| (x as usize) < 6 && !std::mem::replace(&mut seen[x as usize], true));
        if perm {
            sd.ps_order = ps;
        }
        let unburden = data::ABILITIES.iter().position(|a| a.slug == "unburden").map(|x| x as u16).unwrap_or(u16::MAX);
        for (k, &i) in order.iter().enumerate() {
            let m = &tr.mons[side][i];
            let pm = &mut sd.team[k];
            // PS `lastItem` (Recycle, Harvest) outlasts the active stint
            // (sim/battle-actions.ts:146). A knocked-off item is not one.
            pm.consumed_item = m.used_item.as_deref().and_then(|x| data::ITEMS.iter().position(|d| d.slug == slug(x))).map(|x| x as u16).unwrap_or(u16::MAX);
            pm.once_boosts = m.once_boosts;
            pm.ate_berry = m.ate_berry;
            pm.syrup_triggered = m.syrup;
            if let Ok(r) = serde_json::from_value(json!(format!("{:?}", m.last_result))) {
                pm.move_last_turn_result = r;
            }
            if pm.item_id != u16::MAX && data::ITEMS[pm.item_id as usize].slug == "metronome" {
                if let Some((id, n)) = m.streak.as_ref().and_then(|(mv, n)| Some((move_def(mv)?.0, *n))) {
                    (pm.metronome_move, pm.metronome_count) = (id, n);
                }
            }
            // A board skips a fainted mon's PP.
            for (j, v) in board_pp[side][k].as_array().into_iter().flatten().enumerate().take(4) {
                if let Some(x) = v.as_u64() {
                    pm.pp[j] = x.min(pm.max_pp(j) as u64) as u8;
                }
            }
            if mb {
                // Wish and Strength Sap: 12 PP there, 8 in the current rules
                // (data/mods/championsregmb/moves.ts).
                for j in 0..4 {
                    if pm.moves[j] != u16::MAX && super::build::mb_pp(data::MOVES[pm.moves[j] as usize].slug) && pm.max_pp_override[j] == 8 {
                        pm.max_pp_override[j] = 12;
                        pm.pp[j] = board_pp[side][k][j].as_u64().unwrap_or(12).min(12) as u8;
                    }
                }
            }
            if m.active.is_some() {
                // A fainted active keeps these too (a request still lists its
                // moves, Champions Fake Out reads `move_actions`).
                pm.turns_active = m.turns_active.min(255) as u8;
                pm.move_actions = m.move_actions.min(255) as u8;
            }
            if m.ability_off {
                pm.ability_suppressed = true;
                pm.sync_ability();
            }
            if pm.fainted {
                continue;
            }
            if m.ability_off {
                let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind: VolatileKind::GastroAcid, turns_remaining: 0, payload: 0 });
            }
            if m.status == "tox" && m.toxic_ticks == 0 && m.status_line < m.switch_line {
                // Badly poisoned before it came in: the stage starts over
                // (data/conditions.ts:151), which the engine keeps as 0.
                pm.set_toxic_counter(0);
            }
            pm.times_attacked = m.times_attacked.min(255) as u8;
            if champions && pm.status == Status::Freeze && m.frozen_cants > 0 {
                // The third try thaws (data/mods/champions/conditions.ts:43).
                pm.set_sleep_turns(3u8.saturating_sub(m.frozen_cants).max(1));
            }
            if m.active.is_none() {
                continue;
            }
            if m.last_move.is_some() {
                pm.last_used_move_target = m.last_target.unwrap_or(255);
            }
            if let Some(mv) = &m.charging {
                // Mid two-turn move: the release is locked in. Its target is
                // not in the log (the charge line names none): the first
                // live foe.
                if let Some(j) = pm.moves.iter().position(|&x| x != u16::MAX && data::MOVES[x as usize].slug == slug(mv)) {
                    pm.charging_turns = 1;
                    pm.charging_move_slot = j as u8;
                    pm.last_used_move_slot = j as u8;
                    pm.semi_invuln = match slug(mv).as_str() {
                        "dig" => 1,
                        "dive" => 2,
                        "fly" => 3,
                        "bounce" => 4,
                        "phantomforce" => 5,
                        "shadowforce" => 6,
                        "skydrop" => 7,
                        _ => 0,
                    };
                    let single = data::MOVES[pm.moves[j] as usize].target;
                    pm.last_used_move_target = if matches!(single, 0 | 4 | 10 | 13) { foe_alive[side].first().copied().unwrap_or(255) } else { 255 };
                }
            }
            if m.vols.iter().any(|v| v.name == "?DESTINYBOND") {
                let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind: VolatileKind::DestinyBond, turns_remaining: 0, payload: 0 });
            }
            if m.vols.iter().any(|v| v.name == "?TORMENT") && !pm.volatiles.has(VolatileKind::Torment) {
                let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind: VolatileKind::Torment, turns_remaining: 0, payload: 0 });
            }
            if let Some(v) = m.vols.iter().find(|v| v.name == "?SLOWSTART") {
                // data/abilities.ts slowstart: 5, less one at each residual
                // but that of the turn it came in (`pokemon.activeTurns`).
                let mut on_field = false;
                let ticks = view[v.line..].iter().filter(|l| {
                    on_field |= l.starts_with("|turn|");
                    on_field && l.as_str() == "|upkeep"
                });
                pm.slow_start_active_turns = 5u8.saturating_sub(ticks.count().min(5) as u8);
            }
            if let Some(v) = m.vols.iter().find(|v| v.name == "?UPROAR") {
                // Three turns in all, locked into the move (data/moves.ts:20239,
                // 20259); the engine counts them in the payload.
                let slot = pm.moves.iter().position(|&x| x != u16::MAX && data::MOVES[x as usize].slug == "uproar");
                let slot = slot.ok_or_else(|| err("unsupported: volatile uproar", "started by another move"))?;
                let left = 3u32.saturating_sub(view[v.line..].iter().filter(|l| l.as_str() == "|upkeep").count() as u32).max(1);
                let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind: VolatileKind::Uproar, turns_remaining: 0, payload: left });
                pm.lockin_turns = 1;
                pm.lockin_move_slot = slot as u8;
            }
            let upkeeps = |line: usize| view[line..].iter().filter(|l| l.as_str() == "|upkeep").count();
            if m.ally_switch.0 > 0 && upkeeps(m.ally_switch.1) < 2 {
                // Used again at once it works one time in 3, then 9, ...
                // (data/moves.ts allyswitch, duration 2).
                let chance = 3u32.saturating_pow(m.ally_switch.0).min(729);
                let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind: VolatileKind::AllySwitch, turns_remaining: 2 - upkeeps(m.ally_switch.1) as u8, payload: chance });
            }
            if let Some(v) = m.vols.iter().find(|v| v.name == "?LOCKON" && upkeeps(v.line) < 2) {
                // Two turns, on one mon (data/moves.ts lockon). The engine's
                // payload: side << 1 | slot | team index << 8.
                let src: Vec<usize> = v.arg.split(',').filter_map(|x| x.parse().ok()).collect();
                if let &[ss, slot, si] = &src[..] {
                    if let Some(idx) = team_orders[ss].iter().position(|&x| x == si) {
                        let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind: VolatileKind::LockOn, turns_remaining: 2 - upkeeps(v.line) as u8, payload: (ss << 1 | slot | idx << 8) as u32 });
                    }
                }
            }
            for (name, kind) in [("LEECHSEED", VolatileKind::LeechSeed), ("ATTRACT", VolatileKind::Attract)] {
                // Who seeded or charmed it: the board builder takes the first foe.
                let Some(v) = m.vols.iter().find(|v| v.name == name) else { continue };
                let src: Vec<usize> = v.arg.split(',').filter_map(|x| x.parse().ok()).collect();
                let (&[ss, slot, si], Some(old)) = (&src[..], pm.volatiles.get(kind).copied()) else { continue };
                let Some(idx) = team_orders[ss].iter().position(|&x| x == si) else { continue };
                // Leech Seed heals whoever stands in the slot
                // (data/moves.ts leechseed `getAtSlot(sourceSlot)`).
                let who = if kind == VolatileKind::LeechSeed { slot } else { idx };
                pm.volatiles.remove(kind);
                let _ = pm.volatiles.add(vgc_engine_core::Volatile { payload: (ss as u32) << 8 | who as u32, ..old });
            }
            for (name, kind) in [("?OCTOLOCK", VolatileKind::Octolock), ("?SYRUPBOMB", VolatileKind::SyrupBomb)] {
                let Some(v) = m.vols.iter().find(|v| v.name == name) else { continue };
                // Syrup Bomb lasts 4 turns (data/moves.ts:18779).
                let gone = view[v.line..].iter().filter(|l| l.as_str() == "|upkeep").count().min(3) as u8;
                let turns = if kind == VolatileKind::SyrupBomb { 4 - gone } else { 0 };
                // Payload: the source's side << 16 | slot << 8 | team index.
                let src = v.arg.split_once(',').and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)));
                if let Some((ss, si)) = src {
                    let slot = tr.mons[ss][si].active.unwrap_or(0) as u32;
                    let idx = team_orders[ss].iter().position(|&x| x == si).unwrap_or(0) as u32;
                    let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind, turns_remaining: turns, payload: ((ss as u32) << 16) | (slot << 8) | idx });
                }
            }
            for v in m.vols.iter().filter(|v| matches!(v.name.as_str(), "?PARTIALTRAP" | "?TRAPPED")) {
                let src = v.arg.split_once(',').and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)));
                let Some((ss, si)) = src else { continue };
                // The trap ends when its source leaves or faints (`trapped` is
                // linked to it; data/conditions.ts:238 for the other).
                let source = &tr.mons[ss][si];
                let Some(slot) = source.active.filter(|_| !source.fainted && source.switch_line < v.line) else { continue };
                let Some(idx) = team_orders[ss].iter().position(|&x| x == si) else { continue };
                if v.name == "?TRAPPED" {
                    let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind: VolatileKind::Trapped, turns_remaining: 0, payload: ((ss as u32) << 16) | idx as u32 });
                } else {
                    // 5 or 6 residuals, the last without damage
                    // (data/conditions.ts:225); which one is hidden. The
                    // engine's payload: turns left | side << 8 | slot << 16 |
                    // Binding Band << 23 | team index << 24.
                    let gone = view[v.line..].iter().filter(|l| l.as_str() == "|upkeep").count() as u32;
                    let band = picks[ss][idx].item.v.as_deref().is_some_and(|x| slug(x) == "bindingband");
                    let payload = 5u32.saturating_sub(gone).max(1) | (ss as u32) << 8 | (slot as u32) << 16 | (band as u32) << 23 | (idx as u32) << 24;
                    let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind: VolatileKind::PartialTrap, turns_remaining: 0, payload });
                }
            }
            if v13 && m.vols.iter().any(|v| v.name == "FLASHFIRE") {
                // Champions 1.3.0's boost has no End: it outlasts the ability
                // (data/mods/champions/abilities.ts:140; the engine's
                // FLASH_FIRE_PERMANENT).
                pm.volatiles.remove(VolatileKind::FlashFire);
                let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind: VolatileKind::FlashFire, turns_remaining: 0, payload: 1 });
            }
            if let Some(v) = m.vols.iter().find(|v| v.name == "DISABLE" && !view[v.line].contains("[from] ability: Cursed Body")) {
                // Disable binds the move itself, not its slot (data/moves.ts
                // disable `effectState.move`): the engine keeps its id + 1 above
                // the slot.
                if let (Some((id, _)), Some(d)) = (move_def(&v.arg), pm.volatiles.get(VolatileKind::Disable).copied()) {
                    pm.volatiles.remove(VolatileKind::Disable);
                    let _ = pm.volatiles.add(vgc_engine_core::Volatile { payload: (d.payload & 0xFF) | (id as u32 + 1) << 8, ..d });
                }
            }
            if let Some(v) = m.vols.iter().find(|v| v.name == "STOCKPILE") {
                // Payload: layers | Defense gained << 2 | Sp. Def gained << 4.
                let n: Vec<u32> = v.arg.split(',').map(|x| x.parse().unwrap_or(0)).collect();
                if let [layers, def, spd] = n[..] {
                    pm.volatiles.remove(VolatileKind::Stockpile);
                    let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind: VolatileKind::Stockpile, turns_remaining: 0, payload: layers.clamp(1, 3) | def.min(3) << 2 | spd.min(3) << 4 });
                }
            }
            if let Some(v) = m.vols.iter().find(|v| v.name == "?DRAGONCHEER") {
                let _ = v;
                let (types, nt) = pm.effective_types();
                let boost: u8 = if (0..nt as usize).any(|t| types[t] == 14) { 2 } else { 1 };
                if !pm.volatiles.has(VolatileKind::DragonCheer) {
                    let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind: VolatileKind::DragonCheer, turns_remaining: 0, payload: boost as u32 });
                    pm.crit_stage_volatile = pm.crit_stage_volatile.saturating_add(boost);
                }
            }
            if m.vols.iter().any(|v| v.name == "?powertrick") {
                let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind: VolatileKind::PowerTrick, turns_remaining: 0, payload: 0 });
            }
            // Once while it has the ability (data/abilities.ts protean, libero).
            pm.protean_used = m.protean.as_ref() == Some(&m.ability_now);
            // Last Resort's record: the moves used since it came in.
            pm.moves_used = 0;
            for mv in &m.stint_moves {
                if let Some(j) = pm.moves.iter().position(|&x| x != u16::MAX && data::MOVES[x as usize].slug == slug(mv)) {
                    pm.moves_used |= 1 << j;
                }
            }
            if m.stall_count > 0 || m.stall_used_last {
                pm.set_stall(m.stall_count, m.stall_used_last);
            }
            if let Some(n) = m.fallen {
                pm.supreme_overlord_fallen = n;
            }
            if let Some(tc) = &m.type_change {
                let ids: Vec<u8> = tc.split('/').filter_map(|t| data::TYPE_NAMES.iter().position(|x| x.eq_ignore_ascii_case(t.trim())).map(|x| x as u8)).collect();
                if let Some(&a) = ids.first() {
                    pm.set_type_override(a, ids.get(1).copied());
                } else if tc.contains("???") {
                    // Burn Up on a pure Fire mon (data/moves.ts:2114): no type
                    // (the engine's TYPELESS).
                    pm.set_type_override(254, None);
                }
            }
            if let Some(t) = m.added_type.as_deref().filter(|_| !pm.terastallized) {
                pm.added_type = data::TYPE_NAMES.iter().position(|x| x.eq_ignore_ascii_case(t)).map_or(255, |x| x as u8);
            }
            if m.item_lost && m.item_lost_line.is_some_and(|l| l > m.switch_line) && pm.effective_ability_id() == unburden {
                pm.unburden_active = true;
            }
        }
    }
    // Transform / Imposter: the target's species, ability, stats (its own HP),
    // moves at 5 PP, as battle.rs transform_into copies them.
    for side in 0..2 {
        for (k, &i) in team_orders[side].iter().enumerate() {
            let m = &tr.mons[side][i];
            let (Some((ts, ti)), Some(_)) = (m.transformed, m.active) else { continue };
            let Some(tk) = team_orders[ts].iter().position(|&x| x == ti) else { continue };
            let target = b.side(side_ref(ts)).team[tk].clone();
            let pm = if side == 0 { &mut b.p1.team[k] } else { &mut b.p2.team[k] };
            if pm.fainted {
                continue;
            }
            let mut pv = serde_json::to_value(&*pm).map_err(|e| err("board", e.to_string()))?;
            pv["transform_base"] = json!({"species_id": pm.species_id, "ability_id": pm.ability_id, "stats": pv["stats"].clone(), "moves": pv["moves"].clone(), "pp": pv["pp"].clone()});
            let mut np: vgc_engine_core::Pokemon = serde_json::from_value(pv).map_err(|e| err("board", e.to_string()))?;
            np.change_forme(target.species_id, false);
            np.ability_id = target.ability_id;
            np.sync_ability();
            let hp = np.stats.hp;
            np.stats = target.stats;
            np.stats.hp = hp;
            np.moves = target.moves;
            for j in 0..4 {
                let base = if np.moves[j] == u16::MAX { 0 } else { data::MOVES[np.moves[j] as usize].pp.min(5) };
                let used = m.trans_pp.iter().find(|(mv, _)| np.moves[j] != u16::MAX && slug(mv) == data::MOVES[np.moves[j] as usize].slug).map(|x| x.1).unwrap_or(0);
                np.pp[j] = (base as u32).saturating_sub(used) as u8;
            }
            np.last_used_move_slot = m.last_move.as_deref().and_then(|lm| np.moves.iter().position(|&x| x != u16::MAX && data::MOVES[x as usize].slug == slug(lm))).map(|x| x as u8).unwrap_or(255);
            for v in &m.vols {
                let Some((id, _)) = move_def(&v.arg) else { continue };
                let slot = np.moves.iter().position(|&x| x == id).map(|x| x as u8);
                match v.name.as_str() {
                    // Disabled before it transformed: no copied move is shut.
                    "DISABLE" => np.set_disable_move(super::build::lock_turns(&view, v, side, m), slot.unwrap_or(vgc_engine_core::DISABLE_NO_SLOT), id),
                    "ENCORE" => {
                        let slot = slot.ok_or_else(|| err("unsupported: volatile encore", "a move Transform replaced"))?;
                        np.set_encore(super::build::lock_turns(&view, v, side, m), slot);
                    }
                    _ => {}
                }
            }
            *pm = np;
        }
    }
    // Commander (data/abilities.ts commander, data/conditions.ts commanded):
    // the Dondozo keeps its mark, the Tatsugiri is out of play while it lives.
    for side in 0..2 {
        for &i in &team_orders[side] {
            let m = &tr.mons[side][i];
            let (Some(t), Some(_), false) = (m.commander, m.active, m.fainted) else { continue };
            let at = |x: usize| team_orders[side].iter().position(|&y| y == x);
            let (Some(dk), Some(tk)) = (at(i), at(t)) else { continue };
            let sd = if side == 0 { &mut b.p1 } else { &mut b.p2 };
            sd.team[dk].commanded = true;
            sd.team[dk].commanded_by = tk as u8;
            if tr.mons[side][t].active.is_some() && !tr.mons[side][t].fainted {
                sd.team[tk].commanding = true;
            }
        }
    }
    // Outrage and its kind (`lockedmove`, data/conditions.ts:253): locked in
    // after the first hit, and after the second if the lock (2 or 3 turns,
    // hidden) did not end in confusion. One that fell asleep is free.
    for side in 0..2 {
        for (k, &i) in team_orders[side].iter().enumerate() {
            let m = &tr.mons[side][i];
            let pm = if side == 0 { &mut b.p1.team[k] } else { &mut b.p2.team[k] };
            if m.active.is_none() || pm.fainted || !matches!(m.rampage, 1 | 2) || m.status == "slp" {
                continue;
            }
            let mv = m.last_move.as_deref().map(slug).unwrap_or_default();
            let slot = pm.moves.iter().position(|&x| x != u16::MAX && data::MOVES[x as usize].slug == mv).ok_or_else(|| err("unsupported: volatile lockedmove", mv.clone()))?;
            pm.lockin_turns = 1;
            pm.lockin_move_slot = slot as u8;
            // Turns left of the hidden two or three.
            pm.lockin_true = if m.rampage == 1 { 2 } else { 1 };
        }
    }
    // Speed Swap, Power / Guard Split and Power Trick, in log order: each works
    // on the stats both mons had then, which a switch-in or a forme change
    // computes anew (sim/pokemon.ts:1431).
    let mut stats: std::collections::HashMap<(usize, usize), [u16; 6]> = std::collections::HashMap::new();
    let mut changed: HashSet<(usize, usize)> = HashSet::new();
    for op in &tr.stat_log {
        if op.kind == "reset" {
            let (s, i) = op.mon;
            let Some(k) = team_orders[s].iter().position(|&x| x == i) else { continue };
            let sp = &picks[s][k];
            let Some((_, def)) = species_def(&op.species) else { continue };
            stats.insert(op.mon, stats_for(def, sp.level, &sp.nature.v, sp.spread.v, sp.sp, sp.ivs));
            changed.remove(&op.mon);
            continue;
        }
        let Some(mut x) = stats.get(&op.mon).copied() else { continue };
        let mut y = op.other.and_then(|o| stats.get(&o).copied());
        // [hp, atk, def, spa, spd, spe]
        match (op.kind.as_str(), y.as_mut()) {
            ("speedswap", Some(y)) => std::mem::swap(&mut x[5], &mut y[5]),
            ("powersplit" | "guardsplit", Some(y)) => {
                for j in if op.kind == "powersplit" { [1, 3] } else { [2, 4] } {
                    let half = (x[j] + y[j]) / 2;
                    (x[j], y[j]) = (half, half);
                }
            }
            ("transform", Some(y)) => x[1..].copy_from_slice(&y[1..]),
            ("powertrick", _) => x.swap(1, 2),
            _ => continue,
        }
        stats.insert(op.mon, x);
        changed.insert(op.mon);
        if let (Some(o), Some(y), true) = (op.other, y, op.kind != "transform") {
            stats.insert(o, y);
            changed.insert(o);
        }
    }
    for (s, i) in changed {
        if tr.mons[s][i].active.is_none() || tr.mons[s][i].fainted {
            continue;
        }
        if let Some(k) = team_orders[s].iter().position(|&x| x == i) {
            let v = stats[&(s, i)];
            let st = if s == 0 { &mut b.p1.team[k].stats } else { &mut b.p2.team[k].stats };
            (st.atk, st.def, st.spa, st.spd, st.spe) = (v[1], v[2], v[3], v[4], v[5]);
        }
    }
    fn on_field(b: &mut vgc_engine_core::Battle) -> Vec<&mut vgc_engine_core::Pokemon> {
        let (p1, p2) = (&mut b.p1, &mut b.p2);
        [p1, p2].into_iter().flat_map(|sd| {
            let active = sd.active;
            sd.team.iter_mut().enumerate().filter(move |(k, m)| active.iter().any(|&x| x as usize == *k) && !m.fainted).map(|(_, m)| m)
        }).collect()
    }
    for fx in &tr.pseudo {
        let e = field_elapsed(&view, fx.line).clamp(1, 255) as u8;
        let left = vgc_engine_core::ps_board::remaining(5, e);
        match fx.name.as_str() {
            // The engine marks every mon on the field too (PS reads the
            // field: sim/pokemon.ts:2196 isGrounded, 888 ignoringItem).
            "Gravity" => {
                b.gravity_turns = left;
                for pm in on_field(&mut b) {
                    let _ = pm.volatiles.add(vgc_engine_core::Volatile { kind: VolatileKind::GravityGrounded, turns_remaining: 0, payload: 0 });
                }
            }
            "Magic Room" => {
                b.magic_room_turns = left;
                for pm in on_field(&mut b) {
                    pm.item_suppressed = true;
                    pm.sync_item();
                }
            }
            "Wonder Room" => b.wonder_room_turns = left,
            _ => {}
        }
    }
    for side in 0..2 {
        for fx in &tr.side_fx[side] {
            let e = field_elapsed(&view, fx.line).clamp(1, 255) as u8;
            let c = if side == 0 { &mut b.p1.conditions } else { &mut b.p2.conditions };
            match fx.name.as_str() {
                "Safeguard" => c.safeguard_turns = vgc_engine_core::ps_board::remaining(5, e),
                "Mist" => c.mist_turns = vgc_engine_core::ps_board::remaining(5, e),
                _ => {}
            }
        }
    }
    // Future Sight / Doom Desire: the target slot's pending hit (3 end-of-turn
    // ticks from the use). Set through the snapshot form: the field is the
    // engine's own.
    // Cud Chew eats a berry again at the end of the turn after
    // (data/abilities.ts:737); by now abilities are final.
    for side in 0..2 {
        for (k, &i) in team_orders[side].iter().enumerate() {
            let m = &tr.mons[side][i];
            let Some((berry, line)) = m.ate.as_ref().filter(|_| m.active.is_some() && !m.fainted) else { continue };
            let pm = if side == 0 { &mut b.p1.team[k] } else { &mut b.p2.team[k] };
            if data::ABILITIES[pm.ability_id as usize].slug != "cudchew" || view[*line..].iter().filter(|l| l.as_str() == "|upkeep").count() != 1 {
                continue;
            }
            if let Some(id) = data::ITEMS.iter().position(|d| d.slug == slug(berry)) {
                pm.cud_chew_berry = id as u16;
                pm.cud_chew_counter = 1;
            }
        }
    }
    let last_moves: Vec<u16> = tr.last_moves.iter().map(|x| x.as_deref().and_then(move_def).map_or(u16::MAX, |d| d.0)).collect();
    let wishes: Vec<_> = tr.wishes.iter().map(|w| (w, view[w.4..].iter().filter(|l| l.as_str() == "|upkeep").count())).filter(|(w, gone)| w.3 || *gone < 2).collect();
    if !tr.futures.is_empty() || !wishes.is_empty() || last_moves[1] != u16::MAX {
        let mut v = serde_json::to_value(&b).map_err(|e| err("board", e.to_string()))?;
        for (s, key) in ["p1", "p2"].into_iter().enumerate() {
            // Only an engine built with `ps-rng` has `res_order`.
            let c = &mut v[key]["conditions"];
            if c.get("res_order").is_some() {
                c["res_order"] = json!(tr.res_order[s]);
            }
            c["hazard_order"] = json!(tr.hazard_order[s]);
        }
        // Copycat's move (`battle.lastMove`, sim/battle.ts:384).
        (v["last_move_before"], v["last_move_any"]) = (json!(last_moves[0]), json!(last_moves[1]));
        for ((side, slot, i, healing, _), gone) in wishes {
            let Some(k) = team_orders[*side].iter().position(|x| x == i) else { continue };
            if *healing {
                // Waits for a mon that needs it (data/moves.ts healingwish).
                v["healing_wish"][*side][*slot] = json!(true);
            } else {
                // Half the user's HP at the end of the next turn
                // (data/moves.ts wish).
                v["wish_pending"][*side][*slot] = json!({"turns": 2 - gone, "heal": b.side(side_ref(*side)).team[k].stats.hp / 2});
            }
        }
        for (ts, tslot, (ss, si), mv, line) in &tr.futures {
            let turns = 3 - (field_elapsed(&view, *line) - 1).max(0);
            if turns < 1 {
                // Its target had fainted: it ended with a `-hint` alone
                // (data/conditions.ts:404).
                continue;
            }
            let src = team_orders[*ss].iter().position(|x| x == si).unwrap_or(0);
            let id = data::MOVES.iter().position(|d| d.slug == slug(mv)).unwrap_or(0);
            v["future_pending"][*ts][*tslot] = json!({"turns": turns, "source_side": ss, "source_team_idx": src, "move_id": id});
        }
        b = serde_json::from_value(v).map_err(|e| err("board", e.to_string()))?;
    }
    b.rehydrate_caches();

    // The prefix: the real history, as each player saw it.
    let kept: Vec<String> = if kind == InputKind::Raw { head.to_vec() } else { head.iter().filter(|l| keep_for_prefix(l)).cloned().collect() };
    let prefix = match kind {
        InputKind::Raw | InputKind::Spectator => Prefix::Raw(kept),
        InputKind::PerSide(own) => {
            let o = own as usize;
            let other: Vec<String> = kept.iter().map(|l| to_shared(l, o, champions)).collect();
            if o == 0 { Prefix::PerSide([kept, other]) } else { Prefix::PerSide([other, kept]) }
        }
    };

    // The report.
    let mut sides = Map::new();
    let mut active_prior = Map::new();
    let (mut n_prior, mut n_fields) = (0usize, 0usize);
    for side in 0..2 {
        let sref = side_ref(side);
        let mut mons = Vec::new();
        for (k, &i) in team_orders[side].iter().enumerate() {
            let m = &tr.mons[side][i];
            let built = &b.side(sref).team[k];
            let mut r = mon_report(m, &picks[side][k], built, (hps[side][k].1, hps[side][k].2), brought_src[side][k], champions);
            if let Some(slot) = (0..n_active).find(|&s| b.side(sref).active[s] as usize == k) {
                let tag = format!("{}{}", side_key(sref), (b'a' + slot as u8) as char);
                r["active_slot"] = json!(tag);
                active_prior.insert(tag, r["prior_fields"].clone());
            }
            r["team_index"] = json!(k);
            n_prior += r["prior_fields"].as_array().map(Vec::len).unwrap_or(0);
            n_fields += r["n_fields"].as_u64().unwrap_or(0) as usize;
            mons.push(r);
        }
        sides.insert(side_key(sref).to_string(), json!({
            "team": mons,
            "brought": team_src[side].as_str(),
            "team_order": order_src[side].as_str(),
            "knowledge": if know(side) { "full" } else { "viewer" },
            "player": tr.names[side],
        }));
    }
    let mut field_rep = Map::new();
    for (k, v) in board["field"].as_object().into_iter().flatten() {
        let src = if k.ends_with("_duration") { Src::Inferred } else { Src::Exact };
        field_rep.insert(k.clone(), prov(v.clone(), src, None));
    }
    let report = json!({
        "turn": opts.turn,
        "stop": if opts.stop == Stop::Move { "move" } else { "replace" },
        "format": fid,
        "input": kind.name(),
        "viewer": opts.viewer.map(side_key),
        "lookahead": opts.lookahead,
        "prior": prior.source,
        "prior_sha256": prior.sha256,
        "sides": Value::Object(sides),
        "field": Value::Object(field_rep),
        "active_prior_fields": Value::Object(active_prior),
        "n_prior_fields": n_prior,
        "n_fields": n_fields,
    });
    let mut report = report;
    if !decoded.stints.is_empty() {
        report["illusion"] = json!(decoded
            .stints
            .iter()
            .map(|d| json!({
                "side": side_key(side_ref(d.side)),
                "disguise": d.disguise,
                "holder": d.holder,
                "turn": view[..d.start.min(view.len())].iter().filter(|l| l.starts_with("|turn|")).count(),
                "evidence": d.evidence.as_str(),
                "src": d.src.as_str(),
                "active": d.end >= view.len(),
            }))
            .collect::<Vec<_>>());
    }
    if let Some(seed) = opts.prior_sample_seed {
        report["prior_sample_seed"] = json!(seed);
    }
    Ok(Reconstruction { battle: b, format_id: fid, prefix, player_names: tr.names.clone(), report, board, sets: sets_out })
}

/// The lines the state is read from, and which sides show exact HP there.
fn channel_view(head: &[String], kind: InputKind, viewer: Option<SideRef>) -> (Vec<String>, [bool; 2]) {
    match kind {
        InputKind::Raw => {
            let (ch, ex) = match viewer {
                None => (-1, [true, true]),
                Some(SideRef::P1) => (1, [true, false]),
                Some(SideRef::P2) => (2, [false, true]),
            };
            (raw_channel(head, ch), ex)
        }
        InputKind::Spectator => (head.iter().filter(|l| !l.is_empty()).cloned().collect(), [false, false]),
        InputKind::PerSide(own) => {
            let mut ex = [false, false];
            ex[own as usize] = true;
            (head.iter().filter(|l| !l.is_empty() && !l.starts_with("|request|")).cloned().collect(), ex)
        }
    }
}

/// The last `|request|` at or just after the stop in a per-side stream.
fn embedded_request(lines: &[String], cut: usize) -> Option<Value> {
    let mut end = cut;
    while end < lines.len() && (lines[end].starts_with("|request|") || lines[end].is_empty()) {
        end += 1;
    }
    lines[..end].iter().rev().find_map(|l| l.strip_prefix("|request|")).and_then(|j| serde_json::from_str::<Value>(j).ok()).filter(|v| !v.is_null())
}

/// An own-side exact HP line as the other side sees it (a percentage).
fn to_shared(l: &str, own: usize, champions: bool) -> String {
    let p: Vec<&str> = l.split('|').collect();
    let k = match p.get(1).copied() {
        Some("switch" | "drag" | "replace") => 4,
        Some("-damage" | "-heal" | "-sethp") => 3,
        _ => return l.to_string(),
    };
    let Some((side, _, _)) = p.get(2).and_then(|id| parse_ident(id)) else { return l.to_string() };
    if side != own {
        return l.to_string();
    }
    let Some(hp) = p.get(k) else { return l.to_string() };
    let Some((n, d, _, status, fnt)) = parse_hp(hp) else { return l.to_string() };
    if fnt {
        return l.to_string();
    }
    let mut txt = pct_text(n, d, champions);
    if let Some(s) = status {
        txt.push(' ');
        txt.push_str(&s);
    }
    let mut q: Vec<String> = p.iter().map(|x| x.to_string()).collect();
    q[k] = txt;
    q.join("|")
}

fn permutations(v: &[usize]) -> Vec<Vec<usize>> {
    if v.len() <= 1 {
        return vec![v.to_vec()];
    }
    let mut out = Vec::new();
    for i in 0..v.len() {
        let mut rest = v.to_vec();
        let x = rest.remove(i);
        for mut p in permutations(&rest) {
            p.insert(0, x);
            out.push(p);
        }
    }
    out
}

/// PS `side.pokemon` order (mon indices) after the log's switches, for a
/// team picked in `order`: every switch swaps the incoming and outgoing
/// mons' places; Ally Switch swaps the two actives'.
fn ps_positions(tr: &Tracker, side: usize, order: &[usize]) -> Vec<usize> {
    let mut pos: Vec<usize> = order.to_vec();
    for &(s, slot, i) in &tr.switches {
        if s != side {
            continue;
        }
        if slot == usize::MAX {
            if pos.len() >= 2 {
                pos.swap(0, 1);
            }
            continue;
        }
        if let Some(p) = pos.iter().position(|&x| x == i) {
            if p != slot && slot < pos.len() {
                pos.swap(p, slot);
            }
        }
    }
    pos
}
