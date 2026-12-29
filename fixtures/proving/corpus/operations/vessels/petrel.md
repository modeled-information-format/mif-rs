---
id: "b1b606a4-83bd-5969-b0c5-d9d4e3053aa6"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/vessels"
title: "Petrel"
summary: "A car ferry for 177 people, built in 1993."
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
    target: "../berths/fender-row.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-10-13T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "../berths/eel-steps.md"
    metadata:
      validFrom: "2022-10-13T00:00:00Z"
      validUntil: "2024-08-21T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "/operations/berths/bollard-nine.md"
    metadata:
      validFrom: "2024-08-21T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "../../_shared/teams/rope-loft.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-08-12T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "../../_shared/teams/tidewrights.md"
    metadata:
      validFrom: "2023-08-12T00:00:00Z"
  - type: "ferry:certified-by"
    target: "/operations/certificates/petrel-safety-certificate-2022.md"
  - type: "ferry:certified-by"
    target: "../certificates/petrel-safety-certificate-2023.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/petrel-safety-certificate-2024.md"
  - type: "ferry:certified-by"
    target: "../certificates/petrel-safety-certificate-2025.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/petrel-safety-certificate-2026.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Petrel"
  entity_type: "vessel"
  status: "active"
---

# Petrel

Petrel is a car ferry built in 1993. She carries 177 people at 28 knots and burns 172 litres of fuel an hour.

Her wheelhouse was raised by a metre to see over the freight deck.

## Relationships

- ferry:berthed-at [Fender Row](../berths/fender-row.md) from 2021-03-01 until 2022-10-13
- ferry:berthed-at [Eel Steps](../berths/eel-steps.md) from 2022-10-13 until 2024-08-21
- ferry:berthed-at [Bollard Nine](/operations/berths/bollard-nine.md) since 2024-08-21
- ferry:maintained-by [Rope Loft](../../_shared/teams/rope-loft.md) from 2021-03-01 until 2023-08-12
- ferry:maintained-by [Tidewrights](../../_shared/teams/tidewrights.md) since 2023-08-12
- ferry:certified-by [Petrel Safety Certificate 2022](/operations/certificates/petrel-safety-certificate-2022.md)
- ferry:certified-by [Petrel Safety Certificate 2023](../certificates/petrel-safety-certificate-2023.md)
- ferry:certified-by [Petrel Safety Certificate 2024](/operations/certificates/petrel-safety-certificate-2024.md)
- ferry:certified-by [Petrel Safety Certificate 2025](../certificates/petrel-safety-certificate-2025.md)
- ferry:certified-by [Petrel Safety Certificate 2026](/operations/certificates/petrel-safety-certificate-2026.md)
