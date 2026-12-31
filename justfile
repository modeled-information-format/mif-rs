# justfile — local checks for mif-rs
# Run `just` to list all available recipes.

set shell := ["bash", "-euo", "pipefail", "-c"]

# List available recipes
default:
    @just --list

# === Core Development ===

# CI checks more than this: see docs/runbooks/CI-TROUBLESHOOTING.md

# Run the main checks: fmt, clippy, test, test-alone, doc, deny, eval-ci, test-release-check
check: fmt-check lint test test-alone doc-build deny eval-ci test-release-check

# Build in debug mode
build:
    cargo build

# Build in release mode
build-release:
    cargo build --release

# Run one of the binaries (mif-cli, mif-mcp, mif-retrieval)
run BIN *ARGS:
    cargo run --bin {{ BIN }} -- {{ ARGS }}

# Run all tests
test:
    cargo test --all-features

# A build of the whole workspace gives mif-cli and mif-mcp the features that the retrieval
# crates ask for, and a release does not. mif-cli is tested with its feature `retrieval` too.
# Test mif-cli and mif-mcp by themselves, as a release builds them
test-alone:
    cargo test -p mif-cli
    cargo test -p mif-cli --features retrieval
    cargo test -p mif-mcp

# Run tests with stdout visible
test-verbose:
    cargo test --all-features -- --nocapture

# Run a specific test by name
test-single NAME:
    cargo test {{ NAME }}

# Build and open documentation
doc:
    cargo doc --no-deps --all-features --open

# Build documentation without opening. A warning, such as a broken link, fails it, as in CI
doc-build:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features

# Watch for changes and re-run tests
watch:
    cargo watch -x 'test --all-features'

# Give OLD the path of an older mif-cli to see its answers beside the new ones
# Show how identifiers resolve and how records are checked against an ontology
demo-resolution OLD="":
    cargo build -q -p mif-cli
    fixtures/resolution-demo/demo.sh "${CARGO_TARGET_DIR:-target}/debug/mif-cli" {{ if OLD == "" { "" } else { quote(OLD) } }}

# === Linting & Formatting ===

# Format code
fmt:
    cargo fmt

# Check formatting without modifying files
fmt-check:
    cargo fmt -- --check

# Run clippy with CI-equivalent flags
lint:
    cargo clippy --all-targets --all-features -- -D warnings

# Run clippy and auto-fix what it can
lint-fix:
    cargo clippy --all-targets --all-features --fix --allow-dirty

# === Security & Audit ===

# Run cargo-deny supply chain checks
deny:
    cargo deny check

# Run cargo-audit with the exceptions that security-audit.yml accepts
audit:
    cargo audit --deny warnings --ignore RUSTSEC-2024-0436 --ignore RUSTSEC-2026-0543

# Generate SBOM in SPDX format
sbom:
    cargo sbom --output-format spdx_json_2_3

# === Coverage ===

# Generate LCOV coverage report
coverage:
    cargo llvm-cov --all-features --lcov --output-path lcov.info

# Generate HTML coverage report
coverage-html:
    cargo llvm-cov --all-features --html --output-dir coverage-html

# Print coverage summary to stdout
coverage-summary:
    cargo llvm-cov --all-features --summary-only

# === Advanced Testing ===

# Check against minimum supported Rust version
msrv:
    cargo +1.95 check --all-features

# Run tests under Miri for undefined behavior detection
miri:
    cargo +nightly miri test

# Run mutation testing
mutants:
    cargo mutants --output mutants.out --json

# === Template Sync ===

# Template upstream repository — the template this repo forked
# from; pointing this at mif-rs itself made the sync a
# self-referential no-op.
template_repo := "attested-delivery/rust-template"
template_branch := "main"

# Sync shared tooling from the mif-rs upstream
template-sync:
    #!/usr/bin/env bash
    set -euo pipefail
    TMPDIR=$(mktemp -d)
    trap 'rm -rf "$TMPDIR"' EXIT
    echo "Fetching latest template from {{ template_repo }}..."
    git clone --depth 1 --branch {{ template_branch }} \
        "https://github.com/{{ template_repo }}.git" "$TMPDIR/template" 2>/dev/null
    SYNC_PATHS=( \
        ".claude/commands/spec-orchestrator.md" \
        "clippy.toml" \
        "rustfmt.toml" \
        "deny.toml" \
    )
    for p in "${SYNC_PATHS[@]}"; do
        src="$TMPDIR/template/$p"
        if [ -e "$src" ]; then
            mkdir -p "$(dirname "$p")"
            if [ -d "$src" ]; then
                cp -R "$src/." "$p/"
            else
                cp "$src" "$p"
            fi
            echo "  synced: $p"
        else
            echo "  skip (not in template): $p"
        fi
    done
    echo "Done. Review changes with: git diff"

