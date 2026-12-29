# mif-retrieval-ingest

Reads a folder of [MIF](https://mif-spec.dev) documents, and brings an index of `mif-retrieval`
up to date with it.

- `Reader` turns one Markdown file into a validated document without hidden content. It can
  also look for personal data, which is off unless the creator of the index turns it on.
- `Extractor` takes from it the metadata that the index keeps.
- `sections` and `split` divide the text into the passages that are searched.
- `Indexer` does all this for a folder, or for the documents of a release, and embeds only
  what changed. It reports each document that it leaves out, and why.

The program is [`mif-retrieval`](https://github.com/modeled-information-format/mif-rs/tree/main/crates/mif-retrieval-cli), and its
[documentation](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/index.md) says what it does. This crate is a part
of it. Its interface is made for the other parts, and can change in any release before 1.0.
The [design](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/specs/graph-rag/design.md) says how the parts fit
together.

## License

MIT
