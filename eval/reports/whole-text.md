# Whole text in answers (D56, D57)

Measured 2026-12-17 on the branch `feat/impact`, against `main` at `918cf9a`.

## What changed

- `get_concept` and `read_concepts` give a text of any length in pages. The
  pages joined are the text.
- A search result shows whole lines: a section of at most 2,600 characters
  whole, and of a longer one the block that the passage it found is from.
- A page of results has 8,000 tokens. It had 2,000.
- The token count of all-MiniLM-L6-v2 stopped at what the model reads, so a
  long section was counted as a short one. It counts the whole text now.

## On the owner's vault (counts only)

- 98 documents were read through `get_concept` in pages of the usual size: the
  25 longest and every 25th of the rest. Each was the same as the index holds,
  character for character. 36 took more than one page; the longest took 91.
- One search answer had 343,000 characters before the count was put right, and
  18,000 after.
- Of 37,495 passages, 26,008 are parts of a section that was split. 3,095 of
  them start within a table, below its head, which is why a passage alone is
  not what a result shows.
- By the rule of D57, over the 35,665 passages that have a section: 15,692
  show the whole section, 18,900 a block, and 1,073 (3%) the passage, where it
  is a part of one very long line. A result has 858 characters at the median
  and 2,145 at the ninth decile.

## The stored measures

Over every question, by arm. "Found" is evidence recall, "share" evidence
precision, both of the documents in one page of results.

| Vault | Arm | Before: found, share, tokens | Now: found, share, tokens |
| --- | --- | --- | --- |
| proving | hybrid | 0.778, 0.037, 1,096 | 0.778, 0.037, 1,096 |
| proving | auto | 0.980, 0.059, 1,953 | 0.989, 0.051, 2,442 |
| design-patterns-for-ai | hybrid | 0.804, 0.173, 1,914 | 0.947, 0.057, 7,660 |
| design-patterns-for-ai | auto | 0.919, 0.285, 1,914 | 0.963, 0.126, 7,781 |

More of the evidence is on a page, and less of a page is evidence, because a
page is four times as long and holds more documents. These measures count
documents. They do not say whether the text that is shown can be understood
without the rest, which is what D57 is about, so they did not decide it. The
three baselines are recorded again with the decision.
