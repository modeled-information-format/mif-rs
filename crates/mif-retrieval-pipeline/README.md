# mif-retrieval-pipeline

One search of `mif-retrieval`, from a question to what an agent reads:

- `Searcher` ranks the documents that a principal may see, by words and by meaning, and only
  those that hold at the time that the question is about.
- `Routing` decides for which questions the graph of the documents is a third ranking.
- `Reranking` scores the best ones again with a second model, if it is turned on.
- `assemble` puts the passages found together, up to a number of tokens.

The program is [`mif-retrieval`](https://github.com/modeled-information-format/mif-rs/tree/main/crates/mif-retrieval-cli), and its
[documentation](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/index.md) says what it does. This crate is a part
of it. Its interface is made for the other parts, and can change in any release before 1.0.
The [design](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/specs/graph-rag/design.md) says how the parts fit
together.

## License

MIT
