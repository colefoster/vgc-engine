"""vgc_engine.poke_env: poke-env's own players and environments, unchanged, without a server."""

import asyncio
import random
import runpy
from pathlib import Path

import pytest

pytest.importorskip("poke_env")
import numpy as np
import vgc_engine
from gymnasium.spaces import Box
from poke_env import AccountConfiguration
from poke_env.environment import DoublesEnv, SingleAgentWrapper, SinglesEnv
from poke_env.player import ForfeitBattleOrder, MaxBasePowerPlayer, Player, RandomPlayer, SimpleHeuristicsPlayer
from vgc_engine.poke_env import connect

ROOT = Path(__file__).resolve().parents[3]
TEAM = runpy.run_path(str(ROOT / "examples/poke_env_battles.py"))["TEAM"]
FORMATS = ["gen9ou", "gen9customgame", "gen9vgc2025regi", "gen9doublescustomgame"]


def player(cls, battle_format="gen9ou", **kw):
    return cls(battle_format=battle_format, team=kw.pop("team", TEAM), start_listening=False, **kw)


def needs_ps_rng():
    """Gens 1 to 8 are in every wheel but one built without this feature."""
    mon = '[{"species": "Snorlax", "moves": ["Body Slam"]}]'
    try:
        vgc_engine.Battle.from_teams(mon, mon, ps_seed="1,2,3,4")
    except ValueError as e:
        if "built with the ps-rng feature" in str(e):
            pytest.skip("built without ps-rng")


def battle(a, b, n=3):
    asyncio.run(asyncio.wait_for(a.battle_against(b, n_battles=n), 60))


@pytest.mark.parametrize("battle_format", FORMATS)
def test_poke_envs_players_battle(battle_format, caplog):
    a, b = player(RandomPlayer, battle_format), player(SimpleHeuristicsPlayer, battle_format)
    connect(a, b, seed=1)
    battle(a, b, 10)
    assert a.n_finished_battles == b.n_finished_battles == 10
    assert a.n_won_battles == b.n_lost_battles
    assert b.n_won_battles > 5
    assert not [r for r in caplog.records if r.levelname in ("ERROR", "CRITICAL")]
    # Nothing is left behind.
    server = a.ps_client.websocket.server
    assert not server.rooms and not server.challenges


def test_open_team_sheets():
    class Looks(RandomPlayer):
        def teampreview(self, battle):
            self.seen = [mon.item for mon in battle.opponent_team.values()]
            return super().teampreview(battle)

    a, b = (player(Looks, "gen9vgc2025regi", accept_open_team_sheet=True) for _ in range(2))
    connect(a, b, seed=1)
    battle(a, b, 1)
    assert "leftovers" in a.seen and "leftovers" in b.seen


def test_one_player_refuses_open_team_sheets():
    a = player(RandomPlayer, "gen9vgc2025regi", accept_open_team_sheet=True)
    b = player(RandomPlayer, "gen9vgc2025regi")
    connect(a, b, seed=1)
    battle(a, b, 2)
    battle(b, a, 2)
    assert a.n_finished_battles == 4


def test_the_seed_repeats_a_run():
    def run(seed):
        random.seed(5)
        a, b = player(RandomPlayer), player(RandomPlayer)
        connect(a, b, seed=seed)
        battle(a, b, 4)
        return [(x.turn, x.won, sorted((str(m), m.current_hp) for m in x.team.values())) for x in a.battles.values()]

    assert run(1) == run(1) != run(2)


def test_many_battles_at_once():
    a, b = (player(RandomPlayer, max_concurrent_battles=8) for _ in range(2))
    connect(a, b)
    battle(a, b, 30)
    assert a.n_finished_battles == 30


def test_three_players_and_the_ladder():
    trio = [player(cls) for cls in (RandomPlayer, MaxBasePowerPlayer, SimpleHeuristicsPlayer)]
    connect(*trio, seed=1)
    a, b, c = trio
    battle(a, b, 1)
    battle(b, c, 1)
    battle(c, a, 1)
    assert [p.n_finished_battles for p in trio] == [2, 2, 2]

    async def ladder():
        await asyncio.wait_for(asyncio.gather(a.ladder(3), b.ladder(3)), 60)

    asyncio.run(ladder())
    assert [p.n_finished_battles for p in trio] == [5, 5, 2]


def test_forfeit():
    class Quits(Player):
        def choose_move(self, battle):
            return ForfeitBattleOrder()

    a, b = player(Quits), player(RandomPlayer)
    connect(a, b)
    battle(a, b, 2)
    assert (a.n_lost_battles, b.n_won_battles) == (2, 2)


