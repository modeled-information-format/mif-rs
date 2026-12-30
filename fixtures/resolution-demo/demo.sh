#!/usr/bin/env bash
# Shows how mif-cli resolves urn:mif: identifiers and checks records against
# their ontology, on the invented harbor in this folder. It writes no file.
#
# Each step prints its command and the real output, and is checked: the exit
# code has to be right, the expected texts have to be there, and a step that
# expects no warning may print none.
#
# Usage: demo.sh [MIF_CLI [OLDER_MIF_CLI]]
#   MIF_CLI        the program to show; default: target/debug/mif-cli
#   OLDER_MIF_CLI  an older program, to run the same commands for comparison.
#                  Its output is shown and not checked.
# Exit codes: 0 all as expected, 1 a step differs, 2 usage, 4 no program.
#
# No `set -e`: the script goes on after a step that differs, and counts it.
set -uo pipefail

if [ "$#" -gt 2 ]; then
    echo "demo.sh: usage: demo.sh [MIF_CLI [OLDER_MIF_CLI]]" >&2
    exit 2
fi
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Prints the absolute path of a program, because the steps run in this folder.
program() {
    if [ ! -f "$1" ] || [ ! -x "$1" ]; then
        echo "demo.sh: no program at $1 (build it with: cargo build -p mif-cli)" >&2
        return 4
    fi
    printf '%s/%s\n' "$(cd "$(dirname "$1")" && pwd)" "$(basename "$1")"
}
new="$(program "${1:-$here/../../target/debug/mif-cli}")" || exit 4
old=""
if [ "$#" -eq 2 ]; then
    old="$(program "$2")" || exit 4
fi
cd "$here" || exit 4

steps=0
failed=0

# step TITLE EXIT_CODE TEXTS ARGUMENTS...
# TEXTS holds one expected text on each line.
step() {
    local title="$1" expected="$2" texts="$3" output code text
    shift 3
    steps=$((steps + 1))
    printf '\n=== %d. %s\n$ mif-cli %s\n' "$steps" "$title" "$*"
    output="$("$new" "$@" 2>&1)"
    code=$?
    printf '%s\n[exit code %d]\n' "$output" "$code"
    if [ "$code" -ne "$expected" ]; then
        printf 'DIFFERS: expected exit code %d\n' "$expected"
        failed=$((failed + 1))
    fi
    while IFS= read -r text; do
        if [[ "$output" != *"$text"* ]]; then
            printf 'DIFFERS: expected the text: %s\n' "$text"
            failed=$((failed + 1))
        fi
    done <<<"$texts"
    # A link warning that the step does not name is a difference too.
    if [[ "$texts" != *"cannot lead"* && "$output" == *": warning: "* && "$expected" -eq 0 ]]; then
        printf 'DIFFERS: expected no warning\n'
        failed=$((failed + 1))
    fi
    if [ -n "$old" ]; then
        output="$("$old" "$@" 2>&1)"
        code=$?
        printf '%s\n%s\n[exit code %d]\n' '--- the older program:' "$output" "$code"
    fi
}

pier=urn:mif:00000000-0000-4000-8000-000000000001
ontologies=harbor/.mif/ontologies

echo "PART 1: what does an identifier lead to?"
step "A concept, found in a linked bundle" 0 "$pier: found
north-quay.md" \
    resolve "$pier" --bundle harbor
step "An entity, found by its record in .mif/entities" 0 "found
name: Ada Reyes" \
    resolve urn:mif:entity:harbor-pilot:ada-reyes --bundle harbor
step "An entity, found by the short entity_id in a document" 0 "found
bo-lind.md" \
    resolve urn:mif:entity:senior-pilot:bo-lind --bundle harbor
step "The letter case of urn:mif: does not count" 0 "found" \
    resolve URN:MIF:entity:harbor-pilot:ada-reyes --bundle harbor
step "Nothing has this identifier" 1 "unresolved" \
    resolve urn:mif:entity:harbor-pilot:nobody --bundle harbor
step "This is no identifier" 1 "malformed" \
    resolve urn:mif:my-note --bundle harbor
step "MIF has no rule to look this form up" 1 "not-dereferenceable" \
    resolve urn:mif:agent:writer --bundle harbor

printf '\nPART 2: do the links of one document lead somewhere?\n'
step "Every link of a good document" 0 "links to a concept by identifier: 0 in this bundle
1 in linked bundles, 0 unresolved
links to an entity by identifier: 2 in this bundle, 0 unresolved" \
    validate harbor/vessels/sea-heron.md --resolve
step "A draft: warnings, and the document stays valid" 0 "'guided-by' cannot lead to the entity type 'berth'
nobody names no entity
2 in linked bundles, 0 unresolved
links to an entity by identifier: 0 in this bundle, 1 unresolved" \
    validate harbor/drafts/grey-gull.md --resolve

printf '\nPART 3: do the records fit their ontology?\n'
step "The harbor ontology extends the coast ontology" 0 "coast (1.0.0) -> harbor (1.0.0)" \
    ontology resolve harbor --ontologies-dir "$ontologies"
step "Good records: subtypes and inherited rules hold" 0 "checked 2 records: 0 errors, 0 warnings" \
    ontology check harbor/vessels harbor/people --ontologies-dir "$ontologies"
step "Two drafts: every problem is named, with its place" 2 "wrong-value at entity.length
undeclared-attribute at entity.colour
missing-attribute at citations
wrong-value at relationships[0].metadata.season
forbidden-target at relationships[1]
missing-target at relationships[2]
forbidden-source at relationships[0]
checked 2 records: 5 errors, 2 warnings" \
    ontology check harbor/drafts --ontologies-dir "$ontologies"
step "--strict makes the undeclared attribute an error" 2 "error: undeclared-attribute at entity.colour
checked 2 records: 6 errors, 1 warning" \
    ontology check harbor/drafts --ontologies-dir "$ontologies" --strict

printf '\n%d steps, %d differences\n' "$steps" "$failed"
[ "$failed" -eq 0 ]
