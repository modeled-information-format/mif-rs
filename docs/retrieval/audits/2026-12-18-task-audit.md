---
id: ceeebce7-315e-47de-8766-dbae5571b8e6
type: episodic
created: '2026-12-29T09:26:37-05:00'
diataxis_type: reference
title: Audit of the concept task list, 2026-12-18
description: An independent reading of every ticked task of the working concept against the merged code, with a verdict and the evidence for each.
---

# Audit of the concept task list, 2026-12-18

The owner found that tasks had been ticked whose work was not merged, and asked
what else was untrue. A separate agent was given the task list and the three
repositories, and none of the author's conclusions. It read `main` of this
repository at `10253c2`, and `origin/main` of `mif-release` and `MIF`. Its report
is below as it was given, with "bundle" where it wrote "vault".

What was done about it, in the same pull request as this page:

- Every task that is not wholly true as written is unticked in
  [the task list](../specs/graph-rag/tasks.md), with what was found under it.
- The test that 1.4.2 lacked is added.
- Decisions D46 to D51 and the three reports of failed tests, which were only on
  a deleted branch, are back in the design and in `eval/reports`.
- The acceptance run of the code on `main` (`10253c2`), which the audit found
  missing, is in `eval/reports/acceptance-2026-12-18-main.md`. Every gate
  passed; the gates are those of D64. The report of the earlier run stays.
- The agent rules, the task list, the design, the requirements and the pages
  that said "no remote" or "the loader is on a local branch" say what holds
  since D67.
- Gates 3.5 and 4.5 are unticked until the owner decides them again; D66
  stays as the record of the decision of 2026-12-18.

Not done, and open: the reference vectors of the default embedder (1.5.3), a
trial of the view in a browser (2.8.9), a passing run from a fresh clone
(4.4.3), the `check_claims` defect (pull request 3), branch protection on
`main`, and each gate, which is the owner's to decide.

One finding is answered here. The audit says that the phase 3 tuning never
measured the reranker again with the graph's candidates, as D10 promised. That
is so, and no task records it; it is open.

No ticked task is outright false, but 18 of 105 are only partly true and 2 cannot be shown by reading. Every gate task (0.6, 1.10, 2.7, 3.5, 4.5) is among the 18.

Method: reading only. I ran no build, test or evaluation, so PROVEN means the code, test or record exists and reads as doing what the task says, not that the test passes today. For mif-release and MIF I read `origin/main` after a fetch. Every "Owner" decision in the log was written by the same author as the task list; I cannot verify from the repositories that the owner made any of them.

## 1. Counts (105 ticked sub-tasks and gates)

| Verdict | Count |
|---|---|
| PROVEN | 85 |
| PARTLY | 18 |
| NOT PROVEN | 2 |
| FALSE | 0 |

## 2. PARTLY, in full

**Gates**

- **0.6 Phase 0 gate.** The harness and the baselines for arms 1 to 3 on both corpora are there (`eval/baselines/*.json`, `eval/reports/phase-0-*.md`). "The owner has accepted the gold set" rests on 0.4.5 below.
- **1.10 Phase 1 gate.** The gate failed. `eval/reports/phase-1-design-patterns-for-ai.md` has a "Gates failed" section: single-hop recall@10 +0.021, 8 better and 3 worse of 120, p = 0.113 where p < 0.05 is required. It is ticked on exception D41, and the task text was edited (commit `9ee1a8a`) to say "accepted with an exception". Two more points:
  - The "no fixture question type drops by more than 1 point" condition appears in no phase 1 report.
  - The build budget was doubled the same day (D15: 10 to 20 minutes per 10,000 documents, "which no model met"). The measured 88 s per 1,000 documents passes the new 120 s and would fail the old 60 s.
- **2.7 Phase 2 gate.** There is no phase 2 gate report. The figures first appear in the phase 3 reports: path correctness 0.900 over 50 questions (design-patterns-for-ai) and 1.000 over 160 (proving), forbidden documents 0. The parity result is in `docs/reference/plugin-parity.md`: 272 of 1,182 neighborhoods could not be compared because the plugin cuts its answers short.
- **3.5 Phase 3 gate.** Three things fall short of the wording:
  - The task says "on the held-out split … abstention accuracy at least 0.8". On held-out questions of the real bundle it was 0.71 of 41 (`eval/reports/phase-3.md`, "Weak spots"). The gate was applied to all 120 questions, tuning included, where it is 0.808.
  - The regression gate failed (-0.008 context precision on dated questions, proving bundle). It was closed by recording the baselines again (D45, D56), not by a fix.
  - The served abstention gate was later replaced (D64). The task text was rewritten when ticked (commit `a3b47a6`) to say so.
  - The adoption figures are recorded in `design.md` near line 1175: arm 6 multi-hop +0.123, Holm p < 0.0001; temporal +0.109, p = 0.0029.
