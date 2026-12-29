# Evaluation of `design-patterns-for-ai`

- Commit: `9739f104b4aac298c85076b93341bbb74baf100e`
- Gold set: `8335b7f395dc`
- Model: sentence-transformers/all-MiniLM-L6-v2
- Index: 197 documents, 6117 passages, 88 seconds and 165.2 MiB per 1,000 documents

## All questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| single-hop | 120 | auto | recall@10 | 0.958 | 0.933 to 0.979 | 0.950 | 0.000 | 0.000 | 1910 |
| single-hop | 120 | bm25 | recall@10 | 0.879 | 0.838 to 0.917 | 0.917 | 0.000 | 0.000 | 1916 |
| single-hop | 120 | dense | recall@10 | 0.854 | 0.812 to 0.896 | 0.892 | 0.000 | 0.000 | 1914 |
| single-hop | 120 | graph | recall@10 | 0.983 | 0.967 to 0.996 | 0.979 | 0.000 | 0.000 | 1914 |
| single-hop | 120 | graph-only | recall@10 | 0.975 | 0.954 to 0.992 | 0.967 | 0.000 | 0.000 | 1925 |
| single-hop | 120 | hybrid | recall@10 | 0.929 | 0.896 to 0.958 | 0.950 | 0.000 | 0.000 | 1910 |
| single-hop | 120 | neighbors | recall@10 | 0.988 | 0.971 to 1.000 | 0.971 | 0.000 | 0.000 | 1920 |
| single-hop | 120 | pipeline | recall@10 | 0.950 | 0.921 to 0.975 | 0.938 | 0.000 | 0.000 | 1909 |
| multi-hop | 101 | auto | all-evidence-recall@10 | 0.515 | 0.416 to 0.614 | 0.781 | 0.000 | 0.000 | 1917 |
| multi-hop | 101 | bm25 | all-evidence-recall@10 | 0.356 | 0.267 to 0.446 | 0.743 | 0.000 | 0.000 | 1896 |
| multi-hop | 101 | dense | all-evidence-recall@10 | 0.287 | 0.198 to 0.376 | 0.709 | 0.000 | 0.000 | 1912 |
| multi-hop | 101 | graph | all-evidence-recall@10 | 0.515 | 0.416 to 0.614 | 0.797 | 0.000 | 0.000 | 1918 |
| multi-hop | 101 | graph-only | all-evidence-recall@10 | 0.347 | 0.257 to 0.436 | 0.756 | 0.000 | 0.000 | 1909 |
| multi-hop | 101 | hybrid | all-evidence-recall@10 | 0.396 | 0.297 to 0.495 | 0.774 | 0.000 | 0.000 | 1924 |
| multi-hop | 101 | neighbors | all-evidence-recall@10 | 0.475 | 0.376 to 0.574 | 0.778 | 0.000 | 0.000 | 1918 |
| multi-hop | 101 | pipeline | all-evidence-recall@10 | 0.436 | 0.337 to 0.535 | 0.757 | 0.000 | 0.000 | 1910 |
| aggregate | 75 | auto | recall@50 | 0.987 | 0.969 to 0.999 | 0.701 | 0.000 | 0.000 | 1920 |
| aggregate | 75 | bm25 | recall@50 | 0.937 | 0.897 to 0.970 | 0.682 | 0.000 | 0.000 | 1901 |
| aggregate | 75 | dense | recall@50 | 0.709 | 0.647 to 0.769 | 0.470 | 0.000 | 0.000 | 1931 |
| aggregate | 75 | graph | recall@50 | 0.999 | 0.997 to 1.000 | 0.819 | 0.000 | 0.000 | 1919 |
| aggregate | 75 | graph-only | recall@50 | 1.000 | 1.000 to 1.000 | 0.892 | 0.000 | 0.000 | 1913 |
| aggregate | 75 | hybrid | recall@50 | 0.892 | 0.842 to 0.936 | 0.609 | 0.000 | 0.000 | 1913 |
| aggregate | 75 | neighbors | recall@50 | 0.990 | 0.969 to 1.000 | 0.930 | 0.000 | 0.000 | 1908 |
| aggregate | 75 | pipeline | recall@50 | 0.987 | 0.969 to 0.999 | 0.701 | 0.000 | 0.000 | 1920 |
| abstain | 120 | auto | abstention-accuracy | 0.808 | 0.733 to 0.875 | - | 0.000 | 0.000 | 1920 |
| abstain | 120 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1907 |
| abstain | 120 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1919 |
| abstain | 120 | graph | abstention-accuracy | 0.808 | 0.733 to 0.875 | - | 0.000 | 0.000 | 1921 |
| abstain | 120 | graph-only | abstention-accuracy | 0.808 | 0.733 to 0.875 | - | 0.000 | 0.000 | 1911 |
| abstain | 120 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1909 |
| abstain | 120 | neighbors | abstention-accuracy | 0.808 | 0.733 to 0.875 | - | 0.000 | 0.000 | 1924 |
| abstain | 120 | pipeline | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1915 |

