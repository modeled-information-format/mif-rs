# Evaluation of `proving`

- Gold set: `2738aea46dbb`
- Model: sentence-transformers/all-MiniLM-L6-v2
- Index: 398 documents, 796 passages, 4 seconds and 9.9 MiB per 1,000 documents

## All questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| single-hop | 300 | auto | recall@10 | 0.917 | 0.895 to 0.937 | 0.997 | 0.000 | 0.000 | 1966 |
| single-hop | 300 | bm25 | recall@10 | 0.782 | 0.752 to 0.810 | 0.908 | 0.140 | 0.363 | 1182 |
| single-hop | 300 | dense | recall@10 | 0.795 | 0.767 to 0.822 | 0.920 | 0.213 | 0.583 | 1115 |
| single-hop | 300 | graph | recall@10 | 0.938 | 0.918 to 0.957 | 1.000 | 0.000 | 0.000 | 1966 |
| single-hop | 300 | graph-only | recall@10 | 1.000 | 1.000 to 1.000 | 1.000 | 0.000 | 0.000 | 1261 |
| single-hop | 300 | hybrid | recall@10 | 0.778 | 0.750 to 0.807 | 0.927 | 0.143 | 0.530 | 1065 |
| single-hop | 300 | neighbors | recall@10 | 0.812 | 0.773 to 0.848 | 1.000 | 0.000 | 0.000 | 1967 |
| single-hop | 300 | pipeline | recall@10 | 0.853 | 0.827 to 0.878 | 0.995 | 0.000 | 0.000 | 1966 |
| multi-hop | 364 | auto | all-evidence-recall@10 | 0.228 | 0.184 to 0.272 | 0.945 | 0.000 | 0.000 | 1957 |
| multi-hop | 364 | bm25 | all-evidence-recall@10 | 0.016 | 0.005 to 0.030 | 0.625 | 0.055 | 0.371 | 1102 |
| multi-hop | 364 | dense | all-evidence-recall@10 | 0.033 | 0.016 to 0.052 | 0.660 | 0.184 | 0.371 | 1161 |
| multi-hop | 364 | graph | all-evidence-recall@10 | 0.231 | 0.187 to 0.275 | 0.967 | 0.000 | 0.000 | 1957 |
| multi-hop | 364 | graph-only | all-evidence-recall@10 | 0.665 | 0.615 to 0.712 | 0.992 | 0.000 | 0.000 | 1433 |
| multi-hop | 364 | hybrid | all-evidence-recall@10 | 0.027 | 0.011 to 0.047 | 0.680 | 0.096 | 0.374 | 1038 |
| multi-hop | 364 | neighbors | all-evidence-recall@10 | 0.247 | 0.206 to 0.291 | 0.900 | 0.000 | 0.000 | 1957 |
| multi-hop | 364 | pipeline | all-evidence-recall@10 | 0.091 | 0.063 to 0.121 | 0.817 | 0.000 | 0.000 | 1950 |
| aggregate | 67 | auto | recall@50 | 0.796 | 0.730 to 0.858 | 0.796 | 0.000 | 0.000 | 1931 |
| aggregate | 67 | bm25 | recall@50 | 0.625 | 0.545 to 0.703 | 0.625 | 0.030 | 0.134 | 1076 |
| aggregate | 67 | dense | recall@50 | 0.560 | 0.484 to 0.637 | 0.560 | 0.358 | 0.597 | 1062 |
| aggregate | 67 | graph | recall@50 | 0.998 | 0.993 to 1.000 | 0.973 | 0.000 | 0.000 | 1956 |
| aggregate | 67 | graph-only | recall@50 | 1.000 | 1.000 to 1.000 | 1.000 | 0.000 | 0.000 | 1459 |
| aggregate | 67 | hybrid | recall@50 | 0.622 | 0.548 to 0.698 | 0.622 | 0.119 | 0.478 | 957 |
| aggregate | 67 | neighbors | recall@50 | 1.000 | 1.000 to 1.000 | 1.000 | 0.000 | 0.000 | 1973 |
| aggregate | 67 | pipeline | recall@50 | 0.796 | 0.730 to 0.858 | 0.796 | 0.000 | 0.000 | 1931 |
| temporal | 300 | auto | all-evidence-recall@10 | 0.733 | 0.683 to 0.783 | 0.992 | 0.000 | 0.000 | 1928 |
| temporal | 300 | bm25 | all-evidence-recall@10 | 0.417 | 0.360 to 0.473 | 0.784 | 0.273 | 0.590 | 1317 |
| temporal | 300 | dense | all-evidence-recall@10 | 0.360 | 0.307 to 0.413 | 0.713 | 0.280 | 0.617 | 1181 |
| temporal | 300 | graph | all-evidence-recall@10 | 0.733 | 0.683 to 0.783 | 0.992 | 0.000 | 0.000 | 1928 |
| temporal | 300 | graph-only | all-evidence-recall@10 | 0.993 | 0.983 to 1.000 | 1.000 | 0.000 | 0.000 | 917 |
| temporal | 300 | hybrid | all-evidence-recall@10 | 0.383 | 0.330 to 0.440 | 0.785 | 0.347 | 0.657 | 1161 |
| temporal | 300 | neighbors | all-evidence-recall@10 | 0.907 | 0.873 to 0.937 | 1.000 | 0.000 | 0.000 | 1913 |
| temporal | 300 | pipeline | all-evidence-recall@10 | 0.647 | 0.593 to 0.700 | 0.889 | 0.000 | 0.000 | 1903 |
| abstain | 300 | auto | abstention-accuracy | 1.000 | 1.000 to 1.000 | - | 0.000 | 0.000 | 1966 |
| abstain | 300 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.257 | 0.670 | 1398 |
| abstain | 300 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.233 | 0.573 | 1249 |
| abstain | 300 | graph | abstention-accuracy | 1.000 | 1.000 to 1.000 | - | 0.000 | 0.000 | 1966 |
| abstain | 300 | graph-only | abstention-accuracy | 1.000 | 1.000 to 1.000 | - | 0.000 | 0.000 | 1742 |
| abstain | 300 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.223 | 0.577 | 1165 |
| abstain | 300 | neighbors | abstention-accuracy | 1.000 | 1.000 to 1.000 | - | 0.000 | 0.000 | 1969 |
| abstain | 300 | pipeline | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1971 |

