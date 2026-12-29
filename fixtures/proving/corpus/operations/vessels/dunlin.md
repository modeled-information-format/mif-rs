---
id: "b89b1220-e711-5105-bca1-92efb249d4ba"
type: "semantic"
created: "2020-01-06T00:00:00Z"
modified: "2020-01-06T00:00:00Z"
namespace: "operations/vessels"
title: "Dunlin"
summary: "A freight and passenger ferry for 268 people, built in 1997."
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
    target: "../berths/deepwater-arm.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2022-10-29T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "../berths/mussel-slip.md"
    metadata:
      validFrom: "2022-10-29T00:00:00Z"
      validUntil: "2024-06-27T00:00:00Z"
  - type: "ferry:berthed-at"
    target: "/operations/berths/jetty-four.md"
    metadata:
      validFrom: "2024-06-27T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "../../_shared/teams/tidewrights.md"
    metadata:
      validFrom: "2021-03-01T00:00:00Z"
      validUntil: "2023-08-21T00:00:00Z"
  - type: "ferry:maintained-by"
    target: "../../_shared/teams/copper-bench.md"
    metadata:
      validFrom: "2023-08-21T00:00:00Z"
  - type: "ferry:certified-by"
    target: "../certificates/dunlin-safety-certificate-2022.md"
  - type: "ferry:certified-by"
    target: "../certificates/dunlin-safety-certificate-2023.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/dunlin-safety-certificate-2024.md"
  - type: "ferry:certified-by"
    target: "/operations/certificates/dunlin-safety-certificate-2025.md"
  - type: "ferry:certified-by"
    target: "../certificates/dunlin-safety-certificate-2026.md"
ontology:
  "@type": "OntologyReference"
  id: "skerrow-ferries"
  version: "0.1.0"
entity:
  name: "Dunlin"
  entity_type: "vessel"
  status: "active"
---

# Dunlin

Dunlin is a freight and passenger ferry built in 1997. She carries 268 people at 14 knots and burns 156 litres of fuel an hour.

She steers poorly astern.

## Relationships

- ferry:berthed-at [Deepwater Arm](../berths/deepwater-arm.md) from 2021-03-01 until 2022-10-29
- ferry:berthed-at [Mussel Slip](../berths/mussel-slip.md) from 2022-10-29 until 2024-06-27
- ferry:berthed-at [Jetty Four](/operations/berths/jetty-four.md) since 2024-06-27
- ferry:maintained-by [Tidewrights](../../_shared/teams/tidewrights.md) from 2021-03-01 until 2023-08-21
- ferry:maintained-by [Copper Bench](../../_shared/teams/copper-bench.md) since 2023-08-21
- ferry:certified-by [Dunlin Safety Certificate 2022](../certificates/dunlin-safety-certificate-2022.md)
- ferry:certified-by [Dunlin Safety Certificate 2023](../certificates/dunlin-safety-certificate-2023.md)
- ferry:certified-by [Dunlin Safety Certificate 2024](/operations/certificates/dunlin-safety-certificate-2024.md)
- ferry:certified-by [Dunlin Safety Certificate 2025](/operations/certificates/dunlin-safety-certificate-2025.md)
- ferry:certified-by [Dunlin Safety Certificate 2026](../certificates/dunlin-safety-certificate-2026.md)
