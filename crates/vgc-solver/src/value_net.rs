//! State-only value net for the solver's leaf (docs/solver/value-net.md).
//!
//! Two halves:
//!
//! - [`encode`]: `Battle` -> fixed-size features, no protocol history. Each of
//!   the 12 mon tokens (6 per side: active a, active b, then the living bench
//!   in team order) carries [`CAT_PER_MON`] categorical ids and
//!   [`NUM_PER_MON`] floats; [`N_GLOBAL`] floats cover side conditions and the
//!   field. Fainted mons are empty tokens.
//! - [`ValueNet`]: a small DeepSets-style net, weights loaded from the flat
//!   file `tools/value-net/export.py` writes, evaluated on the CPU in plain
//!   Rust. It is antisymmetric by construction:
//!   `logit(s) = f(p1, p2, g) - f(p2, p1, swap(g))`, so a mirrored position
//!   scores exactly 0 and swapping the sides negates the value.
//!
//! The net sees the full state of both sides, hidden information included:
//! inside a solver over determinized worlds that is what a leaf gets.

use vgc_engine_core::data;
use vgc_engine_core::{Battle, Pokemon, Side, SideRef, Status, Terrain, VolatileKind, Weather};

/// Bump when the feature layout changes; the weight file must match.
pub const FEATURE_VERSION: u32 = 1;
pub const MONS_PER_SIDE: usize = 6;
pub const N_MONS: usize = 2 * MONS_PER_SIDE;
pub const CAT_PER_MON: usize = 20;
pub const NUM_PER_MON: usize = 32;
pub const N_GLOBAL: usize = 64;
/// Floats per side block at the start of the global vector (p1, then p2).
pub const SIDE_GLOBAL: usize = 16;
pub const N_CAT: usize = N_MONS * CAT_PER_MON;
pub const N_NUM: usize = N_MONS * NUM_PER_MON + N_GLOBAL;

/// Embedding tables, in order. Column `c` of a mon token reads table
/// `CAT_TABLE[c]`.
pub const TABLE_NAMES: [&str; 9] = ["species", "item", "ability", "move", "type", "tera", "status", "role", "volatile"];
pub const CAT_TABLE: [u8; CAT_PER_MON] = [0, 1, 2, 3, 3, 3, 3, 4, 4, 5, 6, 7, 8, 8, 8, 8, 8, 8, 8, 8];
const T_TYPE: usize = 19; // 0 none + 18 types
const T_TERA: usize = 20; // 0 none + 18 types + stellar
const T_STATUS: usize = 7;
const T_ROLE: usize = 4; // 0 empty, 1 active a, 2 active b, 3 bench
const T_VOLATILE: usize = 65; // 0 none + kind as u8 + 1 (VolatileKind fits a u64 bitmask)

/// Rows per table for the engine build this was compiled with (row 0 = none).
pub fn table_sizes() -> [usize; 9] {
    [
        data::SPECIES.len() + 1,
        data::ITEMS.len() + 1,
        data::ABILITIES.len() + 1,
        data::MOVES.len() + 1,
        T_TYPE,
        T_TERA,
        T_STATUS,
        T_ROLE,
        T_VOLATILE,
    ]
}

/// Engine slug for row `row` (>= 1) of a dex-backed table (0..=3), so a
/// weight file can be remapped onto a later dex build.
pub fn table_slug(table: usize, row: usize) -> &'static str {
    let i = row - 1;
    match table {
        0 => data::SPECIES[i].slug,
        1 => data::ITEMS[i].slug,
        2 => data::ABILITIES[i].slug,
        3 => data::MOVES[i].slug,
        _ => "",
    }
}

/// Layout and vocabulary of this engine build, for training and export:
/// sizes, the column -> table map, and the slugs of the dex-backed tables.
pub fn spec_json() -> serde_json::Value {
    let sizes = table_sizes();
    let mut tables = serde_json::Map::new();
    for (t, name) in TABLE_NAMES.iter().enumerate() {
        let mut e = serde_json::json!({"rows": sizes[t]});
        if t <= 3 {
            e["slugs"] = (1..sizes[t]).map(|r| table_slug(t, r)).collect::<Vec<_>>().into();
        }
        tables.insert(name.to_string(), e);
    }
    serde_json::json!({
        "feature_version": FEATURE_VERSION,
        "mons_per_side": MONS_PER_SIDE, "n_mons": N_MONS, "cat_per_mon": CAT_PER_MON,
        "num_per_mon": NUM_PER_MON, "n_global": N_GLOBAL, "side_global": SIDE_GLOBAL,
        "n_cat": N_CAT, "n_num": N_NUM, "table_names": TABLE_NAMES, "cat_table": CAT_TABLE,
        "tables": tables,
    })
}

