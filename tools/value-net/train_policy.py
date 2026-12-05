"""Train the policy head on the frozen value-net trunk (pnet.py).

  python train_policy.py --data /w/pn/data --vnet-run /w/vn/runs/vn_octnov_d2 --out /w/pn/runs/NAME [--seed 42]

Reads <data>/{train*,val,test}.{cats,nums,pol,meta} from `policy_net_dataset` and the
trunk's spec.json. Loss = -log sum_{j in label} softmax(joint logits over legal)_j.
Keeps the best-val-loss epoch, exports <out>/model.pnet and <out>/report.json
(top-k label recall vs a uniform random pruner of the same k).
"""
import argparse
import json
import sys
import time
from pathlib import Path

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).parent))
from pnet import MAXC, PNet, export_head, load_pol, unpack_mask, vnet_sha  # noqa: E402
from vnet import VNet, load_split  # noqa: E402

KS = (1, 2, 4, 6, 8, 12)


class Split:
    def __init__(self, prefix, spec):
        cats, nums, _ = load_split(prefix, spec)
        # Dex tables can gain rows after the trunk was trained (e.g. ability `specialorder`, row 319 of 320);
        # an id past the trunk's table would index the next table, so read it as "none".
        rows = np.array([spec["tables"][spec["table_names"][t]]["rows"] for t in spec["cat_table"]], dtype=np.int16)
        bad = cats >= rows
        if bad.any():
            print(f"{prefix}: {int(bad.sum())} ids past the trunk's tables -> 0", flush=True)
            cats[bad] = 0
        pol = load_pol(prefix)
        self.cats, self.nums, self.pol = cats, nums, pol
        self.n = len(pol)

    def batch(self, ix, dev):
        r = self.pol[ix]
        pos = r["pos"].astype(np.int64)
        c = torch.from_numpy(self.cats[pos].astype(np.int64)).to(dev)
        x = torch.from_numpy(self.nums[pos].astype(np.float32)).to(dev)
        side = torch.from_numpy(r["side"].astype(np.int64)).to(dev)
        ca = torch.from_numpy(r["ca"].astype(np.int64)).to(dev)
        cb = torch.from_numpy(r["cb"].astype(np.int64)).to(dev)
        legal = torch.from_numpy(unpack_mask(r["legal"])).to(dev)
        label = torch.from_numpy(unpack_mask(r["label"])).to(dev) & legal
        return c, x, side, ca, cb, legal, label


def loss_fn(logits, legal, label):
    B = logits.shape[0]
    lg = logits.masked_fill(~legal, -1e9).reshape(B, -1)
    ll = logits.masked_fill(~label, -1e9).reshape(B, -1)
    return (torch.logsumexp(lg, -1) - torch.logsumexp(ll, -1)).mean()


