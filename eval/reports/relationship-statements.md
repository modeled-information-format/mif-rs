# Relationships as statements: trial

**Outcome: not adopted.** Both trials below failed their rule on the EA kit, so the owner kept only what came before them (D53, the column "Names only"). The code of the trials is not in this repository's `main`.

**Status: FAILED. Run once, 2026-12-17 20:20 UTC, at c34dbc6. Three of the four rules are not met.** The sections "The questions" and "The rule" were committed before any of the new questions was run or read; the result was committed before any was read.

What is tried is design decision D54. It is compared with `main` (571e791) on copies of the same indexes, and the trial before it (D53) is shown beside it.

## The questions

270 questions by two agents that were told nothing of how the tool works and saw only the facts or the notes, which a script drew. None of the combinations was in the last two sets. But 27 of the 90 on design-patterns rest on a single fact that an earlier set asked for in some form.

| Set | EA kit vault | design-patterns-for-ai |
|---|---|---|
| Relationships, loose titles | 73 | 62 |
| Relationships, exact titles | 17 | 28 |
| What a text says | 45 | 45 |

A loose title is how a person would speak of a note: shortened, or described in other words. A question that does not say the kind counts every note that satisfies its facts as right, whatever its kind.

| File | SHA-256 |
|---|---|
| Relationship questions | `16c4f088452d1c847d114d1b4475fdad5a9289c4fe7289903873835ad54a254c` |
| Their answers | `cfab45e0a2aa1199b14e24acbef2963b6a1ef8a3cbc3d467856f555443f44278` |
| Text questions | `f4e02154f6cecd84f9203c5e63f71e676b4057fbe31873d3ff0552e2eee3fa82` |
| Their answers | `03deb0ca27867ee0ac2e5c670386fcf41467a8a3944d870abca0a56cc34c5bc0` |
| The script that scores them | `cf45187703254dfbcd56dcf34f9676ef0199592241ab663c7939c37ad3ce38df` |

## The rule

A question is right when a right note is in the first ten. The trial passes only if all of these hold:

1. **Loose titles, each vault by itself:** the net gain is at least a third of what `main` misses.
2. **Exact titles, each vault:** no net loss.
3. **Text, each vault:** no net loss.
4. No stored baseline falls, and `just check` passes.

The last rule was met by a design that gained nothing with loose titles. This one could not have been.

## The result

A right note in the first ten:

| Questions | Number | `main` | Names only (D53) | Statements (D54) | Gained and lost against `main` |
|---|---|---|---|---|---|
| EA kit, loose titles | 73 | 45 | 51 | 53 | +8 -0 |
| EA kit, exact titles | 17 | 14 | 17 | 17 | +3 -0 |
| EA kit, text | 45 | 33 | 33 | 36 | +3 -0 |
| design-patterns, loose titles | 62 | 47 | 47 | 54 | +7 -0 |
| design-patterns, exact titles | 28 | 28 | 28 | 28 | 0 |
| design-patterns, text | 45 | 39 | 39 | 37 | +0 -2 |

The rule:

1. Loose titles. EA kit: 8 of the 28 that `main` misses, and 10 were needed. **Not met.** design-patterns: 7 of 15, and 5 were needed. Met.
2. Exact titles: nothing lost. **Met.**
3. Text: the EA kit gains 3, design-patterns loses 2. **Not met.**
4. `just check` passes and the baselines of the fixture and of design-patterns hold, but that of the proving vault falls. **Not met.**

A breach: the proving baseline had already failed when the sealed run was started. The check before the run looked at `just check` and not at the stored baselines. They held for the commit before the review's fixes. One of those fixes, to the `neighbors` arm that no route uses, made it fall, and was undone afterwards.

What holds all the same: of the 180 relationship questions none was lost, and 18 were gained. On the EA kit 6 of the 8 gained with loose titles come from D53 already, and statements add 2; on design-patterns all 7 come from statements.

## Why it still misses (found afterwards, with the questions open)

28 questions with a loose title still fail, 20 on the EA kit and 8 on design-patterns.

- In 27 of them the right note is found, at places 11 to 50. Only one is not among the first 50.
- 19 of them ask for a note that has two relationships. Each note counts by its closest statement alone, so a note that fits both gets no more than one that fits either.
- The others mostly describe a note in other words, or name one with many relationships of the same type.

These questions are now known, so they cannot prove a later change.

# Second trial: credit for two relationships (D55)

