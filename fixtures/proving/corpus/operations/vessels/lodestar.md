---
id: "e8e5fd86-6035-5888-95ba-554b28d0d57b"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/vessels"
title: "Lodestar"
summary: "A freight and passenger ferry for 259 people, built in 1968."
tags:
  - "vessel"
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
  - type: "ferry:berthed-at"
    target: "../berths/long-pier-head.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-10-03T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "/operations/berths/ice-house-berth.md"
    metadata:
      validFrom: "2022-10-03T00:00:00Z"
      validUntil: "2024-06-12T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "/operations/berths/cinder-stage.md"
    metadata:
      validFrom: "2024-06-12T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "../../_shared/teams/saltmarsh-gang.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-09-04T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "/_shared/teams/signal-house.md"
    metadata:
      validFrom: "2023-09-04T00:00:00Z"
  - type: "ferry:certified-by"
    target: "/operations/certificates/lodestar-safety-certificate-2022.md"
  - type: "ferry:certified-by"
    target: "../certificates/lodestar-safety-certificate-2023.md"
  - type: "ferry:certified-by"
    target: "../certificates/lodestar-safety-certificate-2024.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/lodestar-safety-certificate-2025.md"
  - type: "ferry:certified-by"
    target: "../certificates/lodestar-safety-certificate-2026.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Lodestar"
  entity_type: "vessel"
  status: "active"
---

# Lodestar

Lodestar is a freight and passenger ferry built in 1968. She carries 259 people at 15 knots and burns 325 litres of fuel an hour.

Her bow door sticks in hard frost.

## Relationships

- ferry:berthed-at [Long Pier Head](../berths/long-pier-head.md) from 2021-03-01 until 2022-10-03
- ferry:berthed-at [Ice House Berth](/operations/berths/ice-house-berth.md) from 2022-10-03 until 2024-06-12
- ferry:berthed-at [Cinder Stage](/operations/berths/cinder-stage.md) since 2024-06-12
- ferry:maintained-by [Saltmarsh Gang](../../_shared/teams/saltmarsh-gang.md) from 2021-03-01 until 2023-09-04
- ferry:maintained-by [Signal House](/_shared/teams/signal-house.md) since 2023-09-04
- ferry:certified-by [Lodestar Safety Certificate 2022](/operations/certificates/lodestar-safety-certificate-2022.md)
- ferry:certified-by [Lodestar Safety Certificate 2023](../certificates/lodestar-safety-certificate-2023.md)
- ferry:certified-by [Lodestar Safety Certificate 2024](../certificates/lodestar-safety-certificate-2024.md)
- ferry:certified-by [Lodestar Safety Certificate 2025](/operations/certificates/lodestar-safety-certificate-2025.md)
- ferry:certified-by [Lodestar Safety Certificate 2026](../certificates/lodestar-safety-certificate-2026.md)
