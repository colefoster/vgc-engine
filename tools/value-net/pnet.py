"""Policy head on the frozen value-net trunk (mimikyu plans/act_policy_head_20261205.md).

The torch model here must match `crates/vgc-solver/src/policy_net.rs` exactly.

Per side s and active slot k, every legal choice is a candidate with 5 int16
features (kind, move_row, target_code, rel_tok, move_slot). The slot score is

    c     = relu(Wc . [e(actor), side_own, side_opp, g_s] + bc)            (H)
    cand  = E_kind[kind] + E_move[move_row] + E_tgt[target_code] + Wr . e(rel_tok)   (H; e = 0 when rel_tok < 0)
    score = w2 . relu(W1 . relu(c + cand) + b1) + b2

and a joint's logit is score_a + score_b, softmaxed over the side's legal
joints. e, the side vectors [sum(actives), max(actives), sum(bench)] and the
globals are the value net's trunk (frozen), with P2's globals side-swapped as
in the trunk. Actor token = 6*s + k.
"""
import hashlib
import json
import struct

import numpy as np
import torch
import torch.nn as nn

MAXC = 32
N_KIND, N_TGT = 5, 4
POL_DTYPE = np.dtype([("pos", "<u4"), ("side", "u1"), ("na", "u1"), ("nb", "u1"), ("flags", "u1"),
                      ("ca", "<i2", (MAXC, 5)), ("cb", "<i2", (MAXC, 5)),
                      ("legal", "u1", (MAXC * MAXC // 8,)), ("label", "u1", (MAXC * MAXC // 8,))])
assert POL_DTYPE.itemsize == 904


def load_pol(prefix):
    return np.memmap(f"{prefix}.pol", dtype=POL_DTYPE, mode="r")   # ~0.9 KB/record; stays in page cache


def unpack_mask(m):
    """(N, 128) u8 -> (N, 32, 32) bool; bit (ia*32 + ib) is byte >> 3, LSB first."""
    return np.unpackbits(m, axis=-1, bitorder="little").reshape(-1, MAXC, MAXC).astype(bool)


def trunk_parts(vn, cats, nums):
    """The value net's per-mon e (B, 12, d), side vectors (B, 2, 3d), globals g and side-swapped gs (B, G)."""
    sp = vn.spec
    B, M, NP, SG = cats.shape[0], sp["n_mons"], sp["num_per_mon"], sp["side_global"]
    mon = nums[:, : M * NP].reshape(B, M, NP)
    g = nums[:, M * NP:]
    idx = torch.where(cats > 0, cats + vn.col_off, torch.zeros_like(cats))
    h = torch.relu(vn.num(mon) + vn.emb(idx).sum(-2))
    e = torch.relu(vn.l2(h))
    present = (mon[..., 0] > 0)
    e = e * present.unsqueeze(-1)
    sides = []
    for s in range(2):
        b = s * sp["mons_per_side"]
        ea, pa = e[:, b:b + 2], present[:, b:b + 2]
        ssum = ea.sum(1)
        emax = torch.where(pa.unsqueeze(-1), ea, torch.full_like(ea, -1e9)).max(1).values
        emax = torch.where(pa.any(1, keepdim=True), emax, torch.zeros_like(emax))
        bench = e[:, b + 2:b + sp["mons_per_side"]].sum(1)
        sides.append(torch.cat([ssum, emax, bench], -1))
    gs = torch.cat([g[:, SG:2 * SG], g[:, :SG], g[:, 2 * SG:]], -1)
    return e, torch.stack(sides, 1), g, gs


class PNet(nn.Module):
    def __init__(self, vn, H=128):
        super().__init__()
        self.vn = vn
        for p in self.vn.parameters():
            p.requires_grad_(False)
        d = vn.dims["d"]
        G = vn.spec["n_global"]
        self.H = H
        self.move_rows = vn.spec["tables"]["move"]["rows"]
        self.E_kind = nn.Embedding(N_KIND, H)
        self.E_move = nn.Embedding(self.move_rows, H)
        self.E_tgt = nn.Embedding(N_TGT, H)
        for t in (self.E_kind, self.E_move, self.E_tgt):
            nn.init.normal_(t.weight, std=0.05)
        self.Wc = nn.Linear(7 * d + G, H)
        self.Wr = nn.Linear(d, H, bias=False)
        self.W1 = nn.Linear(H, H)
        self.w2 = nn.Linear(H, 1)

    def slot_scores(self, e, sides, g, gs, side, slot, cand):
        """cand (B, MAXC, 5) long -> (B, MAXC) scores for side (B,) long and slot (int)."""
        B = e.shape[0]
        ar = torch.arange(B, device=e.device)
        actor = e[ar, side * 6 + slot]
        own = sides[ar, side]
        opp = sides[ar, 1 - side]
        gg = torch.where(side.unsqueeze(-1) == 0, g, gs)
        c = torch.relu(self.Wc(torch.cat([actor, own, opp, gg], -1)))
        kind = cand[..., 0].clamp(0, N_KIND - 1)
        mrow = cand[..., 1].clamp(0, self.move_rows - 1)
        tgt = cand[..., 2].clamp(0, N_TGT - 1)
        rel = cand[..., 3]
        er = e[ar.unsqueeze(-1), rel.clamp(0, 11)] * (rel >= 0).unsqueeze(-1)
        x = self.E_kind(kind) + self.E_move(mrow) + self.E_tgt(tgt) + self.Wr(er)
        h = torch.relu(self.W1(torch.relu(c.unsqueeze(1) + x)))
        return self.w2(h).squeeze(-1)

    def forward(self, cats, nums, side, ca, cb):
        """-> joint logits (B, MAXC, MAXC) = score_a[:, :, None] + score_b[:, None, :] (mask with legal)."""
        with torch.no_grad():
            e, sides, g, gs = trunk_parts(self.vn, cats, nums)
        sa = self.slot_scores(e, sides, g, gs, side, 0, ca)
        sb = self.slot_scores(e, sides, g, gs, side, 1, cb)
        return sa.unsqueeze(-1) + sb.unsqueeze(-2)


def vnet_sha(path):
    return hashlib.sha256(open(path, "rb").read()).hexdigest()


def export_head(model, path, trunk_sha, spec, meta=None):
    """b"VGCPNET1", u32 header length, JSON header, f32 LE tensors in this order:
    E_kind (5,H), E_move (move_rows,H), E_tgt (4,H), Wc^T (7d+G,H), bc (H), Wr^T (d,H), W1^T (H,H), b1 (H),
    w2 (H), b2 (1). Linear weights are stored [in][out] (transposed), as in the vnet file."""
    W = lambda t: t.detach().float().cpu().numpy()
    blobs = [W(model.E_kind.weight), W(model.E_move.weight), W(model.E_tgt.weight),
             W(model.Wc.weight).T, W(model.Wc.bias), W(model.Wr.weight).T,
             W(model.W1.weight).T, W(model.W1.bias), W(model.w2.weight)[0], W(model.w2.bias)]
    header = {"format": "pnet1", "H": model.H, "d": model.vn.dims["d"], "n_global": spec["n_global"],
              "trunk_sha256": trunk_sha, "move_slugs": spec["tables"]["move"].get("slugs"),
              "move_rows": model.move_rows, "maxc": MAXC, "meta": meta or {}}
    hb = json.dumps(header).encode()
    with open(path, "wb") as f:
        f.write(b"VGCPNET1")
        f.write(struct.pack("<I", len(hb)))
        f.write(hb)
        for b in blobs:
            f.write(np.ascontiguousarray(b, dtype="<f4").tobytes())
