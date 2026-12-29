# mif-retrieval-core

The types that the other `mif-retrieval-*` crates share, for search in
[MIF (Modeled Information Format)](https://mif-spec.dev) documents:

- `DocId`, `Scope`, and `Principal`: a document, the group it belongs to, and who asks.
- `Edge` and `read_edges`: the relationships that the frontmatter of a document states.
- `resolve_target`: the document that a relationship or a link points to.
- `Instant`, `Window`, and `parse_duration`: when a document holds.
- `DocMeta`, `Section`, and `Passage`: what an index keeps of a document.
- `Event`: a line of the log.

`mif-frontmatter` parses the documents. This crate reads and writes no files.

The program is [`mif-retrieval`](https://github.com/modeled-information-format/mif-rs/tree/main/crates/mif-retrieval-cli), and its
[documentation](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/index.md) says what it does. This crate is a part
of it. Its interface is made for the other parts, and can change in any release before 1.0.
The [design](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/specs/graph-rag/design.md) says how the parts fit
together.

## License

MIT