## Held-out questions

| Type | Questions | Arm | Primary metric | Mean | 95% interval | Evidence recall | Leakage@10 | Leakage@50 | Context tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| single-hop | 36 | auto | recall@10 | 0.958 | 0.903 to 1.000 | 0.931 | 0.000 | 0.000 | 1901 |
| single-hop | 36 | bm25 | recall@10 | 0.819 | 0.736 to 0.903 | 0.875 | 0.000 | 0.000 | 1912 |
| single-hop | 36 | dense | recall@10 | 0.806 | 0.722 to 0.889 | 0.875 | 0.000 | 0.000 | 1918 |
| single-hop | 36 | graph | recall@10 | 0.986 | 0.958 to 1.000 | 0.986 | 0.000 | 0.000 | 1913 |
| single-hop | 36 | graph-only | recall@10 | 0.944 | 0.889 to 0.986 | 0.931 | 0.000 | 0.000 | 1933 |
| single-hop | 36 | hybrid | recall@10 | 0.875 | 0.806 to 0.944 | 0.917 | 0.000 | 0.000 | 1900 |
| single-hop | 36 | neighbors | recall@10 | 0.972 | 0.931 to 1.000 | 0.972 | 0.000 | 0.000 | 1920 |
| single-hop | 36 | pipeline | recall@10 | 0.944 | 0.889 to 0.986 | 0.917 | 0.000 | 0.000 | 1908 |
| multi-hop | 36 | auto | all-evidence-recall@10 | 0.750 | 0.611 to 0.889 | 0.882 | 0.000 | 0.000 | 1902 |
| multi-hop | 36 | bm25 | all-evidence-recall@10 | 0.389 | 0.222 to 0.556 | 0.801 | 0.000 | 0.000 | 1902 |
| multi-hop | 36 | dense | all-evidence-recall@10 | 0.250 | 0.111 to 0.389 | 0.748 | 0.000 | 0.000 | 1909 |
| multi-hop | 36 | graph | all-evidence-recall@10 | 0.750 | 0.611 to 0.889 | 0.882 | 0.000 | 0.000 | 1902 |
| multi-hop | 36 | graph-only | all-evidence-recall@10 | 0.444 | 0.278 to 0.611 | 0.812 | 0.000 | 0.000 | 1896 |
| multi-hop | 36 | hybrid | all-evidence-recall@10 | 0.472 | 0.306 to 0.639 | 0.817 | 0.000 | 0.000 | 1925 |
| multi-hop | 36 | neighbors | all-evidence-recall@10 | 0.722 | 0.556 to 0.861 | 0.861 | 0.000 | 0.000 | 1913 |
| multi-hop | 36 | pipeline | all-evidence-recall@10 | 0.556 | 0.389 to 0.722 | 0.826 | 0.000 | 0.000 | 1901 |
| aggregate | 34 | auto | recall@50 | 0.981 | 0.950 to 1.000 | 0.682 | 0.000 | 0.000 | 1928 |
| aggregate | 34 | bm25 | recall@50 | 0.917 | 0.842 to 0.978 | 0.630 | 0.000 | 0.000 | 1908 |
| aggregate | 34 | dense | recall@50 | 0.733 | 0.646 to 0.815 | 0.425 | 0.000 | 0.000 | 1929 |
| aggregate | 34 | graph | recall@50 | 0.998 | 0.994 to 1.000 | 0.809 | 0.000 | 0.000 | 1926 |
| aggregate | 34 | graph-only | recall@50 | 1.000 | 1.000 to 1.000 | 0.817 | 0.000 | 0.000 | 1917 |
| aggregate | 34 | hybrid | recall@50 | 0.914 | 0.837 to 0.977 | 0.545 | 0.000 | 0.000 | 1914 |
| aggregate | 34 | neighbors | recall@50 | 0.977 | 0.932 to 1.000 | 0.915 | 0.000 | 0.000 | 1914 |
| aggregate | 34 | pipeline | recall@50 | 0.981 | 0.950 to 1.000 | 0.682 | 0.000 | 0.000 | 1928 |
| abstain | 41 | auto | abstention-accuracy | 0.707 | 0.561 to 0.829 | - | 0.000 | 0.000 | 1927 |
| abstain | 41 | bm25 | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1896 |
| abstain | 41 | dense | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1896 |
| abstain | 41 | graph | abstention-accuracy | 0.707 | 0.561 to 0.829 | - | 0.000 | 0.000 | 1928 |
| abstain | 41 | graph-only | abstention-accuracy | 0.707 | 0.561 to 0.829 | - | 0.000 | 0.000 | 1898 |
| abstain | 41 | hybrid | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1908 |
| abstain | 41 | neighbors | abstention-accuracy | 0.707 | 0.561 to 0.829 | - | 0.000 | 0.000 | 1936 |
| abstain | 41 | pipeline | abstention-accuracy | 0.000 | 0.000 to 0.000 | - | 0.000 | 0.000 | 1910 |

