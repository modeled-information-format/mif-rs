# Concept acceptance

> Run from fresh clones on 2026-12-18, for task 4.4.3. `mif-retrieval` and
> `mif-release` were cloned from GitHub into an empty folder (`mif-release` at
> `f590de9`), `design-patterns-for-ai` and the Obsidian plugin from the
> clones on this machine, and both programs were built there from nothing.
> The search models came from this machine's cache; they were not downloaded
> again. Other builds ran on the machine at the same time, which the build
> time of the index shows: 108 s per 1,000 documents, where the earlier runs
> of the day had 89 and 95.

2026-12-18, commit `3b78fcf0e9e3cde1380979601fe9ae13d8ab1c31`, macos aarch64.

**Every gate passed.** Accepting the concept is the owner's decision.


## `fixture`, served over MCP

56 held-out questions to an index loaded from release 0.1.0, in 248 tool calls.

| Result | Measured |
| --- | --- |
| passed | documents shown to one who may not read them: 0 (0) |
| passed | evidence in the answer: 0.955 of 43 (at least 0.8) |
| passed | documents that a question names, in the facts of its answer: 1.000 of 56 (at least 0.8) |
| passed | gold relationships of those documents, shown in the facts: 1.000 of 41 (at least 1) |
| passed | questions without an answer whose facts show what is not declared: 0.923 of 13 (reported; the server gives no verdict) |
| passed | relationships shown by the graph tools: 1.000 of 41 (at least 0.8) |
| passed | quoted lines found to be stated: 1.000 of 18 (at least 1) |
| passed | invented figures found not to be: 1.000 of 18 (at least 1) |
| passed | slowest 5% of searches: 26 ms (at most 800 ms) |

## `design-patterns-for-ai`, served over MCP

147 held-out questions to an index built from its folder, in 938 tool calls.

| Result | Measured |
| --- | --- |
| passed | documents shown to one who may not read them: 0 (0) |
| passed | evidence in the answer: 0.941 of 106 (at least 0.8) |
| passed | documents that a question names, in the facts of its answer: 1.000 of 147 (at least 0.8) |
| passed | gold relationships of those documents, shown in the facts: 1.000 of 106 (at least 1) |
| passed | questions without an answer whose facts show what is not declared: 0.829 of 41 (reported; the server gives no verdict) |
| passed | relationships shown by the graph tools: 1.000 of 106 (at least 0.8) |
| passed | quoted lines found to be stated: 1.000 of 103 (at least 1) |
| passed | invented figures found not to be: 1.000 of 103 (at least 1) |
| passed | slowest 5% of searches: 74 ms (at most 800 ms) |

## `proving`, all questions in the harness

| Result | Measured |
| --- | --- |
| passed | auto, single-hop: no metric is worse than the baseline |
| passed | auto, multi-hop: no metric is worse than the baseline |
| passed | auto, aggregate: no metric is worse than the baseline |
| passed | auto, temporal: no metric is worse than the baseline |
| passed | auto, abstain: no metric is worse than the baseline |
| passed | bm25, single-hop: no metric is worse than the baseline |
| passed | bm25, multi-hop: no metric is worse than the baseline |
| passed | bm25, aggregate: no metric is worse than the baseline |
| passed | bm25, temporal: no metric is worse than the baseline |
| passed | bm25, abstain: no metric is worse than the baseline |
| passed | dense, single-hop: no metric is worse than the baseline |
| passed | dense, multi-hop: no metric is worse than the baseline |
| passed | dense, aggregate: no metric is worse than the baseline |
| passed | dense, temporal: no metric is worse than the baseline |
| passed | dense, abstain: no metric is worse than the baseline |
| passed | graph, single-hop: no metric is worse than the baseline |
| passed | graph, multi-hop: no metric is worse than the baseline |
| passed | graph, aggregate: no metric is worse than the baseline |
| passed | graph, temporal: no metric is worse than the baseline |
| passed | graph, abstain: no metric is worse than the baseline |
| passed | graph-only, single-hop: no metric is worse than the baseline |
| passed | graph-only, multi-hop: no metric is worse than the baseline |
| passed | graph-only, aggregate: no metric is worse than the baseline |
| passed | graph-only, temporal: no metric is worse than the baseline |
| passed | graph-only, abstain: no metric is worse than the baseline |
| passed | hybrid, single-hop: no metric is worse than the baseline |
| passed | hybrid, multi-hop: no metric is worse than the baseline |
| passed | hybrid, aggregate: no metric is worse than the baseline |
| passed | hybrid, temporal: no metric is worse than the baseline |
| passed | hybrid, abstain: no metric is worse than the baseline |
| passed | neighbors, single-hop: no metric is worse than the baseline |
| passed | neighbors, multi-hop: no metric is worse than the baseline |
| passed | neighbors, aggregate: no metric is worse than the baseline |
| passed | neighbors, temporal: no metric is worse than the baseline |
| passed | neighbors, abstain: no metric is worse than the baseline |
| passed | pipeline, single-hop: no metric is worse than the baseline |
| passed | pipeline, multi-hop: no metric is worse than the baseline |
| passed | pipeline, aggregate: no metric is worse than the baseline |
| passed | pipeline, temporal: no metric is worse than the baseline |
| passed | pipeline, abstain: no metric is worse than the baseline |
| passed | forbidden documents returned or reached in 0 of 11704 checks (0) |
| passed | graph: path correctness 1.000 over 160 questions (at least 0.8) |
| passed | evidence recall 0.989 over 1031 questions (at least 0.8) |
| passed | abstention 1.000 over 300 questions without an answer (at least 0.8), 0.000 over 1031 with one (at most 0.02) |
| passed | warm p95 29 ms (at most 800 ms) |
| passed | warm p95 1.36 times that of pipeline (at most 1.5) |
| passed | index built in 6 s per 1,000 documents (at most 120 s) |

