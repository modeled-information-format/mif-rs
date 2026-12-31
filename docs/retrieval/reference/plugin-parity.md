---
id: 14efeaee-46d7-4aa1-869e-4c4edb91380c
type: semantic
created: '2026-12-29T09:26:37-05:00'
diataxis_type: reference
title: Parity with the Obsidian plugin
description: What mif-retrieval's graph answers share with the Obsidian plugin's, how that is checked, and every intended difference.
---

# Parity with the Obsidian plugin

The graph tools of `mif-retrieval` are ports of those of the MIF Obsidian
plugin, at the commit in `eval/plugin.lock` (Requirement 7.5). This page lists
how that is checked and every difference that is intended. A difference that is
not listed here is a defect.

## Checks

| Check | Where | Runs in |
|---|---|---|
| The plugin's expectations of traversal, graph tools, validity, relationships, and dependents, over the same notes | `crates/mif-retrieval-graph/tests/parity/` | `just check` |
| The plugin's golden table for decay curves | `crates/mif-retrieval-core/tests/data/` | `just check` |
| The answers of both servers to the same questions over the `design-patterns-for-ai` commit in `eval/gold.lock` | `eval/parity/compare.mjs` | `just eval-full` |

`compare.mjs` asks about every document: its relationships to depth 1, 2, and 3,
its neighborhood to depth 1 and 2, its shortest paths to three others, the three
set operations with one other, and what changed. It compares the sets of nodes,
relationships, and paths, the totals, the standings, and the orders that the
design makes normative. At the pinned commits, over 197 documents:

| Answers | Asked | The same | Different by a decision | Cut short by the plugin |
|---|---|---|---|---|
| Relationships | 1,773 | 1,773 | 0 | 0 |
| Neighborhoods | 1,182 | 910 | 0 | 272 |
| Shortest paths | 1,182 | 938 | 244 (D61) | 0 |
| Changes | 2 | 0 | 2 (D60) | 0 |

The plugin cuts an answer at 25,000 characters, so 272 neighborhoods of up to 60
documents cannot be compared. The same neighborhoods of up to 15 documents are
among the 910.

`eval/parity/known-differences.json` lists each of the 246 questions whose answer
differs, with the decision. It names a question by a fingerprint, because not
all identifiers of the corpus are public. For every question about paths and
changes, also where the two agree, `compare.mjs` works out the right answers:

- **D61**: from the plugin's relationships it finds the shortest paths itself. In
  the plugin's order they must be the plugin's answer, and in the order of D61
  they must be that of `mif-retrieval`.
- **D60**: to the plugin's changes it adds each document that was created or
  modified in the period, by the dates in the document. That must be the answer of
  `mif-retrieval`, in the same order and with the same counts. The counts by
  entity type are not compared.

It fails when an answer is not the one that was worked out, when one differs and
is not listed, and when a listed one does not differ, or cannot be compared, any
more. It also fails when a question about paths or changes is refused or cut. After a new commit
in `eval/plugin.lock` or `eval/gold.lock`, `just parity-record` writes the list
again. It refuses while an answer is not the one that was worked out.

## Differences in reading

