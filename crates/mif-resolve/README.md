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
  (section 7.4), or a concept that names it in `entity.entity_id` (section 7.6).
  When both are there, the answer is `Outcome::Ambiguous`.
- The bundle needs no `.mif/config.yaml`. Without one it links to no other.

A store or an index becomes a source with the trait `Source`, which it implements on
its own side. Make the source for one caller: it must give the same answer for a
record that the caller may not see as for one that is not there.

`Vocabulary` checks the entity types of an identifier, and both ends of a
relationship, against a `mif_ontology::ResolvedOntology`. Its findings are told beside
an answer, and never change one.

The crate does not resolve paths, and it reads no web address.
