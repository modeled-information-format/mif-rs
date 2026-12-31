---
id: 67f6f32e-9b9c-4547-a0e3-6f35fbc7419e
type: semantic
created: '2026-12-29T09:26:37-05:00'
title: 'Proposal: One Formula for Exponential Decay'
description: 'A proposal to the MIF specification: give exponential decay one formula, a true half-life.'
---

# Proposal: One Formula for Exponential Decay

Target: `modeled-information-format/MIF`, as a feature request. Proposed record:
`docs/adr/ADR-026-one-decay-formula.md`.

## Problem

The specification gives exponential decay as `e^(-t/halfLife)` (§9.2). After
one half-life, that is 0.37, not one half. ADR-008 notes the conflict and calls
`0.5^(t/halfLife)` canonical, and `docs/GETTING-STARTED.md` tells authors that
strength halves every half-life. The normative text was not changed.

Tools follow the name of the field: the Obsidian plugin and `mnemonic` both
compute `0.5^(t/halfLife)`. A tool written from the specification alone gets
another number for the same concept, and calls it stale sooner.

The stored value has two names as well: `decay.currentStrength`, and
`decay.strength`, which the schema calls an alias. The second is also the name
of a relationship's strength, which is another thing.

## Proposal

For the model `exponential`:

```text
strength = 0.5 ^ (t / halfLife)
```

`t` is the time since the latest of `decay.lastReinforced`, `lastAccessed`,
`recordedAt`, and `created`, and is never below 0. `halfLife` is an ISO 8601
duration
greater than 0, in which a year is 365 days and a month 30.

`decay.strength` is deprecated:

- A reader MUST accept it as `currentStrength`. Where both are there,
  `currentStrength` holds.
- A writer MUST write `currentStrength` and SHOULD NOT write `strength`.
- The alias is removed no earlier than the next major version.

`currentStrength` is a record of what some tool computed at some time. A
consumer that has `halfLife` SHOULD compute the strength.

## Example

```yaml
temporal:
  recordedAt: 2026-01-01T00:00:00Z
  decay:
    model: exponential
    halfLife: P30D
    currentStrength: 0.5     # on 2026-01-31; was `strength`
```

In JSON-LD:

```json
"temporal": {
  "@type": "TemporalMetadata",
  "recordedAt": "2026-01-01T00:00:00Z",
  "decay": { "model": "exponential", "halfLife": "P30D", "currentStrength": 0.5 }
}
```

| Age | Today's text | This decision |
| --- | --- | --- |
| 1 half-life | 0.37 | 0.50 |
| 2 half-lives | 0.14 | 0.25 |
| 3 half-lives | 0.05 | 0.13 |

## Compatibility

Additive and optional. Every document, ontology, and configuration that is
valid today stays valid.

## What would change

- `SPECIFICATION.md` §9.2, §9.3, and the examples in §5.2 and §9.4
- `profiles/ai-memory/SPECIFICATION.md` §3.1
- `schema/mif.schema.json`: `deprecated: true` on `decay.strength`
- ADR-008: an amendment that points here
