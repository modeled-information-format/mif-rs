#!/usr/bin/env bash
# Tests check-publishable.sh with invented crates and an index on this computer.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
server=""
finish() {
    if [ -n "$server" ]; then kill "$server"; wait "$server" 2>/dev/null || true; fi
    rm -rf "$work"
}
trap finish EXIT

# On crates.io, as far as these tests go: `abc`, `there`, and `user`.
mkdir -p "$work/index/3/a" "$work/index/th/er" "$work/index/us/er"
touch "$work/index/3/a/abc" "$work/index/th/er/there" "$work/index/us/er/user"
# The file is there before the server is, for the first look at it.
: >"$work/server"
python3 -u -m http.server 0 --bind 127.0.0.1 --directory "$work/index" >"$work/server" 2>&1 &
server=$!
port=""
for _ in $(seq 100); do
    port=$(sed -n 's/.* port \([0-9][0-9]*\).*/\1/p' "$work/server")
    [ -z "$port" ] || break
    sleep 0.1
done
[ -n "$port" ] || { echo "the index did not start"; exit 1; }

# crate NAME PUBLISH DEPENDENCIES, as `cargo metadata` writes it
crate() { printf '{"name":"%s","publish":%s,"dependencies":[%s]}' "$1" "$2" "$3"; }
# on NAME KIND REQUIREMENT OPTIONAL: a dependency on a crate of the workspace
on() { printf '{"name":"%s","path":"/x","kind":%s,"req":"%s","optional":%s}' "$1" "$2" "$3" "$4"; }

failed=0
# expect CODE TEXT INDEX ARGUMENTS CRATE...: no TEXT means that no crate may be named
expect() {
    local code="$1" text="$2" index="$3" arguments="$4" said got=0
    shift 4
    (IFS=,; printf '{"packages":[%s]}' "$*") >"$work/metadata"
    # $arguments is empty or one option.
    # shellcheck disable=SC2086
    said=$(CRATES_INDEX="$index" CARGO_METADATA="$work/metadata" CRATES_RETRIES=0 \
        NO_PROXY=127.0.0.1 no_proxy=127.0.0.1 \
        bash "$here/check-publishable.sh" $arguments 2>&1) || got=$?
    if [ "$got" -ne "$code" ] || [[ "$said" != *"$text"* ]] ||
        { [ -z "$text" ] && [[ "$said" == *::* ]]; }; then
        echo "FAILED: expected ${code} and '${text}', got ${got}: ${said}"
        failed=1
    fi
}

up="http://127.0.0.1:${port}"
there=$(crate there null "")
kept=$(crate kept '[]' "")

expect 0 "" "$up" "" "$there" "$(crate abc null "$(on there null '^1' false)")"
# A crate that is not published may be missing and may depend on what it likes.
expect 0 "" "$up" "" "$there" "$(crate gone '[]' "$(on kept null '^1' false)")" "$kept"

expect 1 "::error::user depends on kept" "$up" "" "$kept" "$(crate user null "$(on kept null '^1' false)")"
expect 1 "::error::user depends on kept" "$up" "" "$kept" "$(crate user null "$(on kept null '^1' true)")"
expect 1 "::error::user depends on kept" "$up" "" "$kept" "$(crate user null "$(on kept '"dev"' '^1' false)")"
expect 0 "" "$up" "" "$kept" "$(crate user null "$(on kept '"dev"' '*' false)")"

expect 1 "::error::missing is not on crates.io" "$up" "" "$there" "$(crate missing null "")"
expect 0 "::warning::missing is not on crates.io" "$up" "--report" "$there" "$(crate missing null "")"

# Nothing listens on port 1.
expect 1 "::error::cannot tell if there is on crates.io" "http://127.0.0.1:1" "" "$there"
expect 1 "no crate of the workspace is publishable" "$up" "" "$kept"
expect 2 "usage:" "$up" "--other" "$there"

[ "$failed" -eq 0 ] || exit 1
echo "check-publishable.sh: every case is as expected"
