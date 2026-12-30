# One call of each tool

The documents in these calls are invented. A document is named by its
identifier (`urn:mif:...`), its path, or its title where the argument is
`concept`, `path_to`, or `similar_to`, and by its identifier everywhere else.

## mif_retrieval_search

Which rule on watering held in June 2025, and what it replaced:

```json
{"query": "watering rule", "as_of": "2025-06-15", "limit": 5}
```

What is like a document you have: `{"similar_to": "rules/watering.md"}`.

## mif_retrieval_get_concept

```json
{"concept": "rules/watering.md", "include": ["citations"]}
```

The next page of a long one, with what the answer before it gave:
`{"concept": "rules/watering.md", "offset": 19874, "revision": "5f0c6a1be2d94c77"}`.

## mif_retrieval_read_concepts

The documents behind an answer, whole, and how each is related to the rule:

```json
{"concepts": ["log/june.md", "plots/north.md"], "about": "rules/watering.md"}
```

## mif_retrieval_list_relationships

What cites the rule, up to two steps away:

```json
{"concept": "rules/watering.md", "direction": "incoming", "depth": 2}
```

What two documents share: `{"concept": ["a.md", "b.md"], "combine": "intersect"}`.

## mif_retrieval_expand_neighborhood

```json
{"id": "urn:mif:00000000-0000-4000-8000-000000000001", "depth": 1}
```

## mif_retrieval_find_path

```json
{"from": "urn:mif:00000000-0000-4000-8000-000000000001", "to": "urn:mif:00000000-0000-4000-8000-000000000002"}
```

## mif_retrieval_list_dependents

Lines elsewhere that repeat a figure about to change:

```json
{"concept": "rules/watering.md", "old_lines": ["Water 12 litres a day."]}
```

## mif_retrieval_check_claims

```json
{"answer": "The rule allows 12 litres a day.", "cited": ["urn:mif:00000000-0000-4000-8000-000000000001"]}
```

## mif_retrieval_list_changes

```json
{"since": "2025-01-01", "until": "2025-03-31"}
```

## mif_retrieval_trace_impact

What other documents say of a rule, conflicts first:

```json
{"concept": "rules/watering.md"}
```

Read the lines in their order. A `conflict` cites or names the document and
speaks of trouble. A `possible-conflict` does not link it and only shares its
terms: read it before you rest on it. `states` lines are what its dependents
say of it. Go on at `next_offset`.

`relationships` lists what relationships tie to it, in both directions, with the
`metadata` of each, even when no line tells of it. `relationships_depth` of 2 or
3 follows them further; go on at `relationships_next_offset`.

## mif_retrieval_find_gaps

Rules without the relationship that nearly every rule has:

```json
{"kinds": ["missing-usual"], "entity_type": "rule"}
```

The answer has the rules it learned from the documents (`inverses`, `usual`)
with their numbers, and then the gaps. A `one-sided` or `broken-target` gap
is what the documents say. A `missing-usual` gap is a lead: say how many of
how many have the relationship, and that this one may differ for a reason.

