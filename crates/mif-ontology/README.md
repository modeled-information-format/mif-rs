# mif-ontology

Ontology resolution and classification-confidence capabilities for the
[MIF (Modeled Information Format)](https://mif-spec.dev) ecosystem.

Resolves the ontology inheritance chain driven by each ontology definition's
own `extends` list, such as `mif-base` -> `shared-traits` -> a domain
ontology. A chain may be any depth (MIF 1.6.0, section 10.8.7). Ontology content itself is not vendored — load a corpus
from a local directory of ontology definition YAML files via
`load_corpus_from_dir`, then resolve with `resolve_chain`. For the published
ontologies, that directory is the `ontologies/` folder inside a checkout of the
[`ontologies` repository](https://github.com/modeled-information-format/ontologies),
not the checkout itself. Only the `.yaml` and `.yml` files directly in the
directory are read, and each must be an ontology definition.

`load_definitions_from_dir` (or `parse_full_definition` for one document)
returns each definition in full as an `OntologyDefinition`: its metadata,
its namespaces, its entity types, its traits, its relationships, and its
discovery strategies.
`ResolvedOntology::resolve` walks one ontology's `extends` chain over those
definitions and collects what the chain defines:

| Defined twice in a chain | What holds |
|---|---|
| An entity type or a trait | The later one, as a whole |
| A relationship | For each field, the one of the nearest ontology that states it |
| A discovery strategy | The later one, as a whole |
| A namespace | It is declared when any ontology of the chain declares it |

Unrelated ontologies that state a field of a relationship, or the `type_hint` of
a namespace, differently are a conflict, and so are traits of one entity type
that define a field differently: `conflicts()` lists all of them. A `description` of
a relationship, and `mappings` to other vocabularies, are never in conflict.
The `symmetric` and `inverse` of a core relationship type are fixed, and a symmetric
type is its own inverse, so statements that differ there are no conflict either.
`resolve_known` resolves a chain with a parent that is not there, and
`missing()` names it.

One definition that declares two entity types
of the same name is refused by `parse_full_definition` and
`load_definitions_from_dir` (`OntologyError::DuplicateEntityType`);
`parse_definition` and `load_corpus_from_dir` read a definition's metadata
only and do not make that check. Two files in one directory that declare the
same ontology id are refused by both `load_corpus_from_dir` and
`load_definitions_from_dir` (`OntologyError::DuplicateOntologyId`, which
names the id and both files). Both loaders read a directory's files in path
order.
A `ResolvedOntology` answers `id()`, `version()`, `chain()` (`(id, version)` pairs, base
first), `entity_type(name)`, `entity_types()`, `traits()`,
`trait_fields(entity_type)`, `trait_cycles()`, `namespaces()`,
`declares_namespace(path)`, `relationship(name)`, `relationships()`, `routes()`, and
`is_self_or_extended_by(id, &definitions)`.

`ResolvedOntology::type_fields(kind, declared)` gives the `symmetric`, `inverse`, and
`weight` that hold for a relationship type (MIF 1.9.0, section 8.2). What the bundle
declares comes before what the ontology states.

`ResolvedOntology::check_entity(entity_type, &entity)` checks an entity
block against the schema of its entity type and returns every
`EntityViolation`, each with the top-level attribute at fault (where there
is one) and a message. The schema applied is `EntityType::entity_schema()`:
an object schema built from the type's `required` and `properties`, with
additional properties allowed. `EntityType::check_entity` does the same for
a type already in hand, and `EntityType::properties()` returns the
attributes a type declares.

```rust
use mif_ontology::{ResolvedOntology, load_definitions_from_dir};
use serde_json::json;

let definitions = load_definitions_from_dir("ontologies".as_ref())?;
let ontology = ResolvedOntology::resolve("orchard", &definitions)?;
for violation in ontology.check_entity("plant", &json!({"name": 7}))? {
    println!("{:?}: {}", violation.attribute, violation.message);
}
```

`OntologyCheck` checks a whole record, given as JSON-LD, against the ontology
that it names (MIF specification, section 4.3). `parse_markdown` and
`md_to_jsonld` of [`mif-frontmatter`](https://docs.rs/mif-frontmatter) make the
JSON-LD from Markdown. `load(dir)` or
`new(definitions)` prepares it, `record(&jsonld)` gives the problems of one
record, and `ontology(id)` those of an ontology itself. Each `CheckProblem` has
a code such as `wrong-value`, a place such as `entity.depth`, and a message;
`code.severity(strict)` says whether it is an error or a warning. The codes are
those of the shared cases in
[`fixtures/ontology-check/`](https://github.com/modeled-information-format/mif-rs/tree/main/fixtures/ontology-check),
and every value is checked with its own definition, a `format` included. A field
that a trait requires is looked for in the JSON-LD, where a `summary` also gives
`description`, and `modified` or `created` gives `timestamp`.

`record_and_relationships` also checks the relationships of the record. The
caller says what each target leads to, so this crate finds no records and parses
no Markdown. The rule for a relationship and its two ends (section 10.8.8) is
`ResolvedOntology::check_relationship`: its type has to be declared, and both ends
have to be allowed, subtypes included. `record_and_relationships`
checks the `metadata` too, where the ontology declares it for the relationship: each key has
to be declared, and each value has to fit its definition.

Also carries the MIF-level model for embedding-based entity-type
classification (MIF ADR-020): `EntityType` models the full
`ontology.schema.json` entity-type shape including the v1.1 classification
fields (`aliases`, `exemplars`, `negative_examples`) and composes each
type's positive embedding document (`EntityType::embedding_doc()` —
description + aliases + exemplars, never negative examples); the
`confidence` module defines the two-threshold, three-tier score policy
(`auto_classify_eligible`/`flag_for_review`/`trigger_expansion`, with a
top-1/top-2 margin gate on the top tier), the recalibratable
`CalibrationConfig` artifact, and the mutual-similarity cluster criterion
for expansion candidates. All pure model code — consumers supply the
embedding inference and persistence.

`OntologyError` implements `mif_problem::ToProblem`, mapping its fourteen
variants — `Io`, `Yaml`, `Invalid`, `Deserialize`, `NotFound`, `Cycle`,
`TraitCycle`, `Bundle`, `CheckFailed`, `CalibrationInvalid`, `UnknownEntityType`,
`EntityTypeSchemaUnusable`, `DuplicateEntityType`, and `DuplicateOntologyId` — each to its
own distinct RFC 9457 `application/problem+json` representation. `Bundle` gives the problem
of the `mif-core` error in it.

## License

MIT
