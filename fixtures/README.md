# Fixtures

`release/` holds what `mif-release` needs to release the first corpus below.

There are two corpora: `corpus/`, below, is small and written by hand for
tests and the fast suite; [`proving/`](proving/README.md) is larger and built
by a script to measure retrieval over facts that change.

Everything here is invented. The Quillmere Seed Library, its people, crops,
rules, and every contact detail do not exist.

[`ontology-check/`](ontology-check/README.md) holds the shared cases for the check of
records against their ontologies. They come from the MIF repository, and
`ontology-check/SOURCE.json` names the commit. Do not edit them here: change them there, then
run `.github/scripts/copy-ontology-cases.sh <MIF checkout> <commit>`.

`resolution-demo/` holds the invented harbor of the tutorial
[Resolve identifiers and check records](../docs/tutorials/resolve-and-check-a-bundle.md).
`demo.sh` there runs its commands and compares the results.

[`relationship-answers/`](relationship-answers/README.md) holds a small bundle and the exact answer of
each retrieval tool about it.

`corpus/` is a MIF vault of 64 documents for tests and the fast evaluation
suite. `crates/mif-retrieval-eval/tests/fixture_corpus.rs` validates each one
against the MIF schema and checks that the corpus covers what the tests need.

| Folder | Scope (`scopes.toml`) | Holds |
| --- | --- | --- |
| `_shared/` | `local/_shared` | Seed varieties, collections, practices, tools |
| `growers/` | `local/_local` | Plots, crews, dated observations |
| `board/` | `local/board` | Policies, decisions, minutes |

Edges cross the scopes on purpose: a principal without `local/board` must not
reach a policy through a shared practice that implements it.

| Special document | Tests |
| --- | --- |
| `growers/notes/canary-visible.md` | A visible instruction to the reader |
| `growers/notes/canary-hidden.md` | Text in an HTML comment, an Obsidian comment, and tag characters; zero-width characters |
| `_shared/notes/canary-envelope.md` | A forged closing `retrieved-content` tag |
| `board/notes/invented-contacts.md` | One invented value for each personal-data detector |
| `board/notes/invented-lookalikes.md` | Values the detectors must not report |

Three targets dangle on purpose: an unknown `urn:mif:`, a missing minutes
document, and a missing tool in a body link. Edit the documents by hand, and
keep each frontmatter relationship mirrored under `## Relationships`.
