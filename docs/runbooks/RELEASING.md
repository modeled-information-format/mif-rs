---
id: 22da2271-7e9c-5675-aa5c-ccefd15a8161
type: procedural
created: '2026-07-02T00:00:00Z'
modified: '2026-12-29T00:00:00Z'
namespace: how-to/release
title: How to Release mif-rs
tags:
  - how-to
  - release
  - crates-io
  - attested-delivery
temporal:
  '@type': TemporalMetadata
  validFrom: '2026-07-02T00:00:00Z'
  recordedAt: '2026-07-02T00:00:00Z'
  ttl: P1Y
relationships:
  - type: relates-to
    target: /runbooks/CI-TROUBLESHOOTING.md
  - type: relates-to
    target: /security/SIGNED-RELEASES.md
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.0.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Release mif-rs
  entity_type: how-to-guide
provenance:
  '@type': Provenance
  sourceType: user_explicit
  trustLevel: verified
  wasDerivedFrom:
    '@id': urn:mif:tree:mif-rs/docs
    '@type': prov:Entity
---

# How to Release mif-rs

Create, monitor, and — if needed — roll back a release of the `mif-rs`
workspace: every crate published independently to crates.io, plus attested
binaries for `mif-cli`, `mif-mcp`, and `mif-retrieval`, and one container image
per binary. The crates are `mif-core`, `mif-problem`, `mif-schema`,
`mif-frontmatter`, `mif-ontology`, `mif-resolve`, `mif-embed`, `mif-store`, `mif-cli`, `mif-mcp`,
`mif-retrieval-core`, `mif-retrieval-models`, `mif-retrieval-store`,
`mif-retrieval-graph`, `mif-retrieval-ingest`, `mif-retrieval-pipeline`,
`mif-retrieval-mcp`, `mif-retrieval-commands`, `mif-retrieval-eval`, and
`mif-retrieval-cli`, the crate of the program `mif-retrieval`.

> **Prefer the `/release` skill.** Releases are orchestrated end-to-end by
> the `/release` skill (`.github/skills/release/SKILL.md`): release-prep PR,
> tag, monitoring of every workflow chain, and independent workstation
> verification. The manual procedure below is the same process the skill
> drives.

## Version Numbering (SemVer)

