# justfile — local checks for mif-rs
# Run `just` to list all available recipes.

set shell := ["bash", "-euo", "pipefail", "-c"]

# List available recipes
default:
    @just --list

# === Core Development ===

# CI checks more than this: see docs/runbooks/CI-TROUBLESHOOTING.md

# Run the main checks: fmt, clippy, test, doc, deny
check: fmt-check lint test doc-build deny

# Build in debug mode
build:
    cargo build

# Build in release mode
build-release:
    cargo build --release

# Run one of the two binaries (mif-cli, mif-mcp)
run BIN *ARGS:
    cargo run --bin {{ BIN }} -- {{ ARGS }}

# Run all tests
test:
    cargo test --all-features

# Run tests with stdout visible
test-verbose:
    cargo test --all-features -- --nocapture

# Run a specific test by name
test-single NAME:
    cargo test {{ NAME }}

# Build and open documentation
doc:
    cargo doc --no-deps --all-features --open

# Build documentation without opening
doc-build:
    cargo doc --no-deps --all-features

# Watch for changes and re-run tests
watch:
    cargo watch -x 'test --all-features'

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

# Template upstream repository — the template this repo forked from (see
# CLAUDE.md's CI/CD section); pointing this at mif-rs itself made the sync a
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

# Vendor the skills of a mif-docs-plugin release into crates/mif-mcp/skills.
# SRC is a local clone of the plugin; without it the tag is cloned from GitHub.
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

# === Release ===

# Dry-run a crates.io publish
publish-dry:
    cargo publish --dry-run

# Print the commits of the latest release, as a help to write CHANGELOG.md by hand
changelog:
    git-cliff --latest --strip header
