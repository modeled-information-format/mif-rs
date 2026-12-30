# Exact answers about relationships

`bundle/` is a small vault of six invented documents about a ferry crossing, with an ontology
and one relationship type of its own. `cases/` holds one file for each case:

| Key | Meaning |
| --- | --- |
| `tool` and `arguments` | The call. A case without them is about the notices of the build |
| `answer` | The whole answer, or the whole problem when the call is refused |

The index is built at 2026-03-01T06:00:00Z and asked a week later, so that the age of the index
has one right answer.

`pending.txt` names the cases whose answer the server does not give yet, one on a line. The test
`crates/mif-retrieval-mcp/tests/relationship_answers/mod.rs` fails for a case that is not pending and
does not pass, and for one that is pending and does. Take a name off the list in the change that
makes its case pass.

What the bundle holds on purpose:

- `Check Tickets` leads to `Cast Off` by two `precedes` relationships that differ in their
  metadata.
- Nothing declares the relationship type `signals`, nor the entity type `lantern`.
- No line of a document's text names another document, outside `## Relationships`.
