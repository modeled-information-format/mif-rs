---
id: a5c3bb6c-ab86-476e-b99b-d0355d59b817
type: semantic
created: '2026-12-29T09:26:37-05:00'
diataxis_type: reference
title: Command line
description: Every command of the mif-retrieval binary, with its arguments and options, as the program's own --help prints them.
---

# Command line

Every command of the `mif-retrieval` binary, as `mif-retrieval 0.22.0` prints it with
`--help`. This page is written by `just docs-reference` from the program
itself; change the help text in `crates/mif-retrieval-commands`, or for
`eval` in `crates/mif-retrieval-cli`, not this page.

A command that reads an index takes the folder of the bundle (`<ROOT>`) or
`--index <FILE>` for an index file, such as one loaded from a release.

A `mif-cli` that was [built with the feature `retrieval`](../how-to/build-mif-cli-with-retrieval.md)
has the same commands, without `eval`, as `mif-cli retrieval <command>`. They also take
its global options `--data-dir`, `--cache-dir`, and `--format`.

| Command | Does |
| --- | --- |
| [`mif-retrieval index`](#mif-retrieval-index) | Bring the index of a bundle up to date with its documents |
| [`mif-retrieval search`](#mif-retrieval-search) | Search the index of a bundle |
| [`mif-retrieval impact`](#mif-retrieval-impact) | What the other documents say of one document: what a change to it touches, conflicts first |
| [`mif-retrieval connect`](#mif-retrieval-connect) | How two documents are connected: by relationships, and by the lines that are about both |
| [`mif-retrieval changes`](#mif-retrieval-changes) | What was created, changed, replaced, and ended in a period |
| [`mif-retrieval gaps`](#mif-retrieval-gaps) | What the documents lack: relationships declared on one side only, targets that are no document, and what documents of a type usually have |
| [`mif-retrieval serve`](#mif-retrieval-serve) | Serve the index of a bundle to an agent, over the Model Context Protocol |
| [`mif-retrieval entities merges`](#mif-retrieval-entities-merges) | List the entities that may be one, and what was decided of them |
| [`mif-retrieval entities accept`](#mif-retrieval-entities-accept) | Accept a proposal: the two entities are one from now on |
| [`mif-retrieval entities unmerge`](#mif-retrieval-entities-unmerge) | Say that the two entities are two: take an accepted merge back, or turn a proposal down, which is then not made again |
| [`mif-retrieval eval generate`](#mif-retrieval-eval-generate) | Generate a corpus's gold set from its typed edges |
| [`mif-retrieval eval review`](#mif-retrieval-eval-review) | Record the owner's verdicts on gold items, and show whether the set is accepted |
| [`mif-retrieval eval run`](#mif-retrieval-eval-run) | Run the retrieval arms over a gold set, report, and check the baseline |
| [`mif-retrieval eval calibrate`](#mif-retrieval-eval-calibrate) | Set how sure entity linking must be, from the links the owner accepted |
| [`mif-retrieval eval adopt`](#mif-retrieval-eval-adopt) | Test for which questions the graph arms are better, over several runs |
| [`mif-retrieval eval acceptance`](#mif-retrieval-eval-acceptance) | Ask served indexes the held-out questions over MCP, and report for the owner |

## `mif-retrieval`

```text
Search MIF documents by words and by meaning, and ask the graph that they form

Usage: mif-retrieval <COMMAND>

Commands:
  index     Bring the index of a bundle up to date with its documents
  search    Search the index of a bundle
  impact    What the other documents say of one document: what a change to it touches, conflicts first
  connect   How two documents are connected: by relationships, and by the lines that are about both
  changes   What was created, changed, replaced, and ended in a period
  gaps      What the documents lack: relationships declared on one side only, targets that are no document, and what documents of a type usually have
  serve     Serve the index of a bundle to an agent, over the Model Context Protocol
  entities  Entities that may be one: list, accept, and take back
  eval      Evaluation: gold sets, arms, and gates
  help      Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
```

## `mif-retrieval index`

```text
Bring the index of a bundle up to date with its documents

Usage: mif-retrieval index [OPTIONS] <ROOT>

Arguments:
  <ROOT>
          The folder of the bundle

Options:
      --index <FILE>
          The index file [default: one per bundle in the configuration file's `index_dir`, or else in $XDG_DATA_HOME/mif-retrieval]

      --config <FILE>
          The configuration file [default: $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one]

      --scopes <FILE>
          The scope rules [default: $XDG_CONFIG_HOME/mif-retrieval/scopes.toml, if there is one]

      --models <FILE>
          The search models [default: the built-in ones]

      --ignore <GLOB>
          Leave out the bundle paths that match, as well as those that the configuration file leaves out. May be repeated

      --pii-check <WHAT>
          What to do about personal data [default: the configuration file's `pii.check`, or else off]

          Possible values:
          - off:    Do not look for it
          - report: List where it is, and index it
          - block:  List where it is, and leave out the documents that hold it

      --json
          Write the report as JSON

      --log-file <FILE>
          Write the log to this file, after what is in it [default: the configuration file's `log.file`, or else standard error]

      --log-level <LEVEL>
          What to log [default: the configuration file's `log.level`, or else info]

          Possible values:
          - off:   Nothing
          - error: Only that the program failed
          - warn:  Also what failed or was left out
          - info:  Also what was done

  -h, --help
          Print help (see a summary with '-h')
```

## `mif-retrieval search`

```text
Search the index of a bundle

Usage: mif-retrieval search [OPTIONS] [ROOT] <QUESTION>

Arguments:
  [ROOT]      The folder of the bundle. It may be left out when `--index` names the index
  <QUESTION>  The question

Options:
      --index <FILE>               The index file [default: the one that `index` writes]
      --config <FILE>              The configuration file [default: $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one]
      --models <FILE>              The search models [default: the built-in ones]
      --scope <SCOPE>              Search as one who may read this scope, such as local/_shared. May be repeated [default: the configuration file's `principal.scopes`, or else local/_local and local/_shared]
      --rerank-candidates <COUNT>  Rerank this many of the best documents: 0, 10 or 20 [default: the configuration file's `rerank_candidates`, or else 0]
      --reranker <NAME>            The reranker, by its name in the search models [default: the configuration file's `reranker`, or else the one those select]
      --routing <FILE>             What each kind of question is searched for with [default: the configuration file's `routing`, or else the built-in one]
      --as-of <DATE>               Search what held at this date or time [default: the first date in the question, or else now]
      --include-expired            Find documents that do not hold at that time too
      --namespace <NAMESPACE>      Search this namespace and those below it. May be repeated
      --entity-type <TYPE>         Search this entity type. May be repeated
      --concept-type <TYPE>        Search this concept type. May be repeated
      --mode <MODE>                How to search: hybrid is by words and by meaning, semantic by meaning alone, and graph by words, by meaning, and by how documents are related. Auto is what was measured to be best for the kind of question [default: auto] [possible values: auto, hybrid, semantic, graph]
      --limit <LIMIT>              The most documents to show, up to 50 [default: 10]
      --json                       Write the result as JSON
  -h, --help                       Print help
```

## `mif-retrieval impact`

```text
What the other documents say of one document: what a change to it touches, conflicts first

Usage: mif-retrieval impact [OPTIONS] [ROOT] <CONCEPT>

Arguments:
  [ROOT]     The folder of the bundle. It may be left out when `--index` names the index
  <CONCEPT>  The document, by identifier, path, or title

Options:
      --index <FILE>                  The index file [default: the one that `index` writes]
      --config <FILE>                 The configuration file [default: $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one]
      --models <FILE>                 The search models [default: the built-in ones]
      --scope <SCOPE>                 Search as one who may read this scope, such as local/_shared. May be repeated [default: the configuration file's `principal.scopes`, or else local/_local and local/_shared]
      --rerank-candidates <COUNT>     Rerank this many of the best documents: 0, 10 or 20 [default: the configuration file's `rerank_candidates`, or else 0]
      --reranker <NAME>               The reranker, by its name in the search models [default: the configuration file's `reranker`, or else the one those select]
      --routing <FILE>                What each kind of question is searched for with [default: the configuration file's `routing`, or else the built-in one]
      --limit <COUNT>                 The most results on a page [default: the tool's]
      --offset <COUNT>                How many results to skip, for the next page [default: 0]
      --json                          Write the tool's answer as JSON
      --include-expired               Lines and relationships of documents that do not hold now too
      --relationships-depth <COUNT>   How many hops of relationships to follow, from 1 to 3 [default: 1]
      --relationships-limit <COUNT>   The most relationships on a page, up to 100 [default: 50]
      --relationships-offset <COUNT>  How many relationships to skip, for their next page [default: 0]
      --as-of <DATE>                  Answer for this date or time [default: now]
  -h, --help                          Print help
```

## `mif-retrieval connect`

```text
How two documents are connected: by relationships, and by the lines that are about both

Usage: mif-retrieval connect [OPTIONS] --to <DOCUMENT> [ROOT] <FROM>

Arguments:
  [ROOT]  The folder of the bundle. It may be left out when `--index` names the index
  <FROM>  The document to start from, by identifier, path, or title

Options:
      --index <FILE>               The index file [default: the one that `index` writes]
      --config <FILE>              The configuration file [default: $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one]
      --models <FILE>              The search models [default: the built-in ones]
      --scope <SCOPE>              Search as one who may read this scope, such as local/_shared. May be repeated [default: the configuration file's `principal.scopes`, or else local/_local and local/_shared]
      --rerank-candidates <COUNT>  Rerank this many of the best documents: 0, 10 or 20 [default: the configuration file's `rerank_candidates`, or else 0]
      --reranker <NAME>            The reranker, by its name in the search models [default: the configuration file's `reranker`, or else the one those select]
      --routing <FILE>             What each kind of question is searched for with [default: the configuration file's `routing`, or else the built-in one]
      --limit <COUNT>              The most results on a page [default: the tool's]
      --offset <COUNT>             How many results to skip, for the next page [default: 0]
      --json                       Write the tool's answer as JSON
      --to <DOCUMENT>              The document to reach, by identifier, path, or title
      --max-hops <COUNT>           The most hops of a path, from 1 to 6 [default: 4]
      --paths <COUNT>              The most paths, up to 5 [default: 3]
      --include-expired            Pass through documents that do not hold now too
      --as-of <DATE>               Answer for this date or time [default: now]
  -h, --help                       Print help
```

## `mif-retrieval changes`

```text
What was created, changed, replaced, and ended in a period

Usage: mif-retrieval changes [OPTIONS] --since <DATE> [ROOT]

Arguments:
  [ROOT]  The folder of the bundle. It may be left out when `--index` names the index

Options:
      --index <FILE>               The index file [default: the one that `index` writes]
      --config <FILE>              The configuration file [default: $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one]
      --models <FILE>              The search models [default: the built-in ones]
      --scope <SCOPE>              Search as one who may read this scope, such as local/_shared. May be repeated [default: the configuration file's `principal.scopes`, or else local/_local and local/_shared]
      --rerank-candidates <COUNT>  Rerank this many of the best documents: 0, 10 or 20 [default: the configuration file's `rerank_candidates`, or else 0]
      --reranker <NAME>            The reranker, by its name in the search models [default: the configuration file's `reranker`, or else the one those select]
      --routing <FILE>             What each kind of question is searched for with [default: the configuration file's `routing`, or else the built-in one]
      --limit <COUNT>              The most results on a page [default: the tool's]
      --offset <COUNT>             How many results to skip, for the next page [default: 0]
      --json                       Write the tool's answer as JSON
      --since <DATE>               The start of the period, a date or time
      --until <DATE>               The end of the period [default: now]
      --kind <KIND>                Only this kind of change. May be repeated [default: all] [possible values: created, modified, superseded, ended]
      --namespace <NAMESPACE>      Only documents in this namespace and those below it. May be repeated
      --entity-type <TYPE>         Only documents of this entity type. May be repeated
      --concept-type <TYPE>        Only documents of this concept type. May be repeated
  -h, --help                       Print help
```

## `mif-retrieval gaps`

```text
What the documents lack: relationships declared on one side only, targets that are no document, and what documents of a type usually have

Usage: mif-retrieval gaps [OPTIONS] [ROOT]

Arguments:
  [ROOT]  The folder of the bundle. It may be left out when `--index` names the index

Options:
      --index <FILE>               The index file [default: the one that `index` writes]
      --config <FILE>              The configuration file [default: $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one]
      --models <FILE>              The search models [default: the built-in ones]
      --scope <SCOPE>              Search as one who may read this scope, such as local/_shared. May be repeated [default: the configuration file's `principal.scopes`, or else local/_local and local/_shared]
      --rerank-candidates <COUNT>  Rerank this many of the best documents: 0, 10 or 20 [default: the configuration file's `rerank_candidates`, or else 0]
      --reranker <NAME>            The reranker, by its name in the search models [default: the configuration file's `reranker`, or else the one those select]
      --routing <FILE>             What each kind of question is searched for with [default: the configuration file's `routing`, or else the built-in one]
      --limit <COUNT>              The most results on a page [default: the tool's]
      --offset <COUNT>             How many results to skip, for the next page [default: 0]
      --json                       Write the tool's answer as JSON
      --kind <KIND>                Only this kind of gap. May be repeated [default: all] [possible values: one-sided, broken-target, missing-usual]
      --entity-type <TYPE>         Only documents of this entity type. May be repeated
      --type <TYPE>                Only this relationship type. May be repeated
      --include-expired            Documents that do not hold now too
      --as-of <DATE>               Answer for this date or time [default: now]
  -h, --help                       Print help
```

## `mif-retrieval serve`

```text
Serve the index of a bundle to an agent, over the Model Context Protocol

Usage: mif-retrieval serve [OPTIONS] --stdio [ROOT]

Arguments:
  [ROOT]
          The folder of the bundle. It may be left out when `--index` names the index

Options:
      --index <FILE>
          The index file [default: the one that `index` writes]

      --config <FILE>
          The configuration file [default: $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one]

      --models <FILE>
          The search models [default: the built-in ones]

      --scope <SCOPE>
          Search as one who may read this scope, such as local/_shared. May be repeated [default: the configuration file's `principal.scopes`, or else local/_local and local/_shared]

      --rerank-candidates <COUNT>
          Rerank this many of the best documents: 0, 10 or 20 [default: the configuration file's `rerank_candidates`, or else 0]

      --reranker <NAME>
          The reranker, by its name in the search models [default: the configuration file's `reranker`, or else the one those select]

      --routing <FILE>
          What each kind of question is searched for with [default: the configuration file's `routing`, or else the built-in one]

      --stdio
          Serve over standard input and output, for a client that starts this program itself

      --update <WHEN>
          When to update the index, in the way that the command `index` last did [default: the configuration file's `update`, or else start]

          Possible values:
          - off:   Never
          - start: Once, when it starts
          - watch: When it starts, and after each change to the files

      --log-file <FILE>
          Write the log to this file, after what is in it [default: the configuration file's `log.file`, or else standard error]

      --log-level <LEVEL>
          What to log [default: the configuration file's `log.level`, or else info]

          Possible values:
          - off:   Nothing
          - error: Only that the program failed
          - warn:  Also what failed or was left out
          - info:  Also what was done

  -h, --help
          Print help (see a summary with '-h')
```

## `mif-retrieval entities`

```text
Entities that may be one: list, accept, and take back

Usage: mif-retrieval entities <COMMAND>

Commands:
  merges   List the entities that may be one, and what was decided of them
  accept   Accept a proposal: the two entities are one from now on
  unmerge  Say that the two entities are two: take an accepted merge back, or turn a proposal down, which is then not made again
  help     Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

## `mif-retrieval entities merges`

```text
List the entities that may be one, and what was decided of them

Usage: mif-retrieval entities merges [OPTIONS] [ROOT]

Arguments:
  [ROOT]  The folder of the bundle. It may be left out when `--index` names the index

Options:
      --index <FILE>   The index file [default: the one that `index` writes]
      --config <FILE>  The configuration file [default: $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one]
      --json           Write the answer as JSON: the merges with their identifiers, both entities of each, and why they may be one
  -h, --help           Print help
```

## `mif-retrieval entities accept`

```text
Accept a proposal: the two entities are one from now on

Usage: mif-retrieval entities accept [OPTIONS] [ROOT] <MERGE_ID>

Arguments:
  [ROOT]      The folder of the bundle. It may be left out when `--index` names the index
  <MERGE_ID>  The merge, as `entities merges` lists it

Options:
      --index <FILE>   The index file [default: the one that `index` writes]
      --config <FILE>  The configuration file [default: $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one]
      --json           Write the answer as JSON: the merges with their identifiers, both entities of each, and why they may be one
  -h, --help           Print help
```

## `mif-retrieval entities unmerge`

```text
Say that the two entities are two: take an accepted merge back, or turn a proposal down, which is then not made again

Usage: mif-retrieval entities unmerge [OPTIONS] [ROOT] <MERGE_ID>

Arguments:
  [ROOT]      The folder of the bundle. It may be left out when `--index` names the index
  <MERGE_ID>  The merge, as `entities merges` lists it

Options:
      --index <FILE>   The index file [default: the one that `index` writes]
      --config <FILE>  The configuration file [default: $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one]
      --json           Write the answer as JSON: the merges with their identifiers, both entities of each, and why they may be one
  -h, --help           Print help
```

## `mif-retrieval eval`

```text
Evaluation: gold sets, arms, and gates.

For those who work on mif-retrieval itself. These commands read the data of the evaluation, which is in the folder `eval` of the repository of mif-rs and not in the installed program: run them at the root of a clone, or name the folder with `--eval-dir`.

Usage: mif-retrieval eval <COMMAND>

Commands:
  generate    Generate a corpus's gold set from its typed edges
  review      Record the owner's verdicts on gold items, and show whether the set is accepted
  run         Run the retrieval arms over a gold set, report, and check the baseline
  calibrate   Set how sure entity linking must be, from the links the owner accepted
  adopt       Test for which questions the graph arms are better, over several runs
  acceptance  Ask served indexes the held-out questions over MCP, and report for the owner
  help        Print this message or the help of the given subcommand(s)

Options:
  -h, --help
          Print help (see a summary with '-h')
```

## `mif-retrieval eval generate`

```text
Generate a corpus's gold set from its typed edges

Usage: mif-retrieval eval generate [OPTIONS] --corpus <CORPUS>

Options:
      --corpus <CORPUS>      The corpus: a folder, or a Git checkout when a commit is pinned [env: MIF_RETRIEVAL_GOLD_CORPUS=]
      --name <NAME>          The corpus's name in the allow-list and the lock; the folder's name by default
      --commit <COMMIT>      The commit to read; the one in the lock by default. It must be the locked one
      --eval-dir <EVAL_DIR>  The folder holding `allow-list.toml`, `gold.lock`, and `gold/` [default: eval]
  -h, --help                 Print help
```

## `mif-retrieval eval review`

```text
Record the owner's verdicts on gold items, and show whether the set is accepted

Usage: mif-retrieval eval review [OPTIONS] --name <NAME>

Options:
      --name <NAME>                  The corpus's name in the lock
      --accept <ID>...               Items that are good as generated, with their entity links
      --reject <ID>...               Items that are not usable; they leave the set
      --fix <ID>...                  Items that are usable once corrected
      --reject-link <ID=MENTION>...  An entity link that is wrong although its item is accepted
      --note <NOTE>                  A note kept with each verdict given now
      --eval-dir <EVAL_DIR>          The folder holding `gold.lock`, `gold/`, and `reviews/` [default: eval]
  -h, --help                         Print help
```

## `mif-retrieval eval run`

```text
Run the retrieval arms over a gold set, report, and check the baseline

Usage: mif-retrieval eval run [OPTIONS] --corpus <CORPUS> --name <NAME>

Options:
      --corpus <CORPUS>
          The corpus: a folder, or a Git checkout when a commit is pinned
          
          [env: MIF_RETRIEVAL_GOLD_CORPUS=]

      --name <NAME>
          The corpus's name in the allow-list and the lock

      --ontologies <FOLDER>
          Index the documents of arms 4 to 7 with the ontologies in this folder. Those of the corpus itself are never read

      --plugin-repo <PLUGIN_REPO>
          A clone of the Obsidian plugin, which must be at the commit in `plugin.lock`

      --vectors <VECTORS>
          Read the vectors from this cache file, and what the models say about the pipeline's passages from the one beside it that ends in `.recorded`, instead of running the models

      --write-vectors <WRITE_VECTORS>
          Write those two cache files

      --reuse-vectors <REUSE_VECTORS>
          Read the vectors of arms 1 to 3 from this cache file if it is current; otherwise say why, compute them, and write it

      --record-baseline <DECISION>
          Record this run as the baseline, citing the owner decision behind it

      --no-baseline
          Report the scores without a baseline to hold them to

      --time <TIME>
          Time this many questions on each arm; needs the model
          
          [default: 0]

      --embedder <EMBEDDER>
          The embedding model, by its name in `models.toml`
          
          [default: all-MiniLM-L6-v2]

      --reranker <RERANKER>
          The reranking model, by its name in `models.toml`
          
          [default: ms-marco-MiniLM-L-6-v2]

      --rerank <CANDIDATES>
          Add an arm that reranks this many documents of the pipeline arm

      --gates <GATES>
          The gates to hold the run to besides its baseline

          Possible values:
          - fast:    Those of `just check`
          - full:    Those of every full run
          - phase-1: Those of a full run and the upgrade to the new index

      --scores <FILE>
          Write what each arm scored on each question here, for `eval adopt`

      --report <REPORT>
          Write the report here, as JSON and, beside it, as Markdown

      --routing <FILE>
          What each kind of question is searched for with [default: the built-in routing]

      --switch <SWITCH>
          Run the pipeline's arms, except `auto`, with this in the ranking. May be repeated

          Possible values:
          - freshness: A document that has decayed ranks lower
          - trust:     A less trusted document ranks lower
          - folding:   A document that was replaced is under the one that replaced it. `auto` has this too

      --eval-dir <EVAL_DIR>
          The folder holding the gold sets and `baselines/`
          
          [default: eval]

  -h, --help
          Print help (see a summary with '-h')
```

## `mif-retrieval eval calibrate`

```text
Set how sure entity linking must be, from the links the owner accepted

Usage: mif-retrieval eval calibrate [OPTIONS] --corpus <CORPUS> --name <NAME>

Options:
      --corpus <CORPUS>      The corpus: a folder, or a Git checkout when a commit is pinned [env: MIF_RETRIEVAL_GOLD_CORPUS=]
      --name <NAME>          The corpus's name in the allow-list and the lock
      --embedder <EMBEDDER>  The embedding model, by its name in `models.toml` [default: all-MiniLM-L6-v2]
      --out <OUT>            The file to write. One beside a `models.toml` goes with it, and the default goes with the built-in models [default: crates/mif-retrieval-models/calibration.json]
      --eval-dir <EVAL_DIR>  The folder holding `allow-list.toml`, `gold.lock`, and `reviews/` [default: eval]
  -h, --help                 Print help
```

## `mif-retrieval eval adopt`

```text
Test for which questions the graph arms are better, over several runs

Usage: mif-retrieval eval adopt [OPTIONS] <FILE>...

Arguments:
  <FILE>...  What `eval run --scores` wrote, for each corpus

Options:
      --pinned <PINNED>      The corpus on which a graph arm must not be worse [default: design-patterns-for-ai]
      --eval-dir <EVAL_DIR>  The folder holding `gold.lock` and `gold/` [default: eval]
  -h, --help                 Print help
```

## `mif-retrieval eval acceptance`

```text
Ask served indexes the held-out questions over MCP, and report for the owner

Usage: mif-retrieval eval acceptance [OPTIONS] --served <NAME=INDEX> --report <FILE>

Options:
      --served <NAME=INDEX>  An index to serve and ask, with the name of its corpus in the lock. May be repeated
      --run <FILE>           What `eval run --report` wrote, to take into the report. May be repeated
      --report <FILE>        Write the report here, as JSON and, beside it, as Markdown
      --eval-dir <EVAL_DIR>  The folder holding `gold.lock` and `gold/` [default: eval]
  -h, --help                 Print help
```
