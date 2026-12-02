//! Losslessness fuzz for action-independence factoring
//! (`docs/solver/action-factoring.md`).
//!
//! Random doubles positions (4-mon teams from a pool that mixes allow-listed
//! and denied abilities / items / moves, random HP) and random legal joint
//! actions. Every cell the factored enumerator handles itself must give the
//! same frontier as the flat cross product: the same canonical states with
//! the same probabilities (|Δp| summed < 1e-9). Cells it hands back must be
//! the default enumerator's frontier unchanged. Outcome classes are off
//! (factoring defers to them when they apply).
//!
//! The default test runs a small sample; the `#[ignore]` one runs thousands:
//! `cargo test --release -p vgc-solver --test factoring_fuzz -- --ignored`.
use std::collections::HashMap;

use vgc_engine_core::{Battle, BattleConfig, Format, SideRef, TeamBuilder};
use vgc_solver::{
    classify_factorability, enumerate_outcomes_bounded, Factorability, enumerate_outcomes_factored_report, enumerate_outcomes_with, joint_actions,
    set_joint_collapse_disabled, EnumerateOpts, FactorBail, OutcomeFrontier,
};

const LOSSLESS: EnumerateOpts = EnumerateOpts { lossy_damage_3bucket: false, auto_lossy_damage_threshold: None };

/// Mostly allow-listed sets (so the tensor engages often), plus denied
/// abilities / items / moves so the gate's refusals are exercised too.
const POOL: &[&str] = &[
    r#"{"species":"dragonite","level":50,"ability":"multiscale","item":"sitrusberry","nature":"adamant","moves":["extremespeed","dragonclaw","firepunch","protect"]}"#,
    r#"{"species":"metagross","level":50,"ability":"clearbody","item":"focussash","nature":"adamant","moves":["bulletpunch","zenheadbutt","ironhead","protect"]}"#,
    r#"{"species":"hydreigon","level":50,"ability":"levitate","item":"choicespecs","nature":"modest","moves":["dragonpulse","darkpulse","flamethrower","earthpower"]}"#,
    r#"{"species":"lucario","level":50,"ability":"innerfocus","item":"widelens","nature":"timid","moves":["aurasphere","flashcannon","vacuumwave","protect"]}"#,
    r#"{"species":"scizor","level":50,"ability":"technician","item":"metalcoat","nature":"adamant","moves":["bulletpunch","xscissor","aerialace","protect"]}"#,
    r#"{"species":"tyranitar","level":50,"ability":"sandstream","item":"chopleberry","nature":"adamant","moves":["stoneedge","crunch","rockslide","protect"]}"#,
    r#"{"species":"pelipper","level":50,"ability":"drizzle","item":"damprock","nature":"modest","moves":["hydropump","watergun","hurricane","protect"]}"#,
    r#"{"species":"tauros","level":50,"ability":"intimidate","item":"silkscarf","nature":"jolly","moves":["bodyslam","zenheadbutt","closecombat","protect"]}"#,
    r#"{"species":"gengar","level":50,"ability":"cursedbody","item":"leftovers","nature":"timid","moves":["shadowball","sludgebomb","dazzlinggleam","protect"]}"#,
    r#"{"species":"garchomp","level":50,"ability":"roughskin","item":"choicescarf","nature":"jolly","moves":["dragonclaw","earthquake","stoneedge","protect"]}"#,
    r#"{"species":"excadrill","level":50,"ability":"sandrush","item":"lifeorb","nature":"adamant","moves":["highhorsepower","ironhead","rockslide","protect"]}"#,
    r#"{"species":"incineroar","level":50,"ability":"intimidate","item":"sitrusberry","nature":"careful","moves":["fakeout","flareblitz","darkestlariat","partingshot"]}"#,
    r#"{"species":"gardevoir","level":50,"ability":"trace","item":"choicescarf","nature":"modest","moves":["psychic","moonblast","dazzlinggleam","psyshock"]}"#,
    r#"{"species":"kingambit","level":50,"ability":"supremeoverlord","item":"blackglasses","nature":"adamant","moves":["kowtowcleave","ironhead","suckerpunch","protect"]}"#,
    r#"{"species":"rillaboom","level":50,"ability":"grassysurge","item":"miracleseed","nature":"adamant","moves":["grassyglide","woodhammer","highhorsepower","protect"]}"#,
    r#"{"species":"torkoal","level":50,"ability":"drought","item":"charcoal","nature":"quiet","moves":["flamethrower","earthpower","bodypress","protect"]}"#,
    r#"{"species":"venusaur","level":50,"ability":"chlorophyll","item":"lifeorb","nature":"modest","moves":["leafstorm","sludgebomb","earthpower","protect"]}"#,
    r#"{"species":"politoed","level":50,"ability":"drizzle","item":"choicescarf","nature":"modest","moves":["muddywater","icebeam","hydropump","watergun"]}"#,
    r#"{"species":"drampa","level":50,"ability":"berserk","item":"leftovers","nature":"modest","moves":["dragonpulse","hypervoice","flamethrower","protect"]}"#,
    r#"{"species":"arcanine","level":50,"ability":"intimidate","item":"sitrusberry","nature":"adamant","moves":["flareblitz","extremespeed","willowisp","protect"]}"#,
];

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn team(rng: &mut Lcg) -> String {
    let mut picks: Vec<usize> = Vec::new();
    while picks.len() < 4 {
        let i = rng.below(POOL.len());
        if !picks.contains(&i) {
            picks.push(i);
        }
    }
    format!("[{}]", picks.iter().map(|&i| POOL[i]).collect::<Vec<_>>().join(","))
}

