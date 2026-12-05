//! Policy head on the frozen value-net trunk (docs/solver/policy-net.md).
//!
//! Per side and active slot, every `legal_choices` entry is a candidate with
//! five small-int features ([`candidates`]); a joint action's logit is the
//! sum of its two slots' scores. The torch twin is
//! `tools/value-net/pnet.py`; both must agree exactly.

use std::sync::Arc;

use vgc_engine_core::{data, Battle, Choice, SideRef};

use crate::recursive::{NodeMenu, NodeMenuFn};
use crate::value_net::{add, matvec, relu, table_slug, table_sizes, Scratch, TrunkParts, ValueNet, MONS_PER_SIDE, N_GLOBAL, N_MONS};

/// Candidates kept per slot (more are truncated).
pub const MAXC: usize = 32;
pub const N_KIND: usize = 5;
pub const N_TGT: usize = 4;
/// Bytes of one `.pol` record (`POL_DTYPE` in pnet.py).
pub const POL_RECORD: usize = 4 + 4 + 2 * MAXC * 5 * 2 + 2 * (MAXC * MAXC / 8);

pub const KIND_MOVE: i16 = 0;
pub const KIND_MEGA: i16 = 1;
pub const KIND_TERA: i16 = 2;
pub const KIND_SWITCH: i16 = 3;
pub const KIND_PASS: i16 = 4;

/// One candidate: `[kind, move_row, target_code, rel_tok, move_slot]`.
pub type Cand = [i16; 5];

/// The Pass candidate an empty slot gets.
pub const PASS_CAND: Cand = [KIND_PASS, 0, 0, -1, 4];

#[inline]
fn side_ix(s: SideRef) -> usize {
    if s == SideRef::P1 { 0 } else { 1 }
}

/// Value-net token (0..12) of each team member of `side`, as
/// `value_net::encode_side` lays them out: active slot k at token k (when
/// alive), then the living bench in team order from token 2. `-1` = no token.
pub fn team_tokens(b: &Battle, side: SideRef) -> Vec<i16> {
    let s = b.side(side);
    let base = (side_ix(side) * MONS_PER_SIDE) as i16;
    let n_active = b.format().active_count();
    let mut tok = vec![-1i16; s.team.len()];
    let mut used = [false; 8];
    for slot in 0..n_active {
        let idx = s.active[slot] as usize;
        if idx < s.team.len() {
            used[idx] = true;
            if s.team[idx].is_alive() {
                tok[idx] = base + slot as i16;
            }
        }
    }
    let mut t = 2usize;
    for (i, m) in s.team.iter().enumerate() {
        if t >= MONS_PER_SIDE {
            break;
        }
        if i < used.len() && used[i] || !m.is_alive() {
            continue;
        }
        tok[i] = base + t as i16;
        t += 1;
    }
    tok
}

#[inline]
fn move_row(id: u16) -> i16 {
    if id == u16::MAX { 0 } else { (id as i32 + 1) as i16 }
}

/// The candidate features of `side`'s slot `slot` choices, one per entry of
/// `choices` (normally `battle.legal_choices(side, slot)`).
pub fn candidates(b: &Battle, side: SideRef, slot: u8, choices: &[Choice]) -> Vec<Cand> {
    let own = b.side(side);
    let foe_ref = if side == SideRef::P1 { SideRef::P2 } else { SideRef::P1 };
    let own_tok = team_tokens(b, side);
    let foe_tok = team_tokens(b, foe_ref);
    let pos_tok = |s: SideRef, k: u8| -> i16 {
        let (sd, toks) = if s == side { (own, &own_tok) } else { (b.side(foe_ref), &foe_tok) };
        match sd.active.get(k as usize) {
            Some(&i) if (k as usize) < b.format().active_count() => toks.get(i as usize).copied().unwrap_or(-1),
            _ => -1,
        }
    };
    choices
        .iter()
        .map(|c| match *c {
            Choice::Move { move_slot, target, .. } | Choice::MegaEvolve { move_slot, target, .. } | Choice::Terastallize { move_slot, target, .. } => {
                let kind = match c {
                    Choice::MegaEvolve { .. } => KIND_MEGA,
                    Choice::Terastallize { .. } => KIND_TERA,
                    _ => KIND_MOVE,
                };
                let id = if move_slot == vgc_engine_core::STRUGGLE_MOVE_SLOT {
                    data::move_id::STRUGGLE
                } else {
                    own.active_mon(slot as usize).and_then(|m| m.moves.get(move_slot as usize).copied()).unwrap_or(u16::MAX)
                };
                let (code, rel) = match target {
                    Some(t) if t.side != side => (1 + t.slot as i16, pos_tok(t.side, t.slot)),
                    Some(t) if t.slot != slot => (3, pos_tok(t.side, t.slot)),
                    _ => (0, -1),
                };
                let ms = if move_slot <= 3 { move_slot as i16 } else { 4 };
                [kind, move_row(id), code, rel, ms]
            }
            Choice::Switch { team_index, .. } => [KIND_SWITCH, 0, 0, own_tok.get(team_index as usize).copied().unwrap_or(-1), 4],
            Choice::Pass { .. } => PASS_CAND,
        })
        .collect()
}

