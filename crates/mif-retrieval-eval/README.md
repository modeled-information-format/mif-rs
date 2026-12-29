# mif-retrieval-eval

The harness behind `mif-retrieval eval`, which measures how good the answers of
[`mif-retrieval`](https://github.com/modeled-information-format/mif-rs/tree/main/crates/mif-retrieval-cli)
are:

- `Corpus` and `generate`: a bundle of MIF documents, and the questions made from its relationships.
- `Arm` and `run_arm`: one way to search, and its answers to those questions.
- `Scores`, `summarize`, and `Baseline`: how good the answers are, and how they compare.
- `GateSet` and `Acceptance`: whether that is good enough.

This crate is made for that command alone, and is on crates.io because the program needs it there.
Its interface can change in any release before 1.0. Only the crate `mif-retrieval-cli` may depend on
it
([ADR-027](https://modeled-information-format.github.io/mif-rs/adr/adr-027-merge-mif-retrieval-into-mif-rs/)).

The questions and the baselines that it measures with are not in this package. They are in the
folder [`eval`](https://github.com/modeled-information-format/mif-rs/tree/main/eval) of the
repository, and some tests of this crate read them there. The
[design](https://github.com/modeled-information-format/mif-rs/blob/main/docs/retrieval/specs/graph-rag/design.md) says how the parts fit
together.

## License

MIT
