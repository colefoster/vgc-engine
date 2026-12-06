"""State-only value net: zero-copy encoding, the CPU net, and its use as the
solver leaf (`vgc_solver::value_net`, docs/solver/value-net.md)."""
import json
import struct

import pytest

# numpy is a test-only dependency (CI installs it); skip rather than abort collection.
np = pytest.importorskip("numpy")

import vgc_engine

P1 = """[
    {"species":"garchomp","level":50,"ability":"roughskin","item":"lifeorb","nature":"jolly","moves":["earthquake","rockslide","dragonclaw","protect"]},
    {"species":"incineroar","level":50,"ability":"intimidate","item":"sitrusberry","nature":"careful","moves":["fakeout","flareblitz","knockoff","partingshot"]}
]"""
P2 = """[
    {"species":"maushold","level":50,"ability":"technician","item":"widelens","nature":"jolly","moves":["populationbomb","followme","protect","bite"]},
    {"species":"typhlosion","level":50,"ability":"blaze","item":"choicescarf","nature":"timid","moves":["heatwave","eruption","scorchingsands","shadowball"]}
]"""


def synthetic_net(path, h1=16, d=8, h2=16, h3=8, seed=0):
    """A weight file with random weights in the layout export.py writes."""
    sp = vgc_engine.value_net_spec()
    rng = np.random.default_rng(seed)
    blobs = [rng.normal(0, 0.2, (sp["tables"][t]["rows"], h1)) for t in sp["table_names"]]
    for t in blobs:
        t[0] = 0
    shapes = [(sp["num_per_mon"], h1), (h1,), (h1, d), (d,), (6 * d + sp["n_global"], h2), (h2,), (h2, h3), (h3,), (h3,), (1,)]
    blobs += [rng.normal(0, 0.2, s) for s in shapes]
    header = json.dumps({"feature_version": sp["feature_version"], "dims": {"h1": h1, "d": d, "h2": h2, "h3": h3},
                         "tables": sp["tables"]}).encode()
    with open(path, "wb") as f:
        f.write(b"VGCVNET1" + struct.pack("<I", len(header)) + header)
        for b in blobs:
            f.write(np.ascontiguousarray(b, dtype="<f4").tobytes())
    return str(path)


def test_encode_writes_into_numpy():
    sp = vgc_engine.value_net_spec()
    b = vgc_engine.Battle.from_teams(P1, P2, format="doubles", seed=3)
    cats = np.full((2, sp["n_cat"]), -7, dtype=np.int32)
    nums = np.full((2, sp["n_num"]), -7, dtype=np.float32)
    vgc_engine.value_net_encode([b, b], cats, nums)
    assert (cats[0] == cats[1]).all() and (nums[0] == nums[1]).all()
    assert cats.min() >= 0 and nums.min() > -7
    mon = nums[0, : sp["n_mons"] * sp["num_per_mon"]].reshape(sp["n_mons"], sp["num_per_mon"])
    assert mon[:, 0].tolist() == [1, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0]


def test_encode_rejects_wrong_buffers():
    sp = vgc_engine.value_net_spec()
    b = vgc_engine.Battle.from_teams(P1, P2, format="doubles", seed=3)
    with pytest.raises(ValueError):
        vgc_engine.value_net_encode([b], np.zeros((2, sp["n_cat"]), np.int32), np.zeros((1, sp["n_num"]), np.float32))
    with pytest.raises((ValueError, BufferError, TypeError)):
        vgc_engine.value_net_encode([b], np.zeros((1, sp["n_cat"]), np.int64), np.zeros((1, sp["n_num"]), np.float32))


def test_net_values_and_solver_leaf(tmp_path):
    net = vgc_engine.ValueNet(synthetic_net(tmp_path / "n.vnet"))
    a = vgc_engine.Battle.from_teams(P1, P2, format="doubles", seed=3)
    swapped = vgc_engine.Battle.from_teams(P2, P1, format="doubles", seed=3)
    mirror = vgc_engine.Battle.from_teams(P1, P1, format="doubles", seed=3)
    va, vs, vm = net.values([a, swapped, mirror])
    assert -1 <= va <= 1 and abs(va + vs) < 1e-5 and abs(vm) < 1e-6
    p = net.win_prob([a])[0]
    assert abs((2 * p - 1) - va) < 1e-6
    r = vgc_engine.solve_endgame_anytime(a, time_budget_ms=60_000, max_depth=1, replay_budget=200_000, value_net=net)
    base = vgc_engine.solve_endgame_anytime(a, time_budget_ms=60_000, max_depth=1, replay_budget=200_000)
    assert r["depth_completed"] == 1 and base["depth_completed"] == 1
    assert r["value"] != base["value"]
