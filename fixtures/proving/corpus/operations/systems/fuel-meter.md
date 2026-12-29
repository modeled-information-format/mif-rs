---
id: "40401c07-49b2-57c4-8ec7-d052e7ff0e8e"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Fuel Meter"
summary: "The equipment that measures fuel at the hose."
tags:
  - "system"
temporal:
  "@type": "TemporalMetadata"
  validFrom: "2020-01-06T00:00:00Z"
  recordedAt: "2020-01-06T00:00:00Z"
provenance:
  "@type": "Provenance"
  sourceType: "user_explicit"
  trustLevel: "moderate_confidence"
  confidence: 0.8
relationships:
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/dunmarrow-glass.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-09-15T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/holm-rigging-works.md"
    metadata:
      validFrom: "2023-09-15T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Fuel Meter"
  entity_type: "system"
  status: "active"
---

# Fuel Meter

The Fuel Meter measures fuel at the hose. It is tested every 15 weeks and draws 40 amps.

Salt in the connectors causes most of its faults.

## Relationships

- ferry:supplied-by [Dunmarrow Glass](../../board/suppliers/dunmarrow-glass.md) from 2021-03-01 until 2023-09-15
- ferry:supplied-by [Holm Rigging Works](/board/suppliers/holm-rigging-works.md) since 2023-09-15
