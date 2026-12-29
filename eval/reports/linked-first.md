# Linked documents first: the measurement

**Result: one of three conditions was not met.** No question got worse. On the
owner's enterprise-architecture vault 12 of 60 new relationship questions got
better. On `design-patterns-for-ai` none did, where the condition asked for more
that got better than worse: 58 of 60 had their documents before.

| Condition, set before the run | Result |
|---|---|
| Questions about texts: on each real vault no more get worse than better | **Met:** 0 and 0 on both |
| New relationship questions: on each real vault more get better than worse | Enterprise architecture **met** (12 better, 0 worse); `design-patterns-for-ai` **not met** (0 and 0) |
| No stored baseline falls | **Met** |

## The unseen questions

Run once on 2026-12-17 at 18:23 UTC, on commit
`4089d00216e4ef37ebb68459494e85024fcb3cc6`, against the program built from
`6e1ef41`, which ranks as before. Counted is whether a right document is among
the first ten.

| Vault | Questions | Before | After | Better, worse |
|---|---|---|---|---|
| Enterprise architecture | Relationship, one fact | 18 of 26 | 20 of 26 | 2, 0 |
| Enterprise architecture | Relationship, two facts | 19 of 34 | 29 of 34 | 10, 0 |
| Enterprise architecture | Text | 23 of 33 | 23 of 33 | 0, 0 |
| `design-patterns-for-ai` | Relationship, one fact | 22 of 24 | 22 of 24 | 0, 0 |
| `design-patterns-for-ai` | Relationship, two facts | 36 of 36 | 36 of 36 | 0, 0 |
| `design-patterns-for-ai` | Text | 39 of 41 | 39 of 41 | 0, 0 |

## The questions that the change was chosen with

753 questions: the tuning split (no held-out question), 100 earlier ones on the
enterprise-architecture vault, and 201 about texts. Counted is whether all that a
question needs is among the first ten; the rows left out did not change.

| Questions | Before | After |
|---|---|---|
| Enterprise architecture, one fact | 23 of 34 | 30 of 34 |
| Enterprise architecture, two facts | 44 of 66 | 64 of 66 |
| `design-patterns-for-ai`, single-hop | 77 of 84 | 84 of 84 |
| `design-patterns-for-ai`, multi-hop | 25 of 65 | 26 of 65 |
| `proving`, single-hop | 69 of 79 | 77 of 79 |
| `proving`, multi-hop | 25 of 92 | 29 of 92 |
| `proving`, temporal | 50 of 77 | 53 of 77 |

None got worse. A first version moved up every linked document, of whatever
kind. It lost the document of 13 of 81 text questions and was rejected.

## What to keep in mind

- With the optional reranker (20 candidates) the gain is gone: one question was
  better and one worse. It is off by default.
- The relationship questions name documents by their exact titles, as a person
  often will not. About two thirds were to say the kind that they ask for;
  without it nothing moves.
- The enterprise-architecture vault is not in this repository, and neither are
  its questions, so these figures cannot be reproduced from it. SHA-256 of the
  questions: texts
  `59354d955f9fcfdf3a2b4bd2dcc9df298273a23bf25c1d118b2bc2d20277c8b2` (the half
  not used for choosing), relationships
  `884937b157a96a92b44d9815bf25424cc3cac5d3e30778879a33d68dd515a24c`.
- The writers saw titles and relationships, or the notes' texts, and no code.
  There was no second check of their questions.
