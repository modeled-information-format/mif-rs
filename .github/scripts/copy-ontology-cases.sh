#!/usr/bin/env bash
# Copies the shared cases of the ontology check from a checkout of the MIF repository, as
# one commit has them, and records that commit and a digest of the copy.
#
# Usage: copy-ontology-cases.sh <MIF checkout> <commit>
set -euo pipefail

if [ "$#" -ne 2 ]; then
    echo "usage: $0 <MIF checkout> <commit>" >&2
    exit 2
fi
checkout=$1
commit=$(git -C "$checkout" rev-parse --verify "$2^{commit}")
from=test/ontology-check
target=$(cd "$(dirname "$0")/../.." && pwd)/fixtures/ontology-check

new=$(mktemp -d)
trap 'rm -rf "$new"' EXIT
git -C "$checkout" archive "$commit" "$from/README.md" "$from/codes.yaml" "$from/cases" "$from/invalid" |
    tar -x -C "$new"

rm -rf "$target"
mkdir -p "$(dirname "$target")"
mv "$new/$from" "$target"
digest=$(cd "$target" && find . -type f | sed 's|^\./||' | LC_ALL=C sort |
    tr '\n' '\0' | xargs -0 shasum -a 256 | shasum -a 256 | cut -d' ' -f1)
cat > "$target/SOURCE.json" <<JSON
{
  "repository": "https://github.com/modeled-information-format/MIF",
  "path": "$from",
  "commit": "$commit",
  "sha256": "$digest"
}
JSON
echo "copied $(find "$target/cases" -mindepth 1 -maxdepth 1 -type d | wc -l | tr -d ' ') cases," \
    "and $(find "$target/invalid" -type f | wc -l | tr -d ' ') ontologies to refuse, of $commit"
