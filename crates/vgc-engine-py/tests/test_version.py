import re
from pathlib import Path

import vgc_engine


def test_version_matches_pyproject():
    pyproject = Path(__file__).resolve().parents[1] / "pyproject.toml"
    m = re.search(r'^version\s*=\s*"([^"]+)"', pyproject.read_text(), re.M)
    assert m, "no version in pyproject.toml"
    assert vgc_engine.__version__ == m.group(1)


def test_package_carries_the_repository_licences():
    package = Path(__file__).resolve().parents[1]
    for name in ("LICENSE-MIT", "LICENSE-APACHE", "NOTICE"):
        assert (package / name).read_bytes() == (package.parents[1] / name).read_bytes(), f"copy {name} here again"
