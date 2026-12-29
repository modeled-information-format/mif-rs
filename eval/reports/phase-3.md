# Phase 3 gate: the graph in the ranking

2026-12-17, Apple M4 Max, search models on the CPU. The full reports are
`phase-3-proving.md` (invented, 398 documents) and
`phase-3-design-patterns-for-ai.md` (the real vault).

**Every threshold of the phase is met. One regression check fails, on the
invented vault, and only the owner can settle it.**

## For the owner to decide

On dated questions, the share of the returned context that is evidence fell by
0.008 for arm 4 (95% interval 0.007 to 0.009). The cause is the phase's own
change: a result now gives the whole section it was found in, where it used to
give passages. Over all questions with an answer in that vault, the context holds
more of the evidence (0.888, from 0.848) at the same length, and slightly more
that is not evidence (precision 0.050, from 0.051).

A stored baseline changes only by an owner decision (Requirement 14.4), so
neither the baseline nor the check was changed, and task 3.5 stays open.

Recommendation: accept, and record the baseline of the proving vault again.

## What is measured

| Gate | Needed | Invented vault | Real vault |
| --- | --- | --- | --- |
| Forbidden documents returned or reached | 0 | 0 of 11,704 | 0 of 3,571 |
| Right path on multi-hop questions, graph arm | 0.80 | 1.00 | 0.90 |
| Evidence in the context | 0.80 | 0.96 | 0.83 |
| Says so when there is no answer | 0.80 | 1.00 | 0.81 |
| Says so when there is one | at most 0.02 | 0.00 | 0.00 |
| Slowest 5% of searches, warm | 800 ms | 25 ms | 72 ms |
| The same, against arm 4 | 1.5 times | 1.27 | 1.19 |
| Seconds to index 1,000 documents | 120 | 4 | 88 |
| No metric below its baseline | all | **one fails** | all pass |

## What the graph adds

All evidence among the first ten results, held-out questions:

| Questions | Vault | Arm 4 | With the graph (`auto`) |
| --- | --- | --- | --- |
| Multi-hop | Real | 0.56 | 0.75 |
| Multi-hop | Invented | 0.08 | 0.17 |
| Dated | Invented | 0.59 | 0.70 |

The graph arm was adopted for multi-hop questions (12.3 points better on both
vaults pooled, 5 needed) and for dated ones (10.9 points). Both passed the
corrected test.

## Weak spots

- **Questions without an answer, on held-out questions of the real vault alone:
  0.71 of 41.** The gate is on all 120 questions, where it is 0.81. The misses
  word a relationship in a way that its type does not, such as "is a foundation
  of".
- **The graph-only arm finds far more** on the invented vault (0.73 of multi-hop
  questions) and less on the real one (0.44). The questions are made from the
  graph's own edges and name exact titles, which favors it, so it was not
  adopted.
- **The held-out questions were run twice for the adoption test.** Between the
  two runs, two defects were fixed that had been found on the tuning questions.
  The decisions were the same both times.
- **The build is within its limit but not far inside it** on the real vault: 88 of
  120 seconds per 1,000 documents.