/// Per-slot choice lists of `side` as the policy sees them: slot k's
/// `legal_choices` (an empty list becomes one Pass), slot b a lone Pass in
/// singles.
pub fn slot_choices(b: &Battle, side: SideRef) -> [Vec<Choice>; 2] {
    let n_active = b.format().active_count();
    let get = |k: u8| -> Vec<Choice> {
        let v = if (k as usize) < n_active { b.legal_choices(side, k) } else { Vec::new() };
        if v.is_empty() { vec![Choice::Pass { actor_slot: k }] } else { v }
    };
    [get(0), get(1)]
}

/// Indices `(ia, ib)` of a joint action's first two entries in the slot
/// lists (`None` when an entry is not in the list). A one-entry joint maps
/// slot b to index 0.
pub fn joint_index(joint: &[Choice], ca: &[Choice], cb: &[Choice]) -> Option<(usize, usize)> {
    let ia = ca.iter().position(|c| Some(c) == joint.first())?;
    let ib = match joint.get(1).filter(|j| j.actor_slot() == 1) {
        Some(j) => cb.iter().position(|c| c == j)?,
        None => 0,
    };
    Some((ia, ib))
}

// ---------------------------------------------------------------------------
// The head
// ---------------------------------------------------------------------------

const MAGIC: &[u8; 8] = b"VGCPNET1";

/// A loaded policy head with the value net it was trained on (frozen trunk).
#[derive(Clone)]
pub struct PolicyNet {
    h: usize,
    d: usize,
    e_kind: Vec<f32>, // N_KIND x H
    e_move: Vec<f32>, // model rows x H
    /// Engine move row -> model row (`None`: slug unknown to the model, zero vector).
    move_remap: Vec<Option<u32>>,
    e_tgt: Vec<f32>, // N_TGT x H
    wc: Vec<f32>,    // (7d + G) x H
    bc: Vec<f32>,
    wr: Vec<f32>, // d x H
    w1: Vec<f32>, // H x H
    b1: Vec<f32>,
    w2: Vec<f32>, // H
    b2: f32,
    vnet: Arc<ValueNet>,
    /// Free-form provenance from the weight file header.
    pub meta: String,
}

impl std::fmt::Debug for PolicyNet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PolicyNet").field("h", &self.h).field("d", &self.d).field("meta", &self.meta).finish_non_exhaustive()
    }
}

/// Per-caller working memory for [`PolicyNet`].
pub struct PolicyScratch {
    vs: Scratch,
    parts: TrunkParts,
    inp: Vec<f32>,
    c: Vec<f32>,
    x: Vec<f32>,
    h2: Vec<f32>,
}

