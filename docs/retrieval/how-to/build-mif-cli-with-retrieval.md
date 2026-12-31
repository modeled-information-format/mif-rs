---
id: 8ba27c9c-1f2e-4956-8f24-9dcd78e83931
type: procedural
created: '2026-12-29T09:26:37-05:00'
diataxis_type: how-to
title: Build mif-cli with retrieval
description: Build mif-cli with its feature retrieval, so that one program has its own commands and those of mif-retrieval.
---

# Build mif-cli with retrieval

This guide builds a `mif-cli` that also has the commands of `mif-retrieval`, as
`mif-cli retrieval <command>`. The released `mif-cli` does not have them. If you
want both programs side by side, you need no special build: install `mif-retrieval`.

You need Rust 1.95 or later, a C compiler, and Git.

## 1. Build and install it

```sh
cargo install --locked --git https://github.com/modeled-information-format/mif-rs \
  mif-cli --features retrieval
```

In a clone of the repository, this is the same:

```sh
cargo install --locked --path crates/mif-cli --features retrieval
```

It replaces a `mif-cli` that `cargo install` installed before.

## 2. Index a bundle and ask it

```sh
mif-cli retrieval index /path/to/bundle
mif-cli retrieval search /path/to/bundle "What changed in the pump house?"
```

The first `index` downloads the embedding model. The index is the one that
`mif-retrieval` uses: each program finds what the other has indexed. It is not the
vector store of `mif-cli ingest` and `mif-cli search`, which are other commands.

## 3. Set the folders and the format, if you need to

The three global options of `mif-cli` apply to these commands too:

| Option | Meaning for `mif-cli retrieval` |
| --- | --- |
| `--data-dir <DIR>` | The folder that holds the indexes, in place of `$XDG_DATA_HOME/mif-retrieval` and of `index_dir` in retrieval's `config.toml`. `--index <FILE>` still names one file |
| `--cache-dir <DIR>` | The folder for downloaded models |
| `--format json` | The same as `--json`: the answer is JSON. Errors are JSON too |
| `--format pretty` | Errors are plain text |

Without `--format`, an error is plain text on a terminal and JSON otherwise, as for the
other commands of `mif-cli`. `mif-retrieval` always writes plain text.

`index` and `serve` also write their log to standard error, so an error in JSON can come
after lines of the log. For the error alone, turn the log off with `--log-level off`, or
write it to a file with `--log-file <FILE>`.

## 4. Serve it to an agent

Give the client this command. [Connect an agent](connect-an-agent.md) has the rest:

```sh
mif-cli retrieval serve /path/to/bundle --stdio
```

## Check that it works

```sh
mif-cli retrieval --help
```

It lists `index`, `search`, `impact`, `connect`, `changes`, `gaps`, `serve`, and
`entities`. If it says `unrecognized subcommand 'retrieval'`, the program was built
without the feature, or another `mif-cli` comes first on your `PATH`. The evaluation
command, `eval`, is in `mif-retrieval` only. The arguments of every command are in the
[reference](../reference/cli.md).
