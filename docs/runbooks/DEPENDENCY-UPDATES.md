---
id: 1ca32b14-bbd8-5ff7-b345-e49595a2fc9a
type: procedural
created: '2026-07-02T00:00:00Z'
modified: '2026-12-27T00:00:00Z'
namespace: how-to/dependencies
title: How to Manage Cargo and GitHub Actions Dependency Updates
tags:
  - how-to
  - dependencies
  - dependabot
  - cargo-deny
temporal:
  '@type': TemporalMetadata
  validFrom: '2026-07-02T00:00:00Z'
  recordedAt: '2026-07-02T00:00:00Z'
  ttl: P1Y
relationships:
  - type: relates-to
    target: /runbooks/CI-TROUBLESHOOTING.md
  - type: relates-to
    target: /runbooks/SECURITY-RESPONSE.md
ontology:
  '@type': OntologyReference
  id: mif-docs
  version: 1.0.0
  uri: https://mif-spec.dev/ontologies/mif-docs
entity:
  name: Manage Cargo and GitHub Actions Dependency Updates
  entity_type: how-to-guide
---

# How to Manage Cargo and GitHub Actions Dependency Updates

Triage and act on a Dependabot PR, run a manual dependency audit, or add/remove
a dependency in the `mif-rs` workspace while staying inside the license and
supply-chain policy enforced by `deny.toml`.

## Prerequisites

- Write access to `modeled-information-format/mif-rs` (or a fork with a PR open).
- `gh` CLI authenticated.
- `cargo-deny` and `cargo-audit` installed locally for manual checks:
  ```bash
  cargo install cargo-deny cargo-audit
  ```

## Handle an incoming Dependabot PR

Dependabot is configured in `.github/dependabot.yml` across three ecosystems,
all on the same weekly cadence (Mondays 09:00 America/Chicago):

