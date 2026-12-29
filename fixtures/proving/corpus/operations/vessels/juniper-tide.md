---
id: "6a75b90a-3542-5f48-84c2-4ab0311f8993"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/vessels"
title: "Juniper Tide"
summary: "A car ferry for 67 people, built in 1982."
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
    target: "../berths/gannet-stage.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-10-28T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "/operations/berths/deepwater-arm.md"
    metadata:
      validFrom: "2022-10-28T00:00:00Z"
      validUntil: "2024-06-20T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "../berths/net-loft-berth.md"
    metadata:
      validFrom: "2024-06-20T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "../../_shared/teams/rope-loft.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-05-26T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "../../_shared/teams/saltmarsh-gang.md"
    metadata:
      validFrom: "2022-05-26T00:00:00Z"
      validUntil: "2023-08-14T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "../../_shared/teams/rope-loft.md"
    metadata:
      validFrom: "2023-08-14T00:00:00Z"
      validUntil: "2024-12-19T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "/_shared/teams/tidewrights.md"
    metadata:
      validFrom: "2024-12-19T00:00:00Z"
  - type: "ferry:certified-by"
    target: "/operations/certificates/juniper-tide-safety-certificate-2022.md"
  - type: "ferry:certified-by"
    target: "../certificates/juniper-tide-safety-certificate-2023.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/juniper-tide-safety-certificate-2024.md"
  - type: "ferry:certified-by"
    target: "../certificates/juniper-tide-safety-certificate-2025.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/juniper-tide-safety-certificate-2026.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Juniper Tide"
  entity_type: "vessel"
  status: "active"
---

# Juniper Tide

Juniper Tide is a car ferry built in 1982. She carries 67 people at 19 knots and burns 218 litres of fuel an hour.

Her wheelhouse was raised by a metre to see over the freight deck.

## Relationships

- ferry:berthed-at [Gannet Stage](../berths/gannet-stage.md) from 2021-03-01 until 2022-10-28
- ferry:berthed-at [Deepwater Arm](/operations/berths/deepwater-arm.md) from 2022-10-28 until 2024-06-20
- ferry:berthed-at [Net Loft Berth](../berths/net-loft-berth.md) since 2024-06-20
- ferry:maintained-by [Rope Loft](../../_shared/teams/rope-loft.md) from 2021-03-01 until 2022-05-26
- ferry:maintained-by [Saltmarsh Gang](../../_shared/teams/saltmarsh-gang.md) from 2022-05-26 until 2023-08-14
- ferry:maintained-by [Rope Loft](../../_shared/teams/rope-loft.md) from 2023-08-14 until 2024-12-19
- ferry:maintained-by [Tidewrights](/_shared/teams/tidewrights.md) since 2024-12-19
- ferry:certified-by [Juniper Tide Safety Certificate 2022](/operations/certificates/juniper-tide-safety-certificate-2022.md)
- ferry:certified-by [Juniper Tide Safety Certificate 2023](../certificates/juniper-tide-safety-certificate-2023.md)
- ferry:certified-by [Juniper Tide Safety Certificate 2024](/operations/certificates/juniper-tide-safety-certificate-2024.md)
- ferry:certified-by [Juniper Tide Safety Certificate 2025](../certificates/juniper-tide-safety-certificate-2025.md)
- ferry:certified-by [Juniper Tide Safety Certificate 2026](/operations/certificates/juniper-tide-safety-certificate-2026.md)
