# mif-retrieval-models

The two search models of `mif-retrieval`. An `Embedder` turns text into vectors, and a
`Reranker` scores how well a passage answers a question. Neither generates text.

Both run on this computer, with [`candle`](https://github.com/huggingface/candle).
`Models` lists them, each at one fixed commit of its repository on Hugging Face:

| Use | Models | Default |
| --- | --- | --- |
| Embedder | `all-MiniLM-L6-v2`, `gte-modernbert-base` | `all-MiniLM-L6-v2` |
| Reranker | `ms-marco-MiniLM-L-6-v2`, `Qwen3-Reranker-0.6B` | `ms-marco-MiniLM-L-6-v2` |

The first use of a model downloads it to the cache folder, which `mif-embed` uses too. Later
uses need no network. The models have licenses of their own.

The program is [`mif-retrieval`](https://github.com/modeled-information-format/mif-rs/tree/main/crates/mif-retrieval-cli), and its
[documentation](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/index.md) says what it does. This crate is a part
of it. Its interface is made for the other parts, and can change in any release before 1.0.
The [design](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/specs/graph-rag/design.md) says how the parts fit
together.

## License

MIT
