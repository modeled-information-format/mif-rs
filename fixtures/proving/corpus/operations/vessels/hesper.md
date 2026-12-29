---
id: "205ae9a8-c1cd-549c-abfb-c9ee05d0b41f"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/vessels"
title: "Hesper"
summary: "A car ferry for 191 people, built in 1999."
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
    target: "/operations/berths/ice-house-berth.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-11-30T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "../berths/deepwater-arm.md"
    metadata:
      validFrom: "2022-11-30T00:00:00Z"
      validUntil: "2024-07-24T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "../berths/gannet-stage.md"
    metadata:
      validFrom: "2024-07-24T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "/_shared/teams/tidewrights.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-09-04T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "/_shared/teams/copper-bench.md"
    metadata:
      validFrom: "2023-09-04T00:00:00Z"
  - type: "ferry:certified-by"
    target: "/operations/certificates/hesper-safety-certificate-2022.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/hesper-safety-certificate-2023.md"
  - type: "ferry:certified-by"
    target: "../certificates/hesper-safety-certificate-2024.md"
  - type: "ferry:certified-by"
    target: "../certificates/hesper-safety-certificate-2025.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/hesper-safety-certificate-2026.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Hesper"
  entity_type: "vessel"
  status: "active"
---

# Hesper

Hesper is a car ferry built in 1999. She carries 191 people at 22 knots and burns 78 litres of fuel an hour.

She rolls in a beam sea and is kept off the western runs in winter.

## Relationships

- ferry:berthed-at [Ice House Berth](/operations/berths/ice-house-berth.md) from 2021-03-01 until 2022-11-30
- ferry:berthed-at [Deepwater Arm](../berths/deepwater-arm.md) from 2022-11-30 until 2024-07-24
- ferry:berthed-at [Gannet Stage](../berths/gannet-stage.md) since 2024-07-24
- ferry:maintained-by [Tidewrights](/_shared/teams/tidewrights.md) from 2021-03-01 until 2023-09-04
- ferry:maintained-by [Copper Bench](/_shared/teams/copper-bench.md) since 2023-09-04
- ferry:certified-by [Hesper Safety Certificate 2022](/operations/certificates/hesper-safety-certificate-2022.md)
- ferry:certified-by [Hesper Safety Certificate 2023](/operations/certificates/hesper-safety-certificate-2023.md)
- ferry:certified-by [Hesper Safety Certificate 2024](../certificates/hesper-safety-certificate-2024.md)
- ferry:certified-by [Hesper Safety Certificate 2025](../certificates/hesper-safety-certificate-2025.md)
- ferry:certified-by [Hesper Safety Certificate 2026](/operations/certificates/hesper-safety-certificate-2026.md)
