"""The docs and examples do what they say.

- Python blocks of README.md, docs/python.md and this package's README run in order, each page in one namespace.
- Links to files and headings of this repository exist.
- docs/python.md names everything public.
- The examples run.
- Shell, TOML and Rust blocks: tools/docs/install_check.py, in CI's `docs` job.
"""

import os
import re
import subprocess
import sys
from pathlib import Path

import pytest
import vgc_engine

ROOT = Path(__file__).resolve().parents[3]
PAGES = ["README.md", "docs/python.md", "crates/vgc-engine-py/README.md", "benchmarks/README.md", "examples/README.md",
         "docs/poke-env.md"]
WITH_PYTHON = ["README.md", "docs/python.md", "crates/vgc-engine-py/README.md", "docs/poke-env.md"]
EXAMPLES = sorted(p.name for p in (ROOT / "examples").glob("*.py") if p.name != "teams.py")


def blocks(page, language):
    """[(line number, code)] of a page's fenced blocks in one language."""
    text = (ROOT / page).read_text(encoding="utf-8")
    return [(text.count("\n", 0, m.start(1)) + 1, m[1]) for m in re.finditer(rf"^```{language}\n(.*?)^```$", text, re.M | re.S)]


@pytest.mark.parametrize("page", WITH_PYTHON)
def test_python_blocks_run(page):
    if page == "docs/poke-env.md":
        pytest.importorskip("poke_env")
    names = {"__name__": "docs"}
    found = blocks(page, "python")
    assert found
    for line, code in found:
        exec(compile("\n" * (line - 1) + code, str(ROOT / page), "exec"), names)


def test_website_has_the_same_install_command():
    command = re.search(r"^pip install .*$", blocks("README.md", "sh")[0][1], re.M)[0]
    assert command in (ROOT / "product-page/index.html").read_text(encoding="utf-8")


@pytest.mark.parametrize("page", PAGES)
def test_every_block_has_a_language_we_check(page):
    text = (ROOT / page).read_text(encoding="utf-8")
    opened = re.findall(r"^```(.*)$", text, re.M)[::2]
    assert set(opened) <= {"python", "sh", "toml", "rust"}, opened


def heading_id(heading):
    """GitHub's anchor for a heading."""
    return re.sub(r"[^\w\- ]", "", heading.strip().lower().replace("`", "")).replace(" ", "-")


@pytest.mark.parametrize("page", PAGES)
def test_links_exist(page):
    text = re.sub(r"^```.*?^```$", "", (ROOT / page).read_text(encoding="utf-8"), flags=re.M | re.S)
    broken = []
    for target in re.findall(r"\]\(([^)\s]+)\)", text):
        target = target.replace("https://github.com/colefoster/vgc-engine/blob/main/", str(ROOT) + "/")
        if re.match(r"[a-z]+:", target):
            continue
        name, _, anchor = target.partition("#")
        file = (ROOT / page).parent / name if name else ROOT / page
        if not file.exists():
            broken.append(target)
        elif anchor and anchor not in map(heading_id, re.findall(r"^#+ (.*)$", file.read_text(encoding="utf-8"), re.M)):
            broken.append(target)
    assert not broken


def test_reference_names_everything_public():
    text = (ROOT / "docs/python.md").read_text(encoding="utf-8")
    reference = text[text.index("## Reference"):] + text[text.index("## Solve an endgame"):text.index("## Make it fast")]
    names = {n for n in dir(vgc_engine) if not n.startswith("_") and n not in ("vgc_engine", "poke_env")}
    for cls in (vgc_engine.Battle, vgc_engine.BattleStream, vgc_engine.PlayerStreams, vgc_engine.PlayerStream):
        names |= {n for n in vars(cls) if not n.startswith("_")}
    code = set(re.findall(r"\w+", " ".join(re.findall(r"`([^`\n]+)`", reference))))
    assert sorted(names - code) == []


def test_benchmark_names_the_showdown_commit_the_engine_follows():
    pin = re.search(r"checkout ([0-9a-f]{40})\n", (ROOT / "benchmarks/README.md").read_text(encoding="utf-8"))[1]
    assert pin in (ROOT / "README.md").read_text(encoding="utf-8")


def test_benchmark_plays_only_legal_pairs():
    import random
    import runpy

    compare = runpy.run_path(str(ROOT / "benchmarks/compare.py"))
    for seed in range(60):
        choose = random.Random(seed).choice
        battle = vgc_engine.Battle.from_teams(compare["SUN"], compare["SAND"], format=compare["FORMAT"], seed=seed)
        result = "continue"
        while result == "continue":
            picks = [compare["pick"](battle, side, choose) for side in (0, 1)]
            for side, pair in enumerate(picks):
                # A third or fourth entry is who comes in after a U-turn. The engine picks that here.
                legal = [joint[:2] for joint in vgc_engine.joint_actions(battle, f"p{side + 1}")]
                if legal:
                    assert pair in legal
                else:  # both fainted, one left
                    assert [c[0] for c in pair] == ["switch", "pass"]
            result = battle.step_move(*picks)


def test_example_teams_are_legal():
    """All but their size: they are the four you bring, of six."""
    import json
    import runpy

    teams = runpy.run_path(str(ROOT / "examples/teams.py"))
    for team in (teams["SUN"], teams["SAND"]):
        text = "\n\n".join(f"{m['species']} @ {m['item']}\nAbility: {m['ability']}\n{m['nature']} Nature\n"
                           + "\n".join("- " + move for move in m["moves"]) for m in json.loads(team))
        assert [p for p in vgc_engine.parse_and_verify(text, format="regmd") if "allows 6" not in p] == []


@pytest.mark.parametrize("name", EXAMPLES)
def test_example_runs(name):
    if name == "rl_env.py":
        pytest.importorskip("gymnasium")
    if name == "poke_env_battles.py":
        pytest.importorskip("poke_env")
    args = {"parallel_battles.py": ["100"], "poke_env_battles.py": ["10"]}.get(name, [])
    env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1", PYTHONIOENCODING="utf-8")
    run = subprocess.run([sys.executable, str(ROOT / "examples" / name), *args], capture_output=True, text=True,
                         encoding="utf-8", env=env, timeout=120)
    assert run.returncode == 0, run.stderr
    assert run.stdout.strip()


def test_env_passes_the_gymnasium_checker(monkeypatch):
    pytest.importorskip("gymnasium")
    from gymnasium.utils.env_checker import check_env

    monkeypatch.syspath_prepend(str(ROOT / "examples"))
    import rl_env

    class AnyAction(rl_env.DoublesEnv):
        """The checker samples without the mask."""

        def step(self, action):
            return super().step(action if int(action) in self.legal else next(iter(self.legal)))

    check_env(AnyAction(), skip_render_check=True)


def test_benchmark_runs_without_showdown(tmp_path):
    out = tmp_path / "result.json"
    subprocess.run([sys.executable, str(ROOT / "benchmarks/compare.py"), "--games", "3", "--repeat", "1", "--json", str(out)],
                   check=True, stdout=subprocess.DEVNULL, timeout=120)
    assert '"us_per_turn"' in out.read_text()
