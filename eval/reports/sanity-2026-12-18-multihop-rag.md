# Evaluation of `multihop-rag`

- Gold set: `fccc0937586e`
- Model: sentence-transformers/all-MiniLM-L6-v2
- Index: 609 documents, 9551 passages, 56 seconds and 83.3 MiB per 1,000 documents

## All questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| multi-hop | 100 | auto | all-evidence-recall@10 | 0.590 | 0.490 to 0.690 | 0.983 | 0.000 | 0.000 | 7884 |
| multi-hop | 100 | bm25 | all-evidence-recall@10 | 0.630 | 0.540 to 0.730 | 0.963 | 0.000 | 0.000 | 7873 |
| multi-hop | 100 | dense | all-evidence-recall@10 | 0.500 | 0.400 to 0.600 | 0.956 | 0.000 | 0.000 | 7893 |
| multi-hop | 100 | graph | all-evidence-recall@10 | 0.590 | 0.490 to 0.690 | 0.983 | 0.000 | 0.000 | 7888 |
| multi-hop | 100 | graph-only | all-evidence-recall@10 | 0.000 | 0.000 to 0.000 | 0.000 | 0.000 | 0.000 | 0 |
| multi-hop | 100 | hybrid | all-evidence-recall@10 | 0.610 | 0.510 to 0.700 | 0.978 | 0.000 | 0.000 | 7902 |
| multi-hop | 100 | neighbors | all-evidence-recall@10 | 0.590 | 0.490 to 0.690 | 0.983 | 0.000 | 0.000 | 7881 |
| multi-hop | 100 | pipeline | all-evidence-recall@10 | 0.590 | 0.490 to 0.690 | 0.983 | 0.000 | 0.000 | 7881 |
| temporal | 50 | auto | all-evidence-recall@10 | 0.680 | 0.560 to 0.800 | 1.000 | 0.000 | 0.000 | 7852 |
| temporal | 50 | bm25 | all-evidence-recall@10 | 0.720 | 0.600 to 0.840 | 0.983 | 0.000 | 0.000 | 7889 |
| temporal | 50 | dense | all-evidence-recall@10 | 0.620 | 0.480 to 0.760 | 0.980 | 0.000 | 0.000 | 7888 |
| temporal | 50 | graph | all-evidence-recall@10 | 0.680 | 0.560 to 0.800 | 1.000 | 0.000 | 0.000 | 7854 |
| temporal | 50 | graph-only | all-evidence-recall@10 | 0.000 | 0.000 to 0.000 | 0.000 | 0.000 | 0.000 | 0 |
| temporal | 50 | hybrid | all-evidence-recall@10 | 0.700 | 0.560 to 0.820 | 1.000 | 0.000 | 0.000 | 7910 |
| temporal | 50 | neighbors | all-evidence-recall@10 | 0.680 | 0.560 to 0.800 | 1.000 | 0.000 | 0.000 | 7856 |
| temporal | 50 | pipeline | all-evidence-recall@10 | 0.680 | 0.560 to 0.800 | 1.000 | 0.000 | 0.000 | 7856 |
| abstain | 50 | auto | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7813 |
| abstain | 50 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7900 |
| abstain | 50 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7894 |
| abstain | 50 | graph | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7849 |
| abstain | 50 | graph-only | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 0 |
| abstain | 50 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7883 |
| abstain | 50 | neighbors | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7852 |
| abstain | 50 | pipeline | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7852 |

## Held-out questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| multi-hop | 100 | auto | all-evidence-recall@10 | 0.590 | 0.490 to 0.690 | 0.983 | 0.000 | 0.000 | 7884 |
| multi-hop | 100 | bm25 | all-evidence-recall@10 | 0.630 | 0.540 to 0.730 | 0.963 | 0.000 | 0.000 | 7873 |
| multi-hop | 100 | dense | all-evidence-recall@10 | 0.500 | 0.400 to 0.600 | 0.956 | 0.000 | 0.000 | 7893 |
| multi-hop | 100 | graph | all-evidence-recall@10 | 0.590 | 0.490 to 0.690 | 0.983 | 0.000 | 0.000 | 7888 |
| multi-hop | 100 | graph-only | all-evidence-recall@10 | 0.000 | 0.000 to 0.000 | 0.000 | 0.000 | 0.000 | 0 |
| multi-hop | 100 | hybrid | all-evidence-recall@10 | 0.610 | 0.510 to 0.700 | 0.978 | 0.000 | 0.000 | 7902 |
| multi-hop | 100 | neighbors | all-evidence-recall@10 | 0.590 | 0.490 to 0.690 | 0.983 | 0.000 | 0.000 | 7881 |
| multi-hop | 100 | pipeline | all-evidence-recall@10 | 0.590 | 0.490 to 0.690 | 0.983 | 0.000 | 0.000 | 7881 |
| temporal | 50 | auto | all-evidence-recall@10 | 0.680 | 0.560 to 0.800 | 1.000 | 0.000 | 0.000 | 7852 |
| temporal | 50 | bm25 | all-evidence-recall@10 | 0.720 | 0.600 to 0.840 | 0.983 | 0.000 | 0.000 | 7889 |
| temporal | 50 | dense | all-evidence-recall@10 | 0.620 | 0.480 to 0.760 | 0.980 | 0.000 | 0.000 | 7888 |
| temporal | 50 | graph | all-evidence-recall@10 | 0.680 | 0.560 to 0.800 | 1.000 | 0.000 | 0.000 | 7854 |
| temporal | 50 | graph-only | all-evidence-recall@10 | 0.000 | 0.000 to 0.000 | 0.000 | 0.000 | 0.000 | 0 |
| temporal | 50 | hybrid | all-evidence-recall@10 | 0.700 | 0.560 to 0.820 | 1.000 | 0.000 | 0.000 | 7910 |
| temporal | 50 | neighbors | all-evidence-recall@10 | 0.680 | 0.560 to 0.800 | 1.000 | 0.000 | 0.000 | 7856 |
| temporal | 50 | pipeline | all-evidence-recall@10 | 0.680 | 0.560 to 0.800 | 1.000 | 0.000 | 0.000 | 7856 |
| abstain | 50 | auto | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7813 |
| abstain | 50 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7900 |
| abstain | 50 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7894 |
| abstain | 50 | graph | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7849 |
| abstain | 50 | graph-only | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 0 |
| abstain | 50 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7883 |
| abstain | 50 | neighbors | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7852 |
| abstain | 50 | pipeline | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 7852 |
