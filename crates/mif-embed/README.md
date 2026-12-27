# mif-embed

Local sentence-embedding inference for the [MIF (Modeled Information Format)](https://mif-spec.dev) ecosystem, via [`candle`](https://github.com/huggingface/candle).
[docs.rs](https://docs.rs/mif-embed) describes every item, with examples.

`Embedder` loads `sentence-transformers/all-MiniLM-L6-v2` (384-dimensional,
mean-pooled, L2-normalized sentence embeddings, exposed as `EMBEDDING_DIM`)
from the Hugging Face Hub on first use, caching the model files under the
cache folder (`mif_core::Folders`: `$XDG_CACHE_HOME/mif/models`) so later runs are
offline. Inference runs on CPU only.

`Embedder::load()` fetches (or loads from cache) `config.json`,
`tokenizer.json`, and `model.safetensors` for the model repo and builds a
CPU-only `candle` BERT model from them; `Embedder::embed(text)` tokenizes
`text`, runs it through the model, and returns a mean-pooled,
L2-normalized `Vec<f32>` of length `EMBEDDING_DIM`. The model reads at most 512
tokens: `embed` ignores the rest of a longer text without an error. Use
`embed_document` for a whole document, because it splits the text first. Construction is the
expensive step — reuse one `Embedder` across calls to `embed` rather than
reloading the model per call.

`passages::passages(jsonld, count_tokens)` splits the JSON-LD projection of
a MIF document into the `Passage`s to embed for it: first a summary passage
(the title, the entity name, the description, and the entity definition or
first statement), then the body split at headings of level 1 to 3. Each
section passage starts with the title and heading, holds at most
`PASSAGE_MAX_TOKENS` (256) tokens, and overlaps the passage before it by
`PASSAGE_OVERLAP_TOKENS` (32) when a section is split. Link targets, bare
URLs, `**Related:**` lines, table rule rows, and the `Relationships` and
`Navigation` sections are left out. `Embedder::passages(jsonld)` calls it
with the model's own tokenizer (`Embedder::token_count`), and
`Embedder::embed_passages(texts)` embeds the passage texts in batches,
returning one vector per text. `Embedder::embed_document(jsonld)` does both:
it returns one `EmbeddedPassage` per passage, the summary first, and is what
`mif-cli` and `mif-mcp` call to ingest a document.

Each `Passage` (and `EmbeddedPassage`) also carries its own text, without the
title and heading line and without the overlap, and a `Span`: where the
paragraphs and table rows that text came from sit in the document's body, as
character offsets (from 0, end exclusive, in Unicode scalar values) and lines
(from 1). The summary passage has no span. `passages::sections(jsonld)`
returns the body sections as they are written, heading line included, in the
order `Passage::section` indexes.

The model is cached in `mif_core::Folders::models()`, by default
`$XDG_CACHE_HOME/mif/models`. If no home folder is known and none is set,
`Embedder::load()` fails with `EmbedError::Folders` rather than falling
back to an ephemeral location, since a model re-fetched on every run would
defeat the point of caching. `EmbedError` covers the rest of the failure
surface — Hub client initialization, model file fetch, config/tokenizer/
weight loading, tokenization, and inference — and implements
`mif_problem::ToProblem` for RFC 9457 `application/problem+json` reporting.

## License

MIT
