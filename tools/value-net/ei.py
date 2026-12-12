"""Merge value_net_ei_dataset splits into a train set (docs: mimikyu plans/belief_v2_20261210.md).

EI human rows (stop 0/1) replace the identical base rows (matched by the bytes of cats + f16 nums), with
y = lam*outcome + (1-lam)*search target when the solve finished, else the outcome. EI child rows (stop 2,
label 255) get y = search target, dropped when unsolved, weight child_weight.
"""
import hashlib

import numpy as np

from vnet import load_split


def _keys(cats, nums):
    c = np.ascontiguousarray(cats).reshape(len(cats), -1).view(np.uint8).reshape(len(cats), -1)
    n = np.ascontiguousarray(nums.astype(np.float16)).view(np.uint8).reshape(len(nums), -1)
    return np.array([hashlib.blake2b(c[i].tobytes() + n[i].tobytes(), digest_size=8).digest() for i in range(len(c))])


def merge_ei(tr, y, prefixes, spec, lam, child_weight):
    cats, nums, meta = tr
    parts_c, parts_n, parts_m, parts_y, parts_w = [], [], [], [], []
    keys = []
    info = {"lam": lam, "child_weight": child_weight, "human": 0, "human_solved": 0, "child": 0, "child_dropped": 0}
    for p in prefixes:
        c, n, m = load_split(p, spec)
        t = np.fromfile(f"{p}.target", dtype="<f4")
        assert len(t) == len(m), (p, len(t), len(m))
        human = m["stop"] < 2
        solved = np.isfinite(t)
        z = (m["label"] == 1).astype(np.float32)
        yy = np.where(human & solved, lam * z + (1 - lam) * t, z).astype(np.float32)
        keep = human | solved
        ww = np.where(human, 1.0, child_weight).astype(np.float32)
        info["human"] += int(human.sum())
        info["human_solved"] += int((human & solved).sum())
        info["child"] += int((~human & solved).sum())
        info["child_dropped"] += int((~human & ~solved).sum())
        parts_c.append(c[keep]); parts_n.append(n[keep]); parts_m.append(m[keep]); parts_y.append(yy[keep]); parts_w.append(ww[keep])
        keys.append(_keys(c[human], n[human]))
    ei_keys = set(np.concatenate(keys).tolist()) if keys else set()
    base_keys = _keys(cats, nums)
    drop = np.fromiter((k in ei_keys for k in base_keys.tolist()), bool, len(base_keys))
    info["base_rows"] = int(len(y))
    info["base_replaced"] = int(drop.sum())
    km = ~drop
    out_c = np.concatenate([cats[km]] + parts_c)
    out_n = np.concatenate([nums[km]] + parts_n)
    out_m = np.concatenate([meta[km]] + parts_m)
    out_y = np.concatenate([y[km]] + parts_y)
    out_w = np.concatenate([np.ones(int(km.sum()), np.float32)] + parts_w)
    return (out_c, out_n, out_m), out_y, out_w, info
