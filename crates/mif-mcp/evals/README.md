# mif-mcp evaluation

<!-- Diátaxis: Reference -->

Ten questions that test whether a model can answer real questions with
`mif-mcp`'s tools alone, and the corpus they are asked about. The format is
the one the [mcp-builder](https://github.com/anthropics/skills/tree/main/skills/mcp-builder)
skill's evaluation guide specifies.

| Path | What it is |
| --- | --- |
| `evaluation.xml` | The ten question and answer pairs. Each answer is one value, checked by string comparison. |
| `corpus/` | The fixed documents the questions are about. |
| `../tests/evaluation.rs` | The test that works every answer out again from the tools. |

## The corpus

Invented records of a lighthouse station that does not exist. It holds no
real content and no personal data: keepers appear only as roles.

| Folder | Contents |
| --- | --- |
| `corpus/stations/` | Six valid level 3 documents that form a document set. Two relationship targets are no member of it. |
| `corpus/archive/` | Two documents: the target of one of those relationships, and a draft that shares its id with a `stations/` document. |
| `corpus/logbook/` | Eight entries at different levels, three of which are not valid MIF, and a `README.md` with no frontmatter. |
| `corpus/jsonld/` | Three JSON-LD documents. One only survives the round trip in the pre-projected shape. |
| `corpus/ontologies/` | Five ontology definitions. One extends an ontology that is not there. |

The documents that are not valid are that way on purpose. A whole-directory
validation of `corpus/` counts 16 documents, 3 of them failing at level 1.

Every answer depends on these files. Change one and
`cargo test -p mif-mcp --test evaluation` says which answer moved.

## Run the evaluation

The runner is `scripts/evaluation.py` in the mcp-builder skill. It starts the
server itself, asks a Claude model each question, and reports which answers
matched. It needs an `ANTHROPIC_API_KEY`.

1. Install `mif-mcp` and the runner's dependencies:

   ```bash
   cargo install --path crates/mif-mcp
   pip install -r <mcp-builder>/scripts/requirements.txt
   ```

2. From the repository root, run it with the corpus as the server's project
   folder, so that the relative paths in the questions resolve:

   ```bash
   python <mcp-builder>/scripts/evaluation.py crates/mif-mcp/evals/evaluation.xml \
     -t stdio -c mif-mcp -m claude-sonnet-5-6 \
     -e MIF_PROJECT_DIR="$PWD/crates/mif-mcp/evals/corpus" \
     -o evaluation-report.md
   ```

   Always name a model with `-m`. The runner's own default is a model that
   Anthropic has retired.

3. Read the accuracy and the model's feedback on each tool in
   `evaluation-report.md`.

To check only that the answers are still right, with no model and no key:

```bash
cargo test -p mif-mcp --test evaluation
```

That test checks that the file is well formed and has ten distinct questions,
and compares each answer, in order, with one it derives from tool calls. A
question added, removed or moved needs the same change in the test.

## What is not covered

Seven of the fifteen tools are exercised: `validate_mif_document`,
`validate_mif_corpus`, `check_document_set`, `emit_jsonld_document`,
`emit_markdown_document`, `roundtrip_mif_document` and
`resolve_ontology_reference`. The questions use the two `emit_` tools only
without `out`, so nothing is written.

The other eight are left out:

- `search_documents`, `find_similar_documents`, `get_passage` and
  `corpus_stats` read a vector store, which exists only after an ingest.
  Ingesting downloads the `all-MiniLM-L6-v2` embedding model on first use, so
  an answer would depend on the network and on a model's floating-point
  output, and could not be checked in CI. An evaluation question must also
  not rely on an earlier write.
- `resolve_identifier` has its tests in `../src/identifier.rs`. No question
  asks for it yet.
- `ingest_mif_document`, `ingest_mif_corpus` and `remove_document` write the
  store, and the guide allows only questions that read.

Ranking is covered by `mif-cli`'s `retrieval.rs` and `hybrid.rs` tests
instead. The skills, tasks and views the server also offers are protocol
features with their own tests in `../tests/skills_and_tasks.rs`; a question
and answer pair does not reach them.

No run of the model-driven evaluation is recorded here: the answers were
verified by calling the tools of `mif-mcp` 0.18.0 directly.