fn position(rng: &mut Lcg) -> Battle {
    let mut b = Battle::new(
        BattleConfig { format: Format::Doubles, seed: rng.next() },
        TeamBuilder::from_json(&team(rng)).unwrap(),
        TeamBuilder::from_json(&team(rng)).unwrap(),
    );
    // Half the positions are endgames: the bench is down, so a KO can end
    // the battle mid-turn.
    let endgame = rng.below(2) == 0;
    for side in [&mut b.p1, &mut b.p2] {
        let active: Vec<usize> = side.active.iter().map(|&a| a as usize).collect();
        for (k, m) in side.team.iter_mut().enumerate() {
            if endgame && !active.contains(&k) {
                m.current_hp = 0;
                m.fainted = true;
                continue;
            }
            // Full HP a third of the time (Sash / Multiscale live), else 5-99%.
            if rng.below(3) != 0 {
                m.current_hp = ((m.stats.hp as u64 * (5 + rng.below(95)) as u64) / 100).max(1) as u16;
            }
        }
    }
    b.rehydrate_caches();
    b
}

fn dist(f: &OutcomeFrontier) -> HashMap<u64, f64> {
    let mut m = HashMap::new();
    for o in &f.outcomes {
        *m.entry(o.hash).or_default() += o.prob;
    }
    m
}

fn l1(a: &OutcomeFrontier, b: &OutcomeFrontier) -> f64 {
    let (da, db) = (dist(a), dist(b));
    let mut d = 0.0;
    for (k, v) in &da {
        d += (v - db.get(k).copied().unwrap_or(0.0)).abs();
    }
    for (k, v) in &db {
        if !da.contains_key(k) {
            d += v.abs();
        }
    }
    d
}

/// Run `cells` random cells; returns (engaged, refused) counts. Outcome
/// classes are switched off: factoring is defined over (and engages only
/// with) the per-site expansions.
fn fuzz(seed: u64, cells: usize, cap: u64) -> (usize, usize) {
    vgc_solver::classes::set_outcome_classes_disabled(true);
    let mut rng = Lcg(seed);
    let (mut engaged, mut refused, mut done) = (0, 0, 0);
    let mut bails: HashMap<&'static str, usize> = HashMap::new();
    while done < cells {
        let b = position(&mut rng);
        let rows = joint_actions(&b, SideRef::P1);
        let cols = joint_actions(&b, SideRef::P2);
        for k in 0..4 {
            // Half the cells: the first of up to 64 random cells the gate
            // accepts (so the tensor path is exercised often); the rest
            // uniform.
            let mut pick = (&rows[rng.below(rows.len())], &cols[rng.below(cols.len())]);
            if k % 2 == 0 {
                for _ in 0..64 {
                    let cand = (&rows[rng.below(rows.len())], &cols[rng.below(cols.len())]);
                    if classify_factorability(&b, cand.0, cand.1) == Factorability::FullyFactor {
                        pick = cand;
                        break;
                    }
                }
            }
            let (r, c) = pick;
            let rec_seed = rng.next();
            set_joint_collapse_disabled(true);
            let reference = enumerate_outcomes_bounded(&b, r, c, rec_seed, LOSSLESS, Some(cap));
            set_joint_collapse_disabled(false);
            let Ok(reference) = reference else { continue };
            done += 1;
            let (f, rep) = enumerate_outcomes_factored_report(&b, r, c, rec_seed, LOSSLESS);
            match rep.bail {
                None => {
                    engaged += 1;
                    let d = l1(&f, &reference);
                    assert!(d < 1e-9, "factored != flat: L1 {d}\nP1 {r:?}\nP2 {c:?}\n{rep:?}\nbattle {}", serde_json::to_string(&b).unwrap());
                    for o in &f.outcomes {
                        assert_eq!(o.hash, o.battle.canonical_hash());
                    }
                }
                Some(FactorBail::Budget) => unreachable!("no budget installed"),
                Some(bail) => {
                    refused += 1;
                    *bails.entry(bail.as_str()).or_default() += 1;
                    let default = enumerate_outcomes_with(&b, r, c, rec_seed, LOSSLESS);
                    assert!(l1(&f, &default) < 1e-12, "fallback must be the default frontier");
                }
            }
        }
    }
    eprintln!("seed {seed:#x}: engaged {engaged} refused {refused} {bails:?}");
    (engaged, refused)
}

#[test]
fn factored_matches_flat_on_random_cells() {
    let (engaged, refused) = fuzz(0x5EED_FAC7, 80, 4_096);
    assert!(engaged >= 2, "anti-vacuous: tensor engaged on only {engaged} cells ({refused} refused)");
}

#[test]
#[ignore]
fn factored_matches_flat_on_many_random_cells() {
    let mut tot = (0, 0);
    for s in 0..20u64 {
        let (e, r) = fuzz(0xFAC7_0000 + s, 200, 50_000);
        tot = (tot.0 + e, tot.1 + r);
    }
    eprintln!("engaged {} refused {}", tot.0, tot.1);
    assert!(tot.0 >= 200);
}
