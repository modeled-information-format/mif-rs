---
id: f2317e3a-cde4-5b3c-8659-0f3c2c6b55df
type: procedural
created: '2026-07-02T00:00:00Z'
modified: '2026-12-27T00:00:00Z'
namespace: how-to/ci
title: How to Troubleshoot a Failing mif-rs CI Run
tags:
  - how-to
  - ci
  - troubleshooting
temporal:
  '@type': TemporalMetadata
  validFrom: '2026-07-02T00:00:00Z'
  recordedAt: '2026-07-02T00:00:00Z'
  ttl: P1Y
relationships:
  - type: relates-to
    target: /runbooks/RELEASING.md
  - type: relates-to
    target: /runbooks/DEPENDENCY-UPDATES.md
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.0.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Troubleshoot a Failing mif-rs CI Run
  entity_type: how-to-guide
---

# How to Troubleshoot a Failing mif-rs CI Run

Diagnose and fix a failing workflow run on a pull request or push to `main`
in the `mif-rs` workspace, and reproduce the failure locally before pushing a
fix.

## Prerequisites

- `gh` CLI authenticated against `modeled-information-format/mif-rs`.
- A local clone with the same Rust toolchain CI uses (`stable`, plus `1.95`
  for MSRV checks: `rustup install 1.95`).
- `just` installed (the local task runner; run `just` with no arguments to
  list every recipe).

## Step 1 — Read the failing run

```bash
gh run list --status failure --limit 10
gh run view <run-id>
gh run view <run-id> --log-failed
gh run view <run-id> --log > ci-logs.txt   # full logs, if you need more context
```

Or in the browser: **Actions** → the failed run → the failed job (red X) →
expand the failed step → **"Search logs"** to jump to the error.

To retry without changing anything (useful for a suspected flake):

```bash
gh run rerun <run-id> --failed
gh run rerun <run-id>            # re-run the entire workflow
```

## Step 2 — Reproduce locally

`mif-rs` is orchestrated top-level by `pipeline.yml`, which calls
`ci-checks.yml` (schema-drift, views, fmt, clippy, test, test-alone, doc, site, deny, msrv, retrieval-eval), and the org's `pin-check` / `validate-workflows` (actionlint)
reusable workflows. Pull requests also run `style-gate.yml`,
`secrets-scan.yml`, and `spell-check.yml`. Two checks are
required to merge: `CI Checks / All Checks Pass` and `pin-check / pin-check`.

Reproduce the main checks locally:

```bash
just check                # formatting, clippy, tests, tests of single programs, documentation, cargo-deny, retrieval evaluation
RUSTDOCFLAGS="-D warnings" just doc-build   # as CI does: a broken doc link is an error
just msrv                 # builds with Rust 1.95 (rustup toolchain install 1.95)
just schema-drift         # needs the network, curl, and jq
(cd site && npm ci && npm run build)        # needs Node; a broken link in docs/retrieval/ fails it
```