**Status: FAILED. Run once, 2026-12-17 22:01 UTC, at 243897d. The EA kit fails both with loose titles and with text.** The questions and the rule were committed before the run, and this result before any question was read.

## What changed

- A note gets credit for two relationships at once, each matched with its own part of the question.
- Statements count more, and more gradually.
- When a question is rather about a text, the best five by text keep a place in the first ten.
- A part of a question that only says a date is ignored, and a short name counts in full when the question also says its relationship.
- A recognised name is never split. The review before the run asked for this, and the table was made again after it.

On the 936 questions known by now, a right note in the first ten:

| Questions | Number | Names only (D53) | First trial (D54) | This one |
|---|---|---|---|---|
| EA kit, loose titles | 110 | 78 | 84 | 89 |
| design-patterns, loose titles | 95 | 76 | 86 | 89 |
| EA kit, exact titles | 220 | 218 | 219 | 219 |
| design-patterns, exact titles | 115 | 115 | 115 | 115 |
| EA kit, text | 159 | 117 | 121 | 121 |
| design-patterns, text | 237 | 225 | 223 | 226 |

It was chosen on these, so they prove nothing. With loose titles both halves gain. On the EA kit's text questions it gains 10 and loses 6, so those can still go either way. Other settings came out within a few questions of these.

## The questions

257 new ones, made as before. Those about a text on design-patterns are fewer, because few of its notes are left that no earlier set used. 23 of the 90 relationship questions on design-patterns rest on a single fact that an earlier set asked for in some form.

| Set | EA kit vault | design-patterns-for-ai |
|---|---|---|
| Relationships, loose titles | 65 | 70 |
| Relationships, exact titles | 25 | 20 |
| What a text says | 45 | 32 |

| File | SHA-256 |
|---|---|
| Relationship questions | `5f4e7ef90bddde93d7f3cd7e18c7a9112d6a5ae8d8b53cb8a491078f988b7496` |
| Their answers | `24311d484e4215ad6c50a22a51a726ca4e92f930857a38d9a44b40ac10674f06` |
| Text questions | `76a38a92a42c68a2cb7f75d2457e4da874701588ff47646ab90dfc181c6f23ac` |
| Their answers | `cacaada13d6083b45e92e92783cacb567667e7bce8d2c4cb9ed71f077e2b52b1` |
| The script that scores them | `72b2928fbb4f0e4c19a4883b4e04a4075ae95e0c7110bd0caea2725fd0c17c96` |

The rule is the same as above, unchanged. The script now refuses to run unless every gate, the stored baselines included, has passed for exactly the program that is tested.

## The result

A right note in the first ten:

| Questions | Number | `main` | Names only (D53) | This trial (D55) | Gained and lost against `main` |
|---|---|---|---|---|---|
| EA kit, loose titles | 65 | 44 | 44 | 45 | +5 -4 |
| EA kit, exact titles | 25 | 22 | 24 | 25 | +3 -0 |
| EA kit, text | 45 | 39 | 39 | 37 | +1 -3 |
| design-patterns, loose titles | 70 | 59 | 59 | 67 | +8 -0 |
| design-patterns, exact titles | 20 | 20 | 20 | 20 | 0 |
| design-patterns, text | 32 | 27 | 27 | 27 | +2 -2 |

The rule:

1. Loose titles. EA kit: a net gain of 1, and 7 were needed. **Not met.** design-patterns: 8 of 11, and 4 were needed. Met.
2. Exact titles: nothing lost. **Met.**
3. Text: the EA kit loses 2. **Not met.** design-patterns loses nothing on balance. Met.
4. Every gate and every stored baseline holds. **Met.**

On the known questions the EA kit had gained 11 of 110 and lost none. On new ones that did not repeat, so that gain was mostly fitted to the known questions, although each half of them had shown it.

## What D53 did on three sets of new questions

A right note in the first ten, `main` against D53, over the runs of 19:13, 20:20 and 22:01 UTC:

| Questions | 19:13 | 20:20 | 22:01 | Together |
|---|---|---|---|---|
| EA kit, exact titles | 35 to 43 of 43 | 14 to 17 of 17 | 22 to 24 of 25 | 71 to 84 of 85 |
| EA kit, loose titles | 27 to 27 of 37 | 45 to 51 of 73 | 44 to 44 of 65 | 116 to 122 of 175 |

With loose titles only one run of three gained.