#[inline]
fn id16(id: u16) -> i32 {
    if id == u16::MAX { 0 } else { id as i32 + 1 }
}

#[inline]
fn type_row(t: u8) -> i32 {
    if (t as usize) < T_TYPE - 1 { t as i32 + 1 } else { 0 }
}

fn status_row(s: Status) -> i32 {
    match s {
        Status::None => 0,
        Status::Sleep => 1,
        Status::Freeze => 2,
        Status::Paralysis => 3,
        Status::Burn => 4,
        Status::Poison => 5,
        Status::Toxic => 6,
    }
}

#[inline]
fn clip01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

fn encode_mon(m: &Pokemon, role: i32, cats: &mut [i32], nums: &mut [f32]) {
    cats[0] = id16(m.species_id);
    cats[1] = id16(m.item_id);
    cats[2] = id16(m.effective_ability_id());
    for k in 0..4 {
        cats[3 + k] = id16(m.moves[k]);
    }
    let (types, n) = m.effective_types();
    cats[7] = if n >= 1 { type_row(types[0]) } else { 0 };
    cats[8] = if n >= 2 { type_row(types[1]) } else { 0 };
    cats[9] = match m.tera_type {
        t if (t as usize) < T_TYPE - 1 => t as i32 + 1,
        // Stellar is stored as 18 in some paths; 255 = none assigned.
        18 => 19,
        _ => 0,
    };
    cats[10] = status_row(m.status);
    cats[11] = role;
    let nv = (m.volatiles.len as usize).min(8);
    for k in 0..nv {
        cats[12 + k] = (m.volatiles.items[k].kind as u8 as i32 + 1).min(T_VOLATILE as i32 - 1);
    }

    let max_hp = m.stats.hp.max(1) as f32;
    nums[0] = 1.0;
    nums[1] = clip01(m.current_hp as f32 / max_hp);
    nums[2] = m.stats.hp as f32 / 200.0;
    nums[3] = m.stats.atk as f32 / 200.0;
    nums[4] = m.stats.def as f32 / 200.0;
    nums[5] = m.stats.spa as f32 / 200.0;
    nums[6] = m.stats.spd as f32 / 200.0;
    nums[7] = m.stats.spe as f32 / 200.0;
    for k in 0..7 {
        nums[8 + k] = m.boosts[k] as f32 / 6.0;
    }
    for k in 0..4 {
        if m.moves[k] != u16::MAX {
            let mx = m.max_pp(k).max(1) as f32;
            nums[15 + k] = clip01(m.pp[k] as f32 / mx);
        }
    }
    nums[19] = m.terastallized as u8 as f32;
    let active = role == 1 || role == 2;
    nums[20] = (active && m.turns_active == 0) as u8 as f32;
    nums[21] = (m.turns_active.min(5)) as f32 / 5.0;
    nums[22] = clip01(m.substitute_hp() as f32 / max_hp);
    nums[23] = m.must_recharge as u8 as f32;
    nums[24] = (m.charging_turns > 0) as u8 as f32;
    nums[25] = (m.semi_invuln > 0) as u8 as f32;
    nums[26] = m.level as f32 / 100.0;
    nums[27] = (active && m.move_actions == 0) as u8 as f32;
    nums[28] = (m.lockin_turns > 0) as u8 as f32;
    nums[29] = m.ability_suppressed as u8 as f32;
    nums[30] = m.volatiles.get(VolatileKind::ToxicCounter).map_or(0.0, |v| (v.payload as f32 / 15.0).min(1.0));
    nums[31] = 0.0;
}

fn encode_side(side: &Side, n_active: usize, cats: &mut [i32], nums: &mut [f32]) {
    let mut used = [false; 8];
    for slot in 0..n_active {
        let idx = side.active[slot] as usize;
        if idx < side.team.len() {
            used[idx] = true;
            let m = &side.team[idx];
            if m.is_alive() {
                encode_mon(m, slot as i32 + 1, &mut cats[slot * CAT_PER_MON..][..CAT_PER_MON], &mut nums[slot * NUM_PER_MON..][..NUM_PER_MON]);
            }
        }
    }
    let mut tok = 2;
    for (i, m) in side.team.iter().enumerate() {
        if tok >= MONS_PER_SIDE {
            break;
        }
        if i < used.len() && used[i] || !m.is_alive() {
            continue;
        }
        encode_mon(m, 3, &mut cats[tok * CAT_PER_MON..][..CAT_PER_MON], &mut nums[tok * NUM_PER_MON..][..NUM_PER_MON]);
        tok += 1;
    }
}

