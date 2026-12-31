---
id: 4c4d1d81-7d3b-47f1-80a6-ee63b6222247
type: procedural
created: '2026-12-29T09:26:37-05:00'
diataxis_type: tutorial
title: Index a folder and ask it
description: Build mif-retrieval, index the invented seed library that ships in the repository, and ask it questions as two readers with different rights and at two dates.
---

# Index a folder and ask it

In this lesson you build `mif-retrieval`, index a small folder of Modeled
Information Format (MIF) documents, and ask it questions. You see the same
question give different answers to two readers, and to one reader at two
dates.

The folder is `fixtures/corpus` in the repository: 64 invented notes of a seed
library that does not exist, in three folders, each with its own scope.

## Before you start

You need Rust 1.95 or later and Git. The first run downloads the embedding
model, `sentence-transformers/all-MiniLM-L6-v2`, so it needs a network
connection once.

## 1. Build the program

```sh
git clone https://github.com/modeled-information-format/mif-rs.git
cd mif-rs
cargo install --path crates/mif-retrieval-cli
```

`mif-retrieval --version` now prints the name of the program and its version.

## 2. Index the folder

```sh
mif-retrieval index fixtures/corpus --scopes fixtures/scopes.toml --log-level off
```

The scope rules in `fixtures/scopes.toml` give each top-level folder a scope:
`_shared/` is `local/_shared`, `growers/` is `local/_local`, and `board/` is
`local/board`. The report starts like this:

```text
64 documents in /home/you/.local/share/mif-retrieval/corpus-2a0406a1c628.db
64 added, 0 updated, 0 unchanged, 0 removed; 128 passages embedded

Hidden text removed (1):
  growers/notes/canary-hidden.md: 211 bytes
```

The index is one SQLite file, kept outside the folder, in
`$XDG_DATA_HOME/mif-retrieval` (`~/.local/share/mif-retrieval` unless you set
it). The Markdown is unchanged. Run the command again and it reports
`0 added, 0 updated, 64 unchanged`: only what changed is read again.

The report also lists what the documents get wrong. Here that is on purpose:
relationships that lead to no document, and two pairs of entities that are
alike.

## 3. Ask a question

```sh
mif-retrieval search fixtures/corpus "Which bean keeps best in the cool store?" --limit 3
```

```text
3 documents as of 2026-12-18T13:48:57.895435Z
  1. Bluebell Drying Bean
     _shared/varieties/bluebell-drying-bean.md, Bluebell Drying Bean
  2. Cool Store Practice
     _shared/practices/cool-store-practice.md
  3. Winter Keepers Collection
     _shared/varieties/winter-keepers-collection.md
```

Each result is a document, by its title and its path in the folder. The first line
gives the instant the answer is for: now, since the question has no date. Every answer
ends with a line that says when the index was built and how long ago. The examples here
leave it out.

## 4. Ask as another reader

Ask about a rule of the board:

```sh
mif-retrieval search fixtures/corpus "How many packets may a member borrow?" --limit 3
```

```text
3 documents as of 2026-12-18T13:48:58.057465Z
  1. Winter Keepers Collection
     _shared/varieties/winter-keepers-collection.md, Winter Keepers Collection
  2. Bean Moisture Log
     growers/observations/bean-moisture-log.md, Bean Moisture Log
  3. Glasshouse Collection
     _shared/varieties/glasshouse-collection.md, Glasshouse Collection
```

None of these is a lending rule. Without `--scope` you read `local/_local` and
`local/_shared`, and the rule is in `board/`, which you may not read. The
search does not say that something was withheld. Now ask as a reader who may
read the board's documents:

```sh
mif-retrieval search fixtures/corpus "How many packets may a member borrow?" --limit 3 \
    --scope local/board --scope local/_shared
```

```text
3 documents as of 2026-12-18T13:48:58.221842Z
  1. Lending Limits 2026
     board/policies/lending-limits-2026.md, Lending Limits 2026
  2. Trim Lending Decision
     board/decisions/trim-lending-decision.md
  3. Return Ratio Rule
     board/policies/return-ratio-rule.md, Return Ratio Rule
```

## 5. Ask about another date

The library has had three lending rules, each replacing the one before. Ask
what held in June 2024:

```sh
mif-retrieval search fixtures/corpus "How many packets may a member borrow?" --limit 2 \
    --scope local/board --as-of 2024-06-01
```

```text
1 documents as of 2024-06-01T00:00:00Z
  1. Lending Limits 2024
     board/policies/lending-limits-2024.md, Lending Limits 2024
```

The rule of 2026 did not hold then, so it is not in the answer.

## 6. Follow the relationships

The authors wrote typed relationships into the documents. `connect` shows how
two documents are joined by them. It prints each shortest path; the first is
shown here:

```sh
mif-retrieval connect fixtures/corpus "Cool Store Practice" --to "Bluebell Drying Bean"
```

```text
Joined by relationships in 4 hops, 2 shortest paths in all

Path 1
  Cool Store Practice (_shared/practices/cool-store-practice.md)
    | declares uses
  Clay Hygrometer (_shared/tools/clay-hygrometer.md)
    | is the target of uses
  Humidity Jar Practice (_shared/practices/humidity-jar-practice.md)
    | is the target of relates-to
  Dry Store Collection (_shared/varieties/dry-store-collection.md)
    | is the target of part-of
  Bluebell Drying Bean (_shared/varieties/bluebell-drying-bean.md)
```

`gaps` lists what the documents lack. A relationship to a document you may not
read counts as a gap for you, so ask as a reader of every scope. What remains
are the three relationships that the fixture leaves dangling on purpose:

```sh
mif-retrieval gaps fixtures/corpus --limit 3 \
    --scope local/board --scope local/_shared --scope local/_local
```

```text
3 gaps: 3 broken-target

[broken-target] Broadfork (_shared/tools/broadfork.md)
    declares relates-to to /_shared/tools/missing-mattock.md, which is no document

[broken-target] Spring Board Minutes (board/minutes/spring-board-minutes.md)
    declares seedlib:refers-to to /board/minutes/summer-board-minutes.md, which is no document

[broken-target] Growers Circle (growers/plots/growers-circle.md)
    declares relates-to to urn:mif:00000000-0000-4000-8000-00000000dead, which is no document
```

## What you did

You built one index from a folder of Markdown, and asked it by words and by
meaning, as two readers, at two dates, and along the relationships the authors
wrote. The Markdown was never changed.

## Where to go next

- [Connect an agent](../how-to/connect-an-agent.md) serves the same index to an
  agent.
- [Command line](../reference/cli.md) lists every command and option.
- [Run the concept](run-the-concept.md) goes on to a release and an index
  loaded from it.
- [Architecture](../explanation/architecture.md) says why it is built this way.
