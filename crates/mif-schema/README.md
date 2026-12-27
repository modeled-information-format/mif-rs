# mif-schema

JSON Schema validation for the [MIF (Modeled Information Format)](https://mif-spec.dev) ecosystem.

Validates MIF documents and citation objects against the canonical MIF JSON
Schema (draft 2020-12). Schemas are vendored at compile time and resolved
entirely offline. `MIF_SPEC_VERSION` names the MIF release that the schemas come
from.

This checks a markdown document. `mif-frontmatter` turns it into the JSON-LD form
that this crate validates:

```rust
use mif_schema::{Level, MifSchemaError, validate_level};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let markdown = std::fs::read_to_string("cats.md")?;
    let (frontmatter, body) = mif_frontmatter::parse_markdown(&markdown)?;
    let document = mif_frontmatter::md_to_jsonld(&frontmatter, &body)?;

    match validate_level(&document, Level::L1) {
        Ok(()) => println!("valid"),
        Err(MifSchemaError::Invalid(messages)) => println!("invalid: {}", messages.join("; ")),
        Err(other) => return Err(other.into()),
    }
    Ok(())
}
```

Three validation functions cover the schema surface: `validate_document`
validates a MIF document (a JSON-LD-projected memory) against
`mif.schema.json`, `validate_citation` validates a standalone MIF citation
object against `citation.schema.json`, and `validate_ontology_definition`
validates an ontology definition object against `ontology.schema.json`.
`validate_level` does what `validate_document` does, and also requires the fields
of a MIF `Level` (`L1`, `L2`, or `L3`).

A field's `format` is checked as well as its type:

| Format | Valid | Invalid |
|---|---|---|
| `date-time` | A date and a time with its offset (`2026-07-03T10:30:00Z`, `2026-07-03 10:30:00+02:00`), or a date alone (`2026-07-03`) | `yesterday`; a time with no offset (`2026-07-03T10:30:00`) |
| `date` | `2026-07-03` | Anything else |
| `uri` | An absolute RFC 3986 URI (`https://mif-spec.dev/ontologies/foo`) | A relative path (`./foo.yaml`); a URL with a letter outside ASCII |

A date alone in a `date-time` field is accepted here and refused by the MIF
repository's own checks, which hold to RFC 3339.

`MifSchemaError` implements `mif_problem::ToProblem`, mapping each of its
variants to its own RFC 9457 `application/problem+json` representation:

| Variant | Meaning |
|---|---|
| `Invalid` | The instance failed schema validation |
| `LevelFloorViolation` | The instance is valid, but lacks fields that the requested level needs |
| `UnsupportedLevel` | The level asked for is not 1, 2, or 3 |
| `SchemaCompilation` | The vendored schema itself failed to compile: a bug in this crate, not in the instance |

## License

MIT
