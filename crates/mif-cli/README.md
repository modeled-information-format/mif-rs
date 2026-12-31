# mif-cli

Command-line interface for the [MIF (Modeled Information Format)](https://mif-spec.dev) ecosystem.

## Install

With Rust 1.95 or later and a C compiler:

```bash
cargo install mif-cli
```

Or take a [binary from a GitHub Release](https://github.com/modeled-information-format/mif-rs/blob/main/docs/distribution/PACKAGE-MANAGERS.md#from-a-github-release).

New to MIF? The [quick start](https://github.com/modeled-information-format/mif-rs#quick-start) has a small document to try, and what each command prints for it.

## Commands at a glance

```bash
mif-cli validate document.md
mif-cli validate document.json
mif-cli ontology resolve grazing-plan --ontologies-dir ./ontologies
mif-cli ontology check records/ --ontologies-dir ./ontologies
mif-cli ingest document.md
mif-cli search "a furry pet cat" --limit 5
mif-cli find-similar urn:mif:9f2c4e1a-7b3d-4c8e-a1f0-5d6b7c8e9a0b --limit 5
mif-cli corpus-stats
mif-cli search "a furry pet cat" --extra-db-path ~/shared/vectors.db
mif-cli ingest docs/ notes/extra.md --changed-only
mif-cli search "a furry pet cat" --source-prefix docs/ --show-passage
mif-cli remove urn:mif:9f2c4e1a-7b3d-4c8e-a1f0-5d6b7c8e9a0b
mif-cli prune --root . --dry-run --ignore 'archive/**'
mif-cli --format json search "P23" --entity-type practice
mif-cli search "a furry pet cat" --mode semantic
mif-cli get-passage urn:mif:9f2c4e1a-7b3d-4c8e-a1f0-5d6b7c8e9a0b --heading Scope
mif-cli --format json validate document.json
mif-cli validate story/semantic/scene.md --resolve
mif-cli resolve urn:mif:entity:person:ada --bundle story
```

`mif-cli <command> --help` lists every argument.

## Check and convert documents

These commands need no embedding model and no vector store.

### `validate`

`validate` checks a document, either markdown with frontmatter or a JSON-LD projection, against the canonical schema. It also proves that the markdown <-> JSON-LD round trip is lossless.

| Argument | Meaning |
| --- | --- |
| `--level 1\|2\|3` | The MIF level to require. The default, 1, is what the schema requires. This check covers one file, so it does not check that Level 1's bundle is there |
| `--shape v1-canonical\|pre-projected` | How to read a JSON-LD document. One that fails the round trip as `v1-canonical`, the default, may need `pre-projected`. `ingest`, `roundtrip`, `emit-jsonld`, and `emit-markdown` take it too |
| `--resolve` | Also resolve the document's links to other documents and to entities |
| `--bundle DIR` | With `--resolve`: the root of the bundle to resolve in. It needs no `.mif/config.yaml`. The default is the nearest folder above the document that has one |
| `--ontologies-dir DIR` | With `--resolve`: the folder of ontology definitions to check the links against. The default is the bundle's `.mif/ontologies`, if it is there |

`validate --resolve` also resolves each relationship target of the document: identifiers, and paths to files (MIF specification, sections 5.3, 5.3.1, and 7.4). For `urn:mif:<uuid>`, it looks in the document's bundle, then in each bundle that the bundle's `.mif/config.yaml` declares under `linked_bundles`, in the order declared. The bundle is the nearest folder above the document that has a `.mif/config.yaml`; for a document in no bundle, or in a linked bundle that lies inside another bundle and has no `.mif/config.yaml` of its own, the command says so and resolves nothing, unless `--bundle` names the root. When the folders of a bundle are read, a symbolic link is not followed; a document that is itself named by one is in the bundle of the link. `index.md` and `log.md` are never a concept, in any folder (MIF specification, section 3.3). A folder inside the bundle that has a `.mif/config.yaml` of its own, or that the bundle declares as a linked bundle, is another bundle and keeps its own concepts. After the `valid` line it prints one `warning:` line for each target that names no concept, for each target that more than one linked bundle holds, for each declared bundle that was not read (a URI, a folder that is not there, the bundle itself or a folder that holds it), and for files or folders of the bundle that could not be read, then one line that counts the targets found in the bundle, found in linked bundles, and unresolved. An entity, `urn:mif:entity:<type>:<name>`, is looked for in the document's bundle only: its record in `.mif/entities/` (section 7.4), or a concept that names it in `entity.entity_id` (section 7.6), as the whole identifier or in short beside its `entity_type`. A second line counts those links, if there is one. An entity that is claimed more than once gets a `warning:` line, and its type is not judged. A path with a `/` in front starts at the root of the bundle, and any other at the folder of the document; it has to be written in the same letter case as the file. A third line counts those links, if there is one. If the document names an ontology that is there, one `warning:` line tells of each target whose entity type the ontology does not allow, and of each relationship whose type nothing declares or whose ends it does not allow. These are the rules of the MIF specification, section 10.8.8. An ontology that extends one that is not there is used as far as it is known, and a `warning:` line says so. A document whose frontmatter is not valid YAML is named, because a link to it is reported as unresolved. A target in another reserved form of `urn:mif:` (`agent`, `activity`, `conversation`, `vector`, or `bundle`) is not checked, warned about, or counted. A target that does not resolve leaves the document valid and the exit code 0. A `linked_bundles` that cannot be used is the error `bundle-config-invalid`, exit code 2. Only folders are read, and the bundles a linked bundle declares are not followed.

### `resolve`

`resolve ID` says what one identifier leads to: the record of a concept or an entity, what replaced it, and each place that was looked in. It looks in the bundle `--bundle DIR`, or else in the one that the current folder is in, and for a concept also in the bundles that this one links to. `--format json` prints one JSON object, whose `outcome` is one of these:

| `outcome` | Means | Exit code |
| --- | --- | --- |
| `found` | One record | 0 |
| `ambiguous` | Several records, and nothing says which one is meant | 1 |
| `unresolved` | The form is right, and no record has the identifier | 1 |
| `not-dereferenceable` | MIF gives no rule to look up this form, such as `urn:mif:agent:` | 1 |
| `malformed` | It begins `urn:mif:` and is no identifier | 1 |

The entity type is checked against the ontology that the record names, or `--ontology ID`, from the bundle's `.mif/ontologies` or `--ontologies-dir DIR`. What is wrong is a `finding`, and does not change the outcome or the exit code. With no bundle, the command ends with the error `mif-cli-no-bundle`, exit code 2.

### `roundtrip`, `emit-jsonld`, `emit-markdown`

`roundtrip FILE` proves the round trip alone, without the schema. `emit-jsonld FILE` prints the JSON-LD of a document, and `emit-markdown FILE` the markdown of a JSON-LD file, which is all it takes. `--out` writes either to a file, and **replaces any file there**.

### `ontology resolve`

`ontology resolve ID --ontologies-dir DIR` prints the `extends` chain of an ontology. `DIR` holds the ontology definitions as YAML files, such as those of the [ontology corpus](https://github.com/modeled-information-format/ontologies).

### `ontology check`

`ontology check PATH... --ontologies-dir DIR` checks records against the ontology that each one names in `ontology.id`: its type, namespace, and ontology version, the attributes of its entity, and its relationships with their targets (MIF specification, sections 4.3 and 10.8). If the ontology declares, in `metadata`, which keys a relationship takes, each key and value of the `metadata` in a record is checked too. An empty block takes none; without the block, any key is allowed. `validFrom` and `validUntil` are always allowed. A block that is no mapping is not used, and neither is a key without a `type`. A note says so, on stderr or in `notes` of the JSON report. A directory stands for every `.md` file with frontmatter beneath it, except `index.md` and `log.md`. Hidden directories, `node_modules`, and links to directories are not entered. `DIR` is read as `ontology resolve` reads it, without the folders inside it.

```text
records/quay.md: warning: undeclared-attribute at entity.colour: neither the entity type 'berth' nor one of its traits defines 'colour'
records/quay.md: error: wrong-value at entity.depth: "deep" is not of type "number"
checked 1 record: 1 error, 1 warning
```

| Exit code | Meaning |
| --- | --- |
| 0 | No errors. There can be warnings |
| 1 | An ontology file cannot be read |
| 2 | The check found an error, or there is no record or no ontology. Or a file cannot be used: an ontology that is not valid, a document that is no valid MIF document, or a `.mif/config.yaml` that is not valid |
| 4 | An ontology or a trait extends itself |

To tell the cases of exit code 2 apart, use `--format json`. The report on stdout gives the `code` of each problem, such as `no-records`, and `unchecked` lists what could not be checked. Without a report, an ontology or the command line is not valid, and stderr says which.

[`ontology-check-failed`](https://modeled-information-format.github.io/mif-rs/references/errors/ontology-check-failed/v1) says what each code means. `--strict` turns an undeclared attribute, namespace, or `metadata` key of a relationship into an error. A target that cannot be found is always a warning. So is a statement that is not used, such as another `inverse` for a core relationship type, in an ontology or in the `.mif/config.yaml` of the bundle. What that file states for a relationship type of your own comes before what the ontology states. A record that names no ontology has nothing to compare, and the last line counts it.

The target of a relationship is looked for in the bundle of the record and in the bundles that it links to, by the rules of `validate --resolve`; an entity in the bundle of the record only. The bundle is the nearest folder above the record that has a `.mif/config.yaml`, if there is one. For a record in no bundle, an identifier is looked for in everything that was given and that is in no bundle either. A path with a `/` in front starts at the root of the bundle. Without a bundle, it starts at the folder that holds everything that was given, or else at the nearest one above it where the file is. Any other path starts at the folder of the record. A document that a symbolic link leads to as well is checked at both places, and counts as one record. An entity that is claimed more than once is reported, and a link to it is not judged. The configuration can also declare relationship types, under `relationship_types`.

With `--format json`, the command prints one report instead: `records`, `without_ontology`, `errors`, `warnings`, `notes`, `unchecked` (each with `file` and `message`), and `problems`, each with `code`, `severity`, `place`, and `message`. A problem of a record also has `file`, and `record` if the record has an id. A problem of an ontology has `ontology`. The problems `no-records`, `no-ontologies`, and `repeated-entity` have none of these. The `place` of the last one is the identifier of the entity.

## Store and search documents

Each project folder has a vector store of its own, under `$XDG_DATA_HOME/mif/stores`: the one for the current directory is used unless `--db-path` names another (see [Folders](https://github.com/modeled-information-format/mif-rs#folders)). The first `ingest` or `search` downloads the embedding model once, from `huggingface.co`; after that, no command needs the network.

### `ingest`

`ingest` lints, validates, proves a lossless round trip, computes an embedding, and stores it.

It embeds each document as passages: a summary passage (title, entity name, description, and the entity definition or first statement), then one or more passages per body section. Its result line reports the count as `passages=`. Given several files or a directory (every `.md` file with frontmatter beneath it, skipping hidden directories), it loads the model once, attempts every document (unless the store cannot be used, the model cannot be loaded, or the output cannot be written, which ends the run), prints one result line per document, reports each failure on stderr as one plain text line (`FILE: error: ...`, whatever `--format` says), and exits non-zero if any failed; `--changed-only` skips a document the store already holds with the same content and the same recorded path (see `--source-prefix` for what it is relative to; from another folder, or with the store named by another path, it may differ, and the document is embedded again). A second document with the `id` of one stored earlier in the same run is a failure. With `--ontologies-dir DIR`, `ingest` also checks each document as [`ontology check`](#ontology-check) does: one with an error is a failure and is not stored, and a warning is a line on stderr. `--strict` works as it does there. A store that is not there is created by `ingest` alone: a command that reads or removes creates none.

### `search`

`search` ranks the ingested documents by how well they match a text. `--limit` defaults to 10.

There are two ways to rank. `--mode hybrid`, the default, fuses the semantic ranking with a lexical one over passage text, so an identifier (`P23`) or an exact term is found by the passage that holds it; the score printed is then a reciprocal rank fusion value (at most `2/61`, shown to six decimal places), not a cosine similarity. `--mode semantic` ranks by cosine similarity alone and gives the order and scores of releases before 0.13.0. A document ingested before 0.13.0 has no stored text and is ranked by its vectors in either mode until it is ingested again; `corpus-stats` counts these as `documents_without_text=`. `--entity-type`, `--exclude-entity-type`, `--concept-type`, and `--exclude-concept-type` limit results by the document's `entity.entity_type` and `conceptType`; each takes one exact value and can be repeated.

`search` ranks each document by its best-matching passage. `--id-prefix`, `--source-prefix` (the path recorded at ingest, relative to the directory that holds the store's own directory: for `vault/.mif/vectors.db`, `vault`; for a store named `vectors.db` or `./vectors.db`, the current directory; for the default store, to the current directory at ingest), and `--namespace-prefix` limit which documents are ranked, and `--show-passage` appends the heading of the best-matching passage to each line as `[Heading]`; without it the output is `score  id`, as before.

With `--format json` given explicitly, `search` prints `{"matches": [...]}` instead of text lines. Each match has `id`, `score`, `cosine`, `bm25` (null when no passage holds a query term), `path`, `title`, `entity_type`, `concept_type`, `heading`, `text` (the matching passage's own text), and `span` (`start_char`, `end_char`, `start_line`, `end_line` in the document body: characters from 0 with the end exclusive, lines from 1), plus `root` for a multi-root search. Without the flag the output stays `score  id`, whatever the error format defaults to.

### `get-passage`

`get-passage ID --heading HEADING` prints that section of an ingested document as it was written, so a caller can read one section instead of the whole file. A heading that occurs more than once prints each occurrence. Without `--heading` it prints the document's summary and then any text before the first heading, which is what a match with a null `heading` points at; in JSON the summary is the entry with a null `span`. It accepts `--extra-db-path` and takes the document from the first root that holds it, and prints JSON (`id`, `sections` each with `heading`, `text`, `span`) under `--format json`.

### `find-similar`

`find-similar ID` ranks the ingested documents by similarity to one of them. `--limit` defaults to 10. `find-similar` compares document vectors (the summary passage).

### `corpus-stats`

`corpus-stats` reports the count and the embedding dimensionality over the vector store. `corpus-stats` for one root also reports `passages=` and `documents_without_passages=`, the documents not ingested since passages existed.

### `remove` and `prune`

`remove` deletes one document's vectors by id.

`prune --root DIR` removes every stored document whose `id` no file under `DIR` has, counting `.md` and JSON-LD files, and any other file the document was stored from; `--dry-run` lists them. It stops, and removes nothing, if no stored document is found under `DIR`, or at a file that may be a stored document but gives no `id`: one that cannot be read, one with a mistake in its frontmatter, a `.jsonld` file that is no JSON, or one that a document was stored from and that names no `id` now. The error names the file. A folder that cannot be read stops it too. In a few cases the file of a document is not recognized, and the document is removed: the page of the error [`mif-cli-unclear-document`](https://modeled-information-format.github.io/mif-rs/references/errors/mif-cli-unclear-document/v1) lists them. Correct the file, or leave it out with `--ignore` if it is no document: `prune` removes what is stored for a document that is left out. `ingest` reports a page that opens with a `---` rule as a failed document, since it may be one with a mistake, and `prune` passes it over if it gives no `id`.

### Leave files out: `--ignore`

`ingest` and `prune` take a repeatable `--ignore GLOB`. A pattern with no `/` matches a file or directory name at any depth (`drafts`, `*.draft.md`); one with a `/` matches the path relative to the directory being walked (`notes/archive/**`). `*` and `?` stay within one path component and `**` crosses them; there is no negation. `prune` does not look in hidden directories, which `ingest` never ingests from, so a copy of a deleted document left in one (a trash folder, say) no longer keeps it in the store. The same holds for a file `ingest` was given by name from a hidden or ignored directory, from `node_modules`, or from a linked directory: `ingest` stores it, and the next `prune` removes it.

### Search several stores: `--extra-db-path`

`search`, `find-similar`, `corpus-stats`, and `get-passage` accept a repeatable `--extra-db-path` alongside `--db-path`, for example to layer a project's store with a shared central one:

- `search` and `find-similar` merge matches from every store into one ranked list: `find-similar`, and `search --mode semantic`, by cosine similarity. In the default hybrid mode cosine similarities are ranked together and each document keeps the lexical rank it has in its own store.
- `corpus-stats` reports a summed `total_count`, followed by one line per store with its own count and dim.
- `get-passage` takes the document from the first store that holds it.

## Search with `mif-retrieval`: the feature `retrieval`

Built with the Cargo feature `retrieval`, `mif-cli` also has the commands of [`mif-retrieval`](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/index.md), as `mif-cli retrieval <command>`. The feature is off by default, and no release has it: [how to build it](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/how-to/build-mif-cli-with-retrieval.md). These commands use an index of their own, which `mif-retrieval` finds too, and not the vector stores above.

For them, `--data-dir` names the folder of the indexes, `--cache-dir` that of the models, and `--format json` means the same as `--json`.

## Errors

The global `--format pretty|json` flag selects how errors render (defaults to `pretty` on a terminal, `json` otherwise): `pretty` prints plain `Error: ...` text; `json` renders a compact RFC 9457 `application/problem+json` envelope on stderr.

Three kinds of message are plain text whatever `--format` says: a mistake in the arguments themselves, the `FILE: error: ...` line that `ingest` prints for each failed document, and `warning:` lines.

Each problem has a page in the [error reference](https://mif-spec.dev/mif-rs/references/errors/), with its cause and what to do.

## License

MIT
