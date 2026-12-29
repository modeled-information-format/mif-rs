# mif-retrieval-store

The index of `mif-retrieval`: one SQLite file, with its schema and migrations, the text of the
documents for full-text search, and their vectors for search by meaning. SQLite is built in.

`Index` opens or creates the file. Each search, and each read of documents, their text, their
relationships, or their changes, takes the `Principal` it is for, and gives only documents that
principal may see. Some things are not limited to a principal:

- `index_meta`, `change_log`, and `meanings` are about the index as a whole. `meanings` names
  every relationship type in use, and `change_log` says which builds are no longer kept, which
  depends on the changes of all documents. A program must not show what only they say.
- The ranking by words counts how common a word is in all documents. So the documents that a
  principal may not see can change the order of those found.
- `Writer`, which builds the index, reads all of it.

It is not the store of `mif-cli` and `mif-mcp`, which is `mif-store`, and neither reads the
files of the other.

The program is [`mif-retrieval`](https://github.com/modeled-information-format/mif-rs/tree/main/crates/mif-retrieval-cli), and its
[documentation](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/index.md) says what it does. This crate is a part
of it. Its interface is made for the other parts, and can change in any release before 1.0.
The [design](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/specs/graph-rag/design.md) says how the parts fit
together.

## License

MIT
