#!/usr/bin/env python3
"""Do what README.md, docs/python.md and benchmarks/README.md tell a new user to do, in a clean environment.

    python tools/docs/install_check.py [--skip-benchmark]

It runs the pages' shell blocks in a temporary folder, then builds the README's Rust program. The one change: the commit checked out here (commit your work first) stands in for GitHub's.
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GITHUB = "https://github.com/colefoster/vgc-engine"


def blocks(page, language):
    return re.findall(rf"^```{language}\n(.*?)^```$", (ROOT / page).read_text(encoding="utf-8"), re.M | re.S)


def run(what, command, **kw):
    print(f"\n=== {what}\n{command if isinstance(command, str) else ' '.join(map(str, command))}", flush=True)
    start = time.monotonic()
    subprocess.run(command, check=True, **kw)
    print(f"=== {time.monotonic() - start:.0f} s", flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--skip-benchmark", action="store_true", help="leave out the Showdown download and the speed test")
    args = p.parse_args()
    head = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "HEAD"], check=True, stdout=subprocess.PIPE, text=True).stdout.strip()

    install = {b for page in ("README.md", "docs/python.md") for b in blocks(page, "sh") if "pip install" in b}
    assert len(install) == 1, "README.md and docs/python.md must give the same install command"
    commands = blocks("README.md", "sh")[1:]
    toml, rust = blocks("README.md", "toml"), blocks("README.md", "rust")
    assert len(toml) == len(rust) == 1 and f'git = "{GITHUB}"' in toml[0]

    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp).resolve()
        bin_ = tmp / ".venv" / ("Scripts" if os.name == "nt" else "bin")
        bash = shutil.which("bash")  # a bare "bash" is WSL's on Windows
        env = {k: v for k, v in os.environ.items() if k not in ("VGC_DEX_DIR", "PYTHONPATH", "CARGO_TARGET_DIR")}
        env["PATH"] = str(bin_) + os.pathsep + env["PATH"]

        shell = install.pop().replace(f"git+{GITHUB}", f"git+{ROOT.as_uri()}@{head}")
        shell = shell.replace("python3", f'"{Path(sys.executable).as_posix()}"').replace(".venv/bin", f".venv/{bin_.name}")
        run("install, as README.md says", [bash, "-ec", shell], cwd=tmp, env=env)
        check = f"import vgc_engine; assert vgc_engine.__commit__ == {head!r}, vgc_engine.__commit__"
        run("the module is this commit", [str(bin_ / "python"), "-c", check], cwd=tmp, env=env)
        python = blocks("README.md", "python")[0]
        run("first battle, from README.md", [str(bin_ / "python"), "-c", python], cwd=tmp, env=env)
        for block in commands:
            run("command line, from README.md", [bash, "-ec", block], cwd=ROOT, env=env)

        crate = tmp / "crate"
        (crate / "src").mkdir(parents=True)
        path = (ROOT / "crates" / "vgc-engine-core").as_posix()
        (crate / "Cargo.toml").write_text('[package]\nname = "readme"\nversion = "0.0.0"\nedition = "2024"\n\n'
                                          + toml[0].replace(f'git = "{GITHUB}"', f'path = "{path}"'))
        (crate / "src" / "main.rs").write_text(rust[0], encoding="utf-8")
        run("the Rust program in README.md", ["cargo", "run", "--release"], cwd=crate,
            env={**env, "CARGO_TARGET_DIR": str(ROOT / "target"), "VGC_DEX_DIR": str(ROOT / "data" / "dex")})

        if not args.skip_benchmark:
            for block in blocks("benchmarks/README.md", "sh"):
                block = block.replace(f"git clone {GITHUB}", f'git clone "{ROOT.as_posix()}" vgc-engine')
                run("speed test, from benchmarks/README.md", [bash, "-ec", block], cwd=tmp, env=env)


if __name__ == "__main__":
    sys.exit(main())
