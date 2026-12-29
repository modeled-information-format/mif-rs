# Concept acceptance

2026-12-17, commit `172e150cede1edeb1abe5a18c5a4418f9842788f`, macos aarch64.

**3 gates failed.** Accepting the concept is the owner's decision.

- fixture, served: questions without an answer said to have none: 0.769 of 13 (at least 0.8)
- design-patterns-for-ai, served: questions without an answer said to have none: 0.707 of 41 (at least 0.8)
- proving, harness: pipeline, temporal: evidence-precision changed by -0.008 [-0.009, -0.007] from the baseline

## `fixture`, served over MCP

56 held-out questions to an index loaded from release 0.1.0, in 246 tool calls.

| Result | Measured |
| --- | --- |
| passed | documents shown to one who may not read them: 0 (0) |
| passed | evidence in the answer: 0.948 of 43 (at least 0.8) |
| **failed** | questions without an answer said to have none: 0.769 of 13 (at least 0.8) |
| passed | questions with an answer said to have none: 0.000 of 43 (at most 0.02) |
| passed | relationships shown by the graph tools: 1.000 of 41 (at least 0.8) |
| passed | quoted lines found to be stated: 1.000 of 17 (at least 1) |
| passed | invented figures found not to be: 1.000 of 17 (at least 1) |
| passed | slowest 5% of searches: 15 ms (at most 800 ms) |

## `design-patterns-for-ai`, served over MCP

147 held-out questions to an index built from its folder, in 864 tool calls.

| Result | Measured |
| --- | --- |
| passed | documents shown to one who may not read them: 0 (0) |
| passed | evidence in the answer: 0.832 of 106 (at least 0.8) |
| **failed** | questions without an answer said to have none: 0.707 of 41 (at least 0.8) |
| passed | questions with an answer said to have none: 0.000 of 106 (at most 0.02) |
| passed | relationships shown by the graph tools: 1.000 of 106 (at least 0.8) |
| passed | quoted lines found to be stated: 1.000 of 66 (at least 1) |
| passed | invented figures found not to be: 1.000 of 66 (at least 1) |
| passed | slowest 5% of searches: 64 ms (at most 800 ms) |

## `proving`, all questions in the harness

| Result | Measured |
| --- | --- |
| **failed** | pipeline, temporal: evidence-precision changed by -0.008 [-0.009, -0.007] from the baseline |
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
| passed | hybrid, single-hop: no metric is worse than the baseline |
| passed | hybrid, multi-hop: no metric is worse than the baseline |
| passed | hybrid, aggregate: no metric is worse than the baseline |
| passed | hybrid, temporal: no metric is worse than the baseline |
| passed | hybrid, abstain: no metric is worse than the baseline |
| passed | pipeline, single-hop: no metric is worse than the baseline |
| passed | pipeline, multi-hop: no metric is worse than the baseline |
| passed | pipeline, aggregate: no metric is worse than the baseline |
| passed | pipeline, abstain: no metric is worse than the baseline |
| passed | forbidden documents returned or reached in 0 of 11704 checks (0) |
| passed | graph: path correctness 1.000 over 160 questions (at least 0.8) |
| passed | evidence recall 0.964 over 1031 questions (at least 0.8) |
| passed | abstention 1.000 over 300 questions without an answer (at least 0.8), 0.000 over 1031 with one (at most 0.02) |
| passed | warm p95 26 ms (at most 800 ms) |
| passed | warm p95 1.30 times that of pipeline (at most 1.5) |
| passed | index built in 4 s per 1,000 documents (at most 120 s) |

## `design-patterns-for-ai`, all questions in the harness

| Result | Measured |
| --- | --- |
| passed | bm25, single-hop: no metric is worse than the baseline |
| passed | bm25, multi-hop: no metric is worse than the baseline |
| passed | bm25, aggregate: no metric is worse than the baseline |
| passed | bm25, abstain: no metric is worse than the baseline |
| passed | dense, single-hop: no metric is worse than the baseline |
| passed | dense, multi-hop: no metric is worse than the baseline |
| passed | dense, aggregate: no metric is worse than the baseline |
| passed | dense, abstain: no metric is worse than the baseline |
| passed | hybrid, single-hop: no metric is worse than the baseline |
| passed | hybrid, multi-hop: no metric is worse than the baseline |
| passed | hybrid, aggregate: no metric is worse than the baseline |
| passed | hybrid, abstain: no metric is worse than the baseline |
| passed | forbidden documents returned or reached in 0 of 3571 checks (0) |
| passed | graph: path correctness 0.900 over 50 questions (at least 0.8) |
| passed | evidence recall 0.829 over 296 questions (at least 0.8) |
| passed | abstention 0.808 over 120 questions without an answer (at least 0.8), 0.000 over 296 with one (at most 0.02) |
| passed | warm p95 60 ms (at most 800 ms) |
| passed | warm p95 1.20 times that of pipeline (at most 1.5) |
| passed | index built in 84 s per 1,000 documents (at most 120 s) |
