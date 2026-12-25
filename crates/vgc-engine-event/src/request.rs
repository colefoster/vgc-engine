//! `|request|` JSON (`getRequests`, sim/battle.ts, and what it calls), rendered when it is sent.

use crate::battle::Battle;
use crate::ids::{ab, cn, it, mv};
use crate::state::*;
use crate::val::*;
use std::fmt::Write;
use vgc_engine_core::ps_json::Json;

fn quote(s: &str) -> String {
    Json::Str(s.to_string()).stringify()
}

impl Battle {
    fn side_json(&self, s: u8) -> String {
        let mut o = String::new();
        let l = self.log.as_ref().expect("requests need the log's names");
        let _ = write!(o, "{{\"name\":{},\"id\":\"p{}\",\"pokemon\":[", quote(&l.sides[s as usize]), s + 1);
        for (i, p) in self.party(s).into_iter().enumerate() {
            let k = self.p(p);
            let st = k.base_stored;
            let moves: Vec<String> = k.slots().iter().map(|m| format!("\"{}{}\"", mv::NAMES[m.id as usize], self.move_suffix(k, m.id))).collect();
            let _ = write!(
                o,
                "{}{{\"ident\":{},\"details\":{},\"condition\":\"{}\",\"active\":{},\"stats\":{{\"atk\":{},\"def\":{},\"spa\":{},\"spd\":{},\"spe\":{}}},\"moves\":[{}],\"baseAbility\":\"{}\",\"item\":\"{}\",\"pokeball\":\"{}\"",
                if i > 0 { "," } else { "" },
                quote(&format!("p{}: {}", s + 1, l.names[p as usize])),
                quote(&self.details(p)),
                self.health(p).0,
                k.position < self.per_half,
                st[ATK], st[DEF], st[SPA], st[SPD], st[SPE],
                moves.join(","),
                ab::NAMES[k.base_ability as usize],
                it::NAMES[k.item as usize],
                l.balls[p as usize],
            );
            if self.gen_ > 6 {
                let _ = write!(o, ",\"ability\":\"{}\"", ab::NAMES[k.ability as usize]);
            }
            if self.gen_ >= 9 {
                let _ = write!(o, ",\"commanding\":{},\"reviving\":{}", self.has_vol(p, cn::COMMANDING) && !k.fainted, k.is_active && self.reviving(p));
            }
            o.push('}');
        }
        o.push_str("]}");
        o
    }
    /// What the side's move ids carry: Hidden Power's type and power, Return's and Frustration's power.
    fn move_suffix(&self, k: &Pokemon, id: u16) -> String {
        match id {
            mv::HIDDENPOWER => {
                let t = ty::NAMES[k.hp_type as usize].to_lowercase();
                if self.gen_ < 6 { t } else { format!("{t}{}", k.hp_power) }
            }
            mv::RETURN | mv::FRUSTRATION => {
                let h = if id == mv::RETURN { k.happiness } else { 255 - k.happiness };
                // Gen 2's callback returns null for 0, and Showdown prints that.
                if self.gen_ == 2 && h < 3 { "null".into() } else { crate::pokemon::happiness_power(h).to_string() }
            }
            _ => String::new(),
        }
    }
    fn active_json(&self, p: P, r: &MoveReq) -> String {
        let l: Vec<String> = r
            .list()
            .iter()
            .map(|m| {
                if m.id == 0 {
                    return "{\"move\":\"Recharge\",\"id\":\"recharge\"}".into();
                }
                if m.id == mv::FIGHT {
                    return "{\"move\":\"Fight\",\"id\":\"fight\"}".into();
                }
                let mut name = quote(self.name(Eff::mv(m.id)));
                if m.id == mv::HIDDENPOWER && !r.locked {
                    let k = self.p(p);
                    let t = ty::NAMES[k.hp_type as usize];
                    name = if self.gen_ < 6 { format!("\"Hidden Power {t} {}\"", k.hp_power) } else { format!("\"Hidden Power {t}\"") };
                }
                if matches!(m.id, mv::RETURN | mv::FRUSTRATION) && !r.locked {
                    name = quote(&format!("{} {}", self.name(Eff::mv(m.id)), self.move_suffix(self.p(p), m.id)));
                }
                let id = mv::NAMES[m.id as usize];
                if r.struggle {
                    return format!("{{\"move\":{name},\"id\":\"{id}\",\"target\":\"randomNormal\",\"disabled\":false}}");
                }
                let tg = m.tg.map_or(String::new(), |t| format!("\"target\":\"{}\",", t.name()));
                if r.locked {
                    return format!("{{\"move\":{name},\"id\":\"{id}\"}}");
                }
                format!("{{\"move\":{name},\"id\":\"{id}\",\"pp\":{},\"maxpp\":{},{tg}\"disabled\":{}{}}}", m.pp, m.maxpp, m.disabled, if m.refused { ",\"disabledSource\":\"\"" } else { "" })
            })
            .collect();
        let mut o = format!("{{\"moves\":[{}]", l.join(","));
        let target = |id: u16| self.md(id).tg.name();
        for (on, key) in [(r.maybe_disabled, "maybeDisabled"), (r.maybe_locked, "maybeLocked"), (r.trapped && !r.late_trapped, "trapped"), (r.maybe_trapped, "maybeTrapped")] {
            if on {
                let _ = write!(o, ",\"{key}\":true");
            }
        }
        for (on, key) in [(r.can_mega, "canMegaEvo"), (r.can_ultra, "canUltraBurst")] {
            if let Some(x) = on {
                let _ = write!(o, ",\"{key}\":{x}");
            }
        }
        if r.can_z {
            let l: Vec<String> = r.z[..r.n as usize]
                .iter()
                .map(|&id| {
                    if id == 0 {
                        return "null".into();
                    }
                    let own = self.md(id).is(crate::dex::mp::IS_Z);
                    let name = format!("{}{}", if own { "" } else { "Z-" }, self.name(Eff::mv(id)));
                    format!("{{\"move\":{},\"target\":\"{}\"}}", quote(&name), target(id))
                })
                .collect();
            let _ = write!(o, ",\"canZMove\":[{}]", l.join(","));
        }
        if let Some(x) = r.can_dynamax {
            let _ = write!(o, ",\"canDynamax\":{x}");
        }
        if r.has_max {
            let l: Vec<String> = r.max[..r.n as usize]
                .iter()
                .map(|&(id, off)| format!("{{\"move\":\"{}\",\"target\":\"{}\"{}}}", mv::NAMES[id as usize], target(id), if off { ",\"disabled\":true" } else { "" }))
                .collect();
            let _ = write!(o, ",\"maxMoves\":{{\"maxMoves\":[{}]", l.join(","));
            let k = self.p(p);
            if k.gigantamax && k.gmax != 0 {
                let _ = write!(o, ",\"gigantamax\":{}", quote(self.name(Eff::mv(k.gmax))));
            }
            o.push('}');
        }
        if r.late_trapped {
            o.push_str(",\"trapped\":true");
        }
        o.push('}');
        o
    }
    /// A side's current request.
    pub fn request_json(&self, s: u8, update: bool) -> String {
        let side = &self.sides[s as usize];
        let own = self.side_json(s);
        let n = self.per_half as usize;
        let mut o = match side.req {
            _ if self.ended || side.wait => return format!("{{\"wait\":true,\"side\":{own}}}"),
            Req::Switch => {
                let t: Vec<String> = side.active[..n].iter().map(|&p| (p != NONE && self.p(p).switch_flag != SW_NO).to_string()).collect();
                format!("{{\"forceSwitch\":[{}],\"side\":{own}", t.join(","))
            }
            Req::Move => {
                let t: Vec<String> = side.move_req[..n].iter().zip(side.active).map(|(r, p)| self.active_json(p, r)).collect();
                format!("{{\"active\":[{}],\"side\":{own}", t.join(","))
            }
            Req::TeamPreview => {
                let n = if self.format.picked > 0 { format!("\"maxChosenTeamSize\":{},", self.format.picked) } else { String::new() };
                format!("{{\"teamPreview\":true,{n}\"side\":{own}")
            }
            Req::None => return "null".into(),
        };
        let many = self.sides.iter().filter(|x| !x.wait && x.req != Req::None).count() >= 2;
        if !self.format.cancel || !many {
            o.push_str(",\"noCancel\":true");
        }
        if update {
            o.push_str(",\"update\":true");
        }
        o.push('}');
        o
    }
}
