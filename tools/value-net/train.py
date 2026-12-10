"""Train the state-only value net (docs/solver/value-net.md).

  python train.py --data /w/vn/data --out /w/vn/runs/NAME [--epochs 6] [--h1 128 --d 64 --h2 256 --h3 64]

Reads <data>/{train,val,test}.{cats,nums,meta} (--train names one or more
train prefixes) and <data>/spec.json (from
`value_net_dataset`). Keeps the best-val-LL epoch, exports it as
<out>/model.vnet and writes <out>/report.json (val/test metrics, hp_ratio
baseline, per-stage breakdown) and <out>/test_pred.npy.
"""
import argparse
import json
import time
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F

from vnet import VNet, export, load_split, load_splits, ll_stats


def predict(model, cats, nums, dev, bs=8192):
    model.eval()
    out = []
    with torch.no_grad():
        for i in range(0, len(cats), bs):
            c = torch.from_numpy(cats[i:i + bs].astype(np.int64)).to(dev)
            x = torch.from_numpy(nums[i:i + bs].astype(np.float32)).to(dev)
            out.append(torch.sigmoid(model(c, x)).cpu().numpy())
    return np.concatenate(out)


def hp_fit(hp, y):
    """1-parameter logistic p = sigmoid(k * hp_ratio), k by grid + refine on val LL."""
    best = None
    for k in np.concatenate([np.linspace(0.1, 20, 400)]):
        s = ll_stats(1 / (1 + np.exp(-k * hp)), y)["ll"]
        if best is None or s < best[1]:
            best = (k, s)
    return float(best[0])


