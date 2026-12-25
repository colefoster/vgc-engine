#!/bin/sh
# commit_cost.sh COMMITS...: for each commit, in order, on macOS: does it build with and without ps-rng, does it play the
# same games as the commit before it (step_digest), and its retired instructions per step (perf_bench).
# A stand-in for ci_guard.sh's valgrind count. Work files: $OUT (default .cache/commit-cost). BATTLES sets the digest's games.
set -u
cd "$(git rev-parse --show-toplevel)" || exit 1
OUT=${OUT:-$PWD/.cache/commit-cost}; mkdir -p "$OUT/src" "$OUT/bin" "$OUT/digest"
count() { # BINARY BATTLES -> "instructions steps", the lower of two runs
  for _ in 1 2; do /usr/bin/time -l "$1" --battles "$2" 2>&1 |
    awk '/instructions retired/{n=$1} {for (i=2;i<=NF;i++) if ($i ~ /^steps/ && $(i-1)+0) k=$(i-1)+0} END{printf "%.0f %.0f\n", n, k}'; done | sort -n | head -1
}
prev=
for c in "$@"; do
  c=$(git rev-parse --short=8 "$c") || exit 1
  if [ ! -s "$OUT/digest/$c" ]; then
    rm -rf "$OUT/new"; mkdir "$OUT/new"; git archive "$c" crates data Cargo.toml Cargo.lock | tar x -C "$OUT/new"
    rsync -rc --delete "$OUT/new/" "$OUT/src/"
    export CARGO_TARGET_DIR="$OUT/target"
    (cd "$OUT/src" && cargo build --release -q -p vgc-engine-golden --example perf_bench --example step_digest) || { echo "$c does not build"; continue; }
    (cd "$OUT/src" && cargo check -q -p vgc-engine-core --features ps-rng) || echo "$c does not build with ps-rng"
    cp "$OUT/target/release/examples/perf_bench" "$OUT/bin/$c"
    "$OUT/target/release/examples/step_digest" --battles "${BATTLES:-1500}" > "$OUT/digest/$c"
  fi
  same=first; [ -n "$prev" ] && { cmp -s "$OUT/digest/$prev" "$OUT/digest/$c" && same=same || same=DIFFERS; }; prev=$c
  set -- $(count "$OUT/bin/$c" 500) $(count "$OUT/bin/$c" 6000)
  echo "$c $same $(( ($3 - $1) / ($4 - $2) )) $(git log -1 --format=%s "$c")"
done
