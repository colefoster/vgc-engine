import re
from pathlib import Path

import vgc_engine


def test_version_matches_pyproject():
    pyproject = Path(__file__).resolve().parents[1] / "pyproject.toml"
    m = re.search(r'^version\s*=\s*"([^"]+)"', pyproject.read_text(), re.M)
    assert m, "no version in pyproject.toml"
    assert vgc_engine.__version__ == m.group(1)
