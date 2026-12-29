---
id: "4666af68-962f-5b25-9449-a669127112dc"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/systems"
title: "Passenger Counter"
summary: "The equipment that counts people over the gangway."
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
    target: "/board/suppliers/quillon-optics.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-06-07T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/corran-hydraulics.md"
    metadata:
      validFrom: "2022-06-07T00:00:00Z"
      validUntil: "2023-10-02T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "/board/suppliers/quillon-optics.md"
    metadata:
      validFrom: "2023-10-02T00:00:00Z"
      validUntil: "2024-12-18T00:00:00Z"
  - type: "ferry:supplied-by"
    target: "../../board/suppliers/ostrel-marine.md"
    metadata:
      validFrom: "2024-12-18T00:00:00Z"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Passenger Counter"
  entity_type: "system"
  status: "active"
---

# Passenger Counter

The Passenger Counter counts people over the gangway. It is tested every 19 weeks and draws 8 amps.

It fails safe.

## Relationships

- ferry:supplied-by [Quillon Optics](/board/suppliers/quillon-optics.md) from 2021-03-01 until 2022-06-07
- ferry:supplied-by [Corran Hydraulics](/board/suppliers/corran-hydraulics.md) from 2022-06-07 until 2023-10-02
- ferry:supplied-by [Quillon Optics](/board/suppliers/quillon-optics.md) from 2023-10-02 until 2024-12-18
- ferry:supplied-by [Ostrel Marine](../../board/suppliers/ostrel-marine.md) since 2024-12-18
