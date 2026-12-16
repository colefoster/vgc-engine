"""`solve_belief`: Bayesian-game root search over sampled opponent worlds."""
import time

import pytest

import vgc_engine

P1 = """[
    {"species":"maushold","level":50,"ability":"technician","item":"widelens","nature":"jolly","moves":["populationbomb","followme","protect","bite"]},
    {"species":"typhlosion","level":50,"ability":"blaze","item":"choicescarf","nature":"timid","moves":["heatwave","eruption","scorchingsands","shadowball"]}
]"""
P2 = """[
    {"species":"garchomp","level":50,"ability":"roughskin","item":"lifeorb","nature":"jolly","moves":["earthquake","rockslide","dragonclaw","protect"]},
    {"species":"incineroar","level":50,"ability":"intimidate","item":"sitrusberry","nature":"careful","moves":["fakeout","flareblitz","knockoff","partingshot"]}
]"""
CHOMP = """[{"species":"garchomp","level":50,"ability":"roughskin","item":"","nature":"adamant",
             "evs":{"atk":252,"spe":252,"hp":4},"moves":["earthquake","fireblast"]}]"""


def bronzong(ability):
    p2 = ('[{"species":"bronzong","level":50,"ability":"%s","item":"","nature":"relaxed",'
          '"evs":{"hp":252,"def":252},"moves":["gyroball","trickroom"]}]' % ability)
    return vgc_engine.Battle.from_teams(CHOMP, p2, format="singles", seed=5)


@pytest.mark.parametrize("side", ["p1", "p2"])
def test_one_world_is_the_depth1_solve(side):
    b = bronzong("levitate")
    kw = dict(max_depth=1, time_budget_ms=60_000, replay_budget=1_000_000)
    single = vgc_engine.solve_endgame_anytime(b, **kw)
    r = vgc_engine.solve_belief([b], side=side, **kw)
    sign = 1 if side == "p1" else -1
    assert r["converged"] and r["depth_completed"] == 1
    assert abs(r["value_own"] - sign * single["value"]) < 1e-6
    assert r["exploitability"] < 1e-6
    assert r["chosen"] in [j for j, p in r["policy"]]


def test_hidden_ability_weights_the_pick():
    heat, lev = bronzong("heatproof"), bronzong("levitate")
    kw = dict(max_depth=1, time_budget_ms=60_000, replay_budget=1_000_000)
    slot = lambda r: r["chosen"][0][2]
    assert slot(vgc_engine.solve_belief([heat], **kw)) == 0          # Earthquake
    assert slot(vgc_engine.solve_belief([lev], **kw)) == 1           # Fire Blast
    assert slot(vgc_engine.solve_belief([heat, lev], weights=[0.2, 0.8], **kw)) == 1
    r = vgc_engine.solve_belief([heat, lev], weights=[0.9, 0.1], **kw)
    assert slot(r) == 0 and len(r["opp_policies"]) == 2 and abs(sum(r["weights"]) - 1) < 1e-12


def test_python_leaf_is_batched_and_errors_propagate():
    b = vgc_engine.Battle.from_teams(P1, P2, format="doubles", seed=3)
    calls = []

    def leaf(obs):
        calls.append(len(obs))
        return [0.0] * len(obs)

    menu = vgc_engine.joint_actions(b, "p1")[:3]
    r = vgc_engine.solve_belief([b, b], side="p1", leaf=leaf, own_menu=menu, time_budget_ms=60_000)
    assert r["chosen"] in menu and r["own_actions"] == 3
    assert r["leaf_batches"] == len(calls) and r["leaf_states"] == sum(calls)
    assert all(n >= 1 for n in calls)

    def bad(obs):
        raise RuntimeError("boom")

    with pytest.raises(RuntimeError, match="boom"):
        vgc_engine.solve_belief([b], leaf=bad, time_budget_ms=60_000)


def test_deadline():
    b = vgc_engine.Battle.from_teams(P1, P2, format="doubles", seed=3)
    t0 = time.perf_counter()
    r = vgc_engine.solve_belief([b] * 4, time_budget_ms=300, max_depth=3)
    assert time.perf_counter() - t0 < 0.3 + 0.15
    assert r["truncated"]