The `views` job has its own commands: see [below](#mif-mcp-views-failures).

Raw `cargo` equivalents, if you need to run one check in isolation:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features --verbose
cargo test -p mif-cli && cargo test -p mif-cli --features retrieval && cargo test -p mif-mcp
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
cargo deny check
cargo +1.95 check --workspace --all-features
```

CI also sets `RUSTFLAGS="-D warnings"`, so a compiler warning fails every job.

## Clippy failures

**Workflow:** `pipeline.yml` → `ci-checks.yml` (`clippy` job)
**Command:** `cargo clippy --all-targets --all-features -- -D warnings`

The workspace runs clippy's `pedantic` + `nursery` + `cargo` lint groups
(`[workspace.lints]` in the root `Cargo.toml`), so failures are often stricter
than clippy's defaults. A subset is denied as hard errors regardless of `-D
warnings`, because they're incompatible with library code in this workspace:

| Lint | Cause | Fix |
|---|---|---|
| `clippy::unwrap_used` | Called `.unwrap()` outside `#[cfg(test)]` | Use `?` or an explicit match |
| `clippy::expect_used` | Called `.expect()` outside `#[cfg(test)]` | Use `?` or an explicit match |
| `clippy::panic` | Used `panic!()` in library code | Return `Result` instead |
| `clippy::todo` / `clippy::unimplemented` | Placeholder code | Implement it or remove it |
| `clippy::dbg_macro` | Left `dbg!()` in code | Remove it |
| `clippy::print_stdout` / `clippy::print_stderr` | Used `println!`/`eprintln!` | In `mif-cli`, print with `say` and `complain` (`main.rs`). There is no exemption for the binaries. In a library, return the text or an error |
| `clippy::missing_errors_doc` / `missing_panics_doc` | *(allowed workspace-wide — opt-in only)* | N/A |

`#[cfg(test)]` code is exempt from `unwrap_used`/`expect_used`/`dbg_macro`/
`print_stdout` via `clippy.toml`'s `allow-*-in-tests` settings — use plain
`.unwrap()` in tests, not `.unwrap_or_default()` workarounds.

```bash
cargo clippy --workspace --all-targets --all-features -- -D warnings   # see all warnings
cargo clippy --workspace --fix --all-targets --all-features            # auto-fix what it can
```

Only suppress a lint with a genuine reason, inline, with a comment — never a
blanket allow in a crate root or `Cargo.toml`:

```rust
#[allow(clippy::too_many_arguments)]  // Builder pattern requires all fields
fn create_widget(a: u32, b: u32, c: u32, d: u32, e: u32, f: u32, g: u32) -> Widget {
    // ...
}
```

## Format failures

**Workflow:** `pipeline.yml` → `ci-checks.yml` (`fmt` job)
**Command:** `cargo fmt --all -- --check`

```bash
cargo fmt --all                 # fix
cargo fmt --all -- --check      # check without modifying
```

Configured in `rustfmt.toml` (workspace root): `max_width = 100`, `edition =
"2024"`, Unix newlines, `reorder_imports`/`reorder_modules` both on. If
`cargo fmt` produces unexpected results, confirm your local toolchain matches
CI's `stable` channel — the unstable options at the bottom of `rustfmt.toml`
are commented out and only apply under `cargo +nightly fmt`.

## MSRV failures

**Workflow:** `pipeline.yml` → `ci-checks.yml` (`msrv` job)
**Command:** `cargo check --all-features` on toolchain `1.95`
**MSRV:** Rust 1.95 (`rust-version.workspace = true` in every crate)

```bash
rustup install 1.95
cargo +1.95 check --all-features    # matches `just msrv`
```

| Cause | Fix |
|---|---|
| Used a language feature newer than 1.95 | Rewrite with MSRV-compatible syntax, or check which version stabilized it |
| A dependency bumped its own MSRV | Pin it to the last compatible version in the root `Cargo.toml`'s `[workspace.dependencies]` |
| Used a std API newer than 1.95 | Use a polyfill or feature-gate it |

If the MSRV genuinely needs to move, change it everywhere. This finds each place:

```bash
git grep -n '1\.95' -- Cargo.toml clippy.toml justfile .github docs/runbooks docs/distribution '*.md' ':!CHANGELOG.md' ':!docs/adr'
```

The settings are `rust-version` in `Cargo.toml`, `msrv` in `clippy.toml`, both
`msrv` defaults in `ci-checks.yml`, and the `msrv` recipe in the `justfile`. The rest
is documentation. Call the change out in the changelog as a potentially breaking
one.

## cargo-deny failures

**Workflow:** `pipeline.yml` → `ci-checks.yml` (`deny` job)
**Command:** `cargo deny check`
**Configuration:** `deny.toml` (workspace root)

```bash
cargo deny check advisories   # RustSec DB, and yanked versions
cargo deny check licenses     # SPDX allow-list only
cargo deny check bans         # openssl, atty denied
cargo deny check sources      # crates.io only
```

**Advisory failure** (`error[vulnerability]: RUSTSEC-2024-XXXX`): update the
crate (`cargo update -p <crate-name>`), or — if no fix exists — add a dated,
commented exception. It goes in three files: see
[DEPENDENCY-UPDATES.md](https://modeled-information-format.github.io/mif-rs/runbooks/dependency-updates/#step-3--if-no-fix-is-available-yet).

**Yanked version** (`error[yanked]: detected yanked crate`): its author withdrew
that version. Run the `cargo update -p <crate>` that the message names.

**License failure** (`error[rejected]: license 'X' is not in the allow
list`): either drop the dependency, or add the SPDX identifier to
`[licenses] allow` if it's genuinely acceptable — see
[DEPENDENCY-UPDATES.md](https://modeled-information-format.github.io/mif-rs/runbooks/dependency-updates/) for the current allow-list.

**Ban failure** (`error[banned]: crate 'openssl' is banned`): find what pulls
it in (`cargo tree -i openssl`), then either switch to an alternative that
doesn't depend on it, or enable a `rustls` feature flag on the offending
crate instead.

**Source failure** (`error[unknown-registry]: ...`): only crates.io is
allowed. A needed git dependency must be added to `deny.toml`'s
`[sources] allow-git`.

## Test failures

**Workflow:** `pipeline.yml` → `ci-checks.yml` (`test` job, matrix:
`ubuntu-latest`, and for a release `windows-latest`). No check runs on macOS: run
`just check` on a Mac
**Command:** `cargo test --all-features --verbose`

```bash
cargo test --workspace --all-features -- --nocapture     # show output
cargo test -p <crate> test_name                          # one test
cargo test --workspace -- --test-threads=1 pattern       # serialize + filter
cargo test --doc                                         # doc tests only
```

If a test passes on one OS but fails on another, check for: hardcoded `/` or
`\` path separators (use `std::path::PathBuf`), `\n` vs `\r\n` assumptions,
temp-directory path format differences (`std::env::temp_dir()`), or Unix
permission checks that need feature-gating on Windows.

If only the `test-alone` job fails, run `just test-alone`. That job builds `mif-cli`
and `mif-mcp` one at a time, as a release does. A build of the whole workspace turns
on more features of the crates that they share with the `mif-retrieval-*` crates, so a
program can compile or pass there and not by itself. `cargo tree -p mif-cli -e features`
shows which features it has.

On Ubuntu and macOS, `MIF_MODEL_REQUIRED=1` makes the tests that need the embedding model
fail, and not skip, when it cannot be loaded. The step "Load the model once" downloads it
first. If that step fails, Hugging Face could not be reached: run the job again.

For a flaky test, run it repeatedly before assuming it's a real regression:

```bash
for i in $(seq 100); do cargo test test_name || break; done
```

## Documentation failures

**Workflow:** `pipeline.yml` → `ci-checks.yml` (`doc` job)
**Command:** `cargo doc --no-deps --all-features`
**Environment:** `RUSTDOCFLAGS="-D warnings"`

```bash
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
cargo doc --open       # view locally
cargo test --doc       # doc examples compile as doctests
```

Every public item requires a doc comment (`missing_docs = "warn"`
workspace-wide). Common failures: an unresolved intra-doc link (fix the
`[`Type`]` reference), a doc referencing a private type (make it `pub` or
remove the reference), or a doc example that doesn't compile.

## Site failures

**Workflow:** `pipeline.yml` → `ci-checks.yml` (`site` job)

The job builds the documentation site, as `deploy.yml` does after a merge, and
publishes nothing. It needs Node 22.12 or newer:

```bash
cd site
npm ci
npm run build
```

`<page> links to <address>, which is not there` means that a page in
`docs/retrieval/` links to a file that does not exist. Correct the link. Links on
other pages are not checked.

## Schema drift failures

**Workflow:** `pipeline.yml` → `ci-checks.yml` (`schema-drift` job)

The vendored MIF schemas differ from the MIF release that
`crates/mif-schema/src/schemas/VENDOR.json` names. Never edit those files by hand.

```bash
just schema-drift     # names each file that differs
```

To move to a newer MIF release:

1. Copy each file listed in `crates/mif-schema/src/schemas/VENDOR.json` from
   `https://mif-spec.dev/schema/<version>/<upstream>` over its vendored path.
2. Set `mifSpecVersion`, `source`, and every `sha256` (`shasum -a 256 <file>`) in
   `VENDOR.json`, and `MIF_SPEC_VERSION` in `crates/mif-schema/src/lib.rs`.
3. Read the MIF release's CHANGELOG for rule changes that the schemas alone do not
   carry (id forms, conformance levels). Update the code, the fixtures, and the README
   compatibility table to match.
4. Add a CHANGELOG entry that names the new MIF version.
5. Verify: `just schema-drift && just check`.

If the job failed on `curl`, `mif-spec.dev` did not answer: run it
again.

## mif-mcp views failures

**Workflow:** `pipeline.yml` → `ci-checks.yml` (`views` job)

The page that `mif-mcp` serves is built from `crates/mif-mcp/ui/` and committed.
The job fails when the committed page is not what its source builds to, or when a
browser test fails. You need Node.js.

```bash
just build-views      # rebuild the page, then commit crates/mif-mcp/ui/dist/app.html
just views-drift      # rebuild it, and fail if the committed page differs
just test-views       # run the browser tests; downloads a browser the first time
```

## Style failures

**Workflow:** `style-gate.yml`, on every pull request. It is not required to merge.

The organization's style check names the file, the line, and the rule of each
failure in the run's annotations:

| Rule | Fix |
|---|---|
| `banned-word` | Use another word in the README or `docs/`. The list is `brand/banned-words.txt` in the [`.github` repository](https://github.com/modeled-information-format/.github) |
| `adr-location` | Put a decision record at `docs/adr/ADR-NNN-kebab-title.md` |
| `docs-folders` | Do not leave a Diátaxis folder empty |
| `hex-color`, `brand-css-copy` | Take colors from the site's `mif-brand.css`, and do not edit that file |
| `required-files` | Restore the file that it names |

## Coverage

**Workflow:** `ci-coverage.yml` (`coverage` job), by hand only
**Tool:** `cargo-llvm-cov` 0.9.1, workspace-wide, all features
**Threshold:** the job's own "Check coverage threshold" step fails (`exit 1`)
if line coverage drops below **90%** — the Codecov upload step's
`fail_ci_if_error: false` only means the job won't fail if the external
Codecov service itself is unreachable, not that the threshold check is
advisory. `coverage` is a separate workflow from `ci-checks.yml` and isn't
part of that workflow's `all-checks-pass` aggregate.

```bash
cargo install cargo-llvm-cov
cargo llvm-cov --workspace --all-features --lcov --output-path lcov.info
cargo llvm-cov --workspace --all-features --html --output-dir coverage-html
open coverage-html/index.html
cargo llvm-cov --workspace --all-features --summary-only
```

## CodeQL (SAST) failures

**Workflow:** `quality-gates.yml` (`sast` job, calls the org's
`reusable-sast-codeql.yml`)
**Trigger:** weekly (Monday 06:00 UTC), and by hand
**Language:** `rust`, `build-mode: none`

Review findings under **Security → Code scanning alerts**. If a finding is a
genuine false positive, dismiss it with a reason and a comment explaining
why — don't silently ignore it.

| Finding class | Fix |
|---|---|
| Uncontrolled format string | Sanitize input or use a `{}` placeholder, not interpolation |
| Path traversal | Validate and canonicalize user-supplied paths |
| Command injection | Avoid a shell; build the command with `Command::new()` and explicit args |
| Integer overflow | Use `.checked_add()` / `.wrapping_add()` instead of unchecked arithmetic |

## pin-check and actionlint failures

**Workflow:** `pipeline.yml` (`pin-check` and `validate-workflows` jobs, both
calling org reusables). `pin-check / pin-check` is required to merge;
`validate-workflows / actionlint` is not.

- **pin-check** fails when any `uses:` in `.github/workflows/*.yml` isn't
  pinned to a full 40-character commit SHA (a version tag or branch ref
  fails). Resolve the SHA and pin it — see
  [DEPENDENCY-UPDATES.md](https://modeled-information-format.github.io/mif-rs/runbooks/dependency-updates/) for the general "update a
  pinned action" flow.
- **validate-workflows** (`actionlint`) fails on workflow YAML syntax or
  semantic errors — a typo'd `needs:` reference, an invalid `if:` expression,
  etc. Run `actionlint` locally against the changed file to see the same
  error CI reports.

## Docker build failures

**Workflow:** `pipeline.yml` (`docker` job, needs `gate`, calls
`release-docker.yml`). Runs on tags; on the pull request of a release, and by hand, it builds without
pushing (`push: ${{ github.event_name == 'push' }}`). The job itself is gated on `needs.gate.outputs.has-bin-target
== 'true'` (dynamically resolved from `cargo metadata`, not hardcoded) —
true from day one here, since `mif-cli`, `mif-mcp`, and `mif-retrieval-cli` carry
`[[bin]]` targets — so the docker job always runs; it is not tied to any crate's
publish status (see
[RELEASING.md](https://modeled-information-format.github.io/mif-rs/runbooks/releasing/)).

| Error | Cause | Fix |
|---|---|---|
| `failed to solve: Dockerfile: not found` | Missing `Dockerfile` | Confirm it still exists at the repo root |
| `COPY failed: file not found` | Wrong path in `Dockerfile` | Check paths match the `crates/<name>/` layout |
| `denied: denied` on push | Missing registry permissions | Confirm that `pipeline.yml`'s `docker` job still declares `packages: write` |
| `unknown: BIN` / build fails immediately | Missing `--build-arg BIN=<name>` | The `Dockerfile` requires `BIN` (`mif-cli`, `mif-mcp`, or `mif-retrieval`) to select which workspace binary to build — no default |

The `Dockerfile` uses `cargo-chef` for dependency-layer caching (a `chef`/
`planner`/`builder` multi-stage split): the dependency-only layer is cached
independently of application source changes, so a source-only change
rebuilds in seconds rather than recompiling the whole dependency tree.
`release-docker.yml` builds `linux/amd64` only by default — `linux/arm64`
(QEMU-emulated, much slower even with caching) is added only for tag pushes
(`pipeline.yml`'s `docker` job sets `platforms` conditionally on
`github.ref_type == 'tag'`).

Test locally:

```bash
docker build --build-arg BIN=mif-cli -t mif-cli:test .
docker run --rm mif-cli:test --version

# Both platforms, matching what CI builds only for an actual tag push:
docker buildx build --platform linux/amd64,linux/arm64 \
  --build-arg BIN=mif-cli -t mif-cli:test .
```

## Release workflow failures

**Workflow:** `release.yml`, **Trigger:** push of a `v*.*.*` tag.

The release matrix builds the binaries (`mif-cli`, `mif-mcp`,
`mif-retrieval`) across 5 platforms, and `publish.yml` publishes
every crate without `publish = false`, which today is all of them, independently
to crates.io. See
[RELEASING.md](https://modeled-information-format.github.io/mif-rs/runbooks/releasing/) for the full chain and monitoring steps; the
common failure points are:

| Error | Cause | Fix |
|---|---|---|
| `tag vA.B.C does not match Cargo.toml version X.Y.Z`, in `publish.yml` | Workspace `version` doesn't match the tag | Nothing reached crates.io. `release.yml` and `pipeline.yml` do not compare the two, so they can still publish a GitHub Release and images with the wrong version: [roll those back](https://modeled-information-format.github.io/mif-rs/runbooks/releasing/#rollback-procedures). Then set every version field ([checklist](https://modeled-information-format.github.io/mif-rs/runbooks/releasing/#pre-release-checklist)), and release with a new tag |
| `is not on crates.io`, in the step "Check that every crate can be published" | The crate has never been published | Nothing was published: `release.yml`, `pipeline.yml`, and `publish.yml` all stop here. [Publish it by hand](https://modeled-information-format.github.io/mif-rs/runbooks/releasing/#publish-a-new-crate-for-the-first-time), then run the failed jobs of all three again |
| `depends on ..., which has publish = false`, in the same step | A crate to publish needs one that is not published | Nothing was published: `release.yml`, `pipeline.yml`, and `publish.yml` all stop here. Running them again does not help, because the tag fixes the manifests. [Publish the other crate too, or take the dependency out](https://modeled-information-format.github.io/mif-rs/runbooks/releasing/#publish-a-new-crate-for-the-first-time), in a pull request, and release with a new version |
| `cannot tell if ... is on crates.io`, in the same step | crates.io gave no clear answer | Nothing was published. When crates.io answers again, run the failed jobs of all three workflows again |
| `detected yanked crate`, in `publish.yml` | A crate in `Cargo.lock` was withdrawn after the last check | Nothing reached crates.io, and running it again does not help, because the tag fixes `Cargo.lock`. Run `cargo update -p <crate>`, and release a new version. The GitHub Release and the images of this tag can exist by then |
| macos-amd64 build fails | Cross-target leg (`x86_64-apple-darwin` on `macos-latest`) | Check the toolchain step's `targets:` input; the other 4 legs build natively |
| Cargo Audit gate fails | Real advisory in `Cargo.lock` | Fix via a normal PR first (see [DEPENDENCY-UPDATES.md](https://modeled-information-format.github.io/mif-rs/runbooks/dependency-updates/)), then release a new version, because the tag fixes `Cargo.lock` |
| Verify Attestations fails | Missing/unverifiable attestation | The fail-closed gate worked — no release was created. If the cause was temporary, run the failed jobs again: `gh run rerun <run-id> --failed`. If the code has to change, release with a **new** tag. Never run it again once the release exists |
| crates.io publish fails, "No Trusted Publishing config found" | Trusted Publishing not configured for that crate | One-time setup per crate on crates.io: **Settings → Trusted Publishing**, workflow `publish.yml`, environment `release` |
| Homebrew formula not updated | Expected: the workflow is turned off, and there is no tap | None |

## Dependabot merge conflicts

When a Dependabot PR conflicts on `Cargo.lock`, ask it to rebase first:

```bash
gh pr comment <number> --body "@dependabot rebase"
```

If that doesn't clear it:

```bash
gh pr checkout <number>
git merge main
cargo update -p <crate-from-dependabot-pr>   # regenerate the lockfile
git add Cargo.lock
git commit -m "chore: resolve merge conflict in Cargo.lock"
git push
```

Useful comment commands: `@dependabot rebase`, `@dependabot recreate`,
`@dependabot ignore this major version`, `@dependabot ignore this dependency`.
To merge when the checks pass, use `gh pr merge <number> --auto --squash`.

## Quick reference: CI jobs and local equivalents

A pull request runs the short set. The jobs marked "release" run only on the pull
request of a release (a branch named `release/...` or `chore/release-...`), and by hand:
`gh workflow run pipeline.yml --ref <branch> -f stage=ci`.

| CI job | Local equivalent | In `ci-checks.yml`'s `all-checks-pass`? |
|---|---|---|
| MIF schema drift | `just schema-drift` | Yes |
| mif-mcp views | `just views-drift` and `just test-views` | Yes |
| Format | `cargo fmt --all -- --check` | Yes |
| Clippy | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Yes |
| Test (ubuntu; windows: release) | `cargo test --workspace --all-features --verbose` | Yes |
| Test alone (release) | `just test-alone` | Yes |
| Documentation (release) | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features` | Yes |
| Cargo Deny | `cargo deny check`, and `just test-release-check` | Yes |
| MSRV (release) | `cargo +1.95 check --workspace --all-features` | Yes |
| Retrieval evaluation (release) | `just eval-ci`, `just docs-reference --check`, and `just test-models` (for `mif-cli`) | Yes |
| Coverage | `cargo llvm-cov --workspace --all-features` (90% threshold) | No — `ci-coverage.yml`, by hand only |
| CodeQL (SAST) | Static analysis, no local equivalent | No — `quality-gates.yml`, every week |
| Security Audit | `just audit` | No — separate workflow (`security-audit.yml`) |
| Style | No local equivalent; see [Style failures](#style-failures) | No — separate workflow (`style-gate.yml`) |
| pin-check / actionlint | No local equivalent for pin-check; `actionlint` for the linter | No — separate `pipeline.yml` jobs |

Run the full `all-checks-pass` set at once:

```bash
just check
RUSTDOCFLAGS="-D warnings" just doc-build
just msrv
just schema-drift
just views-drift
just test-views
```

`pin-check` is the other required check, and has no local command.

Every one of these now passes locally, or you know exactly which one to fix
before pushing again.
