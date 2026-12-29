# Evaluation of `design-patterns-for-ai`

- Commit: `9739f104b4aac298c85076b93341bbb74baf100e`
- Gold set: `8335b7f395dc`
- Model: sentence-transformers/all-MiniLM-L6-v2
- Index: 197 documents, 6117 passages, 88 seconds and 161.8 MiB per 1,000 documents

## All questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| single-hop | 120 | bm25 | recall@10 | 0.879 | 0.838 to 0.917 | 0.917 | 0.000 | 0.000 | 1916 |
| single-hop | 120 | dense | recall@10 | 0.854 | 0.812 to 0.896 | 0.892 | 0.000 | 0.000 | 1914 |
| single-hop | 120 | hybrid | recall@10 | 0.929 | 0.896 to 0.958 | 0.950 | 0.000 | 0.000 | 1910 |
| single-hop | 120 | pipeline | recall@10 | 0.950 | 0.921 to 0.975 | 0.967 | 0.000 | 0.000 | 1912 |
| multi-hop | 101 | bm25 | all-evidence-recall@10 | 0.356 | 0.267 to 0.446 | 0.743 | 0.000 | 0.000 | 1896 |
| multi-hop | 101 | dense | all-evidence-recall@10 | 0.287 | 0.198 to 0.376 | 0.709 | 0.000 | 0.000 | 1912 |
| multi-hop | 101 | hybrid | all-evidence-recall@10 | 0.396 | 0.297 to 0.495 | 0.774 | 0.000 | 0.000 | 1924 |
| multi-hop | 101 | pipeline | all-evidence-recall@10 | 0.436 | 0.337 to 0.535 | 0.814 | 0.000 | 0.000 | 1921 |
| aggregate | 75 | bm25 | recall@50 | 0.937 | 0.897 to 0.970 | 0.682 | 0.000 | 0.000 | 1901 |
| aggregate | 75 | dense | recall@50 | 0.709 | 0.647 to 0.769 | 0.470 | 0.000 | 0.000 | 1931 |
| aggregate | 75 | hybrid | recall@50 | 0.892 | 0.842 to 0.936 | 0.609 | 0.000 | 0.000 | 1913 |
| aggregate | 75 | pipeline | recall@50 | 0.987 | 0.969 to 0.999 | 0.757 | 0.000 | 0.000 | 1902 |
| abstain | 120 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1907 |
| abstain | 120 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1919 |
| abstain | 120 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1909 |
| abstain | 120 | pipeline | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1913 |

## Held-out questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| single-hop | 36 | bm25 | recall@10 | 0.819 | 0.736 to 0.903 | 0.875 | 0.000 | 0.000 | 1912 |
| single-hop | 36 | dense | recall@10 | 0.806 | 0.722 to 0.889 | 0.875 | 0.000 | 0.000 | 1918 |
| single-hop | 36 | hybrid | recall@10 | 0.875 | 0.806 to 0.944 | 0.917 | 0.000 | 0.000 | 1900 |
| single-hop | 36 | pipeline | recall@10 | 0.944 | 0.889 to 0.986 | 0.972 | 0.000 | 0.000 | 1935 |
| multi-hop | 36 | bm25 | all-evidence-recall@10 | 0.389 | 0.222 to 0.556 | 0.801 | 0.000 | 0.000 | 1902 |
| multi-hop | 36 | dense | all-evidence-recall@10 | 0.250 | 0.111 to 0.389 | 0.748 | 0.000 | 0.000 | 1909 |
| multi-hop | 36 | hybrid | all-evidence-recall@10 | 0.472 | 0.306 to 0.639 | 0.817 | 0.000 | 0.000 | 1925 |
| multi-hop | 36 | pipeline | all-evidence-recall@10 | 0.556 | 0.389 to 0.722 | 0.870 | 0.000 | 0.000 | 1916 |
| aggregate | 34 | bm25 | recall@50 | 0.917 | 0.842 to 0.978 | 0.630 | 0.000 | 0.000 | 1908 |
| aggregate | 34 | dense | recall@50 | 0.733 | 0.646 to 0.815 | 0.425 | 0.000 | 0.000 | 1929 |
| aggregate | 34 | hybrid | recall@50 | 0.914 | 0.837 to 0.977 | 0.545 | 0.000 | 0.000 | 1914 |
| aggregate | 34 | pipeline | recall@50 | 0.981 | 0.950 to 1.000 | 0.766 | 0.000 | 0.000 | 1895 |
| abstain | 41 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1896 |
| abstain | 41 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1896 |
| abstain | 41 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1908 |
| abstain | 41 | pipeline | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1905 |

## Latency on macos aarch64

| Arm | Warm median | Warm p95 | Cold median | Cold p95 |
| --- | --- | --- | --- | --- |
| bm25 | 17 ms | 20 ms | 22 ms | 25 ms |
| dense | 19 ms | 20 ms | 47 ms | 49 ms |
| hybrid | 25 ms | 27 ms | 52 ms | 55 ms |
| pipeline | 49 ms | 53 ms | 82 ms | 88 ms |

Warm median by stage, pipeline: dense 26.7 ms, embed 10.2 ms, fuse 0.0 ms, lexical 11.2 ms, understand 0.0 ms.

## Gates failed

- single-hop recall@10 +0.021 from hybrid, 8 better and 3 worse of 120, p = 0.113 (at least +0.02, p < 0.05)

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
- forbidden documents returned for 0 of 416 questions (0)
- evidence recall 0.861 over 296 questions (at least 0.8)
- warm p95 53 ms (at most 800 ms)
- index built in 88 s per 1,000 documents (at most 120 s)
