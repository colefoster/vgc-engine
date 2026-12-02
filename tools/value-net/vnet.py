"""Value net model, data loading and export (docs/solver/value-net.md).

The torch model here must match `crates/vgc-solver/src/value_net.rs`
exactly: same features, same DeepSets side pooling, same antisymmetric
trunk. `export()` writes the flat weight file the Rust loader reads.
"""
import json
import struct
from pathlib import Path

import numpy as np
import torch
import torch.nn as nn

META_DTYPE = np.dtype([("replay", "<u4"), ("turn", "<u2"), ("stop", "u1"), ("label", "u1"),
                       ("hp", "<f4"), ("alive1", "u1"), ("alive2", "u1"), ("pad", "<u2")])


def load_split(prefix, spec, nums_dtype=np.float16):
    """cats (N, 12, 20) int16, nums (N, 448) float16, meta (N,) structured."""
    meta = np.fromfile(f"{prefix}.meta", dtype=META_DTYPE)
    n = len(meta)
    cats = np.fromfile(f"{prefix}.cats", dtype="<i2").reshape(n, spec["n_mons"], spec["cat_per_mon"])
    nums = np.fromfile(f"{prefix}.nums", dtype="<f4").reshape(n, spec["n_num"]).astype(nums_dtype)
    return cats, nums, meta


def load_splits(prefixes, spec, nums_dtype=np.float16, chunk=200_000):
    """Several splits concatenated, filled in place (no 2x peak)."""
    metas = [np.fromfile(f"{p}.meta", dtype=META_DTYPE) for p in prefixes]
    n = sum(len(m) for m in metas)
    M, C, NN = spec["n_mons"], spec["cat_per_mon"], spec["n_num"]
    cats = np.empty((n, M, C), dtype="<i2")
    nums = np.empty((n, NN), dtype=nums_dtype)
    o = 0
    for p, m in zip(prefixes, metas):
        k = len(m)
        cats[o:o + k] = np.fromfile(f"{p}.cats", dtype="<i2").reshape(k, M, C)
        src = np.memmap(f"{p}.nums", dtype="<f4", mode="r", shape=(k, NN))
        for i in range(0, k, chunk):
            nums[o + i:o + min(k, i + chunk)] = src[i:i + chunk]
        o += k
    return cats, nums, np.concatenate(metas)


class VNet(nn.Module):
    def __init__(self, spec, h1=128, d=64, h2=256, h3=64, dropout=0.0):
        super().__init__()
        # Training-only regularizer; the exported net has no dropout.
        self.drop = nn.Dropout(dropout)
        self.spec = spec
        self.dims = dict(h1=h1, d=d, h2=h2, h3=h3)
        names = spec["table_names"]
        rows = [spec["tables"][k]["rows"] for k in names]
        offs = np.concatenate([[0], np.cumsum(rows)[:-1]])
        # Unified table: table t row r lives at offs[t] + r; every table's row
        # 0 (none) maps to the shared padding row 0.
        self.register_buffer("col_off", torch.tensor([offs[t] for t in spec["cat_table"]], dtype=torch.long))
        self.rows, self.offs = rows, offs
        self.emb = nn.Embedding(int(sum(rows)), h1, padding_idx=0)
        nn.init.normal_(self.emb.weight, std=0.05)
        with torch.no_grad():
            self.emb.weight[0].zero_()
        self.num = nn.Linear(spec["num_per_mon"], h1)
        self.l2 = nn.Linear(h1, d)
        self.t1 = nn.Linear(6 * d + spec["n_global"], h2)
        self.t2 = nn.Linear(h2, h3)
        self.out = nn.Linear(h3, 1)

    def trunk(self, x):
        return self.out(self.drop(torch.relu(self.t2(self.drop(torch.relu(self.t1(x))))))).squeeze(-1)

    def forward(self, cats, nums):
        """cats (B, 12, 20) long, nums (B, 448) float -> P1 logit (B,)."""
        sp = self.spec
        B, M, NP, G, SG = cats.shape[0], sp["n_mons"], sp["num_per_mon"], sp["n_global"], sp["side_global"]
        mon = nums[:, : M * NP].reshape(B, M, NP)
        g = nums[:, M * NP:]
        idx = torch.where(cats > 0, cats + self.col_off, torch.zeros_like(cats))
        h = self.drop(torch.relu(self.num(mon) + self.emb(idx).sum(-2)))
        e = torch.relu(self.l2(h))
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
        xa = torch.cat([sides[0], sides[1], g], -1)
        xb = torch.cat([sides[1], sides[0], gs], -1)
        return self.trunk(xa) - self.trunk(xb)


def export(model, path, meta=None):
    """Flat weight file: b"VGCVNET1", u32 header length, JSON header, f32 LE tensors."""
    sp = model.spec
    W = lambda t: t.detach().float().cpu().numpy()
    emb = W(model.emb.weight)
    tables = {}
    blobs = []
    for t, name in enumerate(sp["table_names"]):
        rows = model.rows[t]
        blk = emb[model.offs[t]:model.offs[t] + rows].copy()
        blk[0] = 0.0
        e = {"rows": rows}
        if "slugs" in sp["tables"][name]:
            e["slugs"] = sp["tables"][name]["slugs"]
        tables[name] = e
        blobs.append(blk)
    blobs += [W(model.num.weight).T, W(model.num.bias), W(model.l2.weight).T, W(model.l2.bias),
              W(model.t1.weight).T, W(model.t1.bias), W(model.t2.weight).T, W(model.t2.bias),
              W(model.out.weight)[0], W(model.out.bias)]
    header = {"feature_version": sp["feature_version"], "dims": model.dims, "tables": tables, "meta": meta or {}}
    hb = json.dumps(header).encode()
    with open(path, "wb") as f:
        f.write(b"VGCVNET1")
        f.write(struct.pack("<I", len(hb)))
        f.write(hb)
        for b in blobs:
            f.write(np.ascontiguousarray(b, dtype="<f4").tobytes())


def ll_stats(p, y, eps=1e-7):
    p = np.clip(p, eps, 1 - eps)
    ll = -(y * np.log(p) + (1 - y) * np.log(1 - p))
    bins = np.minimum((p * 10).astype(int), 9)
    ece = sum(abs(p[bins == k].mean() - y[bins == k].mean()) * (bins == k).mean() for k in range(10) if (bins == k).any())
    return {"ll": float(ll.mean()), "acc": float(((p > 0.5) == (y > 0.5)).mean()), "ece": float(ece),
            "brier": float(((p - y) ** 2).mean()), "n": int(len(y))}