impl PolicyNet {
    /// Load a `tools/value-net/pnet.py` head file for `vnet` (the header's
    /// `trunk_sha256` must be `vnet`'s file hash).
    pub fn load(path: &std::path::Path, vnet: Arc<ValueNet>) -> Result<PolicyNet, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_bytes(&bytes, vnet)
    }

    pub fn from_bytes(bytes: &[u8], vnet: Arc<ValueNet>) -> Result<PolicyNet, String> {
        if bytes.len() < 12 || &bytes[..8] != MAGIC {
            return Err("policy net: bad magic".into());
        }
        let hlen = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let header: serde_json::Value =
            serde_json::from_slice(bytes.get(12..12 + hlen).ok_or("policy net: short header")?).map_err(|e| format!("policy net header: {e}"))?;
        let sha = header["trunk_sha256"].as_str().ok_or("policy net: no trunk_sha256")?;
        if !sha.eq_ignore_ascii_case(&vnet.file_sha256) {
            return Err(format!("policy net: trained on trunk {sha}, value net is {}", vnet.file_sha256));
        }
        let dim = |k: &str| header[k].as_u64().map(|v| v as usize).ok_or(format!("policy net: header.{k}"));
        let (h, d, g, move_rows) = (dim("H")?, dim("d")?, dim("n_global")?, dim("move_rows")?);
        if d != vnet.d() {
            return Err(format!("policy net: d = {d}, value net d = {}", vnet.d()));
        }
        if g != N_GLOBAL {
            return Err(format!("policy net: n_global = {g}, engine {N_GLOBAL}"));
        }
        if h == 0 || move_rows == 0 {
            return Err("policy net: empty dims".into());
        }
        let engine_moves = table_sizes()[3];
        let move_remap: Vec<Option<u32>> = match header["move_slugs"].as_array() {
            Some(slugs) => {
                if slugs.len() + 1 != move_rows {
                    return Err(format!("policy net: {move_rows} move rows, {} slugs", slugs.len()));
                }
                let by_slug: std::collections::HashMap<&str, u32> =
                    slugs.iter().enumerate().map(|(k, v)| (v.as_str().unwrap_or(""), k as u32 + 1)).collect();
                (0..engine_moves).map(|r| if r == 0 { Some(0) } else { by_slug.get(table_slug(3, r)).copied() }).collect()
            }
            None => {
                if move_rows != engine_moves {
                    return Err(format!("policy net: {move_rows} move rows without slugs, engine {engine_moves}"));
                }
                (0..engine_moves as u32).map(Some).collect()
            }
        };
        let mut off = 12 + hlen;
        let mut take = |name: &str, n: usize| -> Result<Vec<f32>, String> {
            let end = off + 4 * n;
            let raw = bytes.get(off..end).ok_or(format!("policy net: tensor {name} truncated"))?;
            off = end;
            Ok(raw.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect())
        };
        let e_kind = take("E_kind", N_KIND * h)?;
        let e_move = take("E_move", move_rows * h)?;
        let e_tgt = take("E_tgt", N_TGT * h)?;
        let wc = take("Wc", (7 * d + g) * h)?;
        let bc = take("bc", h)?;
        let wr = take("Wr", d * h)?;
        let w1 = take("W1", h * h)?;
        let b1 = take("b1", h)?;
        let w2 = take("w2", h)?;
        let b2 = take("b2", 1)?[0];
        if off != bytes.len() {
            return Err(format!("policy net: {} trailing bytes", bytes.len() - off));
        }
        let meta = header.get("meta").map(|m| m.to_string()).unwrap_or_default();
        Ok(PolicyNet { h, d, e_kind, e_move, move_remap, e_tgt, wc, bc, wr, w1, b1, w2, b2, vnet, meta })
    }

    pub fn value_net(&self) -> &Arc<ValueNet> {
        &self.vnet
    }

    pub fn new_scratch(&self) -> PolicyScratch {
        PolicyScratch {
            vs: self.vnet.new_scratch(),
            parts: TrunkParts::default(),
            inp: vec![0.0; 7 * self.d + N_GLOBAL],
            c: vec![0.0; self.h],
            x: vec![0.0; self.h],
            h2: vec![0.0; self.h],
        }
    }

    /// Scores of `side`'s slot `slot` candidates on the trunk features
    /// `parts` (pnet.py `slot_scores`).
    pub fn slot_scores(&self, parts: &TrunkParts, side: SideRef, slot: usize, cands: &[Cand], s: &mut PolicyScratch) -> Vec<f32> {
        let (h, d) = (self.h, self.d);
        let si = side_ix(side);
        let actor = si * MONS_PER_SIDE + slot;
        let inp = &mut s.inp;
        inp[..d].copy_from_slice(&parts.e[actor * d..(actor + 1) * d]);
        inp[d..4 * d].copy_from_slice(&parts.sides[si * 3 * d..(si + 1) * 3 * d]);
        inp[4 * d..7 * d].copy_from_slice(&parts.sides[(1 - si) * 3 * d..(2 - si) * 3 * d]);
        inp[7 * d..].copy_from_slice(if si == 0 { &parts.g } else { &parts.gs });
        matvec(&mut s.c, &self.bc, inp, &self.wc);
        relu(&mut s.c);
        let zero = vec![0.0f32; h];
        let mut out = Vec::with_capacity(cands.len());
        for c in cands {
            let kind = c[0].clamp(0, N_KIND as i16 - 1) as usize;
            let tgt = c[2].clamp(0, N_TGT as i16 - 1) as usize;
            let mrow = self.move_remap.get(c[1].max(0) as usize).copied().flatten();
            let x = &mut s.x;
            x.copy_from_slice(&self.e_kind[kind * h..(kind + 1) * h]);
            add(x, mrow.map_or(&zero[..], |r| &self.e_move[r as usize * h..(r as usize + 1) * h]));
            add(x, &self.e_tgt[tgt * h..(tgt + 1) * h]);
            let rel = c[3];
            if rel >= 0 && (rel as usize) < N_MONS {
                let e = &parts.e[rel as usize * d..(rel as usize + 1) * d];
                for (i, &ei) in e.iter().enumerate() {
                    if ei != 0.0 {
                        for (o, w) in x.iter_mut().zip(&self.wr[i * h..(i + 1) * h]) {
                            *o += ei * w;
                        }
                    }
                }
            }
            for (xi, ci) in x.iter_mut().zip(&s.c) {
                *xi = (ci + *xi).max(0.0);
            }
            matvec(&mut s.h2, &self.b1, x, &self.w1);
            relu(&mut s.h2);
            out.push(self.b2 + s.h2.iter().zip(&self.w2).map(|(a, b)| a * b).sum::<f32>());
        }
        out
    }

    /// Both slots' candidate scores for `side` at `b`: `(choices, cands,
    /// scores)` per slot, candidates over the full [`slot_choices`] lists.
    #[allow(clippy::type_complexity)]
    pub fn side_scores(&self, b: &Battle, side: SideRef, s: &mut PolicyScratch) -> [(Vec<Choice>, Vec<Cand>, Vec<f32>); 2] {
        let mut parts = std::mem::take(&mut s.parts);
        self.vnet.trunk_parts(b, &mut s.vs, &mut parts);
        let ch = slot_choices(b, side);
        let [c0, c1] = ch;
        let k0 = candidates(b, side, 0, &c0);
        let k1 = candidates(b, side, 1, &c1);
        let s0 = self.slot_scores(&parts, side, 0, &k0, s);
        let s1 = self.slot_scores(&parts, side, 1, &k1, s);
        s.parts = parts;
        [(c0, k0, s0), (c1, k1, s1)]
    }

    /// Logit of each joint action (slot a score + slot b score). A joint
    /// whose entries are not in the slots' `legal_choices` gets `-inf`.
    pub fn joint_logits_with(&self, b: &Battle, side: SideRef, joints: &[Vec<Choice>], s: &mut PolicyScratch) -> Vec<f32> {
        let [(ca, _, sa), (cb, _, sb)] = self.side_scores(b, side, s);
        joints.iter().map(|j| joint_index(j, &ca, &cb).map_or(f32::NEG_INFINITY, |(ia, ib)| sa[ia] + sb[ib])).collect()
    }

    pub fn joint_logits(&self, b: &Battle, side: SideRef, joints: &[Vec<Choice>]) -> Vec<f32> {
        self.joint_logits_with(b, side, joints, &mut self.new_scratch())
    }

    /// Indices into `joints` of the `k` highest logits, best first (ties by index).
    pub fn top_k_with(&self, b: &Battle, side: SideRef, joints: &[Vec<Choice>], k: usize, s: &mut PolicyScratch) -> Vec<usize> {
        top_k_of(&self.joint_logits_with(b, side, joints, s), k)
    }

    pub fn top_k(&self, b: &Battle, side: SideRef, joints: &[Vec<Choice>], k: usize) -> Vec<usize> {
        self.top_k_with(b, side, joints, k, &mut self.new_scratch())
    }
}

