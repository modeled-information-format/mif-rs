# mif-resolve

Resolves the identifiers of the
[MIF (Modeled Information Format)](https://mif-spec.dev) ecosystem to their
records, and checks them against an ontology.

`Identifier::parse` reads every form that the specification gives (section 6.1):

| Form | Read as | Looked up |
|---|---|---|
| `urn:mif:<uuid>` | A concept | Yes |
| `urn:mif:entity:<type>:<name>` | An entity | Yes |
| `urn:mif:agent:`, `activity:`, `conversation:`, `vector:`, `bundle:` | Reserved | No: MIF gives no rule |
| `urn:isbn:0451450523` and other namespaces | Another URN | No |
| A path, a web address, a bare UUID | No URN | No |
| `urn:mif:my-note` | Malformed, with the reason | No |

`BundleRecords` reads a bundle and the bundles that it links to (section 5.3.1), and
answers for each identifier:

```rust
use mif_resolve::{BundleRecords, Outcome};

let records = BundleRecords::read("harbor".as_ref())?;
let answer = records.resolve("urn:mif:entity:person:ada");
if let Outcome::Found(record) = &answer.outcome {
    println!("{:?} in {}", record.place, record.source);
}
for step in &answer.trail {
    println!("{}: {}", step.source, step.told);
}
```

- A concept is looked for in the bundle, and then in each linked bundle, in the
  order declared.
- An entity is looked for in the bundle only: its record in `.mif/entities/`
  (section 7.4), or a concept that names it in `entity.entity_id` (section 7.6), as the
  whole identifier or in short: `ram-001` with the entity type `ram` is
  `urn:mif:entity:ram:ram-001`. When it is claimed more than once, the answer is
  `Outcome::Ambiguous`.
- The bundle needs no `.mif/config.yaml`. Without one it links to no other.

A store or an index becomes a source with the trait `Source`, which it implements on
its own side. Make the source for one caller: it must give the same answer for a
record that the caller may not see as for one that is not there.

`Vocabulary` checks the entity types of an identifier against a
`mif_ontology::ResolvedOntology`, and a relationship by the rule of that crate. Its findings are told beside
an answer, and never change one.

`RecordSetCheck` checks a set of records against their ontologies
([ADR-029](https://modeled-information-format.github.io/mif-rs/adr/adr-029-check-records-against-their-ontology-in-the-libraries/)).
`RecordSetCheck::new(OntologyCheck::load(folder)?, strict, read)` prepares it, and `read` gives
the JSON-LD of a file as `Ok(Some(…))`, or `Ok(None)` for a file that is no MIF document.
`parse_markdown` and `md_to_jsonld` of [`mif-frontmatter`](https://docs.rs/mif-frontmatter)
make it from Markdown. Validate each record
against the MIF schema first, because this check does not.
`give` names the files and folders of the set, `record` checks one record, and `finish`
gives a `CheckReport`, which is the same for the same records in any order. Its `notes` say
what was not checked. `refuse_errors(&findings)` turns errors into one
`OntologyError::CheckFailed`.

`follow_path` says what a relationship target that is a path leads to (section 5.3): with a
`/` in front it starts at the root of the bundle, and any other at the folder of the
document. `BundleRecords::resolve_link` takes both identifiers and paths. The crate reads no
web address.