def test_refused_choices_come_back():
    class Stubborn(RandomPlayer):
        refused = 0

        def choose_move(self, battle):
            if self.refused < 3:
                self.refused += 1
                return self.create_order("/choose move 9")
            return super().choose_move(battle)

    a, b = player(Stubborn), player(RandomPlayer)
    connect(a, b)
    battle(a, b, 1)
    assert a.refused == 3 and a.n_finished_battles == 1


def env(base, battle_format, **kw):
    class Env(base):
        def __init__(self, **options):
            super().__init__(**options)
            self.observation_spaces = {agent: Box(0, 1000, shape=(1,), dtype=np.float32) for agent in self.possible_agents}

        def embed_battle(self, battle):
            return np.array([battle.turn], dtype=np.float32)

        def calc_reward(self, battle):
            return self.reward_computing_helper(battle, victory_value=1)

    return Env(battle_format=battle_format, team=kw.pop("team", TEAM), start_listening=False, choose_on_teampreview=False, strict=False, log_level=50)


def sample(space, mask, rng):
    """A random action. In doubles each slot is drawn by itself; poke-env replaces a pair that doesn't go together."""
    sizes = getattr(space, "nvec", [len(mask)])
    parts = np.split(np.asarray(mask), np.cumsum(sizes)[:-1])
    picks = [rng.choice(np.flatnonzero(p)) for p in parts]
    return np.array(picks) if hasattr(space, "nvec") else picks[0]


ENVS = [(SinglesEnv, "gen9ou"), (DoublesEnv, "gen9vgc2025regi")]


@pytest.mark.parametrize("base, battle_format", ENVS)
def test_environment_for_two(base, battle_format):
    e, rng = env(base, battle_format), np.random.default_rng(0)
    connect(e, seed=1)
    for limit in (1000, 5, 1000):  # the second one is left in the middle
        obs, _ = e.reset()
        for _ in range(limit):
            obs, reward, term, trunc, _ = e.step({a: sample(e.action_spaces[a], obs[a]["action_mask"], rng) for a in e.agents})
            if not e.agents:
                break
        assert limit == 5 or (not e.agents and sorted(reward.values()) == [-1, 1])
    e.close()


@pytest.mark.parametrize("base, battle_format", ENVS)
def test_environment_against_a_player(base, battle_format):
    e, rng = SingleAgentWrapper(env(base, battle_format), player(SimpleHeuristicsPlayer, battle_format)), np.random.default_rng(0)
    connect(e, seed=1)
    for _ in range(2):
        obs, _ = e.reset()
        for _ in range(1000):
            obs, reward, terminated, truncated, _ = e.step(sample(e.action_space, obs["action_mask"], rng))
            if terminated or truncated:
                break
        assert terminated and reward in (-1, 1)
    e.close()


OLD = {
    "gen1ou": "Tauros|||NoAbility|bodyslam,hyperbeam,blizzard|||||||]Starmie|||NoAbility|surf,thunderbolt,recover|||||||",
    "gen2ou": "Snorlax||leftovers|NoAbility|bodyslam,rest,earthquake|||||||]Starmie||leftovers|NoAbility|surf,recover|||||||",
    "gen3ou": "Swampert||leftovers|torrent|earthquake,icebeam,protect|||||||]Gengar||leftovers|levitate|thunderbolt,icepunch|||||||",
    "gen4doublesou": "Garchomp||yacheberry|sandveil|earthquake,dragonclaw,protect|||||||]Zapdos||leftovers|pressure|thunderbolt,"
                     "heatwave|||||||]Metagross||lumberry|clearbody|meteormash,explosion|||||||",
    "gen8vgc2021": "Garchomp||lifeorb|roughskin|earthquake,protect|||||||]Zapdos||leftovers|pressure|thunderbolt,protect|||||||]"
                   "Rillaboom||assaultvest|grassysurge|woodhammer|||||||]Incineroar||sitrusberry|intimidate|flareblitz,protect|||||||",
}
MODERN = "Garchomp||leftovers|roughskin|earthquake,dragonclaw,protect|||||||]Rotom-Wash||lumberry|levitate|thunderbolt,hydropump|||||||"
OLD.update(dict.fromkeys(("gen5ou", "gen6doublesou", "gen7ou", "gen8doublesou", "gen9championsnationaldex"), MODERN))


