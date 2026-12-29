# Evaluation of `multihop-rag`

- Gold set: `fccc0937586e`
- Model: sentence-transformers/all-MiniLM-L6-v2
- Index: 609 documents, 9551 passages, 349 seconds and 51.5 MiB per 1,000 documents

## All questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| multi-hop | 100 | bm25 | all-evidence-recall@10 | 0.630 | 0.540 to 0.730 | 0.829 | 0.000 | 0.000 | 1907 |
| multi-hop | 100 | dense | all-evidence-recall@10 | 0.500 | 0.400 to 0.600 | 0.743 | 0.000 | 0.000 | 1885 |
| multi-hop | 100 | hybrid | all-evidence-recall@10 | 0.610 | 0.510 to 0.700 | 0.828 | 0.000 | 0.000 | 1890 |
| temporal | 50 | bm25 | all-evidence-recall@10 | 0.720 | 0.600 to 0.840 | 0.873 | 0.000 | 0.000 | 1900 |
| temporal | 50 | dense | all-evidence-recall@10 | 0.620 | 0.480 to 0.760 | 0.833 | 0.000 | 0.000 | 1899 |
| temporal | 50 | hybrid | all-evidence-recall@10 | 0.700 | 0.560 to 0.820 | 0.860 | 0.000 | 0.000 | 1900 |
| abstain | 50 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1901 |
| abstain | 50 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1906 |
| abstain | 50 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1897 |

## Held-out questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| multi-hop | 100 | bm25 | all-evidence-recall@10 | 0.630 | 0.540 to 0.730 | 0.829 | 0.000 | 0.000 | 1907 |
| multi-hop | 100 | dense | all-evidence-recall@10 | 0.500 | 0.400 to 0.600 | 0.743 | 0.000 | 0.000 | 1885 |
| multi-hop | 100 | hybrid | all-evidence-recall@10 | 0.610 | 0.510 to 0.700 | 0.828 | 0.000 | 0.000 | 1890 |
| temporal | 50 | bm25 | all-evidence-recall@10 | 0.720 | 0.600 to 0.840 | 0.873 | 0.000 | 0.000 | 1900 |
| temporal | 50 | dense | all-evidence-recall@10 | 0.620 | 0.480 to 0.760 | 0.833 | 0.000 | 0.000 | 1899 |
| temporal | 50 | hybrid | all-evidence-recall@10 | 0.700 | 0.560 to 0.820 | 0.860 | 0.000 | 0.000 | 1900 |
| abstain | 50 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1901 |
| abstain | 50 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1906 |
| abstain | 50 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1897 |