/// Indices of the `k` largest values, best first, ties to the lower index.
pub fn top_k_of(logits: &[f32], k: usize) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..logits.len()).collect();
    idx.sort_by(|&a, &b| logits[b].total_cmp(&logits[a]).then(a.cmp(&b)));
    idx.truncate(k);
    idx
}

// ---------------------------------------------------------------------------
// Interior node menus for the belief search
// ---------------------------------------------------------------------------

/// How [`crate::BeliefConfig::node_policy`] restricts the interior.
#[derive(Debug, Clone)]
pub enum NodePolicy {
    /// Each side's top-`k` joints by the policy head.
    Net { net: Arc<PolicyNet>, k: usize },
    /// `k` joints per side picked uniformly at random (seeded by `seed` and
    /// the node's canonical hash): the control for `Net`.
    Random { seed: u64, k: usize },
}

impl NodePolicy {
    pub fn k(&self) -> usize {
        match self {
            NodePolicy::Net { k, .. } | NodePolicy::Random { k, .. } => *k,
        }
    }

    /// The node-menu function (`k = 0` or `k >= list size` keeps that list).
    pub fn menu_fn(&self) -> NodeMenuFn {
        match self.clone() {
            NodePolicy::Net { net, k } => {
                let mut s = net.new_scratch();
                Box::new(move |b: &Battle, rows: &[Vec<Choice>], cols: &[Vec<Choice>]| -> NodeMenu {
                    let mut pick = |side: SideRef, acts: &[Vec<Choice>]| {
                        if k == 0 || k >= acts.len() { None } else { Some(net.top_k_with(b, side, acts, k, &mut s)) }
                    };
                    (pick(SideRef::P1, rows), pick(SideRef::P2, cols))
                })
            }
            NodePolicy::Random { seed, k } => Box::new(move |b: &Battle, rows: &[Vec<Choice>], cols: &[Vec<Choice>]| -> NodeMenu {
                let h = b.canonical_hash();
                let pick = |salt: u64, n: usize| {
                    if k == 0 || k >= n {
                        return None;
                    }
                    let mut x = seed ^ h.rotate_left(17) ^ salt;
                    let mut idx: Vec<usize> = (0..n).collect();
                    for i in 0..k {
                        // splitmix64
                        x = x.wrapping_add(0x9e3779b97f4a7c15);
                        let mut z = x;
                        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
                        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
                        z ^= z >> 31;
                        let j = i + (z % (n - i) as u64) as usize;
                        idx.swap(i, j);
                    }
                    idx.truncate(k);
                    Some(idx)
                };
                (pick(0x5031, rows.len()), pick(0x5032, cols.len()))
            }),
        }
    }
}

