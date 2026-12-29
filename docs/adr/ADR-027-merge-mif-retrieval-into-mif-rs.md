---
# Diátaxis: Explanation
title: "Merge mif-retrieval into the mif-rs Workspace"
description: "Bring the nine mif-retrieval crates into this workspace, keep the separate mif-retrieval binary, offer the same commands in mif-cli behind a feature that is off by default, and let release builds unwind so that one failed request does not stop a server."
type: adr
conceptType: semantic
x-ontology:
  id: mif-docs
  version: "1.0.0"
  entity_type: decision-record
category: architecture
tags:
  - adr
  - architecture
  - workspace
  - retrieval
  - packaging
status: accepted
created: 2026-12-28
updated: 2026-12-29
author: zircote
project: mif-rs
audience:
  - developers
  - architects
related:
  - ADR-003-virtual-cargo-workspace.md
  - ADR-004-libraries-never-depend-on-binaries.md
  - ADR-010-release-profile-panic-abort.md
  - ADR-014-ghcr-package-visibility-manual-process.md
  - ADR-015-local-embeddings-sqlite-vector-store.md
  - ADR-017-rfc9457-error-uri-hosted-on-pages.md
  - ADR-019-mif-rh-crates-in-mif-rs-workspace.md
  - ADR-023-xdg-folders-for-user-files.md
  - ADR-024-mif-mcp-serves-skills-and-tasks.md
  - ADR-026-retire-the-mif-rh-crates.md
---

# ADR-027: Merge mif-retrieval into the mif-rs Workspace

## Status

Accepted. Amends:

