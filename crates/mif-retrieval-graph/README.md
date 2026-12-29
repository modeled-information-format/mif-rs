# mif-retrieval-graph

The graph that MIF documents form with their typed relationships, and the questions that it
answers exactly:

- the neighborhood of a document, and the shortest paths between two;
- the relationships of a document, and what is missing among them;
- what rests on a document that changed, and what changed over a period;
- whether the documents state what an answer says.

A `Graph` is loaded from an index for each question, for one principal and one instant.
`RankGraph` ranks documents by how near they are to where a question starts, by personalized
PageRank.

The program is [`mif-retrieval`](https://github.com/modeled-information-format/mif-rs/tree/main/crates/mif-retrieval-cli), and its
[documentation](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/index.md) says what it does. This crate is a part
of it. Its interface is made for the other parts, and can change in any release before 1.0.
The [design](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/specs/graph-rag/design.md) says how the parts fit
together.

## License

MIT
