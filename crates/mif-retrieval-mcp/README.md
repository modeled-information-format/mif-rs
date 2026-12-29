# mif-retrieval-mcp

The server of `mif-retrieval` for the
[Model Context Protocol (MCP)](https://modelcontextprotocol.io), over standard input and output.

An `Engine` answers eleven tools for one principal, from one index, and `serve_stdio` lets an MCP
client call them. The server also has resources, prompts, a skill, and a view of the graph.
Everything in an answer that comes from a document is under the key `untrusted`.

Only a program and `mif-retrieval-commands` may depend on this crate, because it holds the
parts of a server. `mif-mcp` is another server, for checking and storing MIF documents.

The program is [`mif-retrieval`](https://github.com/modeled-information-format/mif-rs/tree/main/crates/mif-retrieval-cli), and its
[documentation](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/index.md) says what it does. This crate is a part
of it. Its interface is made for the other parts, and can change in any release before 1.0.
The [design](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/specs/graph-rag/design.md) says how the parts fit
together.

## License

MIT
