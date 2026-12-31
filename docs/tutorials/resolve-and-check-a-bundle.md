---
id: 8c65e7e6-68b2-4881-b642-0b4732534aba
type: procedural
created: '2026-12-30T00:00:00Z'
diataxis_type: tutorial
title: Resolve identifiers and check records
description: Follow the identifiers in a small invented bundle to their records, then check its documents against their ontology and see each mistake named.
---

# Resolve identifiers and check records

In this lesson you use `mif-cli` on a small bundle of Modeled Information
Format (MIF) documents. First you ask what a `urn:mif:` identifier leads to.
Then you check documents against the ontology that they name, and see each
mistake in two drafts.

The bundle is `fixtures/resolution-demo` in the repository. Its harbor, ships,
and people are invented:

| Path | Holds |
| --- | --- |
| `harbor/vessels/`, `harbor/people/` | A ferry and a pilot, without mistakes |
| `harbor/drafts/` | Two documents with mistakes, made on purpose |
| `harbor/.mif/entities/` | The record of the pilot Ada Reyes |
| `harbor/.mif/ontologies/` | The ontology `harbor`, which extends `coast` |
| `pier/` | A second bundle, which `harbor/.mif/config.yaml` links to |

## Before you start

You need Git, for the example bundle, and `mif-cli` 0.22.0 or later. Here you
build it from the source, which needs Rust 1.95 or later. If you have
[installed it](https://github.com/modeled-information-format/mif-rs/blob/main/docs/distribution/PACKAGE-MANAGERS.md#install-the-binaries),
leave out the lines with `cargo` and `export`.

```sh
git clone https://github.com/modeled-information-format/mif-rs.git
cd mif-rs
cargo build -p mif-cli
export PATH="$PWD/target/debug:$PATH"
cd fixtures/resolution-demo
```

Paths in the output below are shortened to start at `/home/you/`.

## 1. Follow an identifier to a document

The ferry Sea Heron moors at a place that it names only by identifier. Ask
what that is:

```sh
mif-cli resolve urn:mif:00000000-0000-4000-8000-000000000001 --bundle harbor
```

```text
urn:mif:00000000-0000-4000-8000-000000000001: found
concept: /home/you/mif-rs/fixtures/resolution-demo/pier/north-quay.md
  id: urn:mif:00000000-0000-4000-8000-000000000001
  name: North Quay
  entity type: berth
  ontology: harbor
looked in: own bundle: holds none
looked in: pier: holds 1 record
```

The last two lines show the way: the harbor does not have it, and the linked
bundle does.

## 2. Follow an identifier to a person

An entity has an identifier with a type and a name:

```sh
mif-cli resolve urn:mif:entity:harbor-pilot:ada-reyes --bundle harbor
```

```text
urn:mif:entity:harbor-pilot:ada-reyes: found
entity: /home/you/mif-rs/fixtures/resolution-demo/harbor/.mif/entities/harbor-pilot/ada-reyes.yaml
  id: urn:mif:entity:harbor-pilot:ada-reyes
  name: Ada Reyes
  entity type: HarborPilot
looked in: own bundle: holds 1 record
looked in: pier: not asked: a linked bundle is asked for concepts only
```

A document can define an entity too. `harbor/people/bo-lind.md` has the
`entity_type` `senior-pilot` and the short `entity_id` `bo-lind`:

```sh
mif-cli resolve urn:mif:entity:senior-pilot:bo-lind --bundle harbor
```

The second line of the answer now starts with `concept-of-entity:` and names
that document.

## 3. Ask for something that is not there

```sh
mif-cli resolve urn:mif:entity:harbor-pilot:nobody --bundle harbor
```

```text
urn:mif:entity:harbor-pilot:nobody: unresolved
looked in: own bundle: holds none
looked in: pier: not asked: a linked bundle is asked for concepts only
```

The exit code is 1, so a script can tell. Try `urn:mif:my-note` as well: the
answer is `malformed`, because that is no identifier at all.

## 4. Check all links of a document

```sh
mif-cli validate harbor/drafts/grey-gull.md --resolve
```

```text
harbor/drafts/grey-gull.md: valid
harbor/drafts/grey-gull.md: warning: guided-by -> urn:mif:00000000-0000-4000-8000-000000000001: 'guided-by' cannot lead to the entity type 'berth'
harbor/drafts/grey-gull.md: warning: unresolved link -> urn:mif:entity:harbor-pilot:nobody names no entity in this bundle
harbor/drafts/grey-gull.md: links to a concept by identifier: 0 in this bundle (/home/you/mif-rs/fixtures/resolution-demo/harbor), 2 in linked bundles, 0 unresolved
harbor/drafts/grey-gull.md: links to an entity by identifier: 0 in this bundle, 1 unresolved
```

One link leads to a berth where a pilot belongs, and one leads nowhere. Both
are warnings: the document is still valid MIF, and the exit code is 0.

## 5. Check good records against their ontology

`ontology check` looks at the whole record, not only at its links:

```sh
mif-cli ontology check harbor/vessels harbor/people --ontologies-dir harbor/.mif/ontologies
```

```text
checked 2 records: 0 errors, 0 warnings
```

Open `harbor/.mif/ontologies/harbor.ontology.yaml` to see what was compared.
Sea Heron is guided by Bo Lind, a `senior-pilot`. The ontology asks for a
`harbor-pilot`, and a senior pilot is a subtype of that, so the link is allowed.

## 6. Check the drafts

```sh
mif-cli ontology check harbor/drafts --ontologies-dir harbor/.mif/ontologies
```

```text
harbor/drafts/cy-moss.md: error: forbidden-source at relationships[0]: 'moors-at' cannot start from the entity type 'harbor-pilot'
harbor/drafts/grey-gull.md: error: missing-attribute at citations: a trait of the entity type 'ferry' requires the MIF field 'citations'
harbor/drafts/grey-gull.md: warning: undeclared-attribute at entity.colour: neither the entity type 'ferry' nor one of its traits defines 'colour'
harbor/drafts/grey-gull.md: error: wrong-value at entity.length: "long" is not of type "number"
harbor/drafts/grey-gull.md: error: wrong-value at relationships[0].metadata.season: "spring" is not one of "summer" or "winter"
harbor/drafts/grey-gull.md: error: forbidden-target at relationships[1]: 'guided-by' cannot lead to the entity type 'berth' of urn:mif:00000000-0000-4000-8000-000000000001
harbor/drafts/grey-gull.md: warning: missing-target at relationships[2]: the target 'urn:mif:entity:harbor-pilot:nobody' cannot be found
checked 2 records: 5 errors, 2 warnings
```

Each line has the file, a code, and the place in the document. The line
`Error: the check against the ontology found 5 errors` follows on standard
error, and the exit code is 2. If you send standard error to a file or another
program, that line is a problem description in JSON instead.

Look at the first line. The `harbor` ontology does not say where `moors-at` may
start. That rule, `from: [vessel]`, comes from the `coast` ontology, which
`harbor` extends.

Add `--strict` to the command, and the undeclared attribute `colour` becomes an
error too.

## 7. Run every step at once

```sh
./demo.sh "$(command -v mif-cli)"
```

The script runs the commands of this lesson and a few more, and compares each
result with what is expected. It ends with:

```text
13 steps, 0 differences
```

Give it the path of an older `mif-cli` as a second argument, after the path of
the new one, to see what that program does with the same commands.

## What you did

You followed identifiers to a document in another bundle, to the record of a
person, and to a document that defines a person. You then checked records
against an ontology with an inherited rule, a subtype, and a trait. No file was
changed.

## Where to go next

- [The commands of mif-cli](https://github.com/modeled-information-format/mif-rs/blob/main/crates/mif-cli/README.md)
  lists every argument and exit code.
- [Records do not fit their ontology](https://modeled-information-format.github.io/mif-rs/references/errors/ontology-check-failed/v1/)
  says what each code means.
- [ADR-030](https://modeled-information-format.github.io/mif-rs/adr/adr-030-resolve-identifiers-in-one-crate/)
  says why one library resolves every identifier.
