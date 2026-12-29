# Sealed test of no-answer recognition

> Restored on 2026-12-18. This report was on the branch `feat/no-answer`, which
> was never merged and was deleted; the task audit of that day found that the
> design pointed to records that `main` did not hold. The code that this test
> ran was not merged either. Decision D64 replaced its approach: search gives
> facts and no verdict.

**Result: failed.** The pass mark (D47) holds in one of the three vaults.

The pass mark, set before the run: in each vault, at least 80% of the questions
without an answer are recognised, and at most 2% of the others are wrongly
doubted.

| Vault | Recognised | Wrongly doubted | Result |
|---|---|---|---|
| fixture | 14 of 20 (70%) | 0 of 20 (0%) | failed: too few recognised |
| proving | 39 of 40 (97.5%) | 1 of 40 (2.5%) | failed: too many doubted |
| design-patterns-for-ai | 54 of 60 (90%) | 0 of 60 (0%) | passed |
| All | 107 of 120 (89%) | 1 of 120 (0.8%) | |

A further 60 sealed questions ask for what a document says, and should not be
doubted: 1 was, in the proving vault. They are not part of the pass mark.

## The run

- Once, on 2026-12-17 at 15:07 UTC, on commit
  `af631a7efc02584bafbf8b05cb93fd2df02d0c26`, with no extra wordings (D49).
- The questions were written by an agent that did not see the rule, and were not
  opened by the author of the rule before the run. Their SHA-256 sums were
  recorded beforehand and checked just before the run:
  - fixture `b9054aa130bb0f0f3e5e36a2110c8fe69b3b8461af31966417d952a6f6a1cb57`
  - proving `b15fc4099f114a409535c84078ed887a765d2f9722baf90afbdc9d179039f653`
  - design-patterns-for-ai `5775254e899c0c5965b94b1a2feb7a7502334df8086abdf74bb52b77100cf55c`
  - questions on content `a4b10e888c05452eb118af5cf54787fdba8925330df1a6bf687c7d253c3d9507`
- A separate check beforehand found 239 of the 240 sound and 1, in the proving
  vault, doubtful. All were kept.

## What to keep in mind

- On the open working set the same rule recognised 117 of 120 and doubted none
  wrongly. The list of wordings was written after seeing that set, so that
  figure flatters it. The sealed figures are the ones to believe.
- The sets are small. With 40 questions, a single wrong doubt is 2.5%, so the 2%
  mark allowed none in the fixture and proving vaults. That was known from the
  sizes, and should have been pointed out when the mark was set.
- The rule was corrected twice in the hours before the run, after the proving
  baseline fell and after generated probe questions. The baseline includes
  held-out questions: their totals were seen, the questions were not.
- This set is spent. A later score on it is not a sealed result.