def evaluate(model, sp, dev, bs=4096):
    model.eval()
    tot, n = 0.0, 0
    hits = {k: 0.0 for k in KS}
    rnd = {k: 0.0 for k in KS}
    nlegal, nlabel = 0.0, 0.0
    with torch.no_grad():
        for i in range(0, sp.n, bs):
            ix = np.arange(i, min(sp.n, i + bs))
            c, x, side, ca, cb, legal, label = sp.batch(ix, dev)
            lo = model(c, x, side, ca, cb)
            tot += loss_fn(lo, legal, label).item() * len(ix)
            n += len(ix)
            B = len(ix)
            flat = lo.masked_fill(~legal, -1e9).reshape(B, -1)
            order = flat.argsort(-1, descending=True)
            lab = label.reshape(B, -1)
            L = legal.reshape(B, -1).sum(-1).float()
            M = lab.sum(-1).float()
            nlegal += L.sum().item()
            nlabel += M.sum().item()
            ranked_lab = torch.gather(lab, 1, order)
            for k in KS:
                hits[k] += ranked_lab[:, :k].any(-1).float().sum().item()
                # uniform random k of L joints hits one of M labels with prob 1 - C(L-M, k)/C(L, k)
                miss = torch.ones_like(L)
                for t in range(k):
                    f = torch.clamp((L - M - t) / (L - t).clamp(min=1), min=0)
                    miss = torch.where(t < L, miss * f, miss)
                rnd[k] += (1 - miss).sum().item()
    return {"loss": tot / n, "n": n, "mean_legal": nlegal / n, "mean_label": nlabel / n,
            "recall": {k: hits[k] / n for k in KS}, "random_recall": {k: rnd[k] / n for k in KS}}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", type=Path, required=True)
    ap.add_argument("--vnet-run", type=Path, required=True, help="dir with model.pt + model.vnet of the trunk")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--train", default="train")
    ap.add_argument("--epochs", type=int, default=4)
    ap.add_argument("--bs", type=int, default=1024)
    ap.add_argument("--lr", type=float, default=2e-3)
    ap.add_argument("--wd", type=float, default=1e-4)
    ap.add_argument("--H", type=int, default=128)
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--name", default="")
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    torch.manual_seed(a.seed)
    np.random.seed(a.seed)
    dev = "cuda" if torch.cuda.is_available() else "cpu"
    ck = torch.load(a.vnet_run / "model.pt", map_location="cpu")
    spec = ck["spec"]
    vn = VNet(spec, **ck["dims"])
    vn.load_state_dict(ck["state"])
    vn.eval()
    model = PNet(vn, a.H).to(dev)
    t0 = time.time()
    trs = [Split(a.data / t, spec) for t in a.train.split(",")]
    va = Split(a.data / "val", spec)
    te = Split(a.data / "test", spec)
    print(f"loaded train {[t.n for t in trs]} val {va.n} test {te.n} in {time.time() - t0:.0f}s", flush=True)
    params = [p for p in model.parameters() if p.requires_grad]
    opt = torch.optim.AdamW(params, lr=a.lr, weight_decay=a.wd)
    idx = [(j, i) for j, t in enumerate(trs) for i in range(t.n)]
    idx = np.array(idx, dtype=np.int64)
    n = len(idx)
    steps = a.epochs * (n // a.bs)
    sched = torch.optim.lr_scheduler.OneCycleLR(opt, max_lr=a.lr, total_steps=steps, pct_start=0.05)
    best = (None, 1e9, -1)
    hist = []
    for ep in range(a.epochs):
        model.train()
        model.vn.eval()
        perm = np.random.permutation(n)
        tl, tn = 0.0, 0
        for i in range(0, n - a.bs + 1, a.bs):
            sel = idx[perm[i:i + a.bs]]
            parts = []
            for j, t in enumerate(trs):
                ix = np.sort(sel[sel[:, 0] == j, 1])
                if len(ix):
                    parts.append(t.batch(ix, dev))
            b = [torch.cat([p[q] for p in parts]) for q in range(7)]
            loss = loss_fn(model(*b[:5]), b[5], b[6])
            opt.zero_grad(set_to_none=True)
            loss.backward()
            opt.step()
            sched.step()
            tl += loss.item() * len(sel)
            tn += len(sel)
        m = evaluate(model, va, dev)
        hist.append({"epoch": ep, "train_loss": tl / tn, "val": m, "t": time.time() - t0})
        print(json.dumps(hist[-1]), flush=True)
        if m["loss"] < best[1]:
            best = ({k: v.detach().clone() for k, v in model.state_dict().items()}, m["loss"], ep)
    model.load_state_dict(best[0])
    torch.save({"state": best[0], "H": a.H}, a.out / "model.pt")
    mt = evaluate(model, te, dev)
    sha = vnet_sha(a.vnet_run / "model.vnet")
    meta = {"name": a.name, "best_epoch": best[2], "val_loss": best[1], "test_loss": mt["loss"],
            "trunk": str(a.vnet_run), "trained": time.strftime("%Y-%m-%d"), "seed": a.seed}
    export_head(model.cpu(), a.out / "model.pnet", sha, spec, meta)
    rep = {"name": a.name, "args": {k: str(v) for k, v in vars(a).items()}, "best_epoch": best[2], "history": hist,
           "test": mt, "trunk_sha256": sha, "params": sum(p.numel() for p in params)}
    (a.out / "report.json").write_text(json.dumps(rep, indent=1))
    print(json.dumps(mt, indent=1))


if __name__ == "__main__":
    main()
