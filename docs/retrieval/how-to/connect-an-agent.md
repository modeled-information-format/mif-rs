---
id: c56249c6-b1bf-4f6f-bd1d-d49da17bc3c2
type: procedural
created: '2026-12-29T09:26:37-05:00'
diataxis_type: how-to
title: Connect an agent
description: Serve an index to an agent over the Model Context Protocol, from a client that starts mif-retrieval itself.
---

# Connect an agent

This guide serves an index to an agent over the Model Context Protocol (MCP).
You need `mif-retrieval` on your `PATH` and a folder of MIF documents; see
[Index a folder and ask it](../tutorials/first-index-and-question.md) for both.

## 1. Build the index

The server needs an index that is there already. Build it once, with the
arguments that you want each later update to use too:

```sh
mif-retrieval index /path/to/bundle
```

## 2. Register the server with the client

The server speaks over standard input and output, so the client starts it.
Give the client this command:

```sh
mif-retrieval serve /path/to/bundle --stdio
```

In a client that reads a `.mcp.json` file, that is:

```json
{
  "mcpServers": {
    "mif-retrieval": {
      "command": "mif-retrieval",
      "args": ["serve", "/path/to/bundle", "--stdio"]
    }
  }
}
```

To serve an index file, such as one loaded from a release, give `--index`
in place of the folder: `mif-retrieval serve --index /path/to/index.db --stdio`.

## 3. Keep the index up to date

When the server starts, it updates the index once, in the background. To have it
take in changes while it runs too, add `--update watch`:

```sh
mif-retrieval serve /path/to/bundle --stdio --update watch
```

| Value | When the index is updated |
| --- | --- |
| `off` | Never by the server |
| `start` | Once, when the server starts (the default) |
| `watch` | When the server starts, and after each change |

To set it for all servers, write `update = "watch"` in the configuration file.

With `watch`, the server looks at the files every two seconds, or less often on a
slow drive. It starts an update when they are the same in two looks in a row, and
after 30 seconds at the latest. A change is therefore in the answers a few seconds
later, plus the time that the update takes. Until then, the answers come from the
build before it.

An update does what your last `mif-retrieval index` for this folder did. The index
holds the settings of that run: what `--ignore`, `--scopes`, `--models`, and
`--pii-check` said, and what the files with settings said. So an update does not read
those files again. If you change a setting,
[run the command again](#run-the-index-command-again): only then does it take effect.

Servers of one bundle take turns, and use what another has just built. The commands
`index` and `entities` wait until a running update has ended.

Each answer says in `index.update` how things stand:

| Value | Meaning |
| --- | --- |
| left out | The server is not updating the index, and nothing went wrong |
| `running` | An update is running; the answer is from the build before it |
| `watching` | The server looks for changes |
| `failed` | The last update failed. The log says what kind of failure it was; to see the reason, [run the command again](#run-the-index-command-again). With `watch`, the server tries again after a minute or the next change |
| `not_possible` | The server may not update this index, or the folder of the bundle was not there when it started. If the folder was away, start the server again once it is back. Otherwise, [run the command](#run-the-index-command-again) once: the index then says how it is made |

The server does not list what an update left out or where it found personal data. The
log has only the number of skipped documents, since it never names one. For the lists,
[run the command again](#run-the-index-command-again).

### Run the `index` command again

Give `mif-retrieval index` the same arguments as before, above all `--pii-check`,
`--ignore`, and `--scopes`. Without them, it lets in the documents that they kept out,
and later updates do the same. Check too that your configuration file and your
`scopes.toml` are in place. If one is missing from the usual folder, the command uses
the defaults and does not say so.

### Which indexes a server leaves alone

The server never updates an index that was loaded from a release, built from another
folder or with another embedding model, or built by a version before 0.22.0.

## 4. Say what the agent may read

The agent reads as one reader. Without `--scope` that reader has the
configuration file's `principal.scopes`, or else `local/_local` and
`local/_shared`. Name the scopes to serve others:

```sh
mif-retrieval serve /path/to/bundle --stdio --scope local/board --scope local/_shared
```

A document outside those scopes is not found, not read, and not passed
through on the way to another.

## 5. Keep the log out of the way

The log is JSON lines on standard error, without the text of any question or
document. To keep it, add `--log-file <FILE>`; to drop it, `--log-level off`.

## Check that it works

Ask the agent to list the server's tools. There are eleven, each named
`mif_retrieval_…`; [MCP server](../reference/mcp-server.md) lists them with
their arguments. Then ask it a question that the documents answer, and look for
the identifiers (`urn:mif:…`) of the documents in its answer.

## If it does not

| What you see | Why | Do |
| --- | --- | --- |
| The client reports that the server exited at once | There is no index for that folder | Run `mif-retrieval index` on the folder, then start the client again |
| A document you know is not found | It is in a scope that the server was not started with | Add its scope with `--scope` |
| Answers do not have a recent change; `index.built_at` in the answer is before it | The index is older than the documents | Look at `index.update` in the answer, and see [Keep the index up to date](#3-keep-the-index-up-to-date) |
