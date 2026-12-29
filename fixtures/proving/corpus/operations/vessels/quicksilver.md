---
id: "57f93ac0-c013-54f7-bf7e-eaefee4d16bc"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/vessels"
title: "Quicksilver"
summary: "A freight and passenger ferry for 208 people, built in 2017."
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
      validUntil: "2022-10-22T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "../berths/kelp-wall.md"
    metadata:
      validFrom: "2022-10-22T00:00:00Z"
      validUntil: "2024-08-12T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "../berths/cinder-stage.md"
    metadata:
      validFrom: "2024-08-12T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "/_shared/teams/tidewrights.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-11-07T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "/_shared/teams/signal-house.md"
    metadata:
      validFrom: "2022-11-07T00:00:00Z"
      validUntil: "2024-07-10T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "../../_shared/teams/rope-loft.md"
    metadata:
      validFrom: "2024-07-10T00:00:00Z"
  - type: "ferry:certified-by"
    target: "/operations/certificates/quicksilver-safety-certificate-2022.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/quicksilver-safety-certificate-2023.md"
  - type: "ferry:certified-by"
    target: "../certificates/quicksilver-safety-certificate-2024.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/quicksilver-safety-certificate-2025.md"
  - type: "ferry:certified-by"
    target: "../certificates/quicksilver-safety-certificate-2026.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Quicksilver"
  entity_type: "vessel"
  status: "active"
---

# Quicksilver

Quicksilver is a freight and passenger ferry built in 2017. She carries 208 people at 23 knots and burns 349 litres of fuel an hour.

She steers poorly astern.

## Relationships

- ferry:berthed-at [Hollow Quay](../berths/hollow-quay.md) from 2021-03-01 until 2022-10-22
- ferry:berthed-at [Kelp Wall](../berths/kelp-wall.md) from 2022-10-22 until 2024-08-12
- ferry:berthed-at [Cinder Stage](../berths/cinder-stage.md) since 2024-08-12
- ferry:maintained-by [Tidewrights](/_shared/teams/tidewrights.md) from 2021-03-01 until 2022-11-07
- ferry:maintained-by [Signal House](/_shared/teams/signal-house.md) from 2022-11-07 until 2024-07-10
- ferry:maintained-by [Rope Loft](../../_shared/teams/rope-loft.md) since 2024-07-10
- ferry:certified-by [Quicksilver Safety Certificate 2022](/operations/certificates/quicksilver-safety-certificate-2022.md)
- ferry:certified-by [Quicksilver Safety Certificate 2023](/operations/certificates/quicksilver-safety-certificate-2023.md)
- ferry:certified-by [Quicksilver Safety Certificate 2024](../certificates/quicksilver-safety-certificate-2024.md)
- ferry:certified-by [Quicksilver Safety Certificate 2025](/operations/certificates/quicksilver-safety-certificate-2025.md)
- ferry:certified-by [Quicksilver Safety Certificate 2026](../certificates/quicksilver-safety-certificate-2026.md)