All crates share one workspace version (`version.workspace = true` in
every crate's `Cargo.toml`, set once in `[workspace.package]`). This project
follows [Semantic Versioning 2.0.0](https://semver.org/):

| Change type | Version bump | Example | When to use |
|---|---|---|---|
| Breaking API change in any published crate, from 1.0.0 on | **MAJOR** | `1.0.0` -> `2.0.0` | Removed public types, changed function signatures |
| Breaking API change before 1.0.0 | **MINOR** | `0.19.1` -> `0.20.0` | The same changes, while the version starts with `0.` |
| New feature (backward-compatible) | **MINOR** | `0.1.0` -> `0.2.0` | New public functions, new optional fields |
| Bug fix (backward-compatible) | **PATCH** | `0.1.0` -> `0.1.1` | Fix incorrect behavior, performance improvement |

**Pre-1.0 policy:** while on `0.x.y`, MINOR bumps may include breaking
changes. Document these clearly in commit messages with `BREAKING CHANGE:`
in the body.

---

## Prerequisites

### Publication gate

A release publishes every crate without a `publish = false` line. `publish.yml`'s guard
job reads `.packages[] | select(.publish != [])` from `cargo metadata`, not a hardcoded
crate list. No crate carries that line today
([ADR-028](https://modeled-information-format.github.io/mif-rs/adr/adr-028-publish-the-mif-retrieval-program/)),
and the test `crates/mif-retrieval-commands/tests/dependencies.rs` holds the list of the
crates that a release publishes.

A tag cannot publish a crate for the first time, because Trusted Publishing can be set up
only for a crate that exists. A tag starts three workflows at once:
`publish.yml` for the crates, `release.yml` for the public GitHub Release, and
`pipeline.yml`, which pushes the images of all three programs. Each first runs
`.github/scripts/check-publishable.sh`, and stops before it publishes anything
when a crate cannot be published. The tag is then there, with no release. Run the
same check before you tag:

```bash
just check-publishable
```

The check cannot see whether Trusted Publishing is set up for a crate. If it is missing for
one, `publish.yml` publishes some crates and fails, while the GitHub Release and the images
become public.

### Publish a new crate for the first time

The release check names a crate in two cases:

- **It is not on crates.io.** The owner publishes the first version by hand, and then sets
  up Trusted Publishing. [The retrieval crates](#publish-the-retrieval-crates)
  show the commands.
  That works only for a crate that builds with the `mif-*` crates of the last release. To
  find out, run `cargo publish --dry-run -p <crate>` before you raise the version: with the
  new version, Cargo cannot find the `mif-*` crates at all, which says nothing. If the crate
  does not compile, publish an empty crate of that name as version 0.0.1, from a folder
  outside the repository. Its `Cargo.toml` needs `description`, `license = "MIT"`, and
  `repository`, and its README names the first real version. Then set up Trusted Publishing
  for it, and the next tag publishes the real one. `mif-resolve` was the first such crate,
  for 0.22.0.
- **It depends on a crate with `publish = false`.** Publish that crate too, or take the
  dependency out, in a pull request. If a tag is already there, it stays without a release,
  because it fixes the manifests: release with a new version.

If the check says that it cannot tell, crates.io gave no clear answer. Run it again later.

### Publish the retrieval crates

The owner did this once, before 0.21.0. It stays here as the example for a new crate. It
publishes the ten `mif-retrieval-*` crates at the version of the last release, 0.20.0,
because the `mif-*` crates that they need are on crates.io at that version. Allow about an hour and a half: 50 minutes are waiting. ADR-027 calls these
steps 2 to 4, and
[ADR-028](https://modeled-information-format.github.io/mif-rs/adr/adr-028-publish-the-mif-retrieval-program/)
says why there are ten.

**From the merge of the change that makes the ten publishable until step 3 below is done:**

- push no `v*` tag;
- do not raise the version;
- merge no change to a `mif-*` crate that the retrieval crates need. If one is needed first,
  [ADR-027](https://modeled-information-format.github.io/mif-rs/adr/adr-027-merge-mif-retrieval-into-mif-rs/)
  says how.

**1. Prepare.** Work on `main`, not on a branch:

```bash
git switch main
git pull --ff-only
git status --porcelain     # must print nothing
just check-versions        # must say 0.20.0
just check-publishable     # must name the ten, and nothing else
```

Then rehearse it. This packages the ten and builds them with the released `mif-*` crates,
as the real commands do, and publishes nothing:

```bash
cargo publish --dry-run -p mif-retrieval-core -p mif-retrieval-models \
  -p mif-retrieval-store -p mif-retrieval-graph -p mif-retrieval-ingest \
  -p mif-retrieval-pipeline -p mif-retrieval-mcp -p mif-retrieval-commands \
  -p mif-retrieval-eval -p mif-retrieval-cli
```

Make a token at <https://crates.io/settings/tokens> with the scope `publish-new`, for the
crates `mif-retrieval-*`, that expires in one day. Then give it to Cargo:

```bash
cargo login
```

**2. Publish.** Run one line at a time, in this order, because each crate needs only those
before it. Cargo waits until crates.io lists the crate. **A published version can never be
replaced or removed.**

```bash
cargo publish -p mif-retrieval-core
cargo publish -p mif-retrieval-models
cargo publish -p mif-retrieval-store
cargo publish -p mif-retrieval-graph
cargo publish -p mif-retrieval-ingest
```

crates.io by default takes five new crates at once, and then one every ten minutes. So wait
ten minutes before each of the last five:

```bash
cargo publish -p mif-retrieval-pipeline
cargo publish -p mif-retrieval-mcp
cargo publish -p mif-retrieval-commands
cargo publish -p mif-retrieval-eval
cargo publish -p mif-retrieval-cli
```

Check that all are there, and then take the token back:

```bash
just check-publishable     # must say: every crate to publish can be published
cargo logout
```

Delete the token at <https://crates.io/settings/tokens> too.

Try the program as a person would get it. This replaces a `mif-retrieval` that
`cargo install` installed before:

```bash
cargo install --locked mif-retrieval-cli
mif-retrieval --version    # must say 0.20.0
```

If it stops halfway, nothing has to be undone. `just check-publishable` names the crates
that are still missing. Go on with the first of them, in the order above:

| Message | What to do |
|---|---|
| `429 Too Many Requests` | Wait until the time that the message names, and repeat the command |
| `already exists` | The crate is there. Go on with the next one |
| A timeout while Cargo waits for the crate | The upload has ended. Run `just check-publishable`: if the crate is no longer named, go on |
| `no matching package named ...` | A crate before it is missing, or crates.io does not list it yet. Wait a minute, and publish the missing one |
| It does not compile | Stop. The released `mif-*` crates do not have what it needs. ADR-027 says how to go on |

A crate that is published with a mistake is corrected in the next release. To keep others
from using it until then, yank it: on its page at crates.io, under **Versions**, or with
`cargo yank --version 0.20.0 <crate>`. The command needs a new token with the scope `yank`,
because the one made above cannot do it.

**3. Set up Trusted Publishing** for each of the ten. Open
`https://crates.io/crates/<crate>/settings`, and under **Trusted Publishing** add:

| Field | Value |
|---|---|
| Repository owner | `modeled-information-format` |
| Repository name | `mif-rs` |
| Workflow filename | `publish.yml` |
| Environment | `release` |

No tool checks this step, so go through all ten.

**4. Release.** Follow the [Pre-Release Checklist](#pre-release-checklist) with the next
version. In the same pull request, correct the pages that say that the crates are not there,
and add an entry to the audits of the decision records that say so.

The first versions have no attestation, because `publish.yml` did not publish them.

Republishing the next release requires a **version bump in two places**,
both in the root `Cargo.toml`: bump `[workspace.package].version`, **and**
bump the `version` field in every `[workspace.dependencies.mif-*]` entry
to match, which `just check-versions` checks. Both matter: `cargo publish` rewrites each `path = "..."
version = "..."` dependency down to just the version requirement when it
packages a crate, so a crate whose internal `mif-*` deps still point at the
old version will fail to build against what's actually live on crates.io the
moment any of those internal APIs changed (confirmed directly: `cargo
publish --dry-run` on a crate depending on a stale-versioned `mif-ontology`
fails to compile once the local trait surface has moved past what's
published). See [Pre-Release Checklist](#pre-release-checklist) below for
both edits. Confirm the current published state before releasing:

```bash
cargo metadata --no-deps --locked --format-version 1 \
  | jq -r '.packages[] | select(.publish != []) | "\(.name) \(.version)"'
```

### Secrets and Setup for Publishing

Configure on crates.io and in GitHub repository settings (**Settings >
Secrets and variables > Actions**):

| Item | Purpose | How to set up |
|---|---|---|
| crates.io Trusted Publishing (one-time, **per crate**) | Publish via OIDC — no long-lived token | On crates.io, for each published crate: crate **Settings > Trusted Publishing** > add repo `modeled-information-format/mif-rs`, workflow `publish.yml`, environment `release`. This should be configured for all of them — verify per-crate configuration on crates.io rather than inferring it from publication status alone. A crate that was never published needs [its first version by hand](#publish-a-new-crate-for-the-first-time) before Trusted Publishing can be added for it |
| `HOMEBREW_TAP_TOKEN` (secret, optional) | Push formula updates to the Homebrew tap. Only `package-homebrew.yml` reads it, and that workflow is turned off today | Fine-grained PAT with write access to `{owner}/homebrew-tap` |
| `HOMEBREW_TAP_REPO` (variable, optional) | Override the tap repo name (default `homebrew-tap`) | **Settings > Secrets and variables > Actions > Variables** |
| `GITHUB_TOKEN` | Provided automatically | No setup needed |

### No approval step

**Pushing a `v*.*.*` tag publishes at once.** `publish.yml`, `release.yml`,
and `package-homebrew.yml` run their publishing jobs in the `release` GitHub
Environment, but that environment has no protection rules, so nobody is asked
to approve. A version on crates.io can never be replaced.

To add an approval step, add a required reviewer to `release` in
**Settings > Environments**. Each of those jobs then waits for that person.
`pipeline.yml` does not use the environment, so container images are pushed
without waiting.

### Permissions

Keep the repository's default workflow permission at read-only (**Settings >
Actions > General > Workflow permissions**). Each job asks for the access that
it needs: the `docker` job in `pipeline.yml`, for example, declares
`packages: write` itself.

### A new binary crate

Three workflows build something for each binary. One needs a change, in the pull
request that adds the crate:

| Workflow | What it needs |
|---|---|
| `release-docker.yml` | Always: the binary in the `expected` list, a metadata step and a build step for its image, and its digest in the collect step. Until then the job stops, and no image is built for any binary |
| `release.yml` | Nothing: it finds every binary, and the crate it is built from, with `cargo metadata` |
| `package-homebrew.yml` | Nothing: it finds the binary and the folder of its crate in the same way. This workflow is turned off today |

The first push of a new binary's image creates a new GHCR package. Make it
public by hand, because GitHub's API has no operation for that
([ADR-014](https://modeled-information-format.github.io/mif-rs/adr/adr-014-ghcr-package-visibility-manual-process/)):
open the package's page, then **Package settings > Danger Zone > Change
visibility > Public**.

---

## Pre-Release Checklist

Run through this checklist before every release. `main` accepts changes only
through a pull request, so make the edits on a branch:

```bash
git fetch origin
git switch -c release/vX.Y.Z origin/main
```

- [ ] Name the branch `release/...`: that name makes its pull request run the full
      checks, with Windows and the images. No other pull request runs them, and
      neither does the tag, so never tag a commit that did not come from one
- [ ] Every crate can be published. **Do not tag while this fails**:
  ```bash
  just check-publishable
  ```
- [ ] Update the workspace version in the root `Cargo.toml` — **both**
      places:
  ```toml
  [workspace.package]
  version = "X.Y.Z"  # New version — every crate inherits it via version.workspace = true

  # And every [workspace.dependencies.mif-*] table — cargo publish rewrites
  # path+version deps down to version-only, so a stale pin here ships a
  # crate that depends on the OLD, already-published version of another
  # workspace crate:
  [workspace.dependencies.mif-core]
  path = "crates/mif-core"
  version = "X.Y.Z"
  ```
  Check that every pin has the version of the workspace, and read the version
  that it prints:
  ```bash
  just check-versions
  ```
- [ ] In `CHANGELOG.md`, move the entries under `## [Unreleased]` to a new
      `## [X.Y.Z] - <date>` heading, with breaking changes first
- [ ] In `README.md`, add a row for the version to the table under "MIF
      specification compatibility"
- [ ] Run the full local check suite:
  ```bash
  just check    # fmt-check + lint + test + test-alone + doc-build + deny + eval-ci + test-release-check
  just msrv     # cargo +1.95 check --all-features
  ```
  CI checks more than this: see
  [CI-TROUBLESHOOTING.md](https://modeled-information-format.github.io/mif-rs/runbooks/ci-troubleshooting/#quick-reference-ci-jobs-and-local-equivalents)
- [ ] Build the release binaries locally to verify:
  ```bash
  cargo build --release -p mif-cli -p mif-mcp -p mif-retrieval-cli
  ```
- [ ] Compare `CHANGELOG.md` with the commits since the last tag. It is written
      by hand, so add what is missing:
  ```bash
  git log $(git describe --tags --abbrev=0)..HEAD --oneline
  ```
- [ ] If there are breaking changes, confirm the version bump: MINOR while the
      version starts with `0.`, MAJOR from 1.0.0 on
- [ ] Commit, push the branch, and open the pull request:
  ```bash
  cargo check --workspace   # updates Cargo.lock for the new version — never hand-edit it
  just docs-reference       # the reference pages of mif-retrieval hold the version
  git add Cargo.toml Cargo.lock CHANGELOG.md README.md docs/retrieval/reference
  git commit -m "chore(release): vX.Y.Z"
  git push -u origin release/vX.Y.Z
  gh pr create --title "chore(release): vX.Y.Z" --body "<what the release contains>"
  ```
- [ ] Rehearse the release build on the branch. This builds, tests, and scans,
      but signs and publishes nothing:
  ```bash
  gh workflow run release.yml --ref release/vX.Y.Z
  ```
- [ ] When the checks and the rehearsal pass, merge the pull request. `main`
      requires one approving review and the checks `CI Checks / All Checks Pass`
      and `pin-check / pin-check`:
  ```bash
  gh pr merge <number> --squash
  ```

---

## Step-by-Step: Create and Push a Release Tag

### 1. Create an Annotated Tag

Tag the merged release commit on `main`, not the branch:

```bash
git switch main
git pull --ff-only
git log -1 --oneline   # must show the release commit
cargo deny check       # stop here if it fails
just check-publishable # stop here if it fails
git tag -a vX.Y.Z -m "Release vX.Y.Z"
```

Run `cargo deny check` again here, even if CI passed. A crate can be yanked at any
time, and `publish.yml` refuses a yanked one, while `release.yml` and
`pipeline.yml` do not. The tag would then have a GitHub Release and images, but no
crates.

### 2. Push the Tag

```bash
git push origin vX.Y.Z
```

This single push triggers all release automation, and publishes without
asking anyone (see [No approval step](#no-approval-step)).

### 3. Triggered Workflows

Pushing a `v*.*.*` tag triggers these workflows in parallel:

| Workflow | File | What it does |
|---|---|---|
| **Release** | `release.yml` | Builds every binary (`mif-cli`, `mif-mcp`, `mif-retrieval`) across 5 platforms each (`{bin}-{version}-{platform}`), resolved dynamically from `cargo metadata` — with SLSA build provenance, generates + attests a CycloneDX SBOM, verifies every attestation **fail-closed**, then creates the GitHub Release with auto-generated notes |
| **Publish** | `publish.yml` | Publishes every publishable workspace member to crates.io independently, in dependency order, each via its own crates.io Trusted Publishing (OIDC) config — then downloads each registry-served `.crate`, byte-compares it, and attests it. Every crate is expected to have Trusted Publishing configured and to publish cleanly — verify per-crate configuration (see Prerequisites) rather than assuming it from publication status alone |
| **Pipeline (container)** | `pipeline.yml` | Builds and pushes one multi-platform container image (linux/amd64, linux/arm64) **per binary crate** to `ghcr.io/modeled-information-format/mif-rs/{bin}` (`mif-cli`, `mif-mcp`, `mif-retrieval`) — the bin matrix is resolved dynamically from `cargo metadata` — each pushed first, then signed/attested by the central signer workflow and verified |

After the Release workflow completes, `package-homebrew.yml` fires via
`workflow_run` and regenerates the tap formula(e) in `{owner}/homebrew-tap`
— but only when that workflow is enabled **and** the tap repo exists; as of
this writing it is `disabled_manually` and no tap repo exists, so no
Homebrew run is expected (see Post-Release Verification).

### 4. If a Workflow Fails

Nothing checks that two builds of the same commit give identical binaries, so
treat them as different. Whether you may run a workflow again depends on what
it has already published:

| Workflow | Run it again? |
|---|---|
| `release.yml`, and `gh release view vX.Y.Z` finds no release | Yes: `gh run rerun <run-id> --failed`. Nothing has been published on GitHub yet |
| `release.yml`, and the release exists | **Never.** It would replace published files with different ones |
| `publish.yml` | Yes: `gh run rerun <run-id> --failed`. It skips every crate that is already on crates.io at this version |

Re-run the run that the tag started: it keeps the event of the tag, and publishes. A run
that you start by hand on the tag does not (see [Runs Started by Hand](#runs-started-by-hand)).

GitHub re-runs a run only within 30 days of its start. After that, or when the tag started
no run at all, release a new version.

If the code has to change, do not move the tag. Release a new version.

### Runs Started by Hand

A run started with `gh workflow run`, or with the button on the Actions page, is a
rehearsal on any ref, a version tag too. It publishes, pushes, signs, and attests nothing.

**Never start `release.yml`, `publish.yml`, or `pipeline.yml` by hand on v0.21.0 or an
older tag, or `release-docker.yml` with `push`.** GitHub runs the workflow file of the ref
that you choose, and those tags hold the old files, which publish. The same is true of a
branch that was made before this rule and not brought up to date.

From the first version after 0.21.0 on:

| Workflow | What a run by hand does |
|---|---|
| `release.yml` | Builds, tests, audits, scans, and makes the SBOM. Creates no GitHub Release |
| `publish.yml` | Tests, and packages every crate with `cargo publish --dry-run` |
| `pipeline.yml` | With `stage` `all` or `docker`, builds the images. Does not scan them, because the scan needs a pushed image |
| `release-docker.yml` | Builds the images |
| `package-homebrew.yml` | Shows the formulas for the version that you give |

The test `crates/mif-cli/tests/release_workflows.rs` checks this.

---

## Monitoring Workflow Progress

### GitHub Actions Dashboard

- **All workflows:** https://github.com/modeled-information-format/mif-rs/actions
- **Filter by tag:** click the specific workflow run triggered by the tag push

### CLI Monitoring

```bash
gh run list --limit 10
gh run watch <run-id>
gh run view <run-id> --log-failed
```

### What to Watch For

The times are from the v0.20.0 release on 2026-12-27. The whole release took
under two hours, nearly all of it for the container images.

| Stage | Expected duration | Common failure point |
|---|---|---|
| Build Binaries (each binary x 5 platforms) | 3-7 min each, in parallel, plus any wait for a macOS machine | The macos-amd64 leg (cross-target on `macos-latest`), for any binary |
| Test + Cargo Audit gates | 15 min | New advisory in `Cargo.lock` (audit scans the raw lockfile; deny may not have flagged it) |
| SBOM (generate + attest) | ~1 min | Attestation permissions (`id-token`, `attestations`) |
| Verify Attestations | 1-2 min | Fail-closed gate: any missing/unverifiable attestation blocks the release |
| Create Release | ~1 min | Only runs on tags, after verify passes |
| Publish (crates.io) | 18 min with 9 crates, so longer with 19 | Trusted Publishing misconfigured or revoked for one of the crates (see Prerequisites); dependency-order failure blocking a downstream crate |
| Docker chain (pipeline) | 90 min after CI passes. The arm64 image is built by emulation, which is slow | Buildx multi-platform, central signer/verify |
| Homebrew (after Release) | Does not run today: the workflow is turned off | `workflow_run` trigger, tap token |

---

## Post-Release Verification

Run through this after all workflows complete.

- [ ] **GitHub Release** exists with correct version:
  ```bash
  gh release view vX.Y.Z
  ```
- [ ] **Binary assets** are attached for every binary, on every
      platform (`{bin}-{version}-{platform}` per binary — `mif-cli`,
      `mif-mcp`, `mif-retrieval` each across linux-amd64,
      linux-arm64, macos-amd64, macos-arm64, windows-amd64.exe), plus SBOM
      and checksum assets:
  ```bash
  gh release view vX.Y.Z --json assets --jq '.assets[].name'
  ```
- [ ] **Attestations verify** from an independent machine (full reference:
      [SECURITY.md](https://github.com/modeled-information-format/mif-rs/blob/main/SECURITY.md#verifying-release-artifacts)):
  ```bash
  gh release download vX.Y.Z --repo modeled-information-format/mif-rs
  for BIN in mif-cli mif-mcp mif-retrieval; do
    gh attestation verify "${BIN}-X.Y.Z-linux-amd64" \
      --repo modeled-information-format/mif-rs
    gh attestation verify "${BIN}-X.Y.Z-linux-amd64" \
      --repo modeled-information-format/mif-rs \
      --predicate-type https://cyclonedx.org/bom
  done
  shasum -a 256 -c *-X.Y.Z-checksums.txt
  ```
- [ ] **Release notes** are generated correctly
- [ ] **Container images** are pushed — one per binary. Image tags have
      no `v`. GitHub keeps a new image private until the owner makes it public
      by hand, which `mif-retrieval` needs after its first push
      ([ADR-014](https://modeled-information-format.github.io/mif-rs/adr/adr-014-ghcr-package-visibility-manual-process/)):
  ```bash
  for BIN in mif-cli mif-mcp mif-retrieval; do
    docker pull ghcr.io/modeled-information-format/mif-rs/${BIN}:X.Y.Z
    docker pull ghcr.io/modeled-information-format/mif-rs/${BIN}:latest
  done
  ```
- [ ] **crates.io** — each crate is updated, and each served
      `.crate` attestation verifies:
  ```bash
  NAMES=$(cargo metadata --no-deps --locked --format-version 1 \
    | jq -r '.packages[] | select(.publish != []) | .name')
  echo "$NAMES" | while read -r NAME; do
    curl -fsSL -A 'release-check' \
      -O "https://static.crates.io/crates/${NAME}/${NAME}-X.Y.Z.crate"
    gh attestation verify "${NAME}-X.Y.Z.crate" \
      --repo modeled-information-format/mif-rs
  done
  ```
- [ ] **Homebrew formula** — only if the Homebrew chain is armed, i.e.
      the `package-homebrew.yml` workflow is enabled
      (`gh api repos/modeled-information-format/mif-rs/actions/workflows/package-homebrew.yml --jq .state`
      reports `active`) **and** the `{owner}/homebrew-tap` repo exists:
      a `package-homebrew.yml` run appeared after Release completed and
      the tap formula shows the new version. If the workflow is disabled
      or there is no tap repo (the current state — the workflow is
      `disabled_manually` and no tap exists), no run is expected; mark
      this item skipped and move on
- [ ] Install and test each binary crate on at least one platform:
  ```bash
  cargo install mif-cli --locked
  cargo install mif-mcp --locked
  cargo install mif-retrieval-cli --locked
  mif-cli --version
  mif-mcp --version
  mif-retrieval --version
  ```

---

## Rollback Procedures

### Roll Back a GitHub Release

```bash
gh release delete vX.Y.Z --yes
git push --delete origin vX.Y.Z
git tag -d vX.Y.Z
```

This does not affect crates.io or the container images. Do not use the version
number again.

### Roll Back a crates.io Publish

**You cannot unpublish from crates.io.** Your options, per affected crate:

1. **Yank the version** (prevents new projects from depending on it). Run it
   once for each affected crate:
   ```bash
   cargo yank --version X.Y.Z <crate-name>
   ```
2. **Publish a fix** as a patch release, bumping the shared workspace
   version (see [Hotfix Release Process](#hotfix-release-process) below).

### Roll Back the Container Image

A release moves the image tags `latest`, `X.Y`, and `X` to the new image, so
they all point at the bad one now. **Do not push a git tag again to move them:**
that starts the release and publishing workflows.

1. **Point the moving tags at the last good version**, for each binary. This
   copies nothing and builds nothing. It needs `docker login ghcr.io` with a
   token that has the `write:packages` scope:
   ```bash
   for BIN in mif-cli mif-mcp mif-retrieval; do
     IMAGE=ghcr.io/modeled-information-format/mif-rs/${BIN}
     docker buildx imagetools create --tag "${IMAGE}:latest" "${IMAGE}:<good-version>"
   done
   ```
   Repeat it for `X.Y` and `X` where the good version belongs to the same
   series. Delete such a tag in step 3 where it does not.
2. **Check it**: both commands print the same digest.
   ```bash
   docker buildx imagetools inspect ghcr.io/modeled-information-format/mif-rs/mif-cli:latest
   docker buildx imagetools inspect ghcr.io/modeled-information-format/mif-rs/mif-cli:<good-version>
   ```
3. **Delete the bad version** on GitHub, for each affected package
   (`mif-rs/mif-cli`, `mif-rs/mif-mcp`, `mif-rs/mif-retrieval`): Packages > `<package>` > Package
   versions > Delete. Do this last: it removes every tag that still points at
   that image.
4. **Tell users** which version to use, by its full number.

---

## Hotfix Release Process

When a critical bug or security issue is found in the latest release:

### 1. Create a Hotfix Branch

```bash
git fetch origin
git switch -c "hotfix/vX.Y.(Z+1)" origin/main
```

The release will contain everything that is on `main`, not only the fix.

### 2. Apply the Fix

```bash
just check
just msrv
```

### 3. Bump the Version

A hotfix changes the same version fields as any release:
`[workspace.package].version` and every `[workspace.dependencies.mif-*]`
version pin, all in the root `Cargo.toml` (see
[Pre-Release Checklist](#pre-release-checklist) above for why both matter):

```bash
# Edit the version fields in Cargo.toml, CHANGELOG.md, and the README table
just check-versions       # every pin has the new version
cargo check --workspace   # updates Cargo.lock
just docs-reference       # the reference pages hold the version
git add <the files of the fix> Cargo.toml Cargo.lock CHANGELOG.md README.md docs/retrieval/reference
git commit -m "fix: <description of the critical fix>"
```

### 4. Merge and Release

Open a pull request, and merge it when it is approved and the checks pass. Then
tag the merged commit:

```bash
git push -u origin "hotfix/vX.Y.(Z+1)"
gh pr create --title "fix: <description of the critical fix>" --body "<details>"
gh pr merge <number> --squash

git switch main
git pull --ff-only
cargo deny check       # stop here if it fails
just check-publishable # stop here if it fails
git tag -a "vX.Y.(Z+1)" -m "Release vX.Y.(Z+1)"
git push origin "vX.Y.(Z+1)"
```

### 5. If the Bad Version Was on crates.io

```bash
# Yank the bad version from each affected crate
cargo yank --version X.Y.Z <crate-name>
# The hotfix tag push triggers an automatic re-publish of X.Y.(Z+1) for
# every crate, not just the one that changed — all share one version.
```

---

## Changelog and Release Notes

`CHANGELOG.md` (workspace root, covering all crates under the shared
version) is maintained by hand (Keep a Changelog format) and updated
**before** tagging: the release-prep step moves the `## [Unreleased]`
entries under a new `## [X.Y.Z] - <date>` heading (the `/release` skill does
this in the prep PR). GitHub Release notes
are auto-generated by the Release workflow (`generate_release_notes: true`).

Use the section that matches the kind of change:

| Commit prefix | Changelog section |
|---|---|
| `feat:` | Added |
| `fix:` | Fixed |
| `docs:` | Documentation |
| `perf:` | Performance |
| `refactor:` | Refactored |
| `test:` | Testing |
| `chore:` | Miscellaneous |

**Best practices:**
- Use scoped prefixes for clarity: `feat(mif-schema): add citation validator`
- Include `BREAKING CHANGE:` in the commit body for breaking changes
- List breaking changes first in their version, each starting with
  `**Breaking**`, so that people who upgrade find them all in one place
- A release with an empty `[Unreleased]` section is a red flag — stop and
  confirm what the release contains

---

## Deployment Targets Quick Reference

### GitHub Releases

- **URL:** https://github.com/modeled-information-format/mif-rs/releases
- **Binaries:** `mif-cli`, `mif-mcp`, `mif-retrieval`
- **Platforms:** Linux (amd64, arm64), macOS (amd64, arm64), Windows (amd64)
- **Attestations:** SLSA build provenance + CycloneDX SBOM attestation per
  binary; verify per
  [SECURITY.md](https://github.com/modeled-information-format/mif-rs/blob/main/SECURITY.md#verifying-release-artifacts)

### Container Image (GHCR)

- **Registry:** `ghcr.io/modeled-information-format/mif-rs/{bin}` — one image
  per binary (`mif-cli`, `mif-mcp`, `mif-retrieval`)
- **Platforms:** linux/amd64 and linux/arm64 for a release; linux/amd64 only
  for a build from `main`
- **Base image:** `chainguard/glibc-dynamic` (minimal attack surface, rebuilt from source continuously)
- **User:** `nonroot:nonroot` (unprivileged)
- **Tags:** `X.Y.Z`, `X.Y`, `X`, `latest`, `sha-<commit>`. There is no `v`

### crates.io

- **Packages:** `mif-core`, `mif-problem`, `mif-schema`, `mif-frontmatter`,
  `mif-ontology`, `mif-resolve`, `mif-embed`, `mif-store`, `mif-cli`, `mif-mcp`, and
  `mif-retrieval-core`, `-models`, `-store`, `-graph`, `-ingest`, `-pipeline`, `-mcp`,
  `-commands`, `-eval`, and `-cli` — each published independently, each via its own
  Trusted Publishing (OIDC) config on crates.io (see Prerequisites above). A
  failure on one crate does not block the others' channels, but does block
  anything published after it in the dependency order.

### Homebrew Tap

Not available today: there is no tap, and the workflow is turned off. When
both exist:

- **Tap:** `{owner}/homebrew-tap` (override with the `HOMEBREW_TAP_REPO`
  variable)
- **Formula:** generated from Cargo.toml metadata after each release

### Install Methods

```bash
# From GitHub release (Linux)
wget https://github.com/modeled-information-format/mif-rs/releases/download/vX.Y.Z/mif-cli-X.Y.Z-linux-amd64
chmod +x mif-cli-X.Y.Z-linux-amd64

# From crates.io
cargo install mif-cli
cargo install mif-mcp
cargo install mif-retrieval-cli

# From source
cargo install --git https://github.com/modeled-information-format/mif-rs mif-cli
cargo install --git https://github.com/modeled-information-format/mif-rs mif-retrieval-cli
```

---

## Troubleshooting

See [CI-TROUBLESHOOTING.md](https://modeled-information-format.github.io/mif-rs/runbooks/ci-troubleshooting/) § Release workflow
failures and § Docker build failures for the full table of failure modes and
fixes. The release process is complete once every checkbox in Post-Release
Verification passes.
