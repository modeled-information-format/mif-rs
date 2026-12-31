---
id: 9fe5ca75-49ed-458b-b3fe-9024e1ba6438
type: procedural
created: '2026-12-29T09:26:37-05:00'
diataxis_type: tutorial
title: Run the concept
description: Release an invented bundle, load the release into an index, and ask it questions, as a person and as an agent does.
---

# Run the concept

In this lesson you take the notes of an invented seed library from a folder of
Markdown to an index that answers questions, and you see what it shows when the
notes do not have the answer.

## Before you start

You need Rust 1.95 or later, Python 3, Git, and the clones of two repositories
side by side in one folder, with these names:

```text
mif-release/      on the branch main
mif-rs/
```

Open a terminal in the folder that holds both. Everything the lesson makes goes
into a new folder beside them, `concept`.

## 1. Build the two programs

```sh
cargo build --release --manifest-path mif-release/Cargo.toml -p mif-release-cli
cargo build --release --manifest-path mif-rs/Cargo.toml -p mif-retrieval-cli
export PATH="$PWD/mif-release/target/release:$PWD/mif-rs/target/release:$PATH"
mif-retrieval --version
```

The last command prints the program's name and version.

## 2. Make the bundle

```sh
mkdir concept
cd concept
python3 ../mif-rs/fixtures/release/build.py bundle
ls bundle
```

You now see the folders `_shared`, `board`, and `growers`. Open
`bundle/_shared/practices/wet-fermentation.md` in an editor. Above its text it
lists relationships to other notes, each with a type, such as `conflicts-with`.

## 3. Check it and release it

```sh
cd bundle
mif-release check
```

The first line is:

```text
check ok: profile seed-library
```

Below it are the kinds of record and how many there are of each. Now build a
release of them, and verify it:

```sh
mif-release build --version 0.1.0 --out ../release
mif-release verify ../release
cd ..
```

You see each check pass:

```text
  layout: ok
  checksums: ok
  graph: ok
```

## 4. Load the release into an index

Write down where the index goes, who may read what, and where the names of the
relationship types are:

```sh
cat > loader.yaml <<'YAML'
index: index.db
scopes: ../mif-rs/fixtures/scopes.toml
definitions: bundle
YAML
```

Ask what a load would do:

```sh
mif-release load retrieval-index plan --release release --config loader.yaml
```

The first line says that all is new. It counts the 64 records and the index:

```text
plan for release 0.1.0 to index.db (holds none): 65 to create, 0 to update, 0 to retire, 0 unchanged
```

The first time, this also downloads the embedding model, about 90 MB. Now load
it, and then ask whether the index holds what the release does:

```sh
mif-release load retrieval-index apply --release release --config loader.yaml
mif-release load retrieval-index drift --release release --config loader.yaml
```

The last line is:

```text
drift for release 0.1.0 against index.db (holds 0.1.0): in sync
```

## 5. Ask a question

```sh
mif-retrieval search --index index.db --limit 3 \
    "Which growing practice conflicts with Wet Fermentation?"
```

The second result is the answer:

```text
  1. Wet Fermentation
     _shared/practices/wet-fermentation.md
  2. Dry Scrape Cleaning
     _shared/practices/dry-scrape-cleaning.md
```

## 6. Ask one that the notes do not answer

```sh
mif-retrieval search --index index.db --limit 2 \
    "Which growing practice conflicts with Humidity Jar Practice?"
```

No note says that anything conflicts with it. You still see two notes, because a search
always shows the nearest ones and does not say whether they hold an answer. So read
what a note says before you take it as one.

## 7. Ask about a day in the past

```sh
mif-retrieval search --index index.db --limit 2 \
    "As of 2025-02-02, which plot grows Copper Thread Barley?"
```

The first line has the day of the question, not today's, and `Heron Plot` is
among the results:

```text
2 documents as of 2025-02-02T00:00:00Z
```

## 8. Ask as an agent does

An agent asks over the Model Context Protocol: it starts the server, and writes
requests to it. Write one request to a file. It asks how two notes are
connected:

```sh
cat > request.json <<'JSON'
{"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "mif_retrieval_find_path", "arguments": {"from": "urn:mif:b943d61d-31cc-5930-bedf-035f85d515c2", "to": "urn:mif:e88b78de-5202-5c92-a904-c7374eaa74ff"}, "_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientInfo": {"name": "tutorial", "version": "1"}, "io.modelcontextprotocol/clientCapabilities": {}}}}
JSON
mif-retrieval serve --stdio --index index.db --log-level error < request.json | python3 -m json.tool
```

In the answer, find `structuredContent`. It has `"hops": 1`, and under `paths`
the two notes, `Dry Scrape Cleaning` and `Wet Fermentation`, with the
relationship `conflicts-with` from one to the other.

## What you did

You released a bundle, loaded the release into an index, and had the index answer
a question, look back in time, and answer an agent's request. You also saw what it
shows for a question that the notes do not answer.
To start over, delete the folder `concept`.

`just acceptance` does the same and then measures it: it asks every held-out
question of the proving bundle and of the pinned vault, `design-patterns-for-ai`,
and writes a report. What it needs is at the top of
[`eval/acceptance/run.sh`](../../../eval/acceptance/run.sh).

From here:

- [Concept design](../specs/graph-rag/design.md): how search, the graph, and the
  server work, and why.
- The loader's reference, `docs/reference/loaders/retrieval-index.md` in
  `mif-release`: every setting, and what a load does to records that change.
