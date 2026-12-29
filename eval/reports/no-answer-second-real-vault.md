# No-answer recognition on a second real vault

> Restored on 2026-12-18. This report was on the branch `feat/no-answer`, which
> was never merged and was deleted; the task audit of that day found that the
> design pointed to records that `main` did not hold. The code that this test
> ran was not merged either. Decision D64 replaced its approach: search gives
> facts and no verdict.

**Result: it fails by a wide margin.** This is the first vault that the rule and
its wordings were not made with. The tool says of 14% of the questions that have
an answer that the index does not have it, and recognizes 45% of those that have
none. The mark of D47 does not apply to this vault; it is given to compare.

| | Result | Mark of D47 |
|---|---|---|
| No-answer questions recognized | 27 of 60 (45%) | at least 80% |
| Answerable questions wrongly doubted | **14 of 100 (14%)** | at most 2% |
| No-answer questions said to be supported | 6 of 60 (10%) | none set |
| No-answer questions "not checked" | 27 of 60 (45%) | none set |

Search on the 100 answerable questions, 10 documents each:

| | A right document among them | All right ones (the first 10 of them) |
|---|---|---|
| With the graph | 66 | 53 |
| Without the graph | 55 | 41 |

## Why

The built-in wordings tie everyday words to certain relationship types. A vault
may use such a word for another type. "Covers" does not lead to this vault's
`addresses`, so the tool looks for other relationships, finds none, and doubts.
The same question with "addresses" is supported. This was traced for single
questions, not for all 14.

| Words of the question | Answerable, wrongly doubted | No answer, recognized |
|---|---|---|
| The vault's own for every relationship | 2 of 35 (6%) | 16 of 27 (59%) |
| The vault's own for one of two | 6 of 33 (18%) | 8 of 12 (67%) |
| Other words only | 6 of 32 (19%) | 3 of 21 (14%) |

The vault's own words do better, but do not reach the mark either. The split was
made after the run, by the stems of the type names.

## The run

- Once, on 2026-12-17 at 16:54 UTC, with the program built from `6e1ef41`, the
  same as in `no-answer-sealed-2.md`. No wordings were added for this vault.
- The owner's enterprise-architecture vault, 1,830 documents, indexed on this
  machine and not changed. 696 files were left out, most without frontmatter.
  Its titles and questions are not in this repository.
- 160 questions, 66 of the 100 and 34 of the 60 with two facts. SHA-256
  `998e352334961f7d38068d2c0671e411df9de6f89a8ba45f10092458ad5fda70`.
  Facts are from declared relationships of eight types; documents about people
  and meetings were left out, and so was `relates-to`.
- The writer saw titles, kinds, and relationships only. The background it was
  given had a remark on earlier results. The questions had no second check.
- "Has no answer" means that no declared relationship says so; a text may.
- The questions have been looked at since, so the set is spent.