| Ecosystem | Groups |
|---|---|
| `cargo` | `cargo-patch` (every patch update), `cargo-minor` (minor updates of crates at 1.0 or later), `cargo-0x` (minor updates of the crates still at 0.x, which are named one by one) |
| `github-actions` | `org-pins` (this organization's shared workflows), `codeql-action`, `actions-patch`, `actions-minor` |
| `docker` | `docker` (the base-image digests in the `Dockerfile`) |

`org-pins`, `codeql-action`, and `docker` take every update, major ones too. Any other
major update comes as its own pull request. Each ecosystem has
at most 10 open pull requests, uses the commit prefix `chore(deps)`, and labels them
`dependencies`. Those for `cargo` also get `rust`. The file names a label for the
other two as well, but the repository does not have them. `hf-hub` and `tokenizers` from 1.0.0 on
are ignored; the comments in the file say why.

### Step 1 — Check whether it merges by itself

`dependabot-automerge.yml` approves a pull request and merges it once its checks
pass, if it allows **every** update in it:

| Update | Merges by itself? |
|---|---|
| Patch, such as 1.2.3 to 1.2.4 | Yes. The exception is 0.0.x, where each version is a major one |
| Minor, from 1.0 on, such as 1.2 to 1.3 | Yes |
| Minor, before 1.0, such as 0.43 to 0.44 (the `cargo-0x` group) | **No: it can break the build, and waits for a person** |
| Major | **No: it waits for a person** |
| A new commit of this organization's shared workflows, or a new image digest | Yes |

It does not run on the pull request itself. It runs when `Pipeline` completes, on a
push to `main`, and on a schedule, so a merge can take a while after the checks pass.

```bash
gh pr view <number> --json title,labels,author
gh run list --workflow dependabot-automerge.yml --limit 5   # the log says why it held one
```

### Step 2 — Review one that waits for a person

```bash
gh pr diff <number>
```

Read the dependency's changelog for breaking changes, then:

```bash
gh pr review <number> --approve
gh pr merge <number> --squash
```

### Step 3 — Recover from a stuck or conflicted PR

If Dependabot flags a merge conflict in `Cargo.lock`, ask it to rebase first:

```bash
gh pr comment <number> --body "@dependabot rebase"
```

If that doesn't resolve it, check the PR out and regenerate the lockfile
manually:

```bash
gh pr checkout <number>
git merge main
cargo update -p <crate-from-dependabot-pr>
git add Cargo.lock
git commit -m "chore: resolve merge conflict in Cargo.lock"
git push
```

## Run a manual dependency audit

Use this when a Dependabot cycle hasn't caught something yet, or before a
release.

### Step 1 — Update the advisory database and audit

```bash
just audit
```

That is `cargo audit --deny warnings --ignore RUSTSEC-2024-0436 --ignore RUSTSEC-2026-0543`.
Without the two exceptions, the command reports advisories that are already dealt
with. `security-audit.yml` runs the same command daily at 00:00 UTC, on every push
that touches `Cargo.toml`/`Cargo.lock`, and on manual `workflow_dispatch`.

### Step 2 — Run the full supply-chain policy check

```bash
cargo deny check
```

`deny.toml` (workspace root) enforces four categories, each checkable on its
own:

```bash
cargo deny check advisories   # RustSec DB, and yanked versions
cargo deny check licenses     # SPDX allow-list only
cargo deny check bans         # openssl, atty denied; multiple-versions = warn
cargo deny check sources      # crates.io only
```

Vulnerable and yanked crates are errors. An unsound or unmaintained crate is an error
only if the workspace depends on it directly.

`[licenses] allow` in [`deny.toml`](https://github.com/modeled-information-format/mif-rs/blob/main/deny.toml)
is the list of allowed licenses, all of them permissive.

`[bans] deny` blocks `openssl` (use `rustls`) and `atty` (use
`std::io::IsTerminal`).

### Step 3 — Inspect the dependency graph

```bash
cargo tree                    # full graph
cargo tree --duplicates       # duplicate transitive versions (warn, not deny)
cargo tree -i <crate-name>    # who pulls in a given crate, and why
```

## Fix a security advisory cargo-audit or Dependabot flags

### Step 1 — Assess it

```bash
just audit
cargo tree -i <affected-crate>   # is the vulnerable path actually reachable?
```

### Step 2 — Update the dependency

```bash
cargo update -p <crate-name>
just audit
```

### Step 3 — If no fix is available yet

In order of preference:

1. Pin to an unaffected version in the root `Cargo.toml`'s
   `[workspace.dependencies]`.
2. Add a temporary, dated exception. Three tools read advisories, and each has
   its own list. If you miss one, CI stays red:

   | Tool | Where |
   |---|---|
   | cargo-deny | `deny.toml`, `[advisories] ignore`, with a comment that says why and when to look again |
   | cargo-audit | an `--ignore` in `.github/workflows/security-audit.yml`, and the same in the `audit` recipe of the `justfile` |
   | OSV-Scanner | an `[[IgnoredVulns]]` entry in `osv-scanner.toml` |

   `release.yml` runs `cargo audit` with no exceptions, so an exception does not help
   there: a vulnerability in `Cargo.lock` still stops a release.
3. Replace the dependency with an alternative crate.
4. Fork and patch it.

### Step 4 — Verify and push

```bash
cargo deny check advisories
cargo test --workspace --all-features
git add Cargo.toml Cargo.lock
git commit -m "fix(deps): address RUSTSEC-XXXX-YYYY in <crate>"
git push
```

## Add a new dependency

### Step 1 — Evaluate it against workspace policy

- Can this be done with `std` or an existing workspace dependency instead?
- Is the license in `deny.toml`'s allow-list?
- Does it avoid pulling in `openssl` or `atty` (check `cargo tree -i`)?
- Does it support the workspace MSRV, Rust 1.95 (`rust-version.workspace = true`
  in every crate's `Cargo.toml`)?
- Is it actively maintained, tested, documented?

### Step 2 — Add it and check its feature footprint

Versions belong in the root `Cargo.toml`, so that every crate uses the same one:

```toml
[workspace.dependencies]
<crate-name> = "<version>"
```

Then add it to the crate that needs it. `cargo add` takes the version from there:

```bash
cargo add -p <member> <crate-name>   # such as -p mif-store; add --dev for tests only
cargo tree -p <crate-name>           # what it pulls in transitively
```

Check default features before accepting them. `jsonschema` in this workspace
is a precedent: its defaults pull in a full `reqwest`/`rustls`/`aws-lc-rs`
HTTP-resolver stack the workspace doesn't use, so it's pinned
`default-features = false` in `[workspace.dependencies]`. If a new
dependency's defaults pull in something unexpected, disable defaults and
enable only the features actually needed.

### Step 3 — Verify

```bash
cargo deny check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

### Step 4 — If the license isn't in the allow-list

1. Confirm it's genuinely a safe permissive license — `cargo deny check
   licenses` names the exact crate and license string.
2. Add it to `deny.toml`:
   ```toml
   [licenses]
   allow = [
       # ...existing licenses...
       "NEW-LICENSE-SPDX",
   ]
   ```
3. State why the license was added in the commit message.

## Remove an unused dependency

```bash
cargo install cargo-machete
cargo machete                                     # find unused dependencies
cargo remove -p <member> <crate-name>
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo deny check
```

## Change the Dependabot schedule or grouping

Edit `.github/dependabot.yml`. To add a grouped update:

```yaml
groups:
  new-group-name:
    patterns:
      - "crate-prefix*"
    update-types:
      - "minor"
      - "patch"
```

To ignore a dependency entirely:

```yaml
ignore:
  - dependency-name: "crate-to-ignore"
    versions: [">=2.0.0"]   # or omit to ignore all updates
```

The dependency set is now current with policy, and the audit trail (commit
messages, `deny.toml` exceptions with revisit dates) is in place for anything
that couldn't be fixed immediately.

## Quick Reference

| Task | Command |
|---|---|
| Full supply-chain check | `cargo deny check` |
| Security advisory audit | `just audit` |
| Update all dependencies | `cargo update` |
| Update one dependency | `cargo update -p <crate>` |
| Show dependency tree | `cargo tree` |
| Find duplicate versions | `cargo tree --duplicates` |
| Find unused dependencies | `cargo machete` |
| Add a dependency | `cargo add -p <member> <crate>` |
| Remove a dependency | `cargo remove -p <member> <crate>` |
| List open Dependabot PRs | `gh pr list --label dependencies` |