# === MIF spec alignment ===

# Check the vendored schemas against their pinned mif-spec.dev release mirror
schema-drift:
    #!/usr/bin/env bash
    set -euo pipefail
    lock=crates/mif-schema/src/schemas/VENDOR.json
    base=$(jq -er .source "$lock")
    files=$(jq -er '.files | to_entries[] | [.key, .value.upstream] | @tsv' "$lock")
    if [ "$(wc -l <<<"$files")" -ne 4 ]; then
        echo "  DRIFT: expected 4 vendored files in $lock"; exit 1
    fi
    status=0
    while IFS=$'\t' read -r local upstream; do
        if curl -fsSL "$base$upstream" | cmp -s - "crates/mif-schema/src/schemas/$local"; then
            echo "  ok: $local"
        else
            echo "  DRIFT: $local differs from $base$upstream"; status=1
        fi
    done <<<"$files"
    pinned=$(jq -er .mifSpecVersion "$lock")
    latest=$(curl -fsSL https://mif-spec.dev/schema/index.json | jq -r .aliases.latest || true)
    if [ -n "$latest" ] && [ "$pinned" != "$latest" ]; then
        echo "  note: pinned MIF $pinned, mif-spec.dev latest is $latest"
    fi
    exit "$status"

# === Vendored mif-docs skills ===

# SRC is a local clone of the plugin; without it the tag is cloned from GitHub.
# Vendor the skills of a mif-docs-plugin release into crates/mif-mcp/skills
vendor-skills tag src="":
    bash crates/mif-mcp/vendor-skills.sh "{{tag}}" "{{src}}"

# Check the vendored skills against the digests their lock file pins
skills-drift:
    cargo test -p mif-mcp vendored_skills

# Build the page mif-mcp serves as an MCP App into crates/mif-mcp/ui/dist
build-views:
    cd crates/mif-mcp/ui && npm ci && npm run build

# Check the committed page is what its source builds to
views-drift: build-views
    git diff --exit-code -- crates/mif-mcp/ui/dist/app.html

# Test the built page in a browser against a stand-in host
test-views:
    cd crates/mif-mcp/ui && npx playwright install chromium-headless-shell && npm test

# === Retrieval ===

# Each search model is compared with its published Python code's results, and the committed
# vectors with what the model computes now. The first run downloads the models.
# Run the tests that need the search models that models.toml selects
test-models:
    cargo test --release -p mif-retrieval-models -p mif-retrieval-commands -p mif-retrieval-eval \
        -p mif-cli --features mif-cli/retrieval -- --ignored

# Fast evaluation: the fixture corpus with cached vectors, so no model is needed
eval-ci:
    cargo run -q -p mif-retrieval-cli -- eval run --name fixture --corpus fixtures/corpus \
        --vectors eval/cache/all-MiniLM-L6-v2-1110a243fdf4.bin --rerank 20 --gates fast > /dev/null
    @echo "eval-ci: no arm fell below its baseline, and the fast gates hold"

# Write the fixture's cached vectors
eval-cache:
    cargo run -q --release -p mif-retrieval-cli -- eval run --name fixture \
        --corpus fixtures/corpus --no-baseline --rerank 20 \
        --write-vectors eval/cache/all-MiniLM-L6-v2-1110a243fdf4.bin > /dev/null

# The first run downloads their documents and embeds them, which takes about 15 minutes;
# later runs reuse both.
# Score the outside question sets (reported, never gated)
eval-sanity:
    python3 -I eval/sanity/fetch.py
    cargo build -q --release -p mif-retrieval-cli
    for name in multihop-rag frames; do \
        "${CARGO_TARGET_DIR:-target}/release/mif-retrieval" eval run --name "$name" --eval-dir eval/sanity \
            --corpus "eval/sanity/corpus/$name" --no-baseline \
            --reuse-vectors "eval/sanity/corpus/$name.bin" \
            --report "eval/reports/sanity-$name.json"; \
    done

# Needs MIF_RETRIEVAL_GOLD_CORPUS and MIF_RETRIEVAL_PLUGIN_REPO.
# Full evaluation: the proving vault and the pinned local clones, with latency
eval-full: test-models eval-sanity
    : "${MIF_RETRIEVAL_GOLD_CORPUS:?set it to a design-patterns-for-ai clone}"
    : "${MIF_RETRIEVAL_PLUGIN_REPO:?set it to an obsidian-plugin clone}"
    cargo build -q --release -p mif-retrieval-cli
    "${CARGO_TARGET_DIR:-target}/release/mif-retrieval" eval run --name proving --corpus fixtures/proving/corpus \
        --time 20 --gates full --plugin-repo "$MIF_RETRIEVAL_PLUGIN_REPO" \
        --report eval/reports/proving.json
    "${CARGO_TARGET_DIR:-target}/release/mif-retrieval" eval run --name design-patterns-for-ai \
        --corpus "$MIF_RETRIEVAL_GOLD_CORPUS" --time 20 --gates full \
        --plugin-repo "$MIF_RETRIEVAL_PLUGIN_REPO" \
        --report eval/reports/design-patterns-for-ai.json
    node eval/parity/compare.mjs "${CARGO_TARGET_DIR:-target}/release/mif-retrieval" \
        "$MIF_RETRIEVAL_PLUGIN_REPO" "$MIF_RETRIEVAL_GOLD_CORPUS"

# Needs MIF_RETRIEVAL_GOLD_CORPUS and MIF_RETRIEVAL_PLUGIN_REPO, as eval-full does.
# After a new commit in a lock file: write the known differences from the plugin again
parity-record:
    : "${MIF_RETRIEVAL_GOLD_CORPUS:?set it to a design-patterns-for-ai clone}"
    : "${MIF_RETRIEVAL_PLUGIN_REPO:?set it to an obsidian-plugin clone}"
    cargo build -q --release -p mif-retrieval-cli
    node eval/parity/compare.mjs "${CARGO_TARGET_DIR:-target}/release/mif-retrieval" \
        "$MIF_RETRIEVAL_PLUGIN_REPO" "$MIF_RETRIEVAL_GOLD_CORPUS" --record

# Needs clones of mif-release, design-patterns-for-ai and the plugin: see the script.
# Test the whole use case: a release, its index, an index served over MCP, and every gate
acceptance:
    eval/acceptance/run.sh

# Try the graph view in headless Chrome, in light and dark, with the keyboard
view-trial out="target/view-trial":
    cargo build -q --release -p mif-retrieval-cli
    cd eval/view-trial && npm ci --silent
    program="$(cd "${CARGO_TARGET_DIR:-target}/release" && pwd)/mif-retrieval" && \
        index="$(mktemp -d)/fixture.db" && \
        "$program" index fixtures/corpus --index "$index" --log-level off > /dev/null && \
        node eval/view-trial/trial.mjs "$program" "$index" {{out}}

# With --check nothing is written, and it fails if a page is out of date. The first run
# downloads the embedding model.
# Write docs/retrieval/reference/cli.md and mcp-server.md from the program itself
docs-reference *args:
    cargo build -q -p mif-retrieval-cli
    index="$(mktemp -d)/fixture.db" && \
        "${CARGO_TARGET_DIR:-target}/debug/mif-retrieval" index fixtures/corpus --index "$index" --log-level off > /dev/null && \
        node site/scripts/gen-reference.mjs {{args}} "${CARGO_TARGET_DIR:-target}/debug/mif-retrieval" "$index"

# === Release ===

# Check that the pin of every mif-* crate in Cargo.toml has the version of the workspace
check-versions:
    @awk -F'"' '/^\[/ { table = $1 } \
        /^version *=/ && table == "[workspace.package]" { version = $2 } \
        /^version *=/ && table ~ /^\[workspace\.dependencies\.mif-/ { pin[table] = $2 } \
        END { \
            for (table in pin) { n++; if (pin[table] != version) { print table " has " pin[table] ", not " version; bad = 1 } } \
            if (!n || version == "") { print "no version or no pin found"; bad = 1 } \
            if (!bad) print "all " n " pins have the version " version; \
            exit bad }' Cargo.toml

# Check that no crate to publish is missing on crates.io or needs one that is not published
check-publishable:
    .github/scripts/check-publishable.sh

# Test check-publishable with invented crates, without the network
test-release-check:
    .github/scripts/check-publishable.test.sh

# Package and build every crate that a release publishes, and publish none
publish-dry:
    cargo publish --workspace --dry-run

# Print the commits of the latest release, as a help to write CHANGELOG.md by hand
changelog:
    git-cliff --latest --strip header
