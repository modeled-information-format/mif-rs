---
id: "dc25234e-1b8e-5dc6-8b74-c495b6e1a673"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/vessels"
title: "Grey Mullet"
summary: "A car ferry for 162 people, built in 1983."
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
    target: "../berths/net-loft-berth.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-05-17T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "../berths/fender-row.md"
    metadata:
      validFrom: "2022-05-17T00:00:00Z"
      validUntil: "2023-08-18T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "/operations/berths/anvil-berth.md"
    metadata:
      validFrom: "2023-08-18T00:00:00Z"
      validUntil: "2024-12-05T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "../berths/gannet-stage.md"
    metadata:
      validFrom: "2024-12-05T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "../../_shared/teams/tidewrights.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-08-19T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "../../_shared/teams/saltmarsh-gang.md"
    metadata:
      validFrom: "2023-08-19T00:00:00Z"
  - type: "ferry:certified-by"
    target: "/operations/certificates/grey-mullet-safety-certificate-2022.md"
  - type: "ferry:certified-by"
    target: "../certificates/grey-mullet-safety-certificate-2023.md"
  - type: "ferry:certified-by"
    target: "../certificates/grey-mullet-safety-certificate-2024.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/grey-mullet-safety-certificate-2025.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/grey-mullet-safety-certificate-2026.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Grey Mullet"
  entity_type: "vessel"
  status: "active"
---

# Grey Mullet

Grey Mullet is a car ferry built in 1983. She carries 162 people at 10 knots and burns 343 litres of fuel an hour.

She rolls in a beam sea and is kept off the western runs in winter.

## Relationships

- ferry:berthed-at [Net Loft Berth](../berths/net-loft-berth.md) from 2021-03-01 until 2022-05-17
- ferry:berthed-at [Fender Row](../berths/fender-row.md) from 2022-05-17 until 2023-08-18
- ferry:berthed-at [Anvil Berth](/operations/berths/anvil-berth.md) from 2023-08-18 until 2024-12-05
- ferry:berthed-at [Gannet Stage](../berths/gannet-stage.md) since 2024-12-05
- ferry:maintained-by [Tidewrights](../../_shared/teams/tidewrights.md) from 2021-03-01 until 2023-08-19
- ferry:maintained-by [Saltmarsh Gang](../../_shared/teams/saltmarsh-gang.md) since 2023-08-19
- ferry:certified-by [Grey Mullet Safety Certificate 2022](/operations/certificates/grey-mullet-safety-certificate-2022.md)
- ferry:certified-by [Grey Mullet Safety Certificate 2023](../certificates/grey-mullet-safety-certificate-2023.md)
- ferry:certified-by [Grey Mullet Safety Certificate 2024](../certificates/grey-mullet-safety-certificate-2024.md)
- ferry:certified-by [Grey Mullet Safety Certificate 2025](/operations/certificates/grey-mullet-safety-certificate-2025.md)
- ferry:certified-by [Grey Mullet Safety Certificate 2026](/operations/certificates/grey-mullet-safety-certificate-2026.md)