fn encode_side_global(side: &Side, g: &mut [f32]) {
    let c = &side.conditions;
    g[0] = c.tailwind_turns as f32 / 4.0;
    g[1] = c.reflect_turns as f32 / 5.0;
    g[2] = c.light_screen_turns as f32 / 5.0;
    g[3] = c.aurora_veil_turns as f32 / 5.0;
    g[4] = c.safeguard_turns as f32 / 5.0;
    g[5] = c.mist_turns as f32 / 5.0;
    g[6] = c.wide_guard_this_turn as u8 as f32;
    g[7] = c.quick_guard_this_turn as u8 as f32;
    g[8] = c.stealth_rock as u8 as f32;
    g[9] = c.spikes_layers as f32 / 3.0;
    g[10] = c.toxic_spikes_layers as f32 / 2.0;
    g[11] = c.sticky_web as u8 as f32;
    g[12] = c.tera_used as u8 as f32;
    g[13] = c.mega_used as u8 as f32;
    g[14] = side.team.iter().filter(|m| m.is_alive()).count() as f32 / 6.0;
    g[15] = side.team.len() as f32 / 6.0;
}

/// Write `b`'s features into `cats` (len [`N_CAT`]) and `nums` (len [`N_NUM`]).
/// Every element is written (empty tokens are zero).
pub fn encode(b: &Battle, cats: &mut [i32], nums: &mut [f32]) {
    assert!(cats.len() == N_CAT && nums.len() == N_NUM, "value_net::encode: buffer sizes");
    cats.fill(0);
    nums.fill(0.0);
    let n_active = b.format().active_count();
    let half_c = MONS_PER_SIDE * CAT_PER_MON;
    let half_n = MONS_PER_SIDE * NUM_PER_MON;
    let (c1, c2) = cats.split_at_mut(half_c);
    let (n1, rest) = nums.split_at_mut(half_n);
    let (n2, g) = rest.split_at_mut(half_n);
    encode_side(&b.p1, n_active, c1, n1);
    encode_side(&b.p2, n_active, c2, n2);
    encode_side_global(&b.p1, &mut g[0..SIDE_GLOBAL]);
    encode_side_global(&b.p2, &mut g[SIDE_GLOBAL..2 * SIDE_GLOBAL]);
    let f = &mut g[2 * SIDE_GLOBAL..];
    let w = match b.weather {
        Weather::None => 0,
        Weather::Rain => 1,
        Weather::Sun => 2,
        Weather::Sand => 3,
        Weather::Snow => 4,
        Weather::DeltaStream => 5,
    };
    f[w] = 1.0;
    f[6] = b.weather_turns as f32 / 8.0;
    f[7] = (b.primal_weather_src != 255) as u8 as f32;
    let t = match b.terrain {
        Terrain::None => 0,
        Terrain::Electric => 1,
        Terrain::Grassy => 2,
        Terrain::Psychic => 3,
        Terrain::Misty => 4,
    };
    f[8 + t] = 1.0;
    f[13] = b.terrain_turns as f32 / 8.0;
    f[14] = b.trick_room_turns as f32 / 5.0;
    f[15] = b.gravity_turns as f32 / 5.0;
    f[16] = b.magic_room_turns as f32 / 5.0;
    f[17] = b.wonder_room_turns as f32 / 5.0;
    f[18] = (b.fairy_lock_turns > 0) as u8 as f32;
    f[19] = (b.turn().min(30)) as f32 / 30.0;
    f[20] = b.needs_replacements() as u8 as f32;
}

// ---------------------------------------------------------------------------
// The net
// ---------------------------------------------------------------------------

const MAGIC: &[u8; 8] = b"VGCVNET1";