def stages(meta):
    tot = meta["alive1"].astype(int) + meta["alive2"].astype(int)
    return {"all": np.ones(len(meta), bool), "turn1": meta["turn"] == 1, "alive<=4 (2v2 or less)": tot <= 4,
            "alive5-6": (tot >= 5) & (tot <= 6), "alive>=7": tot >= 7, "replace_stops": meta["stop"] == 1}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--train", default="train", help="comma-separated train split prefixes under --data")
    ap.add_argument("--epochs", type=int, default=6)
    ap.add_argument("--bs", type=int, default=1024)
    ap.add_argument("--lr", type=float, default=2e-3)
    ap.add_argument("--wd", type=float, default=1e-4)
    ap.add_argument("--h1", type=int, default=128)
    ap.add_argument("--d", type=int, default=64)
    ap.add_argument("--h2", type=int, default=256)
    ap.add_argument("--h3", type=int, default=64)
    ap.add_argument("--dropout", type=float, default=0.0)
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--name", default="")
    ap.add_argument("--ei", default="", help="comma-separated value_net_ei_dataset prefixes (absolute or under --data)")
    ap.add_argument("--lam", type=float, default=0.5, help="EI human rows: y = lam*outcome + (1-lam)*search target")
    ap.add_argument("--child-weight", type=float, default=1.0, help="loss weight of EI child rows (stop 2)")
    ap.add_argument("--init", type=Path, default=None, help="warm start from a model.pt")
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    torch.manual_seed(a.seed)
    np.random.seed(a.seed)
    spec = json.loads((a.data / "spec.json").read_text())
    dev = "cuda" if torch.cuda.is_available() else "cpu"
    t0 = time.time()
    tr = load_splits([a.data / t for t in a.train.split(",")], spec)
    va = load_split(a.data / "val", spec)
    te = load_split(a.data / "test", spec)
    print(f"loaded train {len(tr[2])} val {len(va[2])} test {len(te[2])} in {time.time() - t0:.0f}s", flush=True)
    y_np = tr[2]["label"].astype(np.float32)
    w_np = np.ones(len(y_np), np.float32)
    ei_info = {}
    if a.ei:
        from ei import merge_ei
        tr, y_np, w_np, ei_info = merge_ei(tr, y_np, [Path(p) if Path(p).is_absolute() else a.data / p for p in a.ei.split(",")],
                                          spec, a.lam, a.child_weight)
        print("ei:", json.dumps(ei_info), flush=True)
    cats_t = torch.from_numpy(tr[0])
    nums_t = torch.from_numpy(tr[1])
    y_t = torch.from_numpy(y_np)
    w_t = torch.from_numpy(w_np)
    model = VNet(spec, a.h1, a.d, a.h2, a.h3, a.dropout).to(dev)
    if a.init is not None:
        ck = torch.load(a.init, map_location="cpu")
        model.load_state_dict(ck["state"])
        print(f"warm start from {a.init}", flush=True)
    nparam = sum(p.numel() for p in model.parameters())
    opt = torch.optim.AdamW(model.parameters(), lr=a.lr, weight_decay=a.wd)
    n = len(y_t)
    steps = a.epochs * (n // a.bs)
    sched = torch.optim.lr_scheduler.OneCycleLR(opt, max_lr=a.lr, total_steps=steps, pct_start=0.05)
    yv = va[2]["label"].astype(np.float32)
    best = (None, 1e9)
    hist = []
    step = 0
    for ep in range(a.epochs):
        model.train()
        perm = torch.randperm(n)
        tl, tn = 0.0, 0
        for i in range(0, n - a.bs + 1, a.bs):
            ix = perm[i:i + a.bs]
            c = cats_t[ix].to(dev, non_blocking=True).long()
            x = nums_t[ix].to(dev, non_blocking=True).float()
            y = y_t[ix].to(dev, non_blocking=True)
            wb = w_t[ix].to(dev, non_blocking=True)
            loss = (F.binary_cross_entropy_with_logits(model(c, x), y, reduction="none") * wb).sum() / wb.sum()
            opt.zero_grad(set_to_none=True)
            loss.backward()
            opt.step()
            sched.step()
            step += 1
            tl += loss.item() * len(ix)
            tn += len(ix)
        pv = predict(model, va[0], va[1], dev)
        m = ll_stats(pv, yv)
        hist.append({"epoch": ep, "train_ll": tl / tn, **{f"val_{k}": v for k, v in m.items()}, "t": time.time() - t0})
        print(json.dumps(hist[-1]), flush=True)
        if m["ll"] < best[1]:
            best = ({k: v.detach().clone() for k, v in model.state_dict().items()}, m["ll"], ep)
    model.load_state_dict(best[0])
    torch.save({"state": best[0], "dims": model.dims, "spec": spec}, a.out / "model.pt")
    k = hp_fit(va[2]["hp"], yv)
    pt = predict(model, te[0], te[1], dev)
    yt = te[2]["label"].astype(np.float32)
    ph = 1 / (1 + np.exp(-k * te[2]["hp"]))
    np.save(a.out / "test_pred.npy", pt)
    rep = {"ei": ei_info, "name": a.name, "args": {k: str(v) for k, v in vars(a).items()}, "params": nparam, "dims": model.dims, "best_epoch": best[2], "history": hist,
           "hp_ratio_k": k, "n_train": int(n), "test": {}}
    for sname, mask in stages(te[2]).items():
        if mask.sum() == 0:
            continue
        rep["test"][sname] = {"net": ll_stats(pt[mask], yt[mask]), "hp_ratio": ll_stats(ph[mask], yt[mask]),
                              "prior_rate": ll_stats(np.full(mask.sum(), 0.5), yt[mask])}
    meta = {"name": a.name, "data": str(a.data), "best_epoch": best[2], "val_ll": best[1],
            "test_ll": rep["test"]["all"]["net"]["ll"], "trained": time.strftime("%Y-%m-%d")}
    export(model.cpu(), a.out / "model.vnet", meta)
    (a.out / "report.json").write_text(json.dumps(rep, indent=1))
    print(json.dumps(rep["test"], indent=1))


if __name__ == "__main__":
    main()
