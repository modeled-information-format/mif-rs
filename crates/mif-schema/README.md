# mif-schema

JSON Schema validation for the [MIF (Modeled Information Format)](https://mif-spec.dev) ecosystem.

Validates MIF documents and citation objects against the canonical MIF JSON
Schema (draft 2020-12). Schemas are vendored at compile time and resolved
entirely offline.

Three validation functions cover the schema surface: `validate_document`
validates a MIF document (a JSON-LD-projected memory) against
`mif.schema.json`, `validate_citation` validates a standalone MIF citation
object against `citation.schema.json`, and `validate_ontology_definition`
validates an ontology definition object against `ontology.schema.json`.

A field's `format` is checked as well as its type:

| Format | Valid | Invalid |
|---|---|---|
| `date-time` | A date and a time with its offset (`2026-07-03T10:30:00Z`, `2026-07-03 10:30:00+02:00`), or a date alone (`2026-07-03`) | `yesterday`; a time with no offset (`2026-07-03T10:30:00`) |
| `date` | `2026-07-03` | Anything else |
| `uri` | An absolute RFC 3986 URI (`https://mif-spec.dev/ontologies/foo`) | A relative path (`./foo.yaml`); a URL with a letter outside ASCII |

A date alone in a `date-time` field is accepted here and refused by the MIF
repository's own checks, which hold to RFC 3339.

`MifSchemaError` implements `mif_problem::ToProblem`, mapping both its
variants — `Invalid` (the instance failed schema validation) and
`SchemaCompilation` (the vendored schema itself failed to compile,
indicating a bug in this crate rather than the instance) — to distinct RFC
9457 `application/problem+json` representations.

## License

MIT
