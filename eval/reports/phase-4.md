# Phase 4: the concept, for the owner to accept or not

2026-12-17, Apple M4 Max, no cloud service. The full report is
`acceptance-2026-12-17.md`, of `just acceptance` at commit `172e150`, run from
new local clones of this repository and `mif-release`. It also read clones of
`design-patterns-for-ai` and the Obsidian plugin, which the gates need.

**Three gates fail, so task 4.5 is not met as it is written.** No threshold and
no baseline was changed.

| Gate that fails | Needed | Measured |
| --- | --- | --- |
| Says so when there is no answer: invented vault, served, held-out | 0.80 | 0.77 (10 of 13) |
| The same, real vault | 0.80 | 0.71 (29 of 41) |
| Context precision on dated questions, proving vault | no drop | -0.008 |

Everything else passes. Through the server, on held-out questions:

| Gate | Needed | Invented vault | Real vault |
| --- | --- | --- | --- |
| Documents shown to one who may not read them | 0 | 0 | 0 |
| Evidence in the answer | 0.80 | 0.95 | 0.83 |
| Says there is no answer when there is one | at most 0.02 | 0 of 43 | 0 of 106 |
| Relationships shown by the graph tools | 0.80 | 1.00 | 1.00 |
| Slowest 5% of searches | 800 ms | 15 ms | 64 ms |

## For the owner to decide

1. **Questions without an answer.** A miss returns the nearest documents without
   the note that the index does not have what the question states. The misses
   word a relationship in a way that its type does not, such as "is a foundation
   of". Over all 120 such questions of the real vault the share is 0.81, which
   passes. That gate is the design's; holding the served held-out questions
   alone to 0.80 as well was chosen while writing the acceptance run, without
   the owner. The sets are small: one more question right passes the first, four
   more the second.
2. **The precision baseline**, open since phase 3 (`phase-3.md`). Phase 4 was
   begun with it open.

## What the numbers do not show

- **The held-out questions have been asked many times**: twice for the adoption
  test of phase 3, and in each acceptance run since. No rule or threshold was
  changed for them, but defects were fixed between the runs.
- **The leak check says little for the real vault**, where the one who asks may
  read everything. The invented vault is what tests it.
- **A first run of the acceptance is void.** It sent a date with every question,
  which made the results of the real vault look better (evidence 0.89).
- **A fix made after review broke something.** A relationship that had ended hid
  the same one declared again. The proving vault's baseline caught it, no test
  did; it is fixed in `172e150`, with a test.
- **The report is of `172e150`.** A last review then found two defects in how an
  index of schema version 1 is upgraded, and both are fixed. New indexes, which
  are all that the acceptance builds, are made as before, so it was not run
  again.

## The run of 2026-12-18 (`d6b1885`)

`eval/reports/acceptance-2026-12-18.md`. **Every gate passed, and the gates are
not those of the run above.** By the owner's decision D64 a search gives no
verdict on whether the documents answer a question, so the two served gates on
that verdict, which failed at 0.769 and 0.707 against 0.8, are gone. In their
place a search states what is declared of the documents that a question names,
and the gates hold those statements to the gold set.

| | fixture | design-patterns-for-ai |
|---|---|---|
| Evidence in the answer (at least 0.8) | 0.955 of 43 | 0.941 of 106 (0.832 before D56 and D57) |
| Documents that a question names, in the facts (at least 0.8) | 1.000 of 56 | 1.000 of 147 |
| Gold relationships of those documents, in the facts (all) | 1.000 of 41 | 1.000 of 106 |
| Questions without an answer whose facts show what is not declared (reported) | 0.923 of 13 | 0.829 of 41 |

What to hold against it:

- **The tool did not get better at saying that there is no answer.** It stopped
  saying it. A reader, or an agent, concludes from the facts.
- **The names are an easy test.** The gold questions have the exact titles of
  the documents, which is all that the facts go by. A question that names a
  document loosely gets no facts.
- **A first run of that day failed two gates.** One was a defect: for a
  question about a past date the facts left out a relationship that began
  later, and they now count a document's relationships whatever their dates.
  The other was the time to build an index, 162 s per 1,000 documents against
  120; it was 89 in the run reported here and 84 and 94 in two before, and
  indexing was not changed, so the load of the machine is the likely cause and
  was not confirmed.
- **The owner's real vault is not part of the acceptance.** The facts were not
  checked there by hand before this report.

## The run on the code of `main` (`10253c2`)

`eval/reports/acceptance-2026-12-18-main.md`. Run on 2026-12-18 after the
loader was merged, with `mif-release` built from its `main`. Every gate passed.
The figures of correctness are those of the run above; times differ (index
build 95 s per 1,000 documents, 89 above).

## The release path on the owner's vault, and the acceptance (2026-12-18, D66)

Before deciding, the owner had the release path run on their own vault, which
no run had done: the acceptance builds a release of the invented vault only.
It ran on a copy of the vault's committed state, with `mif-release` built from
the local branch that has the loader.

| | |
|---|---|
| Records in the release, by the vault's own profile | 243 |
| Documents in the index built from the folder | 1,838 |
| `check`, `build`, `verify` | passed |
| `plan` | 243 records and the index to create |
| `apply` | 29 s |
| `drift` after it | nothing |
| Records the same as in the folder's index: title, path | 243 of 243 |
| Passages of those records, release and folder | 4,656 and 4,656 |
| Typed relationships that they declare, release and folder | 3,612 and 3,612 |
| Of those, to a document that the index holds, release and folder | 2,902 and 3,296 |
| Relationships declared to those records by documents outside the release | 1,853, none of them in the release's index |

What to hold against it:

- **A release holds what its profile selects.** Here that is two entity types
  of many. The index loaded from it cannot answer about anything else, and the
  answers on impact and connections rest on the documents that are left out.
- **The loader was on a local branch when this was run.** It has been on `main`
  of `mif-release` since its pull request 18, which takes the crates of this
  repository from GitHub by commit.
- **One vault, one release.** A second release, with changes and retirements,
  was not loaded there.

**The owner accepted the concept on 2026-12-18.**