- **4.5 Concept acceptance.** The first run (`acceptance-2026-12-17.md`) failed three gates; `eval/reports/phase-4.md` says "task 4.5 is not met as it is written". The passing run (`acceptance-2026-12-18.md`, commit `d6b1885`) has 104 "passed" lines and none failed, but `phase-4.md` states "the gates are not those of the run above": the two failing served gates (0.769 and 0.707 against 0.8) were removed by D64. Also:
  - The passing run is 8 commits behind current `main` (D65 and pull requests #1 and #2 came after); no acceptance report exists for the code now on `main`.
  - `phase-4.md` records that a first run on 12-18 failed two gates (one defect, one build time of 162 s against 120).

**Work in another repository**

- **2.6.1 Specification proposals.** The five issue texts are on `main` (`docs/proposals/adr-023…027*.md`). The five ADRs are not on MIF `origin/main`, whose newest is ADR-022. They are on branch `docs/retrieval-proposals` (commit `c042397`, also pushed to origin; worktree `worktrees/MIF-retrieval-proposals`). Whether a pull request is open: not verified, as I was told not to use `gh`.

**Known defect on `main`**

- **2.8.1 Output schemas, every test answer held to its schema.** `stdio.rs::answers_fit_their_schemas` exists, but `check_claims` breaks its own output schema on `main`: when every sentence is supported it leaves out the required field `missing`. The fix is commit `e293d74` on branch `fix/check-claims-missing-schema` (pushed, worktree `worktrees/mif-retrieval-claims-schema`), not merged.
- **3.3.2 Claim checks.** The port and tests exist (`mif-retrieval-graph/src/claims.rs`, `stated.rs`, `tests/parity/dependents.rs`). `plugin-parity.md` says three groups of the plugin's `claims.test.ts` were not transcribed. The schema defect above is in this tool.

**Wording no longer matches the code**

- **0.1.1 `git remote` prints nothing, D32 recorded.** D32 is in `docs/instance.md`. The repository now has `origin` on GitHub (D67 ended D32). `docs/instance.md` and `README.md` still say "this repository has no remote".
- **0.5.1 and 3.3.1 The 2,000-token budget and cut.** No 2,000-token limit exists in the code. `CONTEXT_TOKENS` is 8,000 (`mif-retrieval-pipeline/src/context.rs:13`) and text is paged, not cut (D56). The arms themselves are there.
- **2.5.1 rmcp 3.13, eight tools.** `Cargo.toml` has rmcp 3.15.0, and the server has eleven tools (`trace_impact`, `find_gaps` and `read_concepts` were added). The three revisions, the fixed order and the strict schemas are present and tested.
- **3.3.3 Abstention rule and `abstain_threshold` tuning.** The threshold was never set; `routing.toml` says "no score of the reranker told questions with an answer from those without one". The server's verdict was then removed (D64).
- **3.4.2 Chosen values written to `routing.toml` and `models.toml`.** `routing.toml` has them (damping 0.85, uniform weights). Nothing tuned was written to `models.toml`.

**Evidence thinner than the wording**

- **0.4.5 Owner review of at least 150 gold items.** The `eval review` command, the acceptance rule and 152 records exist (150 accept, 2 stale rejects). No record carries a reviewer or a time. Commit `1a1e3ea` says the set was accepted "as recommended after checking each against the pinned commit", and `42bc5cc` added "two more items" four minutes later to reach 150 of 150. That the owner reviewed each item is not shown.
- **0.5.5 Outside question sets.** 200 MultiHop-RAG and 100 FRAMES questions are pinned with sources and licenses. "Run them when the pipeline or harness changes" is not shown: only the phase 0 reports exist, from one commit (`479a3bf`).
- **1.4.2 Header builder tests.** The 64-token cap and drop order are coded and tested, as are the no-title and no-heading cases. I found no test for a summary passage.
- **1.5.3 Reference vectors for each model.** `reference.json` has vectors for one embedder only (gte-modernbert-base) and scores for both rerankers. There is none for the default MiniLM embedder. All four tests are `#[ignore]` and run only under `just test-models`.

## 3. NOT PROVEN

- **2.8.9** The view exists (`mif-retrieval-mcp/src/view/neighborhood.html`) and is tested for loading nothing. "Tried in a browser in light and dark and from the keyboard" needs a person or a recorded trial.
- **4.4.3** Only `phase-4.md` says the 12-17 run was "from new local clones", and that run failed three gates. The passing 12-18 report does not say where it ran. It needs a rerun from a fresh clone.

## 4. PROVEN

- **0.1.2 to 0.1.4** README install and usage sections; workflows untouched since `2846d58`; `.githooks` and `just hooks`; `AGENTS.md` rules.
- **0.2.1 to 0.2.5** Nine crates, `mif-*` at 0.15.0, lints identical to mif-release; `deny.toml` crates.io only (license list not compared with mif-rs, which is outside the three folders); all justfile recipes; core types, `cmp_utf16`, edge reader and `resolve_target` with tests.
- **0.3.1 to 0.3.3** 64 fixture documents in three scopes; `tests/fixture_corpus.rs` covers types, canaries, personal-data samples and schema validation.
- **0.4.1 to 0.4.4, 0.4.6** Allow-list, six templates, BM25 filter, three gold files, `gold.lock`; the proving set has 92 held-out temporal questions against 80 needed.
- **0.5.2 to 0.5.4** Metrics, bootstrap, McNemar, Holm, empty `Judge` and `Reader` traits; baselines carry a `decision` field; lock checks name both commits.
- **1.1.1, 1.1.2** `schema_v1.sql` is string-matched against the design in a test; tests for reopen, read-only, too-new and `VACUUM`.
- **1.2.1 to 1.2.3** `read.rs`, `sanitize.rs` with removed-byte counts, `personal.rs` with four detectors and off, report, block.
- **1.3.1 to 1.3.4** `scopes.rs`; `extract.rs` reads `currentStrength` before `strength`; `ontologies.rs` handles `latest`; `index_meta`.
- **1.4.1, 1.4.3** `passages.rs` and its tests.
- **1.5.1, 1.5.2, 1.5.4, 1.5.5** Traits, pinned revisions in `models.toml`, the four models, `check_embedder`, the committed cache and the unrecorded-text test.
- **1.6.1 to 1.6.3** `tests/indexer.rs` (about 30 tests, including `new_scope_rules_alone_reassign_and_rebuild`).
- **1.7.1 to 1.7.4** Filters in SQL, RRF 60, depth 50, implicit principal, date table test.
- **1.8.1 to 1.8.3** `rerank.rs` with a 5-second timeout; factor switches; the measurement table under "Reranker choice" in the design.
- **1.9.1 to 1.9.3** `event.rs`, `cli/src/log.rs` with the panic hook, `cli/tests/log.rs`, the `opentelemetry` bans.
- **2.1.1 to 2.3.3** `edge_types.rs`, entities and merges, `eval calibrate` with `calibration.json`, the graph primitives on petgraph, `tests/loading.rs`.
- **2.4.1 to 2.4.3** 54 parity tests, `plugin.lock`, `compare.mjs`, `plugin-parity.md` (how complete the transcription is against the plugin's own tests: not verified, the plugin is outside the three folders).
- **2.5.2 to 2.5.4** Envelope neutralization test, read-only open with `query_only`, canary and log tests in `stdio.rs`.
- **2.8.2 to 2.8.8, 2.8.10** `tests/protocol/mod.rs` covers progress, resources, five prompts, completion, elicitation for old and new clients, subscriptions, the skill, events by poll and push, and hidden documents; `schema_v2.sql` has `doc_changes`.
- **2.6.2** Test `what_is_proposed_is_read_from_the_bundle`.
- **3.1.1 to 3.2.3** `rank.rs` (3 hops, 20,000 nodes, stop at 1e-6), `tests/ranking.rs`, three-list fusion at `hybrid.rs:537`, `routing.toml`, the neighbors arm.
- **3.4.1** Tuning table in `design.md` near line 1160.
- **4.1.1, 4.2.1 to 4.2.3** On mif-release `origin/main` at `70e1588` (#18): graph output 0.2.0 with source paths, the loader crate, CLI registration, the reference page, plan, apply, drift, and six conformance tests. The dependency is a git revision (`10253c2`, which is mif-retrieval `origin/main`), not a path. That its `just check` passes: not verified.
- **4.3.1, 4.4.1, 4.4.2** `fixtures/release/profile.yaml`, `eval/acceptance/run.sh` with the rmcp client in `mif-retrieval-eval/src/acceptance.rs`, and the tutorial.

## 5. Other things the owner should know

- **Phase 4 was started while the phase 3 gate was open.** The list's own rule forbids that; `phase-4.md` says "Phase 4 was begun with it open."
- **Baselines were recorded again five times** (`git log -- eval/baselines`). Each failing regression check (D42, D45, D56) was closed that way. All three files now cite D56 and D57.
- **Decisions D46 to D51 have no record.** `design.md` line 157 says they "are on the branch `feat/no-answer`". No such branch exists locally or on origin.
- **Held-out questions were reused.** `phase-3.md` and `phase-4.md` say they were run twice for adoption and again in each acceptance run, with defects fixed in between.
- **Aggregate routing is an open owner decision.** `design.md` leaves it to the owner after arm 6 passed for aggregate questions too. I found no decision recorded.
- **D10 says "Phase 3 measures again, with the graph's candidates"** for the reranker. I found no such measurement; phase 3 tuning was "with no reranker".
- **Stale documents on `main`:**
  - `README.md` Status says "What is left is the owner's acceptance", "no remote", and "22 requirements" where the tasks cite Requirement 23.
  - `docs/instance.md` says there is no remote.
  - `eval/acceptance/run.sh` still says mif-release reads `../mif-retrieval`.
  - `phase-4.md` says "The loader is on a local branch".
- **The scale task list is out of step.** S0.1 and S0.2.1 are unticked although the repository is public and pushed (D67).