## Latency on macos aarch64

| Arm | Warm median | Warm p95 | Cold median | Cold p95 |
| --- | --- | --- | --- | --- |
| bm25 | 19 ms | 23 ms | 20 ms | 30 ms |
| dense | 17 ms | 18 ms | 40 ms | 41 ms |
| hybrid | 23 ms | 26 ms | 47 ms | 49 ms |
| pipeline | 55 ms | 61 ms | 95 ms | 115 ms |
| neighbors | 65 ms | 69 ms | 96 ms | 105 ms |
| graph | 65 ms | 73 ms | 100 ms | 108 ms |
| graph-only | 66 ms | 71 ms | 97 ms | 106 ms |
| auto | 62 ms | 72 ms | 95 ms | 105 ms |

Warm median by stage, pipeline: dense 28.2 ms, embed 9.9 ms, fuse 0.0 ms, lexical 10.3 ms, understand 0.0 ms.

Warm median by stage, neighbors: dense 29.9 ms, embed 9.9 ms, graph 6.1 ms, lexical 10.4 ms, understand 0.6 ms.

Warm median by stage, graph: dense 28.3 ms, embed 9.9 ms, graph 8.0 ms, lexical 10.3 ms, understand 0.6 ms.

Warm median by stage, graph-only: dense 29.3 ms, embed 9.8 ms, graph 6.7 ms, lexical 10.4 ms, understand 0.6 ms.

Warm median by stage, auto: dense 28.2 ms, embed 9.9 ms, fuse 0.0 ms, graph 7.9 ms, lexical 10.3 ms, understand 0.6 ms.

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
- forbidden documents returned or reached in 0 of 3571 checks (0)
- graph: path correctness 0.900 over 50 questions (at least 0.8)
- evidence recall 0.829 over 296 questions (at least 0.8)
- abstention 0.808 over 120 questions without an answer (at least 0.8), 0.000 over 296 with one (at most 0.02)
- warm p95 72 ms (at most 800 ms)
- warm p95 1.19 times that of pipeline (at most 1.5)
- index built in 88 s per 1,000 documents (at most 120 s)