@pytest.mark.parametrize("battle_format", OLD)
def test_older_generations(battle_format, caplog):
    needs_ps_rng()
    a, b = (player(cls, battle_format, team=OLD[battle_format]) for cls in (RandomPlayer, SimpleHeuristicsPlayer))
    connect(a, b, seed=3)
    battle(a, b, 5)
    assert a.n_finished_battles == b.n_finished_battles == 5
    assert not [r for r in caplog.records if r.levelname in ("ERROR", "CRITICAL")]


def test_open_team_sheets_in_an_older_generation(caplog):
    """There are none, so a player that asks for them plays without."""
    needs_ps_rng()
    caplog.set_level(25)  # poke-env logs refused choices below WARNING
    a, b = (player(RandomPlayer, "gen8vgc2021", team=OLD["gen8vgc2021"], accept_open_team_sheet=True) for _ in range(2))
    connect(a, b, seed=3)
    battle(a, b)
    assert a.n_finished_battles == 3
    assert not [r for r in caplog.records if r.levelno >= 25]  # one order for each request: a second would be refused


@pytest.mark.parametrize("battle_format", ["gen1ou", "gen4doublesou", "gen8vgc2021"])
def test_older_generations_end_early_and_train(battle_format):
    needs_ps_rng()

    class Quits(Player):
        def choose_move(self, battle):
            return ForfeitBattleOrder()

    a, b = (player(cls, battle_format, team=OLD[battle_format]) for cls in (Quits, RandomPlayer))
    connect(a, b, seed=3)
    battle(a, b, 2)
    assert (a.n_lost_battles, b.n_won_battles) == (2, 2)

    base = SinglesEnv if battle_format == "gen1ou" else DoublesEnv
    team = OLD[battle_format].replace("explosion", "protect")  # Explosion can end a battle in a tie
    e, rng = env(base, battle_format, team=team), np.random.default_rng(0)
    connect(e, seed=1)
    obs, _ = e.reset()
    for _ in range(1000):
        obs, reward, _, _, _ = e.step({a: sample(e.action_spaces[a], obs[a]["action_mask"], rng) for a in e.agents})
        if not e.agents:
            break
    assert not e.agents and sorted(reward.values()) == [-1, 1]
    e.close()


def test_a_team_of_another_generation_is_refused():
    needs_ps_rng()
    with pytest.raises(ValueError, match="(?i)rillaboom|knock ?off|grassy"):
        connect(player(RandomPlayer, "gen1ou", team="Rillaboom||assaultvest|grassysurge|knockoff|||||||"))


def test_what_connect_refuses():
    for battle_format, why in (("gen9randombattle", "random teams"), ("gen8vgc2020", "Unidentified format: gen8vgc2020|gen 9 only"), ("gen9vgc2025regibo3", "best-of-three")):
        with pytest.raises(ValueError, match=why):
            connect(player(RandomPlayer, battle_format))
    a = player(RandomPlayer)
    connect(a)
    with pytest.raises(ValueError, match="already connected"):
        connect(a, player(RandomPlayer))
    same = AccountConfiguration("Same Name", None)
    with pytest.raises(ValueError, match="same name"):
        connect(player(RandomPlayer, account_configuration=same), player(RandomPlayer, account_configuration=same))
    with pytest.raises(ValueError, match="event loops"):
        connect(env(SinglesEnv, "gen9ou"), player(RandomPlayer))


def test_connect_refuses_a_player_with_a_server():
    a = player(RandomPlayer)
    a.ps_client._listening_coroutine = None  # what start_listening=True leaves
    with pytest.raises(ValueError, match="start_listening=False"):
        connect(a)


def test_mistakes_that_would_leave_a_player_waiting():
    with pytest.raises(ValueError, match="Notamon|notamon"):
        connect(player(RandomPlayer, team="Notamon|||||||||||"))
    with pytest.raises(ValueError, match="environment has no team"):
        connect(env(SinglesEnv, "gen9ou", team=None))
    a, b = player(RandomPlayer), player(RandomPlayer, team=None)
    connect(a, b)
    with pytest.raises(ValueError, match="has no team"):
        battle(a, b, 1)
    a, b = player(RandomPlayer), player(RandomPlayer)
    connect(a, b)
    b._team = type("Builder", (), {"yield_team": lambda self: "Notamon|||||||||||"})()
    with pytest.raises(ValueError, match="Notamon|notamon"):
        battle(a, b, 1)
    assert not a.ps_client.websocket.server.rooms
    a, c = player(RandomPlayer), player(RandomPlayer, "gen9customgame")
    connect(a, c)
    with pytest.raises(ValueError, match="plays gen9customgame, not gen9ou"):
        battle(a, c, 1)
