# Finding what a question is about: the research, and a first test

**Status: a design study. Nothing here is built, and every question used was already known, so the figures prove nothing.**

The ranking of D52 and D53 was made by trial and error. Its approach, to start from the names that are recognised in a question, was not checked against the literature first. It should have been: a paper that the design already cites had measured it as the weaker way.

## What was read

| Source | How far it was read | What it says about this problem |
|---|---|---|
| HippoRAG 2, arXiv 2502.14802 | Ablation table and settings | Recall@5 averaged over three sets: 74.6 from recognised names, 87.1 from matching the question with whole relationships. Without its filter by a language model it is 86.4, so the gain does not need one. Without passages among the starting points it is 81.0 |
| DiFaR, arXiv 2305.12416 (ACL 2023) | Summary only | Embeds facts and finds the closest ones, without recognising names. Steps that depend on each other add up their errors. A reranker over facts helps further |
| STaRK, arXiv 2404.13207 | Results and discussion | Notes with text and relationships together: searching whole documents by meaning misses the relationships. Search by words is a strong baseline |
| mFAR, arXiv 2410.20056 (ICLR 2025) | Results and ablation | Scores each field apart and weights them by the question. Without that, the first result is right 34% of the time and not 44%. It needs training, which this project does not do |
| Fusion functions, arXiv 2210.11934 | Summary only | A weighted sum of scores does better than fusion by rank and needs few examples to tune. This project fuses by rank |
| Entity questions, arXiv 2109.08535 | Summary only | Search by meaning is weak on questions about rare names |

Their models are far larger than the one used here, and their questions are not these. The direction carries over, the figures do not.

## What was tested

Each authored relationship as a statement, "title, type, title", embedded and matched with the question and with each of its parts. How much closer the best statement is than the best passage says how far relationships count. A recognised title is evidence by its length: three words or more count fully, fewer hardly.

666 questions, a right note in the first ten. Variants were chosen on one half; the other half is a check, though both were looked at.

| Questions | Trial (D53) | With statements | Chosen half | Check half |
|---|---|---|---|---|
| EA kit, loose titles | 27 of 37 | 31 | 14 to 18 | 13 to 13 |
| design-patterns, loose titles | 29 of 33 | 32 | 15 to 18 | 14 to 14 |
| EA kit, exact titles | 201 of 203 | 202 | 101 to 102 | 100 to 100 |
| design-patterns, exact titles | 87 of 87 | 87 | 38 to 38 | 49 to 49 |
| EA kit, text | 84 of 114 | 84 | 48 to 48 | 36 to 36 |
| design-patterns, text | 186 of 192 | 185 | 97 to 96 | 89 to 89 |

**The whole gain on loose titles is in the half that the variant was chosen on.** The check half has 33 such questions, and this variant gained none there. Others gained up to 3 there and lost text questions or exact titles.

Cost: 12,969 statements on the EA kit, about two minutes to embed once, and about 20 MB in the index.
