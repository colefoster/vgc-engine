"""Score the value net and mimikyu's WIN model on the same positions.

  python compare_win.py --data /w/vn/data --run /w/vn/runs/NAME --win WIN_PREDICTIONS.parquet

WIN predictions come from mimikyu `scripts/eval_winrate.py --predictions-out`
(replay_id, turn, pov, label, prediction; one row per pov). A position
matches when (replay id, turn) is a move-request stop in our test split.
WIN sees one side's view plus the protocol history; the value net sees the
full state of both sides (hidden info from later reveals and the prior).
"""
import argparse
import json
from pathlib import Path

import numpy as np
import pandas as pd

from vnet import META_DTYPE, ll_stats


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", type=Path, required=True)
    ap.add_argument("--run", type=Path, required=True)
    ap.add_argument("--win", type=Path, required=True)
    ap.add_argument("--out", type=Path, default=None)
    a = ap.parse_args()
    meta = np.fromfile(a.data / "test.meta", dtype=META_DTYPE)
    ids = {}
    with open(a.data / "test.replays.jsonl") as f:
        for line in f:
            r = json.loads(line)
            ids[r["idx"]] = r["id"]
    pred = np.load(a.run / "test_pred.npy")
    rep = json.loads((a.run / "report.json").read_text())
    k = rep["hp_ratio_k"]
    df = pd.DataFrame({"replay_id": [ids[i] for i in meta["replay"]], "turn": meta["turn"].astype(int),
                       "stop": meta["stop"], "label": meta["label"].astype(float), "net": pred,
                       "hp": 1 / (1 + np.exp(-k * meta["hp"])),
                       "alive": meta["alive1"].astype(int) + meta["alive2"].astype(int)})
    df = df[df.stop == 0].drop(columns="stop")
    w = pd.read_parquet(a.win)
    w1 = w[w.pov == "p1"][["replay_id", "turn", "prediction", "label"]].rename(columns={"prediction": "win_p1view", "label": "wl1"})
    w2 = w[w.pov == "p2"][["replay_id", "turn", "prediction"]].rename(columns={"prediction": "win_p2view"})
    ww = w1.merge(w2, on=["replay_id", "turn"])
    ww["win_p2view"] = 1 - ww["win_p2view"]
    ww["win_sym"] = (ww["win_p1view"] + ww["win_p2view"]) / 2
    m = df.merge(ww, on=["replay_id", "turn"])
    agree = float((m["wl1"] == m["label"]).mean())
    out = {"net_test_move_positions": int(len(df)), "win_positions": int(len(ww)), "matched": int(len(m)),
           "matched_replays": int(m.replay_id.nunique()), "label_agreement": agree, "buckets": {}}
    y = m["label"].to_numpy()
    for name, mask in {"all": np.ones(len(m), bool), "turn1": (m.turn == 1).to_numpy(),
                       "alive<=4": (m.alive <= 4).to_numpy(), "alive5-6": ((m.alive >= 5) & (m.alive <= 6)).to_numpy(),
                       "alive>=7": (m.alive >= 7).to_numpy()}.items():
        out["buckets"][name] = {c: ll_stats(m[c].to_numpy()[mask], y[mask]) for c in ["net", "win_p1view", "win_p2view", "win_sym", "hp"]}
    # Replay-bootstrap CI on LL(net) - LL(win_sym).
    eps = 1e-7
    ll = lambda p: -(y * np.log(np.clip(p, eps, 1 - eps)) + (1 - y) * np.log(np.clip(1 - p, eps, 1 - eps)))
    d = pd.DataFrame({"r": m.replay_id, "a": ll(m["net"].to_numpy()), "b": ll(m["win_sym"].to_numpy())}).groupby("r").agg(["sum", "count"])
    sa, sb, cnt = d["a"]["sum"].to_numpy(), d["b"]["sum"].to_numpy(), d["a"]["count"].to_numpy()
    rng = np.random.default_rng(0)
    draws = []
    for _ in range(1000):
        i = rng.integers(0, len(sa), len(sa))
        draws.append((sa[i].sum() - sb[i].sum()) / cnt[i].sum())
    out["dLL_net_minus_win_sym"] = {"point": float((sa.sum() - sb.sum()) / cnt.sum()), "ci95": [float(x) for x in np.percentile(draws, [2.5, 97.5])]}
    s = json.dumps(out, indent=1)
    print(s)
    if a.out:
        a.out.write_text(s)


if __name__ == "__main__":
    main()