## Held-out questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| single-hop | 94 | auto | recall@10 | 0.878 | 0.835 to 0.920 | 1.000 | 0.000 | 0.000 | 1967 |
| single-hop | 94 | bm25 | recall@10 | 0.697 | 0.638 to 0.755 | 0.952 | 0.160 | 0.415 | 1115 |
| single-hop | 94 | dense | recall@10 | 0.707 | 0.660 to 0.755 | 0.888 | 0.266 | 0.766 | 1106 |
| single-hop | 94 | graph | recall@10 | 0.920 | 0.883 to 0.957 | 1.000 | 0.000 | 0.000 | 1970 |
| single-hop | 94 | graph-only | recall@10 | 1.000 | 1.000 to 1.000 | 1.000 | 0.000 | 0.000 | 1396 |
| single-hop | 94 | hybrid | recall@10 | 0.697 | 0.644 to 0.750 | 0.931 | 0.191 | 0.660 | 1029 |
| single-hop | 94 | neighbors | recall@10 | 0.771 | 0.702 to 0.835 | 1.000 | 0.000 | 0.000 | 1970 |
| single-hop | 94 | pipeline | recall@10 | 0.809 | 0.761 to 0.856 | 1.000 | 0.000 | 0.000 | 1970 |
| multi-hop | 118 | auto | all-evidence-recall@10 | 0.169 | 0.102 to 0.237 | 0.957 | 0.000 | 0.000 | 1949 |
| multi-hop | 118 | bm25 | all-evidence-recall@10 | 0.017 | 0.000 to 0.042 | 0.603 | 0.008 | 0.297 | 1094 |
| multi-hop | 118 | dense | all-evidence-recall@10 | 0.008 | 0.000 to 0.025 | 0.695 | 0.093 | 0.203 | 1204 |
| multi-hop | 118 | graph | all-evidence-recall@10 | 0.178 | 0.110 to 0.254 | 0.977 | 0.000 | 0.000 | 1949 |
| multi-hop | 118 | graph-only | all-evidence-recall@10 | 0.729 | 0.653 to 0.805 | 0.985 | 0.000 | 0.000 | 1625 |
| multi-hop | 118 | hybrid | all-evidence-recall@10 | 0.017 | 0.000 to 0.042 | 0.684 | 0.034 | 0.322 | 1076 |
| multi-hop | 118 | neighbors | all-evidence-recall@10 | 0.246 | 0.169 to 0.331 | 0.903 | 0.000 | 0.000 | 1959 |
| multi-hop | 118 | pipeline | all-evidence-recall@10 | 0.076 | 0.034 to 0.127 | 0.785 | 0.000 | 0.000 | 1954 |
| aggregate | 25 | auto | recall@50 | 0.827 | 0.713 to 0.927 | 0.827 | 0.000 | 0.000 | 1976 |
| aggregate | 25 | bm25 | recall@50 | 0.525 | 0.412 to 0.647 | 0.525 | 0.040 | 0.280 | 1224 |
| aggregate | 25 | dense | recall@50 | 0.509 | 0.398 to 0.631 | 0.509 | 0.560 | 0.840 | 1022 |
| aggregate | 25 | graph | recall@50 | 1.000 | 1.000 to 1.000 | 0.987 | 0.000 | 0.000 | 1972 |
| aggregate | 25 | graph-only | recall@50 | 1.000 | 1.000 to 1.000 | 1.000 | 0.000 | 0.000 | 1612 |
| aggregate | 25 | hybrid | recall@50 | 0.546 | 0.433 to 0.665 | 0.546 | 0.240 | 0.800 | 929 |
| aggregate | 25 | neighbors | recall@50 | 1.000 | 1.000 to 1.000 | 1.000 | 0.000 | 0.000 | 1977 |
| aggregate | 25 | pipeline | recall@50 | 0.827 | 0.713 to 0.927 | 0.827 | 0.000 | 0.000 | 1976 |
| temporal | 92 | auto | all-evidence-recall@10 | 0.696 | 0.598 to 0.783 | 1.000 | 0.000 | 0.000 | 1943 |
| temporal | 92 | bm25 | all-evidence-recall@10 | 0.272 | 0.185 to 0.370 | 0.757 | 0.315 | 0.663 | 1324 |
| temporal | 92 | dense | all-evidence-recall@10 | 0.207 | 0.130 to 0.293 | 0.646 | 0.283 | 0.652 | 1134 |
| temporal | 92 | graph | all-evidence-recall@10 | 0.696 | 0.598 to 0.783 | 1.000 | 0.000 | 0.000 | 1943 |
| temporal | 92 | graph-only | all-evidence-recall@10 | 0.978 | 0.946 to 1.000 | 1.000 | 0.000 | 0.000 | 1062 |
| temporal | 92 | hybrid | all-evidence-recall@10 | 0.293 | 0.207 to 0.391 | 0.750 | 0.457 | 0.750 | 1142 |
| temporal | 92 | neighbors | all-evidence-recall@10 | 0.783 | 0.696 to 0.859 | 1.000 | 0.000 | 0.000 | 1933 |
| temporal | 92 | pipeline | all-evidence-recall@10 | 0.587 | 0.489 to 0.685 | 0.876 | 0.000 | 0.000 | 1929 |
| abstain | 100 | auto | abstention-accuracy | 1.000 | 1.000 to 1.000 | - | 0.000 | 0.000 | 1961 |
| abstain | 100 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.450 | 0.850 | 1461 |
| abstain | 100 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.380 | 0.630 | 1170 |
| abstain | 100 | graph | abstention-accuracy | 1.000 | 1.000 to 1.000 | - | 0.000 | 0.000 | 1961 |
| abstain | 100 | graph-only | abstention-accuracy | 1.000 | 1.000 to 1.000 | - | 0.000 | 0.000 | 1709 |
| abstain | 100 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.370 | 0.680 | 1125 |
| abstain | 100 | neighbors | abstention-accuracy | 1.000 | 1.000 to 1.000 | - | 0.000 | 0.000 | 1963 |
| abstain | 100 | pipeline | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1964 |

