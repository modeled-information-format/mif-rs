# Evaluation of `frames`

- Gold set: `d98816cbf59d`
- Model: sentence-transformers/all-MiniLM-L6-v2
- Index: 318 documents, 21405 passages, 1416 seconds and 197.2 MiB per 1,000 documents

## All questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| multi-hop | 100 | bm25 | all-evidence-recall@10 | 0.700 | 0.610 to 0.790 | 0.886 | 0.000 | 0.000 | 1905 |
| multi-hop | 100 | dense | all-evidence-recall@10 | 0.760 | 0.670 to 0.840 | 0.933 | 0.000 | 0.000 | 1910 |
| multi-hop | 100 | hybrid | all-evidence-recall@10 | 0.820 | 0.740 to 0.890 | 0.951 | 0.000 | 0.000 | 1911 |

## Held-out questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| multi-hop | 100 | bm25 | all-evidence-recall@10 | 0.700 | 0.610 to 0.790 | 0.886 | 0.000 | 0.000 | 1905 |
| multi-hop | 100 | dense | all-evidence-recall@10 | 0.760 | 0.670 to 0.840 | 0.933 | 0.000 | 0.000 | 1910 |
| multi-hop | 100 | hybrid | all-evidence-recall@10 | 0.820 | 0.740 to 0.890 | 0.951 | 0.000 | 0.000 | 1911 |