| Subject | The plugin | mif-retrieval | Why |
|---|---|---|---|
| A date-time without a time zone, in a MIF field | Local time of the device | The document is not valid, and is skipped and reported | The MIF specification asks for a time zone (D18) |
| The same in an argument, or in the `metadata` of a relationship | Local time of the device | Coordinated Universal Time | The answer must not depend on the machine (D18) |
| Ties between changes at one time | `localeCompare` | UTF-16 code units | As above (D18) |
| Access reinforcement kept on the device | Slows decay | Not used | The index has no device (D18) |
| Small letters in titles | JavaScript's `toLowerCase` | Rust's `to_lowercase` | They differ for a few characters, such as `İ`. `compare.mjs` lists titles that hold one; the pinned corpus has none |
| Spaces and underscores in a relationship type, as in `Relates To` | A hyphen for the space and one for the capital: `relates--to` | One hyphen: `relates-to` | The rule of `mif-core`, which every tool here shares (#367) |
| A relationship written as a link in the body | Not followed | Followed, where no relationship in the frontmatter has the same target | Requirement 7; the corpora write both |
| Relationships with the same ends and type that differ in their `metadata` | One | Each, with its `metadata` | They hold under different conditions (D70) |
| A document that declares `superseded-by` | Not superseded by it | Superseded | The inverse is derived |
| A relationship with `validFrom` or `validUntil` of its own | Always followed | Hidden outside its window | Requirement 9 |
| A document without a valid identifier | Found by path | Left out of the index, and reported | Every row is keyed by identifier |
| A document that the reader may not see | No such notion | Read as a target that does not exist | Requirement 11 |

## Kept as they are

Two answers of the plugin may surprise, and are the same here. The counts of a
document's relationships, which `counts_only` adds up, cover every relationship
it has, whatever the filters and the instant: they show what else is there. And
`path_to` finds no way to a document that does not hold, unless
`include_expired` is given, while `find_path` finds one to either end named.

## Differences in answers

| Subject | The plugin | mif-retrieval | Why |
|---|---|---|---|
| An answer that is too long | Gives fewer nodes or rows until it fits in 25,000 characters | Gives what `limit` asks for, and pages with `offset` | An answer depends on the question alone |
| The inputs `detail` and `response_format` | Offered | Left out | Every answer is structured |
| The order of a listing | By declaration | By hop, type, direction, and target, with incoming relationships by the path of the source | It does not change when a document is edited |
| The relationship shown for each document of a set operation | The first declared | The first in the order above | As above |
| A start that does not hold | Counted among those left out once a relationship leads back to it | Not counted, as the answer shows it | The count says what is missing |
| The order of shortest paths, and so which of them `limit` shows | By title | Through documents that are not episodic first, then through those with fewer relationships, then by title | What happened once, or a document that is related to very many, joins two documents less (D61) |
| What `list_changes` lists | Superseded and ended | Also created and modified; `kinds` narrows it | A vault that is edited in place has little else to say of a period (D60) |
| A search that only expired documents match | Counts them | Counts them, and does not list them | The same rule for every mode |
| A dated or numbered sentence that is marked "(computed)" | Not checked | Checked | Requirement 10.3 has no exemption |

## Claim checks

`mif_retrieval_check_claims` holds a draft answer to the documents it cites. It
has the plugin's rules for what a figure and a date are and for when a document
states one, and the expectations of `tests/claims.test.ts` about them are
transcribed beside the code (`claims.rs` and `stated.rs` in
`crates/mif-retrieval-graph/src/`) and in `tests/parity/dependents.rs`.

Like the plugin, it reads numbers in digits only. It differs on purpose in one
thing: it gives no verdict on a sentence without a figure or date, or where a
number in words, such as "thirty-four" or "45 million", may matter.

Three more groups of that file are about an author's bundle and not about an
answer: lines that rest on an outside source named by tag, citations that the
text and the frontmatter disagree on, and the relationship that a text states.
The plugin's functions for them are ported as library functions of
`mif-retrieval-graph` (`checks.rs`, `citations.rs`, and `phrase.rs` in its
`src/`), and no tool or command calls them. Their expectations are transcribed
in `tests/parity/claims.rs`, each test under the name of the plugin's:

| Group | Tests | Expectations | Transcribed |
|---|---|---|---|
| Lines that rest on an outside source named by tag | 4 | 9 | 4 tests, 9 expectations |
| Citation mismatches | 4 | 5 | 3 tests, 4 expectations |
| The relationship a text states | 3 | 23 | 3 tests, 23 expectations |

One test is not applicable: "is always part of the bundle checks, as
information", of the citation mismatches. Its one expectation is about the
codes and messages of the plugin's `bundleDiagnostics`, a check of a whole
bundle in the editor, which `mif-retrieval` does not have.

A line's number in these functions is its place in the document's file, from
1, as everywhere in `mif-retrieval`; the plugin counts from 0 in the body.
