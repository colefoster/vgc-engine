"""Policy head on the value-net trunk (`vgc_solver::policy_net`) and the
belief search's interior node menus (docs/solver/policy-net.md)."""
import hashlib
import json
import struct

import numpy as np
import pytest

import vgc_engine
from test_value_net import P1, P2, synthetic_net


def synthetic_head(path, vnet_path, H=8, d=8, seed=1, sha=None):
    """A head file in pnet.py's export_head layout, random weights."""
    sp = vgc_engine.value_net_spec()
    mv = sp["tables"]["move"]
    rng = np.random.default_rng(seed)
    G = sp["n_global"]
    shapes = [(5, H), (mv["rows"], H), (4, H), (7 * d + G, H), (H,), (d, H), (H, H), (H,), (H,), (1,)]
    sha = sha or hashlib.sha256(open(vnet_path, "rb").read()).hexdigest()
    header = json.dumps({"format": "pnet1", "H": H, "d": d, "n_global": G, "trunk_sha256": sha,
                         "move_slugs": mv["slugs"], "move_rows": mv["rows"], "maxc": 32, "meta": {"name": "synthetic"}}).encode()
    with open(path, "wb") as f:
        f.write(b"VGCPNET1" + struct.pack("<I", len(header)) + header)
        for s in shapes:
            f.write(np.ascontiguousarray(rng.normal(0, 0.3, s), dtype="<f4").tobytes())
    return str(path)


@pytest.fixture
def nets(tmp_path):
    vpath = synthetic_net(tmp_path / "t.vnet")
    vn = vgc_engine.ValueNet(vpath)
    pn = vgc_engine.PolicyNet(synthetic_head(tmp_path / "t.pnet", vpath), vn)
    return vn, pn, vpath


def test_load_checks_the_trunk(tmp_path, nets):
    vn, pn, vpath = nets
    assert json.loads(pn.meta)["name"] == "synthetic"
    with pytest.raises(ValueError, match="trunk"):
        vgc_engine.PolicyNet(synthetic_head(tmp_path / "bad.pnet", vpath, sha="0" * 64), vn)
    with pytest.raises(ValueError):
        vgc_engine.PolicyNet(synthetic_head(tmp_path / "d.pnet", vpath, d=12), vn)


def test_joint_logits_and_top_k(nets):
    vn, pn, _ = nets
    b = vgc_engine.Battle.from_teams(P1, P2, format="doubles", seed=3)
    for side in ("p1", "p2"):
        joints = vgc_engine.joint_actions(b, side)
        lg = pn.joint_logits(b, side)
        assert len(lg) == len(joints) and np.isfinite(lg).all() and np.std(lg) > 0
        assert pn.joint_logits(b, side, joints) == lg
        rev = pn.joint_logits(b, side, joints[::-1])
        assert rev == lg[::-1]
        top = pn.top_k(b, 5, side)
        assert top == sorted(range(len(lg)), key=lambda i: (-lg[i], i))[:5]
        assert len(pn.top_k(b, 10_000, side)) == len(joints)


def test_belief_interior_menus(nets):
    vn, pn, _ = nets
    b = vgc_engine.Battle.from_teams(P1, P2, format="doubles", seed=3)
    worlds = [b, b]
    kw = dict(side="p1", time_budget_ms=60_000, value_net=vn, anytime=False)
    d1 = vgc_engine.solve_belief(worlds, max_depth=1, **kw)
    d1p = vgc_engine.solve_belief(worlds, max_depth=1, policy_net=pn, node_k=3, **kw)
    assert d1["value_own"] == d1p["value_own"] and d1p["interior_menu_calls"] == 0
    # Root menus keep the test fast; the interior is full width but for the menus.
    menus = dict(own_menu=vgc_engine.joint_actions(b, "p1")[:4], opp_menus=[vgc_engine.joint_actions(b, "p2")[:4]] * 2)
    t0 = time.time()
    r = vgc_engine.solve_belief(worlds, max_depth=2, policy_net=pn, node_k=3, **menus, **{**kw, "time_budget_ms": 20_000})
    assert time.time() - t0 < 21
    assert r["chosen"] is not None and r["depth_completed"] == 2, (r["depth_completed"], r["elapsed_ms"])
    assert r["interior_menu_calls"] > 0 and r["interior_menu_fallbacks"] == 0
    rr = vgc_engine.solve_belief(worlds, max_depth=2, node_random_seed=7, node_k=3, **menus, **{**kw, "time_budget_ms": 20_000})
    assert rr["depth_completed"] == 2 and rr["interior_menu_calls"] > 0
    print("depth 2 policy", r["elapsed_ms"], "random", rr["elapsed_ms"], "menu calls", r["interior_menu_calls"])
    with pytest.raises(ValueError):
        vgc_engine.solve_belief(worlds, max_depth=2, node_k=3, **kw)
    with pytest.raises(ValueError):
        vgc_engine.solve_belief(worlds, max_depth=2, node_k=3, policy_net=pn, node_random_seed=1, **kw)


import time  # noqa: E402
