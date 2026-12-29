---
id: "eb57f3b8-d06e-5e98-a55d-bc84bb782a20"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/routes"
title: "Lighthouse Circular"
summary: "The 165-minute sailing between Little Cantle and Penhallan Quay."
tags:
  - "route"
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
  - type: "ferry:served-by"
    target: "../vessels/northern-pearl.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-06-13T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/grey-mullet.md"
    metadata:
      validFrom: "2022-06-13T00:00:00Z"
      validUntil: "2023-09-15T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/quicksilver.md"
    metadata:
      validFrom: "2023-09-15T00:00:00Z"
      validUntil: "2025-01-02T00:00:00Z"
  - type: "ferry:served-by"
    target: "../vessels/petrel.md"
    metadata:
      validFrom: "2025-01-02T00:00:00Z"
  - type: "ferry:departs-from"
    target: "/operations/harbours/little-cantle.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Lighthouse Circular"
  entity_type: "route"
  status: "active"
---

# Lighthouse Circular

Lighthouse Circular takes 165 minutes and sails 12 times a day. It is the first service cancelled in a gale.

The vessel on this route has changed over the years; each period is listed below.

## Relationships

- ferry:served-by [Northern Pearl](../vessels/northern-pearl.md) from 2021-03-01 until 2022-06-13
- ferry:served-by [Grey Mullet](../vessels/grey-mullet.md) from 2022-06-13 until 2023-09-15
- ferry:served-by [Quicksilver](../vessels/quicksilver.md) from 2023-09-15 until 2025-01-02
- ferry:served-by [Petrel](../vessels/petrel.md) since 2025-01-02
- ferry:departs-from [Little Cantle](/operations/harbours/little-cantle.md)
