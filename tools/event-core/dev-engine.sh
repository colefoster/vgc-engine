#!/bin/sh
# Builds this worktree's vgc without optimisation and installs it as the engine `dev` for `allgens.js probe`, in seconds.
# For finding bugs only: scores need `allgens.js build`, which builds one commit from an empty folder.
#   sh tools/event-core/dev-engine.sh && node tools/allgens/allgens.js probe gen6singles --count 200 --engine dev-darwin
set -e
cd "$(dirname "$0")/../.."
export CARGO_PROFILE_DEV_DEBUG=0
export VGC_DEX_DIR="${VGC_DEX_DIR:-$HOME/Dev/localdex/data}"
cargo build -q -p vgc-engine-cli --bin vgc
d="${ALLGENS_CACHE:-.cache/allgens}/engine/dev-darwin"
mkdir -p "$d"
cp target/debug/vgc "$d/vgc"
sha=$(shasum -a 256 "$d/vgc" | cut -d' ' -f1)
printf '{"commit":"%s","dirty":true,"sha256":"%s","dex":null,"from":"working files, debug build","built":"%s"}\n' \
	"$(git rev-parse HEAD)" "$sha" "$(date -u +%FT%TZ)" > "$d/engine.json"
echo "$d"
