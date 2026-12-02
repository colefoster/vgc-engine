#!/usr/bin/env bash
# Performance regression guard: compares two perf_bench binaries (the base
# commit's and the head's) by instructions executed per step, counted by
# valgrind's cachegrind.
#
# Usage:
#   tools/perf/ci_guard.sh BASE_PERF_BENCH HEAD_PERF_BENCH
#
# Env:
#   BATTLES       battles per run (default 1000, about 20k steps; ~5 s each under cachegrind)
#   MAX_PCT       allowed growth of instructions/step, in percent (default 5)
#   ALLOW         set to 1 to report a regression without failing
#   WALL_RUNS     alternating wall-clock runs per binary, informational only (default 5)
#
# Why instruction counts, not ns/step: GitHub-hosted runners are shared VMs
# whose wall-clock timings swing by 10-20% between runs, so a 5-10% time
# threshold would be flaky. Cachegrind's instruction count for a fixed-seed
# perf_bench run is deterministic, and on this engine it tracks ns/step
# closely (docs/perf/2026-12-perf-recovery.md: 36e9c43e -> 0.7.0 was +40%
# instructions/step and +39% ns/step). Mispredicted branches (cachegrind's
# simulated predictor) are reported alongside; the gate is instructions.
# Both binaries are built in the same job, so the toolchain matches.
set -euo pipefail

BASE="$1"
HEAD="$2"
BATTLES="${BATTLES:-1000}"
MAX_PCT="${MAX_PCT:-5}"
ALLOW="${ALLOW:-0}"
WALL_RUNS="${WALL_RUNS:-5}"

count() {
  valgrind --tool=cachegrind --cache-sim=no --branch-sim=yes --cachegrind-out-file=/dev/null \
    "$1" --battles "$BATTLES" 2>&1 \
  | python3 -c '
import re, sys
t = sys.stdin.read()
steps = int(re.search(r"battles, (\d+) steps", t).group(1))
ir = int(re.search(r"I\s+refs:\s+([\d,]+)", t).group(1).replace(",", ""))
mp = int(re.search(r"Mispredicts:\s+([\d,]+)", t).group(1).replace(",", ""))
print(steps, ir, mp)
'
}

read -r b_steps b_ir b_mp < <(count "$BASE")
read -r h_steps h_ir h_mp < <(count "$HEAD")

wall=""
for _ in $(seq "$WALL_RUNS"); do
  for v in base head; do
    bin="$BASE"; [ "$v" = head ] && bin="$HEAD"
    ns=$("$bin" --battles 3000 2>&1 | grep -o '[0-9]* ns/step' | cut -d' ' -f1)
    wall="$wall $v:$ns"
  done
done

B_STEPS=$b_steps B_IR=$b_ir B_MP=$b_mp H_STEPS=$h_steps H_IR=$h_ir H_MP=$h_mp \
MAX_PCT=$MAX_PCT ALLOW=$ALLOW WALL="$wall" python3 - <<'PY'
import os, statistics, sys
e = os.environ
b_ir = int(e["B_IR"]) / int(e["B_STEPS"]); h_ir = int(e["H_IR"]) / int(e["H_STEPS"])
b_mp = int(e["B_MP"]) / int(e["B_STEPS"]); h_mp = int(e["H_MP"]) / int(e["H_STEPS"])
wall = {"base": [], "head": []}
for x in e["WALL"].split():
    k, v = x.split(":")
    if v:
        wall[k].append(int(v))
pct = (h_ir / b_ir - 1) * 100
print(f"{'':<22}{'base':>12}{'head':>12}{'change':>10}")
print(f"{'instructions/step':<22}{b_ir:>12,.0f}{h_ir:>12,.0f}{pct:>+9.1f}%")
print(f"{'mispredicts/step':<22}{b_mp:>12,.0f}{h_mp:>12,.0f}{(h_mp / b_mp - 1) * 100:>+9.1f}%")
if wall["base"] and wall["head"]:
    wb, wh = statistics.median(wall["base"]), statistics.median(wall["head"])
    print(f"{'ns/step (wall, median)':<22}{wb:>12,.0f}{wh:>12,.0f}{(wh / wb - 1) * 100:>+9.1f}%   (informational: shared runner)")
limit = float(e["MAX_PCT"])
if pct > limit:
    msg = f"instructions/step grew {pct:.1f}% (limit {limit:.0f}%)"
    if e["ALLOW"] == "1":
        print(f"WARNING: {msg}; allowed by the perf-regression-ok label")
    else:
        print(f"FAIL: {msg}. If the cost is intended, add the perf-regression-ok label.")
        sys.exit(1)
else:
    print(f"OK: within {limit:.0f}%")
PY