def test_value_net_leaf(tmp_path):
    """value_net= scores the depth-limit states with the net in Rust: one world equals the anytime solve with
    the same net, and it refuses a Python leaf at the same time."""
    from test_value_net import synthetic_net
    net = vgc_engine.ValueNet(str(synthetic_net(tmp_path / "n.vnet")))
    b = bronzong("levitate")
    kw = dict(max_depth=1, time_budget_ms=60_000, replay_budget=1_000_000)
    single = vgc_engine.solve_endgame_anytime(b, value_net=net, **kw)
    r = vgc_engine.solve_belief([b], value_net=net, **kw)
    assert r["converged"] and abs(r["value_own"] - single["value"]) < 1e-6
    with pytest.raises(ValueError, match="leaf or value_net"):
        vgc_engine.solve_belief([b], value_net=net, leaf=lambda obs: [0.0] * len(obs), **kw)


def test_threads_do_not_change_the_result(tmp_path):
    from test_value_net import synthetic_net
    net = vgc_engine.ValueNet(str(synthetic_net(tmp_path / "n.vnet")))
    b = vgc_engine.Battle.from_teams(P1, P2, format="doubles", seed=3)
    kw = dict(weights=[0.6, 0.4], own_menu=vgc_engine.joint_actions(b, "p1")[:6], value_net=net,
              outcome_classes=True, time_budget_ms=120_000)
    one, four = (vgc_engine.solve_belief([b, b], threads=n, **kw) for n in (1, 4))
    assert one["converged"] and one["root_cells"] > 4
    drop = lambda r: {k: v for k, v in r.items() if k != "elapsed_ms"}  # noqa: E731
    assert drop(one) == drop(four)


def test_threads_keep_the_deadline(tmp_path):
    from test_value_net import synthetic_net
    net = vgc_engine.ValueNet(str(synthetic_net(tmp_path / "n.vnet")))
    b = vgc_engine.Battle.from_teams(P1, P2, format="doubles", seed=3)
    t0 = time.perf_counter()
    r = vgc_engine.solve_belief([b] * 4, value_net=net, threads=4, time_budget_ms=100, max_depth=3)
    assert time.perf_counter() - t0 < 0.1 + 0.15
    assert r["truncated"]


def test_opp_prior_blends_a_model_of_the_opponent(tmp_path):
    from test_value_net import synthetic_net
    net = vgc_engine.ValueNet(str(synthetic_net(tmp_path / "n.vnet")))
    b = vgc_engine.Battle.from_teams(P1, P2, format="doubles", seed=3)
    menu, opp = vgc_engine.joint_actions(b, "p1")[:6], vgc_engine.joint_actions(b, "p2")
    kw = dict(own_menu=menu, value_net=net, outcome_classes=True, time_budget_ms=120_000)
    drop = lambda r: {k: v for k, v in r.items() if k != "elapsed_ms"}  # noqa: E731
    plain = vgc_engine.solve_belief([b, b], **kw)
    model = [(opp[0], 0.75), (opp[5], 0.25)]
    off = vgc_engine.solve_belief([b, b], opp_prior=[model, None], opp_prior_weight=0.0, **kw)
    assert drop(off) == drop(plain) and plain["opp_prior_worlds"] == 0

    # weight 1: the value is the best row against the model's own two columns
    cols = [dict((str(j), v) for j, v in vgc_engine.solve_belief([b], opp_menus=[[o]], **kw)["action_values"])
            for o in (opp[0], opp[5])]
    r = vgc_engine.solve_belief([b], opp_prior=[model], opp_prior_weight=1.0, **kw)
    best = max(0.75 * cols[0][str(j)] + 0.25 * cols[1][str(j)] for j in menu
               if str(j) in cols[0] and str(j) in cols[1])
    assert r["converged"] and r["opp_prior_worlds"] == 1 and r["value_own"] >= best - 1e-6
    # an opponent held partly to a fixed plan is never better for it
    half = vgc_engine.solve_belief([b, b], opp_prior=[model, model], opp_prior_weight=0.5, threads=4, **kw)
    assert plain["value_own"] - 1e-6 <= half["value_own"] <= r["value_own"] + 1e-6
    # an illegal joint leaves the equilibrium opponent
    bad = vgc_engine.solve_belief([b], opp_prior=[[([("switch", 0, 5, -1, -1)], 1.0)]], opp_prior_weight=1.0, **kw)
    assert bad["opp_prior_worlds"] == 0 and abs(bad["value_own"] - plain["value_own"]) < 1e-6
    with pytest.raises(ValueError, match="one entry"):
        vgc_engine.solve_belief([b, b], opp_prior=[model], opp_prior_weight=0.5, **kw)
