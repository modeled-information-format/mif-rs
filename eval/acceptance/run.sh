#!/usr/bin/env bash
# The concept acceptance run (design, "Concept acceptance"): `just acceptance`.
#
#   MIF_RETRIEVAL_GOLD_CORPUS  a clone of design-patterns-for-ai
#   MIF_RETRIEVAL_PLUGIN_REPO  a clone of the Obsidian plugin
#   MIF_RELEASE_REPO           a clone of mif-release [default: ../mif-release],
#                              which takes this repository's crates from GitHub
#                              at the commit that its Cargo.toml names
#
# The clones are only read. It fails at the end when a gate did, with the
# report written all the same.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${MIF_RETRIEVAL_GOLD_CORPUS:?set it to a design-patterns-for-ai clone}"
: "${MIF_RETRIEVAL_PLUGIN_REPO:?set it to an obsidian-plugin clone}"
release_repo="${MIF_RELEASE_REPO:-../mif-release}"
root="$PWD"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

echo "== Building the two programs"
cargo build -q --release -p mif-retrieval-cli
cargo build -q --release --manifest-path "$release_repo/Cargo.toml" -p mif-release-cli
retrieval="${CARGO_TARGET_DIR:-$root/target}/release/mif-retrieval"
release="${CARGO_TARGET_DIR:-$release_repo/target}/release/mif-release"
release="$(cd "$(dirname "$release")" && pwd)/mif-release"

echo "== 1. A release of the fixture vault"
python3 -I fixtures/release/build.py "$work/vault"
(
    cd "$work/vault"
    "$release" check
    "$release" build --version 0.1.0 --out "$work/release"
    "$release" verify "$work/release"
)

echo "== 2. The release, loaded into a new index"
cat > "$work/loader.yaml" <<YAML
index: $work/fixture.db
scopes: $root/fixtures/scopes.toml
definitions: $root/fixtures/corpus
YAML
load() { "$release" load retrieval-index "$1" --release "$work/release" --config "$work/loader.yaml"; }
load plan
load apply
load drift

echo "== 4. design-patterns-for-ai at its pinned commit, indexed from its folder"
commit="$(sed -n 's/^commit = "\(.*\)"$/\1/p' eval/gold.lock)"
mkdir "$work/patterns"
git -C "$MIF_RETRIEVAL_GOLD_CORPUS" archive "$commit" | tar -x -C "$work/patterns"
"$retrieval" index "$work/patterns" --index "$work/patterns.db" --log-level error

echo "== 5. Every gate of a full run, on both vaults"
full() {
    local code=0
    "$retrieval" eval run --name "$1" --corpus "$2" --time 20 --gates full \
        --plugin-repo "$MIF_RETRIEVAL_PLUGIN_REPO" --report "$work/$1.json" > /dev/null || code=$?
    # 2 is a gate that failed, which the report says.
    [ "$code" -eq 0 ] || { [ "$code" -eq 2 ] && [ -s "$work/$1.json" ]; }
}
full proving fixtures/proving/corpus
full design-patterns-for-ai "$MIF_RETRIEVAL_GOLD_CORPUS"

echo "== 3 and 4. Both indexes, served and asked over MCP"
"$retrieval" eval acceptance \
    --served "fixture=$work/fixture.db" --served "design-patterns-for-ai=$work/patterns.db" \
    --run "$work/proving.json" --run "$work/design-patterns-for-ai.json" \
    --report "eval/reports/acceptance-$(date -u +%F).json"
