# mif-retrieval-store

The index of `mif-retrieval`: one SQLite file, with its schema and migrations, the text of the
documents for full-text search, and their vectors for search by meaning. SQLite is built in.

`Index` opens or creates the file. Every search and every read takes the `Principal` it is for,
and gives only what that principal may see.

It is not the store of `mif-cli` and `mif-mcp`, which is `mif-store`, and neither reads the
files of the other.

The program is [`mif-retrieval`](https://github.com/modeled-information-format/mif-rs/tree/main/crates/mif-retrieval-cli), and its
[documentation](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/index.md) says what it does. This crate is a part
of it. Its interface is made for the other parts, and can change in any release before 1.0.
The [design](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/specs/graph-rag/design.md) says how the parts fit
together.

## License

MIT