// ---------------------------------------------------------------------------
// SHA-256 (trunk check; no dependency for one hash)
// ---------------------------------------------------------------------------

/// Lowercase hex SHA-256 of `data`.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
        0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
        0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
        0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
        0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
        0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut hs: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend(bits.to_be_bytes());
    let mut w = [0u32; 64];
    for chunk in msg.chunks_exact(64) {
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[4 * i..4 * i + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = hs;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in hs.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *x = x.wrapping_add(y);
        }
    }
    hs.iter().map(|x| format!("{x:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value_net::tests::{battle, synthetic, P1, P2};
    use crate::value_net::spec_json;

    fn vnet() -> Arc<ValueNet> {
        Arc::new(ValueNet::from_bytes(&synthetic(16, 8, 16, 8, None)).unwrap())
    }

    fn rnd(n: usize, seed: &mut u64) -> Vec<f32> {
        (0..n)
            .map(|_| {
                *seed ^= *seed << 13;
                *seed ^= *seed >> 7;
                *seed ^= *seed << 17;
                ((*seed >> 40) as f32 / (1u64 << 24) as f32 - 0.5) * 0.4
            })
            .collect()
    }

    /// A head file in pnet.py's `export_head` layout.
    fn head_bytes(vn: &ValueNet, h: usize, sha: &str, rename_move: Option<&str>, extra: usize) -> Vec<u8> {
        let mut slugs = spec_json()["tables"]["move"]["slugs"].clone();
        if let Some(m) = rename_move {
            for v in slugs.as_array_mut().unwrap() {
                if v == m {
                    *v = "not-a-move".into();
                }
            }
        }
        let rows = table_sizes()[3];
        let d = vn.d();
        let header = serde_json::json!({"format": "pnet1", "H": h, "d": d, "n_global": N_GLOBAL, "trunk_sha256": sha,
            "move_slugs": slugs, "move_rows": rows, "maxc": MAXC, "meta": {"name": "test"}});
        let hb = header.to_string().into_bytes();
        let n = N_KIND * h + rows * h + N_TGT * h + (7 * d + N_GLOBAL) * h + h + d * h + h * h + h + h + 1 + extra;
        let mut out = MAGIC.to_vec();
        out.extend((hb.len() as u32).to_le_bytes());
        out.extend(hb);
        let mut seed = 0x1234_5678_9abc_def1u64;
        for v in rnd(n, &mut seed) {
            out.extend(v.to_le_bytes());
        }
        out
    }

    #[test]
    fn sha256_vectors() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let long = vec![b'a'; 1000];
        assert_eq!(sha256_hex(&long), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
    }

    #[test]
    fn loader_checks_trunk_and_shapes() {
        let vn = vnet();
        let sha = vn.file_sha256.clone();
        assert!(PolicyNet::from_bytes(&head_bytes(&vn, 8, &sha, None, 0), vn.clone()).is_ok());
        let e = PolicyNet::from_bytes(&head_bytes(&vn, 8, &"0".repeat(64), None, 0), vn.clone()).unwrap_err();
        assert!(e.contains("trunk"), "{e}");
        let f = head_bytes(&vn, 8, &sha, None, 0);
        assert!(PolicyNet::from_bytes(&f[..f.len() - 4], vn.clone()).unwrap_err().contains("truncated"));
        assert!(PolicyNet::from_bytes(&head_bytes(&vn, 8, &sha, None, 1), vn.clone()).unwrap_err().contains("trailing"));
        assert!(PolicyNet::from_bytes(b"VGCVNET1xxxx", vn.clone()).unwrap_err().contains("magic"));
        // A head for a different trunk width.
        let other = Arc::new(ValueNet::from_bytes(&synthetic(16, 12, 16, 8, None)).unwrap());
        let mut f = head_bytes(&vn, 8, &other.file_sha256, None, 0);
        assert!(PolicyNet::from_bytes(&f, other.clone()).unwrap_err().contains("d = 8"));
        // move_slugs length must match move_rows.
        let hlen = u32::from_le_bytes(f[8..12].try_into().unwrap()) as usize;
        let mut hd: serde_json::Value = serde_json::from_slice(&f[12..12 + hlen]).unwrap();
        hd["trunk_sha256"] = sha.clone().into();
        hd["move_slugs"].as_array_mut().unwrap().pop();
        let hb = hd.to_string().into_bytes();
        let mut g = MAGIC.to_vec();
        g.extend((hb.len() as u32).to_le_bytes());
        g.extend(hb);
        g.extend(f.split_off(12 + hlen));
        assert!(PolicyNet::from_bytes(&g, vn).unwrap_err().contains("slugs"));
    }

    /// The scores against a direct transcription of pnet.py's formula.
    #[test]
    fn scores_match_the_reference_formula() {
        let vn = vnet();
        let net = PolicyNet::from_bytes(&head_bytes(&vn, 8, &vn.file_sha256.clone(), None, 0), vn.clone()).unwrap();
        let b = battle(P1, P2);
        let mut s = net.new_scratch();
        let (h, d) = (net.h, net.d);
        let mut parts = TrunkParts::default();
        vn.trunk_parts(&b, &mut vn.new_scratch(), &mut parts);
        for side in [SideRef::P1, SideRef::P2] {
            let si = side_ix(side);
            let got = net.side_scores(&b, side, &mut s);
            for (k, (ch, cands, scores)) in got.iter().enumerate() {
                assert_eq!(ch.len(), cands.len());
                let actor = 6 * si + k;
                let mut inp: Vec<f32> = parts.e[actor * d..(actor + 1) * d].to_vec();
                inp.extend(&parts.sides[si * 3 * d..(si + 1) * 3 * d]);
                inp.extend(&parts.sides[(1 - si) * 3 * d..(2 - si) * 3 * d]);
                inp.extend(if si == 0 { &parts.g } else { &parts.gs });
                let lin = |x: &[f32], w: &[f32], bias: Option<&[f32]>| -> Vec<f32> {
                    (0..h).map(|o| bias.map_or(0.0, |b| b[o]) + x.iter().enumerate().map(|(i, xi)| xi * w[i * h + o]).sum::<f32>()).collect()
                };
                let c: Vec<f32> = lin(&inp, &net.wc, Some(&net.bc)).into_iter().map(|v| v.max(0.0)).collect();
                for (cand, &score) in cands.iter().zip(scores) {
                    let er: Vec<f32> = if cand[3] >= 0 { parts.e[cand[3] as usize * d..(cand[3] as usize + 1) * d].to_vec() } else { vec![0.0; d] };
                    let wr = lin(&er, &net.wr, None);
                    let x: Vec<f32> = (0..h)
                        .map(|o| net.e_kind[cand[0] as usize * h + o] + net.e_move[cand[1] as usize * h + o] + net.e_tgt[cand[2] as usize * h + o] + wr[o])
                        .collect();
                    let hh: Vec<f32> = (0..h).map(|o| (c[o] + x[o]).max(0.0)).collect();
                    let h2: Vec<f32> = lin(&hh, &net.w1, Some(&net.b1)).into_iter().map(|v| v.max(0.0)).collect();
                    let want = net.b2 + h2.iter().zip(&net.w2).map(|(a, b)| a * b).sum::<f32>();
                    assert!((want - score).abs() < 1e-5, "{side:?} slot {k} {cand:?}: {score} vs {want}");
                }
            }
            // Joint logits are slot a + slot b, and top_k orders them.
            let joints = crate::joint_actions(&b, side);
            let lg = net.joint_logits(&b, side, &joints);
            for (j, &l) in joints.iter().zip(&lg) {
                let (ia, ib) = joint_index(j, &got[0].0, &got[1].0).unwrap();
                assert_eq!(l, got[0].2[ia] + got[1].2[ib]);
            }
            let top = net.top_k(&b, side, &joints, 5);
            assert_eq!(top.len(), 5.min(joints.len()));
            assert!(top.windows(2).all(|w| lg[w[0]] >= lg[w[1]]));
            assert_eq!(net.top_k(&b, side, &joints, joints.len() + 3).len(), joints.len());
        }
    }

    #[test]
    fn unknown_move_slug_is_a_zero_row() {
        let vn = vnet();
        let b = battle(P1, P2);
        // Garchomp's first move.
        let mv = data::MOVES[b.p1.team[0].moves[0] as usize].slug;
        let full = PolicyNet::from_bytes(&head_bytes(&vn, 8, &vn.file_sha256.clone(), None, 0), vn.clone()).unwrap();
        let dropped = PolicyNet::from_bytes(&head_bytes(&vn, 8, &vn.file_sha256.clone(), Some(mv), 0), vn.clone()).unwrap();
        let mut z = full.clone();
        let row = b.p1.team[0].moves[0] as usize + 1;
        z.e_move[row * 8..(row + 1) * 8].fill(0.0);
        let sc = |n: &PolicyNet| n.side_scores(&b, SideRef::P1, &mut n.new_scratch())[0].2.clone();
        assert_ne!(sc(&full), sc(&dropped));
        assert_eq!(sc(&z), sc(&dropped));
    }

    #[test]
    fn candidates_and_menus() {
        let b = battle(P1, P2);
        let ch = slot_choices(&b, SideRef::P1);
        let c = candidates(&b, SideRef::P1, 0, &ch[0]);
        for (choice, cand) in ch[0].iter().zip(&c) {
            match choice {
                Choice::Switch { team_index, .. } => {
                    assert_eq!(cand[0], KIND_SWITCH);
                    assert_eq!(cand[3], team_tokens(&b, SideRef::P1)[*team_index as usize]);
                    assert!(cand[3] >= 2);
                }
                Choice::Move { target: Some(t), .. } if t.side == SideRef::P2 => {
                    assert_eq!(cand[2], 1 + t.slot as i16);
                    assert_eq!(cand[3], 6 + t.slot as i16);
                }
                _ => {}
            }
        }
        // P2 has two mons: slot b's bench is empty, tokens 8.. unused.
        assert_eq!(team_tokens(&b, SideRef::P2), vec![6, 7]);
        // k >= list size (or 0) keeps the full lists.
        let rows = crate::joint_actions(&b, SideRef::P1);
        let cols = crate::joint_actions(&b, SideRef::P2);
        for k in [0, rows.len().max(cols.len())] {
            let mut f = NodePolicy::Random { seed: 1, k }.menu_fn();
            assert_eq!(f(&b, &rows, &cols), (None, None));
        }
        let mut f = NodePolicy::Random { seed: 1, k: 3 }.menu_fn();
        let (r, c2) = f(&b, &rows, &cols);
        let r = r.unwrap();
        assert_eq!(r.len(), 3);
        assert!(r.iter().all(|&i| i < rows.len()));
        assert_eq!(f(&b, &rows, &cols).0.unwrap(), r, "deterministic per node");
        assert_eq!(c2.unwrap().len(), 3);
    }
}
