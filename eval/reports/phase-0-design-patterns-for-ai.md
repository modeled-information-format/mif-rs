# Evaluation of `design-patterns-for-ai`

- Commit: `9739f104b4aac298c85076b93341bbb74baf100e`
- Gold set: `8335b7f395dc`
- Model: sentence-transformers/all-MiniLM-L6-v2
- Index: 200 documents, 6145 passages, 646 seconds and 90.4 MiB per 1,000 documents

## All questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| single-hop | 120 | bm25 | recall@10 | 0.879 | 0.838 to 0.917 | 0.917 | 0.000 | 0.000 | 1916 |
| single-hop | 120 | dense | recall@10 | 0.854 | 0.812 to 0.896 | 0.892 | 0.000 | 0.000 | 1914 |
| single-hop | 120 | hybrid | recall@10 | 0.929 | 0.896 to 0.958 | 0.950 | 0.000 | 0.000 | 1910 |
| multi-hop | 101 | bm25 | all-evidence-recall@10 | 0.356 | 0.267 to 0.446 | 0.743 | 0.000 | 0.000 | 1896 |
| multi-hop | 101 | dense | all-evidence-recall@10 | 0.287 | 0.198 to 0.376 | 0.709 | 0.000 | 0.000 | 1912 |
| multi-hop | 101 | hybrid | all-evidence-recall@10 | 0.396 | 0.297 to 0.495 | 0.774 | 0.000 | 0.000 | 1924 |
| aggregate | 75 | bm25 | recall@50 | 0.937 | 0.897 to 0.970 | 0.682 | 0.000 | 0.000 | 1901 |
| aggregate | 75 | dense | recall@50 | 0.709 | 0.647 to 0.769 | 0.470 | 0.000 | 0.000 | 1931 |
| aggregate | 75 | hybrid | recall@50 | 0.892 | 0.842 to 0.936 | 0.609 | 0.000 | 0.000 | 1913 |
| abstain | 120 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1907 |
| abstain | 120 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1919 |
| abstain | 120 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1909 |

## Held-out questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| single-hop | 36 | bm25 | recall@10 | 0.819 | 0.736 to 0.903 | 0.875 | 0.000 | 0.000 | 1912 |
| single-hop | 36 | dense | recall@10 | 0.806 | 0.722 to 0.889 | 0.875 | 0.000 | 0.000 | 1918 |
| single-hop | 36 | hybrid | recall@10 | 0.875 | 0.806 to 0.944 | 0.917 | 0.000 | 0.000 | 1900 |
| multi-hop | 36 | bm25 | all-evidence-recall@10 | 0.389 | 0.222 to 0.556 | 0.801 | 0.000 | 0.000 | 1902 |
| multi-hop | 36 | dense | all-evidence-recall@10 | 0.250 | 0.111 to 0.389 | 0.748 | 0.000 | 0.000 | 1909 |
| multi-hop | 36 | hybrid | all-evidence-recall@10 | 0.472 | 0.306 to 0.639 | 0.817 | 0.000 | 0.000 | 1925 |
| aggregate | 34 | bm25 | recall@50 | 0.917 | 0.842 to 0.978 | 0.630 | 0.000 | 0.000 | 1908 |
| aggregate | 34 | dense | recall@50 | 0.733 | 0.646 to 0.815 | 0.425 | 0.000 | 0.000 | 1929 |
| aggregate | 34 | hybrid | recall@50 | 0.914 | 0.837 to 0.977 | 0.545 | 0.000 | 0.000 | 1914 |
| abstain | 41 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1896 |
| abstain | 41 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1896 |
| abstain | 41 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1908 |

## Latency on macos aarch64

| Arm | Warm median | Warm p95 | Cold median | Cold p95 |
| --- | --- | --- | --- | --- |
| bm25 | 11 ms | 14 ms | 16 ms | 19 ms |
| dense | 26 ms | 27 ms | 51 ms | 53 ms |
| hybrid | 32 ms | 34 ms | 58 ms | 60 ms |

## Gates passed

- bm25, single-hop: no metric is worse than the baseline
- bm25, multi-hop: no metric is worse than the baseline
- bm25, aggregate: no metric is worse than the baseline
- bm25, abstain: no metric is worse than the baseline
- dense, single-hop: no metric is worse than the baseline
- dense, multi-hop: no metric is worse than the baseline
- dense, aggregate: no metric is worse than the baseline
- dense, abstain: no metric is worse than the baseline
- hybrid, single-hop: no metric is worse than the baseline
- hybrid, multi-hop: no metric is worse than the baseline
- hybrid, aggregate: no metric is worse than the baseline
- hybrid, abstain: no metric is worse than the baseline