- [ADR-004](https://modeled-information-format.github.io/mif-rs/adr/adr-004-libraries-never-depend-on-binaries/):
  one library may hold command-line code, and one an MCP server, if no other
  library is built on them. An unpublished one may hold an MCP client.
- [ADR-010](https://modeled-information-format.github.io/mif-rs/adr/adr-010-release-profile-panic-abort/):
  release builds unwind. The rest of that record stands.
- [ADR-023](https://modeled-information-format.github.io/mif-rs/adr/adr-023-xdg-folders-for-user-files/):
  retrieval keeps its own folders and configuration file.

Amended by [ADR-028: Publish the mif-retrieval Program on
crates.io](https://modeled-information-format.github.io/mif-rs/adr/adr-028-publish-the-mif-retrieval-program/):
`mif-retrieval-cli` and `mif-retrieval-eval` are published too, so there are ten crates to
publish where this record says eight, and `cargo install mif-retrieval-cli` works.

It also replaces two rules of the `mif-retrieval` repository: decision D1, that
its code lives in a repository of its own, and Requirement 20.2, as far as that
allows `mif-rs` crates only by their crates.io version. The rest of 20.2 stands:
retrieval does not write its own parsing, projection, ontology resolution,
validation, or problem details.

## Context

### Background and Problem Statement

`mif-retrieval` searches MIF documents and answers questions from the graph
they form. It has nine crates in its own repository, and it is built on seven
crates of this one. Its owner first chose a separate repository. On 2026-12-28
the owner decided to bring it into this workspace. The acceptance of the
retrieval concept is still open, and this record does not decide it.

### Current Limitations

1. **It falls behind.** On 2026-12-28 it used version 0.18.1 of the `mif-*`
   crates, while this workspace was at 0.20.0. A change here that breaks
   retrieval is found only when someone raises the version there.
2. **The two cannot be linked into one program as they are.** They use
   `rusqlite` 0.43 and 0.44, and a program can hold only one copy of the SQLite
   library that those link to.
3. **`mif-cli` cannot offer retrieval.** A person who wants both installs two
   programs from two releases.
4. **A panic ends a server.** The retrieval server catches a panic so that it
   fails one request. Releases of this workspace up to 0.20.0 are built with
   `panic = "abort"`, which would end the server instead. Cargo sets this for a
   whole build, not for one package.

## Decision Drivers

### Primary Decision Drivers

1. **One change, one check**: a change to a shared library is tested against
   retrieval in the same pull request.
2. **Present use goes on**: the `mif-retrieval` command keeps its name, its
   arguments, its index, and its answers, for documents that are valid MIF. See
   "Negative" for those that are not.
3. **One failed request does not end a server.**

### Secondary Decision Drivers

1. **`mif-cli` stays as small as it is** for people who do not want retrieval.
2. **The public libraries stay free of command-line code**, as ADR-004 says.
3. **No second copy to maintain.**

## Considered Options

### Option 1: Merge the crates, and keep two binaries (chosen)

**Description**: The crates move here under their present names. The
`mif-retrieval` binary is still built. A feature of `mif-cli` adds the same
commands to it.

**Advantages**:

- A breaking change is found where it is made.
- One lock file, so there is one `rusqlite` and one of each search-model
  library.
- One release carries versions that were tested together.

**Disadvantages**:

- The workspace roughly doubles in code, and every pull request checks all of
  it.
- Retrieval takes this workspace's version number, although it is younger than
  the crates beside it.
- Its tests have never run on Windows in CI.

**Risk Assessment**:

- **Technical Risk**: Medium. Features are shared across one build, so one crate
  can change how another is compiled. See "Negative" below.
- **Schedule Risk**: Medium. CI takes longer.
- **Ecosystem Risk**: Low. The published crates keep their names and interfaces.

### Option 2: Keep two repositories, and publish the retrieval crates

**Description**: `mif-cli` depends on the retrieval crates from crates.io.

**Advantages**:

- Nothing moves, and each repository keeps its own pace.

**Disadvantages**: The dependency runs in a circle between repositories:
retrieval needs this workspace's libraries, and this workspace's program needs
retrieval. Each breaking change then takes a release here, a release there, and
another release here.

**Risk Assessment**:

- **Technical Risk**: Medium. `mif-cli` could link two versions of `mif-core`.
- **Schedule Risk**: High. Three releases for one change.
- **Ecosystem Risk**: Medium.

### Option 3: Merge the crates, and drop the separate binary

**Description**: `mif-cli` becomes the only program.

**Advantages**:

- One program to build, sign, and describe.

**Disadvantages**: It breaks every MCP configuration and script that starts
`mif-retrieval`, and everyone who uses `mif-cli` would carry the server and the
graph code.

**Risk Assessment**:

- **Technical Risk**: Low.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: High. Present users have to change their setup.

### Option 4: Replace `mif-store` and `mif-mcp` with retrieval's

**Description**: Merge the crates, and unify the two stores and the two servers
at the same time.

**Advantages**:

- No two things that look alike.

**Disadvantages**: They are not alike. `mif-store` keeps vectors and passages of
documents that a person ingests. Retrieval's index also keeps edges, entities,
scopes, and changes, and is rebuilt from a bundle. `mif-mcp` serves writing and
validation. The retrieval server answers questions over one index.

**Risk Assessment**:

- **Technical Risk**: High. Two working stores and their data would change with
  the move, so a fault could come from either.
- **Schedule Risk**: High.
- **Ecosystem Risk**: High. Present stores would have to be ingested again.

## Decision

**Crates.** The nine crates move to `crates/` under their present names. A tenth,
`mif-retrieval-commands`, holds the command line that is now inside the
`mif-retrieval` binary, so that both programs run the same code.

**Programs.**

- `mif-retrieval` is built and released as a separate binary.
- `mif-cli` has a Cargo feature, `retrieval`, **off by default**. With it, the
  commands are `mif-cli retrieval <command>`. They are grouped because both
  programs have a `search`, and the two searches differ.
- The released `mif-cli` is built without the feature.
- The evaluation command, `eval`, is in the `mif-retrieval` binary only.
- The binary `mif-retrieval` is built from the crate `mif-retrieval-cli`, which
  keeps its name. It is released in three ways, as the other two binaries are: in
  the GitHub Release, as a container image, and as a Homebrew formula. It cannot
  be installed with `cargo install` from crates.io, because its crate is not
  published. Three workflows need a change. The change that adds the
  crate makes all three:
  - `release.yml` builds each binary with `-p` and the name of the binary, so it
    would look for a crate `mif-retrieval` and fail. The rehearsal in
    `docs/runbooks/RELEASING.md` shows this before the tag; if it is skipped, the
    release fails after its tag is public. The workflow has to look up the crate
    with `cargo metadata`.
  - `release-docker.yml` compares the binaries with a fixed list and stops on a
    difference, so no image at all would be built. The list, the build steps, and
    the collected digests get `mif-retrieval`. After the first push, the owner
    makes the new image public by hand, as
    [ADR-014](https://modeled-information-format.github.io/mif-rs/adr/adr-014-ghcr-package-visibility-manual-process/)
    says.
  - `package-homebrew.yml` finds the crate already, but its formula builds from
    `crates/<binary>`, a folder that does not exist here, and it skips every crate
    with `publish = false`, which `mif-retrieval-cli` keeps. The path and that
    condition change. The workflow is turned off today, so no formula is published
    for any binary until the owner turns it on.

**The global options of `mif-cli`.** They apply to `mif-cli retrieval` too, and none
is accepted and then ignored:

- `--data-dir` names the folder that holds the indexes, in place of
  `$XDG_DATA_HOME/mif-retrieval` and of `index_dir` in retrieval's `config.toml`.
  `--index` still names one file.
- `--cache-dir` names the folder for downloaded models, as for the other commands.
- `--format json` means the same as retrieval's own `--json`. `--format` also says how
  an error is written, as for the other commands.

**The rule of ADR-004.** Two published libraries hold what ADR-004 keeps out of
libraries: `mif-retrieval-commands` depends on `clap`, and `mif-retrieval-mcp` on
`rmcp`.

- Only binary crates may depend on `mif-retrieval-commands`.
- Only `mif-retrieval-commands` and binary crates may depend on
  `mif-retrieval-mcp`.
- `mif-retrieval-eval` uses `rmcp` as a client. It is not published, and only the
  crate `mif-retrieval-cli` may depend on it.
- No library depends on a binary. The rule for the seven libraries does not
  change.

**Panics.** `[profile.release]` uses `panic = "unwind"`. `strip`, thin LTO, and
one code generation unit stay.

**Folders.** Retrieval keeps the `mif-retrieval` folder under
`$XDG_CONFIG_HOME` and `$XDG_DATA_HOME`, with its own `config.toml`. Both
programs use it, so an index that one builds is found by the other. Downloaded
models are kept where `mif_core::Folders` says, as now.

**Stores and servers.** Both stores and both MCP servers stay.

**Import.** The code is copied without its Git history. The commit that adds it
names the commit it was copied from. This fits squash merges and signed commits,
and the old repository keeps the history.

**What moves besides the crates.** No target folder exists here yet, so nothing is
overwritten:

| From `mif-retrieval` | To | Why |
|---|---|---|
| `fixtures/` | `fixtures/` | Tests of `-ingest`, `-mcp`, and `-eval` read it at `../../fixtures` |
| `eval/` | `eval/` | Tests of `-eval` read `gold/`, `gold.lock`, `reviews/`, `allow-list.toml`, and `cache/` in it, and it is the default of `--eval-dir` |
| `docs/specs/` | `docs/retrieval/specs/` | A test of `-store` compares the database schema with `graph-rag/design.md`. The path in that test changes |
| `docs/tutorials/`, `how-to/`, `reference/`, `explanation/`, `proposals/`, `audits/` | `docs/retrieval/`, each under its own name | They are about retrieval. `docs/specs/` beside the `docs/spec/` that is here would be easy to mix up |
| `site/scripts/gen-reference.mjs` | `site/scripts/` | It writes the reference pages from the program itself |

- Pages about the old repository itself stay behind: its template, its gates, its
  release pipeline, and how to build its site.
- The entries for `eval/` in `.gitattributes` and `.gitignore` move too.
- `just eval-ci`, the fast evaluation, becomes part of `just check` and a job in
  `ci-checks.yml`. It needs no model.
- The pages join this repository's site, under `/mif-rs/retrieval/`. The old address,
  `mif-spec.dev/mif-retrieval/`, leads to them before the old repository is archived.

**Error addresses.** Each error has an address with a slug, which
[ADR-017](https://modeled-information-format.github.io/mif-rs/adr/adr-017-rfc9457-error-uri-hosted-on-pages/)
wants to be unique in the workspace, with a page of its own. Retrieval has 48 slugs
and none of the pages. Six slugs clash:

| Slug | Used by |
|---|---|
| `invalid-document` | `-core`, and a page here |
| `no-cache-dir` | `-models`, and a page here, for an error of earlier releases |
| `duplicate-id` | `-ingest` and `-store` |
| `sqlite` | `-store` and `-eval` |
| `no-document` | `-graph` and `-mcp` |
| `invalid-config` | `-cli` and `-eval` |

The change that copies the crates makes each slug unique and writes its page, before
the first publish, because a published address does not change. The tests in
`mif-problem` find a slug only where it is written as `slug: "…"`. Most of retrieval's
are set in another way: in a `match` that returns a tuple, or as an argument of a
function. The same change makes the tests cover every way, and the slugs of existing
pages too, so that no address of an earlier error is used again.

**Publishing.** Eight crates are published on crates.io, the first time by hand
and from then on by each release tag: `mif-retrieval-core`, `-models`, `-ingest`,
`-store`, `-graph`, `-pipeline`, `-mcp`, and `-commands`. crates.io refuses a
`mif-cli` that depends on an unpublished crate, even an optional one.
`mif-retrieval-eval` and `mif-retrieval-cli`, the crate of the binary, stay
unpublished, so no published crate may depend on them.

A tag cannot publish these eight the first time. `publish.yml` signs in with
crates.io Trusted Publishing, which can be set up only for a crate that exists.
So the owner publishes each of the eight once by hand. They need the `mif-*`
crates of the same version on crates.io, and those are published by a tag. The
order that works uses the version that is already released:

1. Merge the change that makes the eight publishable. Leave the workspace at the
   version of the last release, whose `mif-*` crates are on crates.io.
2. From `main`, the owner publishes the eight at that version with
   `cargo publish -p <crate>`: `mif-retrieval-core`, `-models`, `-store`, `-graph`,
   `-ingest`, `-pipeline`, `-mcp`, `-commands`. Each depends only on crates before
   it. crates.io by default takes five new crates at once and then one every ten
   minutes, so the last three have to wait.
3. The owner sets up Trusted Publishing for each: this repository, `publish.yml`,
   environment `release`.
4. Raise the version and push the tag. The tag publishes every crate, as now.

This holds while the eight work with the released `mif-*` crates. `cargo publish`
checks only that they compile. If retrieval needs a change in a `mif-*` crate
first, an ordinary tagged release carries that change, and steps 1 to 4 then start
from the version of that release. Such a release works only while, on `main`:

- each of the eight that is there has `publish = false`, so `publish.yml` leaves it
  out; and
- `mif-cli` does not depend on any of them, not even through the feature.

So it has to come before the change that adds the feature to `mif-cli`, and before
step 1. If either is already merged and step 2 is not done, that change is taken
back first. The `mif-*` crates are never published by hand for this: `publish.yml`
compares each crate on crates.io with the one it packages, and stops if they
differ.

**The old repository.** It is archived after step 4, once everything that uses it has
moved and its site's address leads here. Until then it gets no new features.

**Telemetry.** `deny.toml` takes over retrieval's ban on telemetry crates, for the
whole workspace.

## Consequences

### Positive

1. A change that breaks retrieval fails in the pull request that makes it.
2. Both programs give the same answers, because they run the same code.
3. A panic does not end a server. `mif-mcp` gains from this too. This was tested on
   2026-12-28 with release builds changed to panic on purpose. With `abort`, each
   panic ended the server. With `unwind`, the server went on each time, and the
   client got an error: from a tool, a batch job, `get_job_progress`, the lists of
   tools, resources, and skills, `resources/read`, and `tasks/get`.

   Unwinding alone is not enough. The MCP library drops a request whose handler
   panics, so the client would wait until its own time limit. `mif-mcp` therefore
   catches a panic around every request. A tool call then answers as every other
   call that fails does, with a problem in text and `isError: true`. For a batch job
   the problem also says how many documents the job was done with. Any other request
   gets a protocol error. Neither holds the message of the panic, because that may
   quote a document. The message goes to standard error only.

### Negative

1. **Larger programs, for everyone.** Measured on macOS (Apple silicon) with Rust
   1.101.0, before any retrieval code is added:

   | Program | `abort` | `unwind` | Change |
   |---|---|---|---|
   | `mif-cli` | 13.17 MB | 15.12 MB | +15% |
   | `mif-mcp` | 16.21 MB | 18.76 MB | +16% |

2. **More to check.** The code and the CI time grow for every pull request.
3. **Eight more public crates to maintain.** A published version can be yanked,
   but not removed.
4. **A first publish by hand.** The owner publishes eight crates and sets up
   Trusted Publishing for each before the first tag that publishes them. If that is
   forgotten, the tag publishes some crates and fails on the rest. These first
   versions have no attestation, because `publish.yml` did not publish them.
5. **Shared features.** Cargo joins the features of all crates that it builds
   together. So a build of the whole workspace gives `mif-cli` and `mif-mcp` the
   features that retrieval asks for, **also with the `retrieval` feature off**.
   Among them are extra features of `rusqlite`, `clap`, and `rmcp`. Two can change
   results: `float_roundtrip` for `serde_json`, which reads some decimal numbers
   more exactly, and, on macOS, Apple's math library for the search models, which
   may change a vector slightly. The `Dockerfile` and the tests in CI build
   the whole workspace, while `release.yml` builds one crate at a time with `-p`, so
   the tests would not cover what is released. The change that adds the feature
   therefore also builds and tests with `-p mif-cli` and `-p mif-mcp`, and the tests
   of `mif-cli`'s rankings have to pass unchanged in every build. Those tests skip
   where the search model cannot be loaded, and `ci-checks.yml` loads and requires
   it on Ubuntu only. macOS is the one system that gets Apple's library, so the
   same change also loads and requires the model on `macos-latest`.
6. **`git blame` stops at the copy.** Older history is in the archived repository.
7. **Two builds of `mif-cli` to test.** The released `mif-cli` does not have
   the feature, so CI has to build and test with it on and off.
8. **Some documents are no longer indexed.** Retrieval moves to the validator of
   this workspace, which refuses a date and time without seconds or a time zone
   (`2026-07-02T10:30:00`), a value that is no date (`soon`), and an address that is
   relative or has letters outside ASCII that are not percent-encoded. `index` skips
   such a document and reports it, and loading a release that holds one is refused.
   An index that exists keeps the old content of such a document until the document
   is mended or removed.
   The owner decided on 2026-12-28 that documents follow the specification.
   Retrieval's decision D18, to read a time without a zone as Coordinated Universal
   Time, now holds only for what a person types in an argument or a question, and
   for the dates in a relationship's `metadata`.
9. **Another exit code after a panic.** On Linux and macOS, a panic in `mif-cli`
   ended it by a signal, which a shell shows as 134. It now ends with exit code
   101. A server goes on, as "Positive" says.

### Neutral

1. `mif-cli` keeps its own `search`. Whether the two searches should become one is
   a later question, and retrieval's evaluation can answer it.
2. Retrieval's version goes from 0.1.0 to that of the workspace.
3. How identifiers such as `urn:mif:<uuid>` are read does not change here. That
   needs a decision of its own.

## Decision Outcome

Met when:

- `mif-retrieval` and `mif-cli retrieval` print the same output for the same
  arguments and index;
- with `mif-cli retrieval`, `--data-dir`, `--cache-dir`, and `--format` do what this
  record says, each shown by a test;
- each slug is used for one error only and has a page, and the tests in `mif-problem`
  fail if that is not so, however the slug is set;
- `just check` and CI run the fast evaluation, and it passes;
- the workspace builds and passes its tests with the feature on and off, and so do
  `-p mif-cli` and `-p mif-mcp` by themselves;
- the answers over a test bundle of valid documents equal those of the last binary
  built from the old repository;
- `cargo metadata` shows no library that depends on `mif-retrieval-commands`, and
  none but that one that depends on `mif-retrieval-mcp`;
- it also shows that only `mif-retrieval-cli` depends on `mif-retrieval-eval`;
- a release has the `mif-retrieval` binary for every platform, and its container
  image;
- the formula that `package-homebrew.yml` would write for `mif-retrieval` builds
  from `crates/mif-retrieval-cli`;
- the tests of `mif-cli`'s rankings run, and do not skip, on Ubuntu and on macOS;
- the eight crates exist on crates.io, each with Trusted Publishing, before the
  first tag that publishes them;
- a panic in one request leaves the server running.

## Related Decisions

- [ADR-003: Virtual Cargo Workspace, Not a Root Package](https://modeled-information-format.github.io/mif-rs/adr/adr-003-virtual-cargo-workspace/) — the workspace that the crates join.
- [ADR-004: Library Crates Never Depend on the Binary Crates](https://modeled-information-format.github.io/mif-rs/adr/adr-004-libraries-never-depend-on-binaries/) — amended by this record.
- [ADR-010: Release Profile](https://modeled-information-format.github.io/mif-rs/adr/adr-010-release-profile-panic-abort/) — amended by this record.
- [ADR-014: GHCR Package Visibility](https://modeled-information-format.github.io/mif-rs/adr/adr-014-ghcr-package-visibility-manual-process/) — why the new image is made public by hand.
- [ADR-015: Local Embeddings and a SQLite Brute-Force Vector Store](https://modeled-information-format.github.io/mif-rs/adr/adr-015-local-embeddings-sqlite-vector-store/) — the store that stays beside retrieval's index.
- [ADR-017: RFC 9457 Error-Type URIs](https://modeled-information-format.github.io/mif-rs/adr/adr-017-rfc9457-error-uri-hosted-on-pages/) — the rule for error addresses, which retrieval's errors have to meet.
- [ADR-019: mif-rh Crates Inside the mif-rs Workspace](https://modeled-information-format.github.io/mif-rs/adr/adr-019-mif-rh-crates-in-mif-rs-workspace/) — an earlier merge of this kind, for the same reason.
- [ADR-023: XDG Folders for a User's Files](https://modeled-information-format.github.io/mif-rs/adr/adr-023-xdg-folders-for-user-files/) — amended by this record.
- [ADR-024: mif-mcp Serves the mif-docs Skills and Runs Batch Jobs as Tasks](https://modeled-information-format.github.io/mif-rs/adr/adr-024-mif-mcp-serves-skills-and-tasks/) — the server that stays separate.
- [ADR-026: Retire the mif-rh Crates](https://modeled-information-format.github.io/mif-rs/adr/adr-026-retire-the-mif-rh-crates/) — that engine was removed because nothing used it any more, not because of where it was.

## Links

- [The `mif-retrieval` repository](https://github.com/modeled-information-format/mif-retrieval)
- [Retrieval's decision log](https://github.com/modeled-information-format/mif-retrieval/blob/main/docs/specs/graph-rag/design.md) — D1 and D2
- [Cargo Book: `panic`](https://doc.rust-lang.org/cargo/reference/profiles.html#panic)
- [Cargo Book: feature unification](https://doc.rust-lang.org/cargo/reference/features.html#feature-unification)

## More Information

- **Date**: 2026-12-28

## Audit

### 2026-12-28

**Status:** Partial

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| Release builds unwind, and the server survived each panic that was tested | Cargo.toml | `[profile.release]` | compliant |
| The crates, the command library, and the `mif-cli` feature | - | - | pending |

**Summary:** The panic setting is carried out. The rest is not yet.

**Action Required:** Audit it again when the crates are merged.

### 2026-12-29

**Status:** Partial

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| `mif-cli` offers the same commands behind the feature `retrieval`, off by default, and the three global options apply | crates/mif-cli/src/main.rs, crates/mif-cli/src/retrieval.rs | `AnyCommand` | compliant |
| Only binary crates depend on the command library, and a test keeps it so | crates/mif-retrieval-commands/tests/dependencies.rs | `RULES` | compliant |
| `mif-cli` and `mif-mcp` are tested by themselves, and the model is required on macOS | .github/workflows/ci-checks.yml | `test-alone`, `test` | compliant |
| A tag stops before anything is published, while a crate cannot be published | .github/scripts/check-publishable.sh | release.yml, pipeline.yml, publish.yml | compliant |
| All ten crates are publishable, by ADR-028, and a test holds the list | crates/mif-retrieval-commands/tests/dependencies.rs | `PUBLISHED` | compliant |
| The crates work with the released `mif-*` 0.20.0: all ten are packaged and compiled with it, the tests of the eight libraries that `mif-cli` needs pass, and `mif-retrieval` gives the same answers built with either | - | - | compliant |
| The ten crates are not on crates.io | - | "Publishing", steps 2 to 4 | pending |

**Summary:** The merger of the code is carried out, and so is step 1 of "Publishing". Until
the ten crates are published, no version tag may be pushed: `mif-cli` now depends on one of
them. ADR-028 changed how many are published, and its consequences say what a tag does now if
a step of the first publish is forgotten.

**Action Required:** The owner carries out steps 2 to 4 before the next tag, with the commands
in [RELEASING.md](../runbooks/RELEASING.md).

### 2026-12-29, for the release of 0.21.0

**Status:** Partial

**Findings:**

| Finding | Files | Lines | Assessment |
| --- | --- | --- | --- |
| The ten crates are on crates.io at 0.20.0, each with Trusted Publishing | - | - | compliant |
| 0.21.0 is the first release with the binary `mif-retrieval` for every platform and its container image | - | "Decision Outcome" | pending |

**Summary:** The first publish by hand is done, so a version tag can publish every crate.

**Action Required:** After the tag, check that the release has the binary for every platform,
and make the new container image public. Then archive the `mif-retrieval` repository, as "The
old repository" says.