/// A loaded value net. Immutable; [`ValueNet::value`] needs a [`Scratch`].
#[derive(Debug, Clone)]
pub struct ValueNet {
    h1: usize,
    d: usize,
    h2: usize,
    h3: usize,
    /// Per table: rows x h1, row-major.
    tables: Vec<Vec<f32>>,
    /// Per table: engine row -> model row (0 when the model never saw it).
    remap: Vec<Vec<u32>>,
    w_num: Vec<f32>, // NUM_PER_MON x h1
    b1: Vec<f32>,
    w2: Vec<f32>, // h1 x d
    b2: Vec<f32>,
    wt1: Vec<f32>, // (6d + N_GLOBAL) x h2
    bt1: Vec<f32>,
    wt2: Vec<f32>, // h2 x h3
    bt2: Vec<f32>,
    wo: Vec<f32>, // h3
    bo: f32,
    /// Free-form provenance from the weight file (run name, data window).
    pub meta: String,
    /// Hex SHA-256 of the weight file's bytes (a policy head names its trunk by it).
    pub file_sha256: String,
}

/// The frozen trunk's features for one state ([`ValueNet::trunk_parts`]):
/// `e` per token (`N_MONS x d`, zero for empty tokens), `sides` = P1's then
/// P2's `[sum(actives), max(actives), sum(bench)]` (`2 x 3d`), the globals
/// `g` and their side-swapped copy `gs` (P2's view), as the trunk feeds them.
#[derive(Debug, Clone, Default)]
pub struct TrunkParts {
    pub d: usize,
    pub e: Vec<f32>,
    pub sides: Vec<f32>,
    pub g: Vec<f32>,
    pub gs: Vec<f32>,
}

/// Per-caller working memory for [`ValueNet::logit_encoded`].
#[derive(Debug, Clone)]
pub struct Scratch {
    cats: Vec<i32>,
    nums: Vec<f32>,
    h: Vec<f32>,
    e: Vec<f32>,
    x: Vec<f32>,
    t1: Vec<f32>,
    t2: Vec<f32>,
}

#[inline(always)]
fn axpy(out: &mut [f32], a: f32, row: &[f32]) {
    for (o, r) in out.iter_mut().zip(row) {
        *o += a * r;
    }
}

#[inline(always)]
pub(crate) fn add(out: &mut [f32], row: &[f32]) {
    for (o, r) in out.iter_mut().zip(row) {
        *o += r;
    }
}

#[inline(always)]
pub(crate) fn relu(v: &mut [f32]) {
    for x in v {
        *x = x.max(0.0);
    }
}

/// `out = b + x · W` (W is `x.len() x out.len()`, row-major). Zero inputs are
/// skipped: most features are sparse.
#[inline(always)]
pub(crate) fn matvec(out: &mut [f32], b: &[f32], x: &[f32], w: &[f32]) {
    let n = out.len();
    out.copy_from_slice(b);
    for (i, &xi) in x.iter().enumerate() {
        if xi != 0.0 {
            axpy(out, xi, &w[i * n..(i + 1) * n]);
        }
    }
}

impl ValueNet {
    pub fn new_scratch(&self) -> Scratch {
        Scratch {
            cats: vec![0; N_CAT],
            nums: vec![0.0; N_NUM],
            h: vec![0.0; self.h1],
            e: vec![0.0; N_MONS * self.d],
            x: vec![0.0; 2 * (6 * self.d + N_GLOBAL)],
            t1: vec![0.0; self.h2],
            t2: vec![0.0; self.h3],
        }
    }

