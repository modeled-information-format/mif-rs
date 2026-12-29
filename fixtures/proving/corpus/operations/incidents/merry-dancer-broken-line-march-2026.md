---
id: "b848c5f3-fc46-5998-a7b8-1eb4f6a9d256"
type: "episodic"
created: "2026-03-23T00:00:00Z"
modified: "2026-03-23T00:00:00Z"
namespace: "operations/incidents"
title: "Merry Dancer Broken Line March 2026"
summary: "Merry Dancer parted a stern line in a squall."
tags:
  - "incident"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2026-03-22T00:00:00Z"
  recordedAt: "2026-03-23T00:00:00Z"
  decay:
    model: "exponential"
    halfLife: "P180D"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "ferry:concerns"
    target: "../vessels/merry-dancer.md"
  - type: "mentioned-in"
    target: "../../board/minutes/spring-2026-board-minutes.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Merry Dancer Broken Line March 2026"
  entity_type: "incident"
  status: "active"
---

# Merry Dancer Broken Line March 2026

On 22 March 2026 Merry Dancer parted a stern line in a squall. One crew member was treated ashore. The report was closed after 20 days.

## Relationships

- ferry:concerns [Merry Dancer](../vessels/merry-dancer.md)
- mentioned-in [Spring 2026 Board Minutes](../../board/minutes/spring-2026-board-minutes.md)
