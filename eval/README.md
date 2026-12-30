# Evaluation data

| Path | Holds |
| --- | --- |
| `allow-list.toml` | The edge types, wording, scopes, and exclusions the gold-set generator uses, per corpus |
| `gold.lock` | The commit each gold set was generated from, and the instant (`now`) its questions are asked at |
| `reviews/*.jsonl` | The owner's verdicts on sampled items; generating a set applies them |
| `gold/*.jsonl` | The gold sets, one item per line (`GoldItem` in `mif-retrieval-eval`) |
| `baselines/*.json` | Each item's score by arm, which later runs must not fall below, and the owner decision behind it |
| `cache/all-MiniLM-L6-v2-1110a243fdf4.bin` | The fixture's passages and vectors for arms 1 to 3, so that `just check` needs no model |
| `cache/all-MiniLM-L6-v2-1110a243fdf4.recorded` | What the models say about the passages of the pipeline: token counts, vectors, and reranking scores |
| `parity/compare.mjs` | Compares the plugin's answers with mif-retrieval's; see `docs/retrieval/reference/plugin-parity.md` |
| `parity/known-differences.json` | The questions that the two answer differently on purpose, each with the decision |
| `plugin.lock` | The Obsidian plugin commit that graph parity is measured against |
| `reports/` | Reports of runs; only those of phase gates and acceptance are committed |

## Running

`just eval-ci`, part of `just check`, scores arms 1 to 3 and the pipeline, with
and without a reranker, on the fixture from the cache, and holds them to the
fast gates. `just eval-cache` rewrites the cache after the fixture, its gold
set, the model, or how documents are split changes; a check fails until then.
A new version of `mif-embed` that changes none of these leaves the cache as it
is. Each cache file also holds what the model said about a few fixed texts.
`--reuse-vectors` and `just test-models` load the model and compare that with
what it says now, and split the documents again with its token counts.
`--reuse-vectors` says why when it computes the vectors again. `just check` and
CI load no model, so they cannot find that a new `mif-embed` or candle computes
other vectors with the same model: run `just test-models` by hand after moving
either. `just eval-full` embeds and scores the proving vault and the
pinned vault, measures latency, and writes `reports/`:

```sh
export MIF_RETRIEVAL_GOLD_CORPUS=/path/to/design-patterns-for-ai
export MIF_RETRIEVAL_PLUGIN_REPO=/path/to/obsidian-plugin
just eval-full
```

A run fails when any metric of an arm is clearly worse than its baseline on a
question type: when the 95% interval of the paired difference is wholly on the
worse side of zero. It also fails when the documents, questions, or model files
are not those of the baseline; owner verdicts do not count as a change. A
new baseline is recorded with `eval run --record-baseline "<owner decision>"`,
and only for a decision the owner has made.

## Regenerating

```sh
mif-retrieval eval generate --corpus fixtures/corpus --name fixture
mif-retrieval eval generate --corpus fixtures/proving/corpus --name proving
mif-retrieval eval generate --corpus ../design-patterns-for-ai
```

The last reads the commit in `gold.lock` from the checkout (or from
`MIF_RETRIEVAL_GOLD_CORPUS`), so uncommitted changes there have no effect. The
same inputs give the same bytes. A test fails when `gold/fixture.jsonl` or
`gold/proving.jsonl` does not match its corpus.

After a new commit in `gold.lock` or `plugin.lock`, write the known differences
from the plugin again. It needs `MIF_RETRIEVAL_GOLD_CORPUS` and
`MIF_RETRIEVAL_PLUGIN_REPO`:

```sh
just parity-record
```

## Reviewing

```sh
mif-retrieval eval review --name design-patterns-for-ai
mif-retrieval eval review --name design-patterns-for-ai --reject ID --note "why"
```

The first shows where the review stands. A set is accepted when at least 150
items are reviewed, 90% of them are accepted, and no question type has more
than 20% of its sample rejected. A rejected item leaves the set; a later verdict on it
brings it back. A verdict holds for the question, answer, and evidence that were
reviewed: when generating gives anything else, it no longer counts. The sample of
`design-patterns-for-ai` was checked item by item against the pinned commit by
the coding agent, and the owner accepted its recommended verdicts.

## How items are made

- Questions come from the typed edges in the allow-list that are valid at
  `now`, and from each document's definition. A hop is used only when it has
  one answer.
- An edge authored several times with different validity periods is one edge,
  valid in each of them.
- A question is dropped when the document it asks about has another edge of the
  same type to a document that no question may name (an excluded type or
  folder, a title two documents share, a dangling target): a reader could
  answer with that one. A list is dropped when such a document belongs in it.
- A bridge is dropped when an allowed edge joins its two ends directly, or when
  one of its steps leads every document of an entity type to one target: "the
  hub for the anti-pattern that ..." is the same page whichever it is.
- Bridge, comparison, and aggregation questions are dropped when the top BM25
  passage is the answer document or names every answer. Passages come from
  `mif_embed`, split with an estimate of four tokens to three words so that no
  model is needed.
- A template over `max_per_template` keeps items from each edge-type sequence
  in turn.
- Negative questions ask for an edge that a document's entity type usually
  has and this document does not, or for a two-edge path whose ends exist but
  do not meet.
- A temporal question's answer on its date differs from the answer at `now`.

## Limits to know when reading results

- **No temporal items for `design-patterns-for-ai`.** In the pinned commit no
  document has a `validUntil`, and every edge that changes over time is a
  `relates-to`. Temporal retrieval is measured on the proving vault instead:
  300 questions, 92 of them held out (design decision D33).
- **The proving vault is invented and regular.** Its documents of one type read
  alike, so its scores are for comparing arms, not for predicting how well
  retrieval does on real notes.
- **Temporal questions ask about the day a change took effect**, the hardest
  day to get right. None asks about a day in the middle of a period.
- **Split.** Requirement 13.6 puts every item with one edge-type sequence in
  one split. The design assigns splits within each template, which would let
  the same sequence land on both sides in two templates. Here a sequence keeps
  the split its first template gave it, so a template can hold out more or
  less than 30%.
- A definition question has no edges; its split key is
  `definition:<entity type>`.
- Negative questions are checked against edges only. Prose can still answer
  one, which the owner's review is there to catch.