    /// Load a weight file (`tools/value-net/export.py`).
    pub fn load(path: &std::path::Path) -> Result<ValueNet, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_bytes(&bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<ValueNet, String> {
        if bytes.len() < 12 || &bytes[..8] != MAGIC {
            return Err("value net: bad magic".into());
        }
        let hlen = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let header: serde_json::Value =
            serde_json::from_slice(bytes.get(12..12 + hlen).ok_or("value net: short header")?).map_err(|e| format!("value net header: {e}"))?;
        let fv = header["feature_version"].as_u64().unwrap_or(0) as u32;
        if fv != FEATURE_VERSION {
            return Err(format!("value net: feature_version {fv}, engine encodes {FEATURE_VERSION}"));
        }
        let dim = |k: &str| header["dims"][k].as_u64().map(|v| v as usize).ok_or(format!("value net: dims.{k}"));
        let (h1, d, h2, h3) = (dim("h1")?, dim("d")?, dim("h2")?, dim("h3")?);
        let mut off = 12 + hlen;
        let mut take = |name: &str, n: usize| -> Result<Vec<f32>, String> {
            let end = off + 4 * n;
            let raw = bytes.get(off..end).ok_or(format!("value net: tensor {name} truncated"))?;
            off = end;
            Ok(raw.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect())
        };
        let sizes_now = table_sizes();
        let mut tables = Vec::with_capacity(9);
        let mut remap = Vec::with_capacity(9);
        for (t, name) in TABLE_NAMES.iter().enumerate() {
            let rows = header["tables"][name]["rows"].as_u64().ok_or(format!("value net: tables.{name}.rows"))? as usize;
            tables.push(take(name, rows * h1)?);
            let map: Vec<u32> = if t <= 3 {
                let slugs = header["tables"][name]["slugs"].as_array().ok_or(format!("value net: tables.{name}.slugs"))?;
                if slugs.len() + 1 != rows {
                    return Err(format!("value net: {name} has {rows} rows, {} slugs", slugs.len()));
                }
                let mut by_slug = std::collections::HashMap::with_capacity(slugs.len());
                for (k, s) in slugs.iter().enumerate() {
                    by_slug.insert(s.as_str().unwrap_or(""), k as u32 + 1);
                }
                (0..sizes_now[t]).map(|r| if r == 0 { 0 } else { by_slug.get(table_slug(t, r)).copied().unwrap_or(0) }).collect()
            } else {
                if rows != sizes_now[t] {
                    return Err(format!("value net: {name} has {rows} rows, engine {}", sizes_now[t]));
                }
                (0..rows as u32).collect()
            };
            remap.push(map);
        }
        let w_num = take("w_num", NUM_PER_MON * h1)?;
        let b1 = take("b1", h1)?;
        let w2 = take("w2", h1 * d)?;
        let b2 = take("b2", d)?;
        let wt1 = take("wt1", (6 * d + N_GLOBAL) * h2)?;
        let bt1 = take("bt1", h2)?;
        let wt2 = take("wt2", h2 * h3)?;
        let bt2 = take("bt2", h3)?;
        let wo = take("wo", h3)?;
        let bo = take("bo", 1)?[0];
        if off != bytes.len() {
            return Err(format!("value net: {} trailing bytes", bytes.len() - off));
        }
        let meta = header.get("meta").map(|m| m.to_string()).unwrap_or_default();
        Ok(ValueNet { h1, d, h2, h3, tables, remap, w_num, b1, w2, b2, wt1, bt1, wt2, bt2, wo, bo, meta, file_sha256: crate::policy_net::sha256_hex(bytes) })
    }

    /// Weights in the net (for reports).
    pub fn param_count(&self) -> usize {
        self.tables.iter().map(Vec::len).sum::<usize>()
            + self.w_num.len() + self.b1.len() + self.w2.len() + self.b2.len()
            + self.wt1.len() + self.bt1.len() + self.wt2.len() + self.bt2.len() + self.wo.len() + 1
    }

    #[inline(always)]
    fn trunk(&self, x: &[f32], t1: &mut [f32], t2: &mut [f32]) -> f32 {
        matvec(t1, &self.bt1, x, &self.wt1);
        relu(t1);
        matvec(t2, &self.bt2, t1, &self.wt2);
        relu(t2);
        self.bo + t2.iter().zip(&self.wo).map(|(a, b)| a * b).sum::<f32>()
    }

    /// P1-perspective logit of P1 winning, from encoded features. Uses
    /// AVX2 + FMA when the CPU has them (the workspace builds for baseline
    /// x86-64).
    pub fn logit_encoded(&self, cats: &[i32], nums: &[f32], s: &mut Scratch) -> f32 {
        #[cfg(target_arch = "x86_64")]
        {
            if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
                // SAFETY: the CPU supports AVX2 and FMA (checked just above).
                return unsafe { self.logit_avx2(cats, nums, s) };
            }
        }
        self.logit_impl(cats, nums, s)
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn logit_avx2(&self, cats: &[i32], nums: &[f32], s: &mut Scratch) -> f32 {
        self.logit_impl(cats, nums, s)
    }

    #[inline(always)]
    fn logit_impl(&self, cats: &[i32], nums: &[f32], s: &mut Scratch) -> f32 {
        self.embed(cats, nums, s);
        let (xa, xb) = s.x.split_at(6 * self.d + N_GLOBAL);
        let fa = self.trunk(xa, &mut s.t1, &mut s.t2);
        let fb = self.trunk(xb, &mut s.t1, &mut s.t2);
        fa - fb
    }

    /// Per-token embeddings into `s.e` (tokens with `present = false` are
    /// left stale) and both orientations of the trunk input into `s.x`:
    /// `[side p1, side p2, g]` then `[side p2, side p1, swap(g)]`, each side
    /// `[sum(actives), max(actives), sum(bench)]`.
    #[inline(always)]
    fn embed(&self, cats: &[i32], nums: &[f32], s: &mut Scratch) -> [bool; N_MONS] {
        let (h1, d) = (self.h1, self.d);
        let mut present = [false; N_MONS];
        for m in 0..N_MONS {
            let num = &nums[m * NUM_PER_MON..(m + 1) * NUM_PER_MON];
            if num[0] == 0.0 {
                continue;
            }
            present[m] = true;
            let h = &mut s.h[..];
            matvec(h, &self.b1, num, &self.w_num);
            let cat = &cats[m * CAT_PER_MON..(m + 1) * CAT_PER_MON];
            for (c, &v) in cat.iter().enumerate() {
                if v <= 0 {
                    continue;
                }
                let t = CAT_TABLE[c] as usize;
                let row = self.remap[t].get(v as usize).copied().unwrap_or(0) as usize;
                if row != 0 {
                    add(h, &self.tables[t][row * h1..(row + 1) * h1]);
                }
            }
            relu(h);
            let e = &mut s.e[m * d..(m + 1) * d];
            matvec(e, &self.b2, h, &self.w2);
            relu(e);
        }
        // Side vectors: [sum(actives), max(actives), sum(bench)].
        let sv = 3 * d;
        let g = &nums[N_MONS * NUM_PER_MON..];
        let (xa, xb) = s.x.split_at_mut(6 * d + N_GLOBAL);
        for side in 0..2 {
            let base = side * MONS_PER_SIDE;
            let out = &mut xa[side * sv..(side + 1) * sv];
            out.fill(0.0);
            let mut any = false;
            for m in base..base + 2 {
                if !present[m] {
                    continue;
                }
                let e = &s.e[m * d..(m + 1) * d];
                add(&mut out[..d], e);
                if any {
                    for (o, &v) in out[d..2 * d].iter_mut().zip(e) {
                        *o = o.max(v);
                    }
                } else {
                    out[d..2 * d].copy_from_slice(e);
                    any = true;
                }
            }
            for m in base + 2..base + MONS_PER_SIDE {
                if present[m] {
                    add(&mut out[2 * d..], &s.e[m * d..(m + 1) * d]);
                }
            }
        }
        xa[6 * d..].copy_from_slice(g);
        // Swapped orientation.
        xb[..sv].copy_from_slice(&xa[sv..2 * sv]);
        xb[sv..2 * sv].copy_from_slice(&xa[..sv]);
        xb[6 * d..6 * d + SIDE_GLOBAL].copy_from_slice(&g[SIDE_GLOBAL..2 * SIDE_GLOBAL]);
        xb[6 * d + SIDE_GLOBAL..6 * d + 2 * SIDE_GLOBAL].copy_from_slice(&g[..SIDE_GLOBAL]);
        xb[6 * d + 2 * SIDE_GLOBAL..].copy_from_slice(&g[2 * SIDE_GLOBAL..]);
        present
    }

    /// Embedding width `d` (per-token vector).
    pub fn d(&self) -> usize {
        self.d
    }

    /// The trunk's intermediate features for `b` (what a head on the frozen
    /// trunk reads), computed exactly as [`Self::logit`] computes them.
    pub fn trunk_parts(&self, b: &Battle, s: &mut Scratch, out: &mut TrunkParts) {
        let (mut cats, mut nums) = (std::mem::take(&mut s.cats), std::mem::take(&mut s.nums));
        encode(b, &mut cats, &mut nums);
        self.trunk_parts_encoded(&cats, &nums, s, out);
        s.cats = cats;
        s.nums = nums;
    }

    /// [`Self::trunk_parts`] from encoded features.
    pub fn trunk_parts_encoded(&self, cats: &[i32], nums: &[f32], s: &mut Scratch, out: &mut TrunkParts) {
        let d = self.d;
        let present = self.embed_dispatch(cats, nums, s);
        out.d = d;
        out.e.resize(N_MONS * d, 0.0);
        for m in 0..N_MONS {
            let dst = &mut out.e[m * d..(m + 1) * d];
            if present[m] { dst.copy_from_slice(&s.e[m * d..(m + 1) * d]) } else { dst.fill(0.0) }
        }
        let w = 6 * d + N_GLOBAL;
        out.sides.clear();
        out.sides.extend_from_slice(&s.x[..6 * d]);
        out.g.clear();
        out.g.extend_from_slice(&s.x[6 * d..w]);
        out.gs.clear();
        out.gs.extend_from_slice(&s.x[w + 6 * d..2 * w]);
    }

    fn embed_dispatch(&self, cats: &[i32], nums: &[f32], s: &mut Scratch) -> [bool; N_MONS] {
        #[cfg(target_arch = "x86_64")]
        {
            if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
                // SAFETY: the CPU supports AVX2 and FMA (checked just above).
                return unsafe { self.embed_avx2(cats, nums, s) };
            }
        }
        self.embed(cats, nums, s)
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn embed_avx2(&self, cats: &[i32], nums: &[f32], s: &mut Scratch) -> [bool; N_MONS] {
        self.embed(cats, nums, s)
    }

    /// P1-perspective logit of P1 winning.
    pub fn logit(&self, b: &Battle, s: &mut Scratch) -> f32 {
        let (mut cats, mut nums) = (std::mem::take(&mut s.cats), std::mem::take(&mut s.nums));
        encode(b, &mut cats, &mut nums);
        let z = self.logit_encoded(&cats, &nums, s);
        s.cats = cats;
        s.nums = nums;
        z
    }

    /// Solver leaf value: P1's expected payoff in `[-1, 1]`
    /// (`2 * P(P1 wins) - 1`); terminal states score exactly, like
    /// [`crate::hp_ratio_leaf`].
    pub fn value(&self, b: &Battle, s: &mut Scratch) -> f64 {
        if let Some(w) = b.winner() {
            return match w {
                Some(SideRef::P1) => 1.0,
                Some(SideRef::P2) => -1.0,
                None => 0.0,
            };
        }
        (0.5 * self.logit(b, s) as f64).tanh()
    }

    /// A scalar leaf closure for the recursive solver
    /// (`endgame_solve_anytime(&b, &cfg, net.leaf(), ...)`).
    pub fn leaf(&self) -> impl FnMut(&Battle) -> f64 + '_ {
        let mut s = self.new_scratch();
        move |b: &Battle| self.value(b, &mut s)
    }
}