## Latency on macos aarch64

| Arm | Warm median | Warm p95 | Cold median | Cold p95 |
| --- | --- | --- | --- | --- |
| bm25 | 0 ms | 0 ms | 3 ms | 4 ms |
| dense | 12 ms | 12 ms | 35 ms | 36 ms |
| hybrid | 13 ms | 13 ms | 35 ms | 36 ms |
| pipeline | 19 ms | 20 ms | 46 ms | 48 ms |
| neighbors | 23 ms | 25 ms | 51 ms | 52 ms |
| graph | 23 ms | 25 ms | 51 ms | 53 ms |
| graph-only | 21 ms | 24 ms | 48 ms | 52 ms |
| auto | 23 ms | 25 ms | 51 ms | 53 ms |

Warm median by stage, pipeline: dense 0.5 ms, embed 9.8 ms, fuse 0.0 ms, lexical 0.7 ms, understand 0.0 ms.

Warm median by stage, neighbors: dense 0.5 ms, embed 9.8 ms, graph 3.7 ms, lexical 0.8 ms, understand 0.7 ms.

Warm median by stage, graph: dense 0.5 ms, embed 9.8 ms, graph 3.8 ms, lexical 0.8 ms, understand 0.7 ms.

Warm median by stage, graph-only: dense 0.5 ms, embed 9.8 ms, graph 3.7 ms, lexical 0.8 ms, understand 0.7 ms.

Warm median by stage, auto: dense 0.5 ms, embed 9.7 ms, fuse 0.0 ms, graph 3.8 ms, lexical 0.8 ms, understand 0.7 ms.

## Gates failed

- pipeline, temporal: evidence-precision changed by -0.008 [-0.009, -0.007] from the baseline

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
- pipeline, single-hop: no metric is worse than the baseline
- pipeline, multi-hop: no metric is worse than the baseline
- pipeline, aggregate: no metric is worse than the baseline
- pipeline, abstain: no metric is worse than the baseline
- forbidden documents returned or reached in 0 of 11704 checks (0)
- graph: path correctness 1.000 over 160 questions (at least 0.8)
- evidence recall 0.964 over 1031 questions (at least 0.8)
- abstention 1.000 over 300 questions without an answer (at least 0.8), 0.000 over 1031 with one (at most 0.02)
- warm p95 25 ms (at most 800 ms)
- warm p95 1.27 times that of pipeline (at most 1.5)
- index built in 4 s per 1,000 documents (at most 120 s)
