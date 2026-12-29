# Outside question sets

Two public question sets show that the pipeline runs end to end on data it was
not built for (Requirement 13.7). Their scores are reported and never gated,
and never used to adopt a stage. `just eval-sanity` runs them, and
`just eval-full` includes it.

| Set | Questions here | Documents | Licenses |
| --- | --- | --- | --- |
| [MultiHop-RAG](https://huggingface.co/datasets/yixuantt/MultiHopRAG) (Tang and Yang, 2024) | 200 of 2,556: 50 each of inference, comparison, temporal, and null | 609 news articles | Dataset ODC-BY 1.0; the articles belong to their publishers |
| [FRAMES](https://huggingface.co/datasets/google/frames-benchmark) (Krishna and others, 2024) | 100 of 824 | The 318 Wikipedia pages those questions name | Dataset Apache 2.0; Wikipedia text CC BY-SA 4.0 |

`gold/` holds the questions, changed only in form: each names its source
documents by an identifier made from the address. `sources.json` pins the
dataset files by revision and SHA-256, and each Wikipedia page by revision.
`fetch.py` downloads the documents into `corpus/`, which is not committed,
because the text is not ours to publish. The vectors beside them are
computed again when the documents, the questions, or `mif-embed` change.

The questions were chosen by the order of their SHA-256, so nobody picked them.
A FRAMES question was passed over when one of its pages no longer exists.

Read the FRAMES scores with care: the pages are stripped of most wiki markup by
simple rules, and they were revised after the questions were written.