## `design-patterns-for-ai`, all questions in the harness

| Result | Measured |
| --- | --- |
| passed | auto, single-hop: no metric is worse than the baseline |
| passed | auto, multi-hop: no metric is worse than the baseline |
| passed | auto, aggregate: no metric is worse than the baseline |
| passed | auto, abstain: no metric is worse than the baseline |
| passed | bm25, single-hop: no metric is worse than the baseline |
| passed | bm25, multi-hop: no metric is worse than the baseline |
| passed | bm25, aggregate: no metric is worse than the baseline |
| passed | bm25, abstain: no metric is worse than the baseline |
| passed | dense, single-hop: no metric is worse than the baseline |
| passed | dense, multi-hop: no metric is worse than the baseline |
| passed | dense, aggregate: no metric is worse than the baseline |
| passed | dense, abstain: no metric is worse than the baseline |
| passed | graph, single-hop: no metric is worse than the baseline |
| passed | graph, multi-hop: no metric is worse than the baseline |
| passed | graph, aggregate: no metric is worse than the baseline |
| passed | graph, abstain: no metric is worse than the baseline |
| passed | graph-only, single-hop: no metric is worse than the baseline |
| passed | graph-only, multi-hop: no metric is worse than the baseline |
| passed | graph-only, aggregate: no metric is worse than the baseline |
| passed | graph-only, abstain: no metric is worse than the baseline |
| passed | hybrid, single-hop: no metric is worse than the baseline |
| passed | hybrid, multi-hop: no metric is worse than the baseline |
| passed | hybrid, aggregate: no metric is worse than the baseline |
| passed | hybrid, abstain: no metric is worse than the baseline |
| passed | neighbors, single-hop: no metric is worse than the baseline |
| passed | neighbors, multi-hop: no metric is worse than the baseline |
| passed | neighbors, aggregate: no metric is worse than the baseline |
| passed | neighbors, abstain: no metric is worse than the baseline |
| passed | pipeline, single-hop: no metric is worse than the baseline |
| passed | pipeline, multi-hop: no metric is worse than the baseline |
| passed | pipeline, aggregate: no metric is worse than the baseline |
| passed | pipeline, abstain: no metric is worse than the baseline |
| passed | forbidden documents returned or reached in 0 of 3571 checks (0) |
| passed | graph: path correctness 0.900 over 50 questions (at least 0.8) |
| passed | evidence recall 0.963 over 296 questions (at least 0.8) |
| passed | abstention 0.808 over 120 questions without an answer (at least 0.8), 0.000 over 296 with one (at most 0.02) |
| passed | warm p95 63 ms (at most 800 ms) |
| passed | warm p95 1.19 times that of pipeline (at most 1.5) |
| passed | index built in 108 s per 1,000 documents (at most 120 s) |
