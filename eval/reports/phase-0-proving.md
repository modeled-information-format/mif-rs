# Evaluation of `proving`

- Gold set: `2738aea46dbb`
- Model: sentence-transformers/all-MiniLM-L6-v2
- Index: 398 documents, 796 passages, 30 seconds and 6.6 MiB per 1,000 documents

## All questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| single-hop | 300 | bm25 | recall@10 | 0.782 | 0.752 to 0.810 | 0.908 | 0.140 | 0.363 | 1182 |
| single-hop | 300 | dense | recall@10 | 0.795 | 0.767 to 0.822 | 0.920 | 0.213 | 0.583 | 1115 |
| single-hop | 300 | hybrid | recall@10 | 0.778 | 0.750 to 0.807 | 0.927 | 0.143 | 0.530 | 1065 |
| multi-hop | 364 | bm25 | all-evidence-recall@10 | 0.016 | 0.005 to 0.030 | 0.625 | 0.055 | 0.371 | 1102 |
| multi-hop | 364 | dense | all-evidence-recall@10 | 0.033 | 0.016 to 0.052 | 0.660 | 0.184 | 0.371 | 1161 |
| multi-hop | 364 | hybrid | all-evidence-recall@10 | 0.027 | 0.011 to 0.047 | 0.680 | 0.096 | 0.374 | 1038 |
| aggregate | 67 | bm25 | recall@50 | 0.625 | 0.545 to 0.703 | 0.625 | 0.030 | 0.134 | 1076 |
| aggregate | 67 | dense | recall@50 | 0.560 | 0.484 to 0.637 | 0.560 | 0.358 | 0.597 | 1062 |
| aggregate | 67 | hybrid | recall@50 | 0.622 | 0.548 to 0.698 | 0.622 | 0.119 | 0.478 | 957 |
| temporal | 300 | bm25 | all-evidence-recall@10 | 0.417 | 0.360 to 0.473 | 0.784 | 0.273 | 0.590 | 1317 |
| temporal | 300 | dense | all-evidence-recall@10 | 0.360 | 0.307 to 0.413 | 0.713 | 0.280 | 0.617 | 1181 |
| temporal | 300 | hybrid | all-evidence-recall@10 | 0.383 | 0.330 to 0.440 | 0.785 | 0.347 | 0.657 | 1161 |
| abstain | 300 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.257 | 0.670 | 1398 |
| abstain | 300 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.233 | 0.573 | 1249 |
| abstain | 300 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.223 | 0.577 | 1165 |

## Held-out questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| single-hop | 94 | bm25 | recall@10 | 0.697 | 0.638 to 0.755 | 0.952 | 0.160 | 0.415 | 1115 |
| single-hop | 94 | dense | recall@10 | 0.707 | 0.660 to 0.755 | 0.888 | 0.266 | 0.766 | 1106 |
| single-hop | 94 | hybrid | recall@10 | 0.697 | 0.644 to 0.750 | 0.931 | 0.191 | 0.660 | 1029 |
| multi-hop | 118 | bm25 | all-evidence-recall@10 | 0.017 | 0.000 to 0.042 | 0.603 | 0.008 | 0.297 | 1094 |
| multi-hop | 118 | dense | all-evidence-recall@10 | 0.008 | 0.000 to 0.025 | 0.695 | 0.093 | 0.203 | 1204 |
| multi-hop | 118 | hybrid | all-evidence-recall@10 | 0.017 | 0.000 to 0.042 | 0.684 | 0.034 | 0.322 | 1076 |
| aggregate | 25 | bm25 | recall@50 | 0.525 | 0.412 to 0.647 | 0.525 | 0.040 | 0.280 | 1224 |
| aggregate | 25 | dense | recall@50 | 0.509 | 0.398 to 0.631 | 0.509 | 0.560 | 0.840 | 1022 |
| aggregate | 25 | hybrid | recall@50 | 0.546 | 0.433 to 0.665 | 0.546 | 0.240 | 0.800 | 929 |
| temporal | 92 | bm25 | all-evidence-recall@10 | 0.272 | 0.185 to 0.370 | 0.757 | 0.315 | 0.663 | 1324 |
| temporal | 92 | dense | all-evidence-recall@10 | 0.207 | 0.130 to 0.293 | 0.646 | 0.283 | 0.652 | 1134 |
| temporal | 92 | hybrid | all-evidence-recall@10 | 0.293 | 0.207 to 0.391 | 0.750 | 0.457 | 0.750 | 1142 |
| abstain | 100 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.450 | 0.850 | 1461 |
| abstain | 100 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.380 | 0.630 | 1170 |
| abstain | 100 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.370 | 0.680 | 1125 |

## Latency on macos aarch64

| Arm | Warm median | Warm p95 | Cold median | Cold p95 |
| --- | --- | --- | --- | --- |
| bm25 | 0 ms | 1 ms | 3 ms | 4 ms |
| dense | 20 ms | 20 ms | 45 ms | 46 ms |
| hybrid | 21 ms | 22 ms | 46 ms | 48 ms |

## Gates passed

- bm25, single-hop: no metric is worse than the baseline
- bm25, multi-hop: no metric is worse than the baseline
- bm25, aggregate: no metric is worse than the baseline
- bm25, temporal: no metric is worse than the baseline
- bm25, abstain: no metric is worse than the baseline
- dense, single-hop: no metric is worse than the baseline
- dense, multi-hop: no metric is worse than the baseline
- dense, aggregate: no metric is worse than the baseline
- dense, temporal: no metric is worse than the baseline
- dense, abstain: no metric is worse than the baseline
- hybrid, single-hop: no metric is worse than the baseline
- hybrid, multi-hop: no metric is worse than the baseline
- hybrid, aggregate: no metric is worse than the baseline
- hybrid, temporal: no metric is worse than the baseline
- hybrid, abstain: no metric is worse than the baseline
