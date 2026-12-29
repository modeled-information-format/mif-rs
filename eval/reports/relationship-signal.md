# The relationship as the signal: trial

**Status: run once, 2026-12-17 19:13 UTC, at ab3e460. The rule is met, but questions that use a loose title gain nothing.** The sections "The questions" and "The rule" were committed before any of the new questions was run or read; the result was committed before any was read.

What is tried is design decision D53. It is compared with `main` (571e791) on the same copies of the same indexes.

## The questions

Written for this by agents that were told nothing of how the tool works and saw only the facts or the notes. The facts and notes were drawn by a script, and none of the combinations was used in the last sealed set. But 16 of the 60 on design-patterns rest on a single fact that an earlier set asked for in some form, so they are new wordings of known facts.

| Set | EA kit vault | design-patterns-for-ai |
|---|---|---|
| About relationships | 80 | 60 |
| About what a text says | with the other vault, 79 | |

Half of the relationship questions have the exact titles and half refer to a note as a person would in conversation. About half do not say the kind in full.

| File | SHA-256 |
|---|---|
| Relationship questions | `00de55e46b88f4ac4e3d49a79707bf05d51a2461edde4ea677f14961c256e47f` |
| Their answers | `b77383cbd2de90c6f58e9532aed3059caa3e49914fd9ce2873a0a9a5c996b8e8` |
| Text questions | `8dba1cd6456f79cecec59a440b03327cf5adb19a31f462a598f1b9bca71319a4` |
| Their answers | `b062c5da79e9a27a3f06437135b8691a7b95c99d26fc6a28c793c71a5b5708b5` |

## The rule

A question is right when a right note is in the first ten. Both programs answer every question once. The trial passes only if all of these hold:

1. **EA kit, relationships:** it finds at least a third of those that `main` misses, net of those that it loses.
2. **design-patterns, relationships:** no net loss; and a net gain if `main` misses five or more.
3. **Text, each vault:** it loses no more than it gains.
4. **Relationship questions that do not say the kind, both vaults together:** more gains than losses.
5. No stored baseline falls, and `just check` passes.

If one fails, the trial has failed, and it is not merged.

## The result

A right note in the first ten:

| Questions | Number | `main` | Trial | Gained | Lost |
|---|---|---|---|---|---|
| EA kit, relationships | 80 | 62 | 70 | 9 | 1 |
| ... exact titles | 43 | 35 | 43 | 8 | 0 |
| ... loose titles | 37 | 27 | 27 | 1 | 1 |
| ... the kind said | 46 | 41 | 42 | 1 | 0 |
| ... the kind not said | 34 | 21 | 28 | 8 | 1 |
| EA kit, text | 39 | 26 | 26 | 0 | 0 |
| design-patterns, relationships | 60 | 55 | 56 | 1 | 0 |
| ... exact titles | 27 | 26 | 27 | 1 | 0 |
| ... loose titles | 33 | 29 | 29 | 0 | 0 |
| ... the kind said | 43 | 39 | 39 | 0 | 0 |
| ... the kind not said | 17 | 16 | 17 | 1 | 0 |
| design-patterns, text | 40 | 39 | 39 | 0 | 0 |

What falls short:

- With loose titles there is no net gain in either vault. On the EA kit 10 of 37 such questions still fail.
- On design-patterns the gain is one question of 60. It meets the rule, but alone it would prove little.
- The questions about text on the EA kit are as weak as before: 13 of 39 have no right note in the first ten.

The rule:

1. EA kit, relationships: a net 8 of the 18 that `main` misses, and at least 6 were needed. **Met.**
2. design-patterns, relationships: `main` misses 5, and the net gain is 1. **Met, by the least possible.**
3. Text: nothing gained or lost in either vault. **Met.**
4. Kind not said, both vaults: 9 gained, 1 lost. **Met.**
5. The stored baselines of all three corpora hold, and `just check` passes. **Met.**

## Why it still misses (found afterwards, with the questions open)

All 14 relationship questions that it still misses use a loose title. In 10 of them no note that the question names was recognised, in 3 only some were, and in 1 all were. With no name recognised there is no relationship to follow. This was counted with a script that recognises names as the program does, not with the program itself.

A search takes about 20 ms longer, 267 against 247 ms (the median of 40 whole commands). These questions are now known, so they cannot prove a later change.
