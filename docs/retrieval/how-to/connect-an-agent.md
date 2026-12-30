---
diataxis_type: how-to
title: Connect an agent
description: Serve an index to an agent over the Model Context Protocol, from a client that starts mif-retrieval itself.
---

# Connect an agent

This guide serves an index to an agent over the Model Context Protocol (MCP).
You need `mif-retrieval` on your `PATH` and a folder of MIF documents; see
[Index a folder and ask it](../tutorials/first-index-and-question.md) for both.

## 1. Build the index

The server reads an index and does not build one. Build it first, and again
whenever the documents change:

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

## 3. Say what the agent may read

The agent reads as one reader. Without `--scope` that reader has the
configuration file's `principal.scopes`, or else `local/_local` and
`local/_shared`. Name the scopes to serve others:

```sh
mif-retrieval serve /path/to/bundle --stdio --scope local/board --scope local/_shared
```

A document outside those scopes is not found, not read, and not passed
through on the way to another.

## 4. Keep the log out of the way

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
| Answers do not have a recent change; `index.built_at` in the answer is before it | The index is older than the documents | Run `mif-retrieval index` again |
