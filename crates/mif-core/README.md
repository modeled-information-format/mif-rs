# mif-core

Shared foundational types for the [MIF (Modeled Information Format)](https://mif-spec.dev) ecosystem.

| For | Items |
| --- | --- |
| Parts of a document | `OntologyReference`, `EntityReference`, `EntityId`, `EntityType`, `KnownEntityType`, `EntityData`, `ConceptType` |
| Concept ids (`urn:mif:<uuid>`) | `concept_urn`, `concept_uuid`, `is_concept_urn`, `comparable_id`, `id_spellings` |
| The files of a bundle, and the bundles it links to | `BundleFiles`, `BundleFolders`, `linked_bundles`, `bundle_of`, `bundle_root`, `declared_relationship_types`, `DeclaredTypes`, `DeclaredType`, `relationship_token`, `core_relationship_types`, `core_inverse`. [`mif-resolve`](https://docs.rs/mif-resolve) resolves identifiers in them |
| Where the tools keep a user's stores and models | `Folders`, `FolderSettings`, `set_folder_arguments` |
| Writing files | `replace_file`, which restores the old file if writing fails, and `can_create` |

[docs.rs](https://docs.rs/mif-core) describes every item. Field definitions are taken directly from the canonical MIF
JSON Schema at <https://mif-spec.dev/schema/>.

`EntityId` is the entity identifier object nested inside an
`EntityReference` (its `@id` field). `EntityType` classifies an entity as
either a closed, well-known type or a custom ontology-defined one: it is a
`Known(KnownEntityType) | Custom(String)` enum (via `#[serde(untagged)]`)
rather than a plain closed enum, so that a custom type from an ontology
(e.g. `grazing-plan`, `soil-profile`) round-trips verbatim instead of being
discarded. `KnownEntityType` is that closed set of well-known values
(`Person`, `Organization`, `Technology`, `Concept`, `File`).

## License

MIT
