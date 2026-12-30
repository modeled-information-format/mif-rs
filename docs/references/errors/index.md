---
id: 3f164871-e832-4829-9de4-4c11e71ff4f2
type: semantic
created: '2026-07-03T19:29:05-04:00'
title: "Error reference"
description: "The RFC 9457 Problem Details catalog that every mif-rs crate emits."
---

The library crates `mif-core`, `mif-schema`, `mif-ontology`,
`mif-frontmatter`, `mif-embed`, and `mif-store`, the binaries `mif-cli` and
`mif-mcp`, and the `mif-retrieval-*` crates, with the binary `mif-retrieval`, map
their errors to an [RFC 9457](https://www.rfc-editor.org/rfc/rfc9457)
`application/problem+json` envelope via the shared `mif_problem` crate. Each
problem type gets a stable, versioned `type` URI of the form:

```text
https://modeled-information-format.github.io/mif-rs/references/errors/{slug}/{version}
```

That URI is dereferenceable: it resolves to the reference page documenting
that exact problem type, one page per `{slug}/{version}` pair below.

## Schema validation (`mif-schema`)

- [schema-compilation/v1](/mif-rs/references/errors/schema-compilation/v1/)
- [invalid-document/v1](/mif-rs/references/errors/invalid-document/v1/)
- [level-floor-violation/v1](/mif-rs/references/errors/level-floor-violation/v1/)
- [unsupported-level/v1](/mif-rs/references/errors/unsupported-level/v1/)

## Ontology resolution (`mif-ontology`)

- [mif-ontology-io/v1](/mif-rs/references/errors/mif-ontology-io/v1/)
- [invalid-yaml/v1](/mif-rs/references/errors/invalid-yaml/v1/)
- [invalid-ontology-definition/v1](/mif-rs/references/errors/invalid-ontology-definition/v1/)
- [ontology-metadata-mismatch/v1](/mif-rs/references/errors/ontology-metadata-mismatch/v1/)
- [ontology-not-found/v1](/mif-rs/references/errors/ontology-not-found/v1/)
- [ontology-check-failed/v1](/mif-rs/references/errors/ontology-check-failed/v1/)
- [ontology-extends-cycle/v1](/mif-rs/references/errors/ontology-extends-cycle/v1/)
- [trait-extends-cycle/v1](/mif-rs/references/errors/trait-extends-cycle/v1/)
- [calibration-invalid/v1](/mif-rs/references/errors/calibration-invalid/v1/)
- [unknown-entity-type/v1](/mif-rs/references/errors/unknown-entity-type/v1/)
- [entity-type-schema-unusable/v1](/mif-rs/references/errors/entity-type-schema-unusable/v1/)
- [duplicate-entity-type/v1](/mif-rs/references/errors/duplicate-entity-type/v1/)
- [duplicate-ontology-id/v1](/mif-rs/references/errors/duplicate-ontology-id/v1/)

## Frontmatter projection (`mif-frontmatter`)

- [missing-frontmatter/v1](/mif-rs/references/errors/missing-frontmatter/v1/)
- [invalid-frontmatter-yaml/v1](/mif-rs/references/errors/invalid-frontmatter-yaml/v1/)
- [frontmatter-not-a-mapping/v1](/mif-rs/references/errors/frontmatter-not-a-mapping/v1/)
- [yaml-serialization-failure/v1](/mif-rs/references/errors/yaml-serialization-failure/v1/)
- [field-json-conversion-failure/v1](/mif-rs/references/errors/field-json-conversion-failure/v1/)
- [field-yaml-conversion-failure/v1](/mif-rs/references/errors/field-yaml-conversion-failure/v1/)
- [field-not-a-string/v1](/mif-rs/references/errors/field-not-a-string/v1/)
- [jsonld-not-an-object/v1](/mif-rs/references/errors/jsonld-not-an-object/v1/)
- [json-roundtrip-failure/v1](/mif-rs/references/errors/json-roundtrip-failure/v1/)
- [roundtrip-drift/v1](/mif-rs/references/errors/roundtrip-drift/v1/)
- [unknown-frontmatter-shape/v1](/mif-rs/references/errors/unknown-frontmatter-shape/v1/)

## Folders (`mif-core`)

- [no-home-folder/v1](/mif-rs/references/errors/no-home-folder/v1/)
- [user-config-invalid/v1](/mif-rs/references/errors/user-config-invalid/v1/)
- [current-dir-unavailable/v1](/mif-rs/references/errors/current-dir-unavailable/v1/)
- [earlier-store-unused/v1](/mif-rs/references/errors/earlier-store-unused/v1/)
- [nothing-stored/v1](/mif-rs/references/errors/nothing-stored/v1/)
- [no-project-folder/v1](/mif-rs/references/errors/no-project-folder/v1/)

## Bundles (`mif-core`)

- [bundle-config-invalid/v1](/mif-rs/references/errors/bundle-config-invalid/v1/)

## Embedding (`mif-embed`)

- [no-cache-dir/v1](/mif-rs/references/errors/no-cache-dir/v1/) (retired: 0.15.x and earlier; now `no-home-folder/v1`)
- [hub-client-init-failure/v1](/mif-rs/references/errors/hub-client-init-failure/v1/)
- [model-fetch-failure/v1](/mif-rs/references/errors/model-fetch-failure/v1/)
- [read-cached-model-file-failure/v1](/mif-rs/references/errors/read-cached-model-file-failure/v1/)
- [invalid-model-config/v1](/mif-rs/references/errors/invalid-model-config/v1/)
- [load-tokenizer-failure/v1](/mif-rs/references/errors/load-tokenizer-failure/v1/)
- [load-model-weights-failure/v1](/mif-rs/references/errors/load-model-weights-failure/v1/)
- [tokenize-failure/v1](/mif-rs/references/errors/tokenize-failure/v1/)
- [inference-failure/v1](/mif-rs/references/errors/inference-failure/v1/)

## Vector store (`mif-store`)

- [missing-parent-dir/v1](/mif-rs/references/errors/missing-parent-dir/v1/)
- [store-not-found/v1](/mif-rs/references/errors/store-not-found/v1/)
- [open-database-failure/v1](/mif-rs/references/errors/open-database-failure/v1/)
- [sqlite-query-failure/v1](/mif-rs/references/errors/sqlite-query-failure/v1/)
- [dimension-too-large/v1](/mif-rs/references/errors/dimension-too-large/v1/)
- [corrupt-dimension/v1](/mif-rs/references/errors/corrupt-dimension/v1/)
- [vector-blob-mismatch/v1](/mif-rs/references/errors/vector-blob-mismatch/v1/)
- [multi-root-operation-failure/v1](/mif-rs/references/errors/multi-root-operation-failure/v1/)

## CLI and MCP server (`mif-cli`, `mif-mcp`)

The problem types listed here are unique to `mif-cli`/`mif-mcp`, and each is
defined **per binary** with its own `mif-cli-*`/`mif-mcp-*` prefixed slug — `mif-cli` and `mif-mcp` never
share a slug with each other or with `mif-ontology` (which defines its own
separate `mif-ontology-io` problem type for a file that cannot be read; see [mif-ontology-io/v1](/mif-rs/references/errors/mif-ontology-io/v1/)
above). Every other failure they report delegates verbatim to the wrapped
library crate's own problem type. One adds to the detail: an error that ends
`ingest_mif_corpus` also says what had become of the documents before it.

- [mif-cli-invalid-json/v1](/mif-rs/references/errors/mif-cli-invalid-json/v1/)
- [mif-mcp-invalid-json/v1](/mif-rs/references/errors/mif-mcp-invalid-json/v1/)
- [mif-cli-document-not-found/v1](/mif-rs/references/errors/mif-cli-document-not-found/v1/)
- [mif-cli-documents-not-checked/v1](/mif-rs/references/errors/mif-cli-documents-not-checked/v1/)
- [mif-mcp-document-not-found/v1](/mif-rs/references/errors/mif-mcp-document-not-found/v1/)
- [mif-cli-no-bundle/v1](/mif-rs/references/errors/mif-cli-no-bundle/v1/)
- [mif-mcp-no-bundle/v1](/mif-rs/references/errors/mif-mcp-no-bundle/v1/)
- [mif-cli-io/v1](/mif-rs/references/errors/mif-cli-io/v1/)
- [mif-mcp-io/v1](/mif-rs/references/errors/mif-mcp-io/v1/)
- [mif-cli-write-failure/v1](/mif-rs/references/errors/mif-cli-write-failure/v1/)
- [mif-mcp-write-failure/v1](/mif-rs/references/errors/mif-mcp-write-failure/v1/)
- [mif-cli-json-serialize-failure/v1](/mif-rs/references/errors/mif-cli-json-serialize-failure/v1/)
- [mif-mcp-json-serialize-failure/v1](/mif-rs/references/errors/mif-mcp-json-serialize-failure/v1/)
- [mif-cli-duplicate-id/v1](/mif-rs/references/errors/mif-cli-duplicate-id/v1/)
- [mif-mcp-duplicate-id/v1](/mif-rs/references/errors/mif-mcp-duplicate-id/v1/)
- [mif-cli-ingest-batch-failed/v1](/mif-rs/references/errors/mif-cli-ingest-batch-failed/v1/)
- [mif-cli-prune-empty-root/v1](/mif-rs/references/errors/mif-cli-prune-empty-root/v1/)
- [mif-cli-unclear-document/v1](/mif-rs/references/errors/mif-cli-unclear-document/v1/)
- [mif-cli-section-not-found/v1](/mif-rs/references/errors/mif-cli-section-not-found/v1/)
- [mif-mcp-section-not-found/v1](/mif-rs/references/errors/mif-mcp-section-not-found/v1/)
- [mif-mcp-invalid-arguments/v1](/mif-rs/references/errors/mif-mcp-invalid-arguments/v1/)
- [mif-mcp-no-project/v1](/mif-rs/references/errors/mif-mcp-no-project/v1/)
- [mif-mcp-outside-project/v1](/mif-rs/references/errors/mif-mcp-outside-project/v1/)
- [mif-mcp-unfinished/v1](/mif-rs/references/errors/mif-mcp-unfinished/v1/)
- [mif-cli-invalid-ignore-pattern/v1](/mif-rs/references/errors/mif-cli-invalid-ignore-pattern/v1/)

## Retrieval: documents and identifiers (`mif-retrieval-core`)

- [mif-retrieval-core-invalid-doc-id/v1](/mif-rs/references/errors/mif-retrieval-core-invalid-doc-id/v1/)
- [invalid-scope/v1](/mif-rs/references/errors/invalid-scope/v1/)
- [mif-retrieval-core-invalid-instant/v1](/mif-rs/references/errors/mif-retrieval-core-invalid-instant/v1/)
- [mif-retrieval-core-invalid-document/v1](/mif-rs/references/errors/mif-retrieval-core-invalid-document/v1/)

## Retrieval: search models (`mif-retrieval-models`)

- [mif-retrieval-models-config/v1](/mif-rs/references/errors/mif-retrieval-models-config/v1/)
- [mif-retrieval-models-no-cache-dir/v1](/mif-rs/references/errors/mif-retrieval-models-no-cache-dir/v1/)
- [mif-retrieval-models-fetch/v1](/mif-rs/references/errors/mif-retrieval-models-fetch/v1/)
- [mif-retrieval-models-files/v1](/mif-rs/references/errors/mif-retrieval-models-files/v1/)
- [mif-retrieval-models-failed/v1](/mif-rs/references/errors/mif-retrieval-models-failed/v1/)

## Retrieval: indexing (`mif-retrieval-ingest`)

- [mif-retrieval-ingest-invalid-bundle-config/v1](/mif-rs/references/errors/mif-retrieval-ingest-invalid-bundle-config/v1/)
- [mif-retrieval-ingest-duplicate-id/v1](/mif-rs/references/errors/mif-retrieval-ingest-duplicate-id/v1/)
- [mif-retrieval-ingest-unreadable/v1](/mif-rs/references/errors/mif-retrieval-ingest-unreadable/v1/)
- [mif-retrieval-ingest-no-merge/v1](/mif-rs/references/errors/mif-retrieval-ingest-no-merge/v1/)
- [mif-retrieval-ingest-symbolic-link/v1](/mif-rs/references/errors/mif-retrieval-ingest-symbolic-link/v1/)
- [mif-retrieval-ingest-no-documents/v1](/mif-rs/references/errors/mif-retrieval-ingest-no-documents/v1/)
- [mif-retrieval-ingest-not-loaded/v1](/mif-rs/references/errors/mif-retrieval-ingest-not-loaded/v1/)
- [mif-retrieval-ingest-path-taken/v1](/mif-rs/references/errors/mif-retrieval-ingest-path-taken/v1/)
- [no-scope/v1](/mif-rs/references/errors/no-scope/v1/)
- [invalid-scopes/v1](/mif-rs/references/errors/invalid-scopes/v1/)
- [mif-retrieval-ingest-invalid-mif/v1](/mif-rs/references/errors/mif-retrieval-ingest-invalid-mif/v1/)
- [personal-data/v1](/mif-rs/references/errors/personal-data/v1/)

## Retrieval: the index (`mif-retrieval-store`)

- [index-create/v1](/mif-rs/references/errors/index-create/v1/)
- [index-open/v1](/mif-rs/references/errors/index-open/v1/)
- [mif-retrieval-store-schema-too-new/v1](/mif-rs/references/errors/mif-retrieval-store-schema-too-new/v1/)
- [not-an-index/v1](/mif-rs/references/errors/not-an-index/v1/)
- [mif-retrieval-store-duplicate-id/v1](/mif-rs/references/errors/mif-retrieval-store-duplicate-id/v1/)
- [mif-retrieval-store-model-mismatch/v1](/mif-rs/references/errors/mif-retrieval-store-model-mismatch/v1/)
- [mif-retrieval-store-vectors/v1](/mif-rs/references/errors/mif-retrieval-store-vectors/v1/)
- [index-damaged/v1](/mif-rs/references/errors/index-damaged/v1/)
- [mif-retrieval-store-sqlite/v1](/mif-rs/references/errors/mif-retrieval-store-sqlite/v1/)

## Retrieval: the graph (`mif-retrieval-graph`)

- [mif-retrieval-graph-no-document/v1](/mif-rs/references/errors/mif-retrieval-graph-no-document/v1/)
- [graph-query/v1](/mif-rs/references/errors/graph-query/v1/)

## Retrieval: search (`mif-retrieval-pipeline`)

- [invalid-routing/v1](/mif-rs/references/errors/invalid-routing/v1/)
- [mif-retrieval-pipeline-stopped/v1](/mif-rs/references/errors/mif-retrieval-pipeline-stopped/v1/)

## Retrieval: MCP server (`mif-retrieval-mcp`)

- [mif-retrieval-mcp-invalid-argument/v1](/mif-rs/references/errors/mif-retrieval-mcp-invalid-argument/v1/)
- [mif-retrieval-mcp-no-document/v1](/mif-rs/references/errors/mif-retrieval-mcp-no-document/v1/)
- [mif-retrieval-mcp-changed/v1](/mif-rs/references/errors/mif-retrieval-mcp-changed/v1/)
- [mif-retrieval-mcp-too-many-requests/v1](/mif-rs/references/errors/mif-retrieval-mcp-too-many-requests/v1/)
- [mif-retrieval-mcp-cancelled/v1](/mif-rs/references/errors/mif-retrieval-mcp-cancelled/v1/)
- [mif-retrieval-mcp-internal-error/v1](/mif-rs/references/errors/mif-retrieval-mcp-internal-error/v1/)
- [mif-retrieval-mcp-serve/v1](/mif-rs/references/errors/mif-retrieval-mcp-serve/v1/)
- [reranker-unavailable/v1](/mif-rs/references/errors/reranker-unavailable/v1/)

## Retrieval: evaluation (`mif-retrieval-eval`)

- [mif-retrieval-eval-io/v1](/mif-rs/references/errors/mif-retrieval-eval-io/v1/)
- [mif-retrieval-eval-invalid-corpus/v1](/mif-rs/references/errors/mif-retrieval-eval-invalid-corpus/v1/)
- [mif-retrieval-eval-invalid-config/v1](/mif-rs/references/errors/mif-retrieval-eval-invalid-config/v1/)
- [mif-retrieval-eval-sqlite/v1](/mif-rs/references/errors/mif-retrieval-eval-sqlite/v1/)
- [mif-retrieval-eval-model/v1](/mif-rs/references/errors/mif-retrieval-eval-model/v1/)
- [mif-retrieval-eval-store/v1](/mif-rs/references/errors/mif-retrieval-eval-store/v1/)
- [mif-retrieval-eval-gate/v1](/mif-rs/references/errors/mif-retrieval-eval-gate/v1/)
- [mif-retrieval-eval-served/v1](/mif-rs/references/errors/mif-retrieval-eval-served/v1/)
- [mif-retrieval-eval-git/v1](/mif-rs/references/errors/mif-retrieval-eval-git/v1/)

## Retrieval: command line (`mif-retrieval-commands`)

- [mif-retrieval-commands-invalid-config/v1](/mif-rs/references/errors/mif-retrieval-commands-invalid-config/v1/)

## Retired: research-harness engine (`mif-rh`)

`mif-rh` is retired, and 0.19.1 is its last release. These pages stay because
every released version links to them. It was the compiled research-harness
ontology engine — deterministic
`resolve()`/`review()`, the hypothesis layer (`suggest_type()`, the
`FindingIndex`, the suggestion queue), and confidence calibration. Three of
its `MifRhError` variants (`Ontology`, `Frontmatter`, `Embed`) wrapped and
delegated verbatim to `mif-ontology`/`mif-frontmatter`/`mif-embed`'s own
problem types rather than defining their own — those wrapped variants are
not listed again below.

- [git-command-failed/v1](/mif-rs/references/errors/git-command-failed/v1/)
- [finding-io/v1](/mif-rs/references/errors/finding-io/v1/)
- [finding-invalid-json/v1](/mif-rs/references/errors/finding-invalid-json/v1/)
- [mif-rh-io/v1](/mif-rs/references/errors/mif-rh-io/v1/)
- [mif-rh-invalid-json/v1](/mif-rs/references/errors/mif-rh-invalid-json/v1/)
- [json-serialize-failure/v1](/mif-rs/references/errors/json-serialize-failure/v1/)
- [ontology-pack-invalid-yaml/v1](/mif-rs/references/errors/ontology-pack-invalid-yaml/v1/)
- [frontmatter-yaml-serialize-failure/v1](/mif-rs/references/errors/frontmatter-yaml-serialize-failure/v1/)
- [catalog-missing/v1](/mif-rs/references/errors/catalog-missing/v1/)
- [config-missing/v1](/mif-rs/references/errors/config-missing/v1/)
- [direct-binding-invalid/v1](/mif-rs/references/errors/direct-binding-invalid/v1/)
- [schema-compilation-failed/v1](/mif-rs/references/errors/schema-compilation-failed/v1/)
- [ref-schema-missing-id/v1](/mif-rs/references/errors/ref-schema-missing-id/v1/)
- [schema-validation-failed/v1](/mif-rs/references/errors/schema-validation-failed/v1/)
- [invalid-toggle-value/v1](/mif-rs/references/errors/invalid-toggle-value/v1/)
- [empty-source-content/v1](/mif-rs/references/errors/empty-source-content/v1/)
- [pack-not-declared/v1](/mif-rs/references/errors/pack-not-declared/v1/)
- [no-findings-found/v1](/mif-rs/references/errors/no-findings-found/v1/)
- [no-surviving-findings/v1](/mif-rs/references/errors/no-surviving-findings/v1/)
- [artifact-not-publishable/v1](/mif-rs/references/errors/artifact-not-publishable/v1/)
- [missing-provenance/v1](/mif-rs/references/errors/missing-provenance/v1/)
- [reconcile-environment-broken/v1](/mif-rs/references/errors/reconcile-environment-broken/v1/)
- [topic-not-registered/v1](/mif-rs/references/errors/topic-not-registered/v1/)
- [invalid-concordance/v1](/mif-rs/references/errors/invalid-concordance/v1/)
- [ontology-map-unusable/v1](/mif-rs/references/errors/ontology-map-unusable/v1/)
- [relationship-target-finding-unparseable/v1](/mif-rs/references/errors/relationship-target-finding-unparseable/v1/)
- [subtype-of-cycle/v1](/mif-rs/references/errors/subtype-of-cycle/v1/)
- [entity-type-schema-invalid/v1](/mif-rs/references/errors/entity-type-schema-invalid/v1/)
- [index-failure/v1](/mif-rs/references/errors/index-failure/v1/)
- [lock-io/v1](/mif-rs/references/errors/lock-io/v1/)
- [lock-held/v1](/mif-rs/references/errors/lock-held/v1/)
- [queue-topic-mismatch/v1](/mif-rs/references/errors/queue-topic-mismatch/v1/)
- [registry-fetch-failed/v1](/mif-rs/references/errors/registry-fetch-failed/v1/)
- [registry-index-invalid/v1](/mif-rs/references/errors/registry-index-invalid/v1/)
- [ontology-not-in-registry/v1](/mif-rs/references/errors/ontology-not-in-registry/v1/)
- [lock-source-mismatch/v1](/mif-rs/references/errors/lock-source-mismatch/v1/)
- [ontology-pack-not-utf8/v1](/mif-rs/references/errors/ontology-pack-not-utf8/v1/)
- [index-pin-mismatch/v1](/mif-rs/references/errors/index-pin-mismatch/v1/)
- [ontology-checksum-mismatch/v1](/mif-rs/references/errors/ontology-checksum-mismatch/v1/)
- [unsafe-index-path/v1](/mif-rs/references/errors/unsafe-index-path/v1/)
- [malformed-ontology-id/v1](/mif-rs/references/errors/malformed-ontology-id/v1/)
- [config-malformed/v1](/mif-rs/references/errors/config-malformed/v1/)
- [no-entity-types-found/v1](/mif-rs/references/errors/no-entity-types-found/v1/)
- [no-clusters-found/v1](/mif-rs/references/errors/no-clusters-found/v1/)
- [version-not-semver/v1](/mif-rs/references/errors/version-not-semver/v1/)
- [version-missing/v1](/mif-rs/references/errors/version-missing/v1/)
- [version-unchanged/v1](/mif-rs/references/errors/version-unchanged/v1/)
- [pack-not-found/v1](/mif-rs/references/errors/pack-not-found/v1/)
- [pack-ambiguous/v1](/mif-rs/references/errors/pack-ambiguous/v1/)
- [pack-file-missing/v1](/mif-rs/references/errors/pack-file-missing/v1/)
- [pack-version-invalid/v1](/mif-rs/references/errors/pack-version-invalid/v1/)
- [pack-ahead-of-release/v1](/mif-rs/references/errors/pack-ahead-of-release/v1/)
- [changelog-anchor-missing/v1](/mif-rs/references/errors/changelog-anchor-missing/v1/)
- [verification-failed/v1](/mif-rs/references/errors/verification-failed/v1/)
