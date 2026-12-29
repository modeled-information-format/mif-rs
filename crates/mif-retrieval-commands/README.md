# mif-retrieval-commands

The commands of mif-retrieval, for every program that offers them: `index`, `search`, `impact`,
`connect`, `changes`, `gaps`, `serve`, and `entities`. The program flattens `Command` into its own
`clap` subcommands, runs it with `Options`, and gets the answer or a problem back. The documentation
of the crate has an example. Its interface can change in any release before 1.0.

Only a program may depend on this crate, because it holds command-line code
([ADR-027](https://modeled-information-format.github.io/mif-rs/adr/adr-027-merge-mif-retrieval-into-mif-rs/)).

Part of the [mif-rs](https://github.com/modeled-information-format/mif-rs) workspace. See the
[design](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/specs/graph-rag/design.md) for its interfaces.

## License

MIT
