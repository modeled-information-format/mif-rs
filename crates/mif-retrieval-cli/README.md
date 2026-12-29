# mif-retrieval-cli

The program `mif-retrieval`: it searches a folder of
[MIF (Modeled Information Format)](https://mif-spec.dev) documents by words and by meaning, and
answers questions from the graph that their relationships form. A person asks on the command line.
An agent asks through the Model Context Protocol (MCP) server that `mif-retrieval serve` starts.

It builds one SQLite index from the documents and never changes them. The search models run on
this computer, and the documents stay on it.

## Install

With Rust 1.95 or later and a C compiler:

```bash
cargo install --locked mif-retrieval-cli
```

This installs the program under the name `mif-retrieval`. Without Rust, take a
[binary from a GitHub Release](https://github.com/modeled-information-format/mif-rs/blob/main/docs/distribution/PACKAGE-MANAGERS.md#from-a-github-release).

## A first index and search

A MIF document is a markdown file that opens with at least an `id` (a UUID), a `type` (`semantic`,
`episodic`, or `procedural`), and the date it was `created`. Make a folder `notes` with these two:

`notes/cats.md`

```markdown
---
id: 3f0b6c1e-8a52-4d7b-9c1f-2e6a4b5d7c80
type: semantic
created: 2026-12-27T00:00:00Z
title: Cats
---

# Cats

A cat is a small furry animal that people keep as a pet.
```

`notes/feeding.md`

```markdown
---
id: 8d2a7f40-51c3-4e9b-a6d8-0b7c9e1f3a25
type: procedural
created: 2026-12-28T00:00:00Z
title: Feeding a cat
relationships:
  - type: relates-to
    target: cats.md
---

# Feeding a cat

Give a grown cat two small meals a day, and fresh water at all times.
```

Index the folder:

```console
$ mif-retrieval index notes --log-level off
2 documents in /home/you/.local/share/mif-retrieval/notes-cdf4644d32f0.db
2 added, 0 updated, 0 unchanged, 0 removed; 4 passages embedded
```

The first run downloads a search model once, from `huggingface.co`. Later runs need no network, and
read only the documents that changed. Now ask:

```console
$ mif-retrieval search notes "How much food does a cat need?"
2 documents as of 2026-12-29T13:06:17.872256Z
  1. Feeding a cat
     feeding.md, Feeding a cat
  2. Cats
     cats.md
```

The best match is first, with its path in the folder.

## Commands

| Command | Does |
| --- | --- |
| `index` | Brings the index of a folder up to date with its documents |
| `search` | Finds the documents that answer a question |
| `impact` | Shows what the other documents say of one document, before you change it |
| `connect` | Shows how two documents are connected |
| `changes` | Lists what was created, changed, replaced, and ended in a period |
| `gaps` | Lists what the documents lack, such as a relationship to no document |
| `serve` | Serves the index to an agent over MCP |
| `entities` | Lists the entities that may be one, and records what you decide |
| `eval` | Measures how good the answers are |

`mif-retrieval <command> --help` lists every argument.

`eval` is for those who work on `mif-retrieval` itself. It needs the folder `eval` of the
[repository](https://github.com/modeled-information-format/mif-rs), which is not in this package.
Run it at the root of a clone, or name the folder with `--eval-dir`.

## More

- [Documentation](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/index.md):
  tutorials, every command and option, and how it works
- [Connect an agent](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/how-to/connect-an-agent.md)
- `mif-cli` offers the same commands, without `eval`, when it is
  [built with the feature `retrieval`](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/how-to/build-mif-cli-with-retrieval.md)

## License

MIT
