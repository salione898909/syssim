# Executive verdict · VERIFIED

2026-12-28T10:00:33Z · SysSim 2.2.0 · Simulation only. This report does not certify compliance. Targets are RTO ≤ 5000 ms, RPO ≤ 0 writes and errors ≤ 10 bps.

## DORA Art. 24–25 hypothesis matrix

Baseline findings and remediated re-test proof

| Hypothesis | Seed | Model | RTO ms | Recovered | RPO writes | Errors / total | Error bps | Result |
|---|---|---|---|---|---|---|---|---|
| interruption / control | 41 | baseline | 0 | true | 0 | 0 / 4000 | 0.000 | PASS |
| interruption / control | 41 | remediated | 0 | true | 0 | 0 / 4000 | 0.000 | PASS |
| interruption / 3x surge | 41 | baseline | 0 | true | 0 | 0 / 12000 | 0.000 | PASS |
| interruption / 3x surge | 41 | remediated | 0 | true | 0 | 0 / 12000 | 0.000 | PASS |
| interruption / declared fault | 41 | baseline | 45001 | true | 0 | 900 / 4000 | 2250.000 | FAIL |
| interruption / declared fault | 41 | remediated | 0 | true | 0 | 0 / 4000 | 0.000 | PASS |

## Policy delta P001–P013

```json
{
  "baseline": [
    "P013 api SPOT_WITHOUT_PDB_OR_FALLBACK. Set pdb_min_available: 80% on_demand_fallback: true"
  ],
  "introduced": [],
  "remediated": [],
  "resolved": [
    "P013 api SPOT_WITHOUT_PDB_OR_FALLBACK. Set pdb_min_available: 80% on_demand_fallback: true"
  ],
  "rules": [
    "P001",
    "P002",
    "P003",
    "P004",
    "P005",
    "P006",
    "P007",
    "P008",
    "P009",
    "P010",
    "P011",
    "P012",
    "P013"
  ]
}
```

## Model SHA-256

```json
{
  "baseline": "47f2b4e1d0d28a18195b9a2105d6761752c40b37698618579eb50e0780c5ccee",
  "remediated": "30ee2b949b7213ac64d40fda98f22ac5b9e38d4168a9b0a928aa1bea7cd27ef4"
}
```
