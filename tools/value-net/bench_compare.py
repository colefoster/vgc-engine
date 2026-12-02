"""Compare endgame_anytime_bench runs that differ only in --leaf.

  python bench_compare.py BASE.jsonl OTHER.jsonl [...]

Per run: mean / p50 / p90 wall ms, leaf ms share, depth completed, exact
solves; against BASE: how often the root argmax joint action changes, and
how well the root value predicts the real game's winner (LL of
(value + 1) / 2, P1's view; fixtures carry the label).
"""
import json
import sys

import numpy as np


def load(p):
    return {r["i"]: r for r in map(json.loads, open(p))}


def ll(v, y, eps=1e-4):
    p = np.clip((np.asarray(v) + 1) / 2, eps, 1 - eps)
    return float(-(y * np.log(p) + (1 - y) * np.log(1 - p)).mean())


def main():
    runs = [(p, load(p)) for p in sys.argv[1:]]
    base_name, base = runs[0]
    keys = sorted(set.intersection(*[set(r) for _, r in runs]))
    # Root-value LL on the fixtures where every run has a value.
    common = [k for k in keys if all(r[k]["value"] is not None for _, r in runs)]
    out = {"fixtures": len(keys), "value_fixtures_all_runs": len(common), "runs": {}}
    for name, r in runs:
        rows = [r[k] for k in keys]
        ms = np.array([x["ms"] for x in rows])
        lm = np.array([x.get("leaf_ms", 0.0) for x in rows])
        dep = np.array([x["depth"] for x in rows])
        y = np.array([r[k]["label"] for k in common], float)
        both_top = [k for k in keys if r[k]["top"] is not None and base[k]["top"] is not None]
        out["runs"][name] = {
            "ms_mean": float(ms.mean()), "ms_p50": float(np.median(ms)), "ms_p90": float(np.percentile(ms, 90)),
            "leaf_ms_mean": float(lm.mean()), "leaf_share": float(lm.sum() / ms.sum()),
            "leaf_calls_mean": float(np.mean([x["leaf_calls"] for x in rows])),
            "leaf_us_per_call": float(lm.sum() * 1000 / max(1, sum(x["leaf_calls"] for x in rows))),
            "depth_mean": float(dep.mean()), "depth0": int((dep == 0).sum()),
            "exact": int(sum(x["prov"] in ("exact", "terminal") for x in rows)),
            "timed_out": int(sum(bool(x["timed_out"]) for x in rows)),
            "top_changed_vs_base": float(np.mean([r[k]["top"] != base[k]["top"] for k in both_top])) if both_top else None,
            "n_top_compared": len(both_top),
            "root_value_ll": ll([r[k]["value"] for k in common], y),
            "root_value_acc": float(np.mean([(r[k]["value"] > 0) == (r[k]["label"] == 1) for k in common])),
        }
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
