# Evaluation of `frames`

- Gold set: `d98816cbf59d`
- Model: sentence-transformers/all-MiniLM-L6-v2
- Index: 318 documents, 21407 passages, 178 seconds and 316.3 MiB per 1,000 documents

## All questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| multi-hop | 100 | auto | all-evidence-recall@10 | 0.850 | 0.780 to 0.920 | 0.982 | 0.000 | 0.000 | 7817 |
| multi-hop | 100 | bm25 | all-evidence-recall@10 | 0.700 | 0.610 to 0.790 | 0.977 | 0.000 | 0.000 | 7893 |
| multi-hop | 100 | dense | all-evidence-recall@10 | 0.760 | 0.670 to 0.840 | 0.982 | 0.000 | 0.000 | 7151 |
| multi-hop | 100 | graph | all-evidence-recall@10 | 0.850 | 0.780 to 0.920 | 0.982 | 0.000 | 0.000 | 7805 |
| multi-hop | 100 | graph-only | all-evidence-recall@10 | 0.050 | 0.010 to 0.100 | 0.238 | 0.000 | 0.000 | 183 |
| multi-hop | 100 | hybrid | all-evidence-recall@10 | 0.820 | 0.740 to 0.890 | 0.993 | 0.000 | 0.000 | 7675 |
| multi-hop | 100 | neighbors | all-evidence-recall@10 | 0.850 | 0.780 to 0.920 | 0.982 | 0.000 | 0.000 | 7807 |
| multi-hop | 100 | pipeline | all-evidence-recall@10 | 0.850 | 0.780 to 0.920 | 0.982 | 0.000 | 0.000 | 7807 |

## Held-out questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| multi-hop | 100 | auto | all-evidence-recall@10 | 0.850 | 0.780 to 0.920 | 0.982 | 0.000 | 0.000 | 7817 |
| multi-hop | 100 | bm25 | all-evidence-recall@10 | 0.700 | 0.610 to 0.790 | 0.977 | 0.000 | 0.000 | 7893 |
| multi-hop | 100 | dense | all-evidence-recall@10 | 0.760 | 0.670 to 0.840 | 0.982 | 0.000 | 0.000 | 7151 |
| multi-hop | 100 | graph | all-evidence-recall@10 | 0.850 | 0.780 to 0.920 | 0.982 | 0.000 | 0.000 | 7805 |
| multi-hop | 100 | graph-only | all-evidence-recall@10 | 0.050 | 0.010 to 0.100 | 0.238 | 0.000 | 0.000 | 183 |
| multi-hop | 100 | hybrid | all-evidence-recall@10 | 0.820 | 0.740 to 0.890 | 0.993 | 0.000 | 0.000 | 7675 |
| multi-hop | 100 | neighbors | all-evidence-recall@10 | 0.850 | 0.780 to 0.920 | 0.982 | 0.000 | 0.000 | 7807 |
| multi-hop | 100 | pipeline | all-evidence-recall@10 | 0.850 | 0.780 to 0.920 | 0.982 | 0.000 | 0.000 | 7807 |
