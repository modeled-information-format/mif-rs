---
id: "c24a299f-7719-507f-8210-61fe9b9e5dcb"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/vessels"
title: "Evening Primrose"
summary: "A freight and passenger ferry for 47 people, built in 1971."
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
    target: "../berths/hollow-quay.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-10-28T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "/operations/berths/gannet-stage.md"
    metadata:
      validFrom: "2022-10-28T00:00:00Z"
      validUntil: "2024-08-29T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "/operations/berths/jetty-four.md"
    metadata:
      validFrom: "2024-08-29T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "../../_shared/teams/copper-bench.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-10-20T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "../../_shared/teams/tidewrights.md"
    metadata:
      validFrom: "2023-10-20T00:00:00Z"
  - type: "ferry:certified-by"
    target: "../certificates/evening-primrose-safety-certificate-2022.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/evening-primrose-safety-certificate-2023.md"
  - type: "ferry:certified-by"
    target: "../certificates/evening-primrose-safety-certificate-2024.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/evening-primrose-safety-certificate-2025.md"
  - type: "ferry:certified-by"
    target: "../certificates/evening-primrose-safety-certificate-2026.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Evening Primrose"
  entity_type: "vessel"
  status: "active"
---

# Evening Primrose

Evening Primrose is a freight and passenger ferry built in 1971. She carries 47 people at 17 knots and burns 264 litres of fuel an hour.

Her wheelhouse was raised by a metre to see over the freight deck.

## Relationships

- ferry:berthed-at [Hollow Quay](../berths/hollow-quay.md) from 2021-03-01 until 2022-10-28
- ferry:berthed-at [Gannet Stage](/operations/berths/gannet-stage.md) from 2022-10-28 until 2024-08-29
- ferry:berthed-at [Jetty Four](/operations/berths/jetty-four.md) since 2024-08-29
- ferry:maintained-by [Copper Bench](../../_shared/teams/copper-bench.md) from 2021-03-01 until 2023-10-20
- ferry:maintained-by [Tidewrights](../../_shared/teams/tidewrights.md) since 2023-10-20
- ferry:certified-by [Evening Primrose Safety Certificate 2022](../certificates/evening-primrose-safety-certificate-2022.md)
- ferry:certified-by [Evening Primrose Safety Certificate 2023](/operations/certificates/evening-primrose-safety-certificate-2023.md)
- ferry:certified-by [Evening Primrose Safety Certificate 2024](../certificates/evening-primrose-safety-certificate-2024.md)
- ferry:certified-by [Evening Primrose Safety Certificate 2025](/operations/certificates/evening-primrose-safety-certificate-2025.md)
- ferry:certified-by [Evening Primrose Safety Certificate 2026](../certificates/evening-primrose-safety-certificate-2026.md)
