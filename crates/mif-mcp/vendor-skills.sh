#!/usr/bin/env bash
# Vendors the skills of a mif-docs-plugin release into crates/mif-mcp/skills
# and rewrites the lock file, skills/VENDOR.json. `just vendor-skills` and the
# vendor-skills workflow both run this, so there is one way to vendor.
#
# Usage: vendor-skills.sh <tag> [local clone of the plugin]
# Run from the repository root. Needs git, jq, tar and shasum.
set -euo pipefail
tag=${1:?usage: vendor-skills.sh <tag> [local clone]}
src=${2:-}
dest=crates/mif-mcp/skills
lock=$dest/VENDOR.json
repo=https://github.com/modeled-information-format/mif-docs-plugin
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if [ -n "$src" ]; then
    git -C "$src" archive "$tag" skills | tar -x -C "$work"
    commit=$(git -C "$src" rev-parse "$tag^{commit}")
else
    git clone --quiet --depth 1 --branch "$tag" "$repo" "$work/clone"
    commit=$(git -C "$work/clone" rev-parse HEAD)
    mv "$work/clone/skills" "$work/skills"
fi
excluded=$(jq -c '.excluded' "$lock")
omitted=$(jq -c '.omitted' "$lock")
if [ -n "$(find "$work/skills" -type l)" ]; then
    echo "error: the skills of $tag hold symbolic links, which the lock file cannot pin" >&2
    exit 1
fi
# The new tree is built beside the old one, which is replaced only at the end.
new=$dest.new
rm -rf "$new"
trap 'rm -rf "$work" "$new"' EXIT
mkdir "$new"
for skill in "$work"/skills/*/; do
    name=$(basename "$skill")
    if jq -e --arg n "$name" 'has($n)' <<<"$excluded" >/dev/null; then
        echo "  excluded: $name"; continue
    fi
    cp -R "$skill" "$new/$name"
    for part in $(jq -r '.[]' <<<"$omitted"); do rm -rf "${new:?}/${name:?}/${part:?}"; done
done
files=$(cd "$new" && find . -type f ! -name VENDOR.json | sed 's|^\./||' | LC_ALL=C sort \
    | while read -r f; do printf '%s\t%s\n' "$f" "$(shasum -a 256 "$f" | cut -d' ' -f1)"; done \
    | jq -Rn '[inputs | split("\t") | {key: .[0], value: .[1]}] | from_entries')
jq -n --arg tag "$tag" --arg commit "$commit" --arg repo "$repo" \
    --argjson excluded "$excluded" --argjson omitted "$omitted" --argjson files "$files" \
    '{pluginVersion: ($tag | ltrimstr("v")), tag: $tag, commit: $commit, source: $repo,
      excluded: $excluded, omitted: $omitted, files: $files}' > "$new/VENDOR.json"
rm -rf "$dest.old"
mv "$dest" "$dest.old"
mv "$new" "$dest"
rm -rf "$dest.old"
echo "vendored $(jq '.files | length' "$lock") files from $tag ($commit)"