/// The net as a [`crate::BatchLeafEval`] for the single-ply matrix game
/// ([`crate::solve_turn`]).
pub fn batch_leaf(net: std::sync::Arc<ValueNet>) -> crate::BatchLeafEval {
    let mut s = net.new_scratch();
    Box::new(move |states: &[&Battle]| states.iter().map(|b| net.value(b, &mut s)).collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use vgc_engine_core::{BattleConfig, Format, TeamBuilder};

    pub(crate) const P1: &str = r#"[
        {"species":"garchomp","level":50,"ability":"roughskin","item":"lifeorb","nature":"adamant","moves":["earthquake","dragonclaw","aerialace","ironhead"]},
        {"species":"pelipper","level":50,"ability":"drizzle","item":"focussash","nature":"modest","moves":["hurricane","weatherball","tailwind","airslash"]},
        {"species":"incineroar","level":50,"ability":"intimidate","item":"sitrusberry","nature":"careful","moves":["fakeout","flareblitz","knockoff","partingshot"]}
    ]"#;
    pub(crate) const P2: &str = r#"[
        {"species":"pikachu","level":50,"ability":"static","item":"focussash","nature":"hardy","moves":["thunderbolt","quickattack","grassknot","feint"]},
        {"species":"fluttermane","level":50,"ability":"protosynthesis","item":"choicespecs","nature":"timid","moves":["moonblast","shadowball","dazzlinggleam","mysticalfire"]}
    ]"#;

    pub(crate) fn battle(a: &str, b: &str) -> Battle {
        let cfg = BattleConfig { format: Format::Doubles, seed: 7 };
        Battle::new(cfg, TeamBuilder::from_json(a).unwrap(), TeamBuilder::from_json(b).unwrap())
    }

    /// A weight file with deterministic pseudo-random weights.
    pub(crate) fn synthetic(h1: usize, d: usize, h2: usize, h3: usize, drop_species: Option<&str>) -> Vec<u8> {
        let spec = spec_json();
        let mut tables = spec["tables"].clone();
        if let Some(s) = drop_species {
            // Rename one slug so it no longer matches the engine's.
            for v in tables["species"]["slugs"].as_array_mut().unwrap() {
                if v == s {
                    *v = "not-a-mon".into();
                }
            }
        }
        let header = serde_json::json!({"feature_version": FEATURE_VERSION, "dims": {"h1": h1, "d": d, "h2": h2, "h3": h3}, "tables": tables});
        let hb = header.to_string().into_bytes();
        let n: usize = table_sizes().iter().sum::<usize>() * h1 + NUM_PER_MON * h1 + h1 + h1 * d + d + (6 * d + N_GLOBAL) * h2 + h2 + h2 * h3 + h3 + h3 + 1;
        let mut out = MAGIC.to_vec();
        out.extend((hb.len() as u32).to_le_bytes());
        out.extend(hb);
        let mut x: u64 = 0x9e3779b97f4a7c15;
        for _ in 0..n {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let v = ((x >> 40) as f32 / (1u64 << 24) as f32 - 0.5) * 0.3;
            out.extend(v.to_le_bytes());
        }
        out
    }

    #[test]
    fn encode_layout() {
        let b = battle(P1, P2);
        let (mut c, mut n) = (vec![0; N_CAT], vec![0.0; N_NUM]);
        encode(&b, &mut c, &mut n);
        let present: Vec<f32> = (0..N_MONS).map(|m| n[m * NUM_PER_MON]).collect();
        assert_eq!(present, vec![1., 1., 1., 0., 0., 0., 1., 1., 0., 0., 0., 0.]);
        // Roles: active a, active b, bench.
        assert_eq!([c[11], c[CAT_PER_MON + 11], c[2 * CAT_PER_MON + 11]], [1, 2, 3]);
        assert_eq!(table_slug(0, c[0] as usize), "garchomp");
        assert_eq!(table_slug(0, c[6 * CAT_PER_MON] as usize), "pikachu");
        assert_eq!(n[1], 1.0); // full HP
        assert!(n[N_MONS * NUM_PER_MON + 2 * SIDE_GLOBAL] == 1.0 || b.weather != Weather::None);
    }

    #[test]
    fn swapping_sides_negates_the_value() {
        let net = ValueNet::from_bytes(&synthetic(32, 16, 32, 16, None)).unwrap();
        let mut s = net.new_scratch();
        let b = battle(P1, P2);
        let mut sw = b.clone();
        std::mem::swap(&mut sw.p1, &mut sw.p2);
        let (v, w) = (net.value(&b, &mut s), net.value(&sw, &mut s));
        assert!(v.abs() > 1e-4, "degenerate synthetic net");
        assert!((v + w).abs() < 1e-5, "{v} vs {w}");
        let mirror = battle(P1, P1);
        assert!(net.value(&mirror, &mut s).abs() < 1e-6);
    }

    #[test]
    fn unknown_slug_maps_to_the_none_row() {
        let b = battle(P1, P2);
        let full = ValueNet::from_bytes(&synthetic(32, 16, 32, 16, None)).unwrap();
        let dropped = ValueNet::from_bytes(&synthetic(32, 16, 32, 16, Some("pikachu"))).unwrap();
        let (mut s1, mut s2) = (full.new_scratch(), dropped.new_scratch());
        assert_ne!(full.logit(&b, &mut s1), dropped.logit(&b, &mut s2));
        // Zero Pikachu's species row in `full`: now it equals `dropped`.
        let mut z = full.clone();
        let row = (0..data::SPECIES.len()).find(|&i| data::SPECIES[i].slug == "pikachu").unwrap() + 1;
        z.tables[0][row * 32..(row + 1) * 32].fill(0.0);
        assert!((z.logit(&b, &mut s1) - dropped.logit(&b, &mut s2)).abs() < 1e-6);
    }

    #[test]
    fn rejects_bad_files() {
        let mut f = synthetic(8, 8, 8, 8, None);
        assert!(ValueNet::from_bytes(&f[..f.len() - 4]).is_err());
        f.push(0);
        assert!(ValueNet::from_bytes(&f).is_err());
        assert!(ValueNet::from_bytes(b"nope").is_err());
    }

    #[test]
    fn terminal_states_score_exactly() {
        let net = ValueNet::from_bytes(&synthetic(8, 8, 8, 8, None)).unwrap();
        let mut s = net.new_scratch();
        let mut b = battle(P1, P2);
        b.set_ended(Some(SideRef::P2));
        assert_eq!(net.value(&b, &mut s), -1.0);
    }
}
