# Blind validation • 10 trials

Locked "2026-12-22T07:51:18Z" UTC · SHA-256 `606f4db295e0086df1985e1c2a2ac8edc1a444aa4d1ca5278d050d9825c7d9a2`

Holdout 480 RPS. Capacity grid step_rps = 25 (±25 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute % | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12431 | 12295 | 12263–12335 | 0.59 | +1.11% | 1.37 | INFO
High | p95_us | 15623 | 14667 | 14479–14935 | 3.11 | +6.52% | 7.90 | INFO
High | p99_us | 17391 | 16211 | 15983–16343 | 2.22 | +7.28% | 8.81 | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.00% | 0.00 | INFO
Capacity | max_sustainable_rps | 675 | 675 | 650–675 | 3.70 | within 1 step (±25 RPS) | 3.85 | PASS
Cache offline | p50_us | 50111 | 47711 | 47615–47775 | 0.34 | +5.03% | 5.24 | INFO
Cache offline | p95_us | 50111 | 49903 | 49727–50047 | 0.64 | +0.42% | 0.77 | INFO
Cache offline | p99_us | 50111 | 50623 | 50207–52351 | 4.24 | -1.01% | 4.28 | PASS
Cache offline | error_bps | 7972 | 3773.5 | 3708–3847 | 3.68 | +111.26% | 114.99 | INFO

**PASS**

## Known Misses & Scope

Local HTTP only. Trials repeat on one server with a shared calibration. Latency p99 and capacity use locked median tolerances and worst-case limits ten percentage points higher. Other metrics are diagnostic. Relative error is undefined for nonzero predictions against zero observations.

- Trial 1 Cache offline error_bps predicted 7972, observed 3777 (111.07% absolute deviation).
- Trial 2 Cache offline error_bps predicted 7972, observed 3847 (107.23% absolute deviation).
- Trial 3 Cache offline error_bps predicted 7972, observed 3791 (110.29% absolute deviation).
- Trial 4 Cache offline error_bps predicted 7972, observed 3777 (111.07% absolute deviation).
- Trial 5 Cache offline error_bps predicted 7972, observed 3708 (114.99% absolute deviation).
- Trial 6 Cache offline error_bps predicted 7972, observed 3729 (113.78% absolute deviation).
- Trial 7 Cache offline error_bps predicted 7972, observed 3736 (113.38% absolute deviation).
- Trial 8 Cache offline error_bps predicted 7972, observed 3770 (111.46% absolute deviation).
- Trial 9 Cache offline error_bps predicted 7972, observed 3805 (109.51% absolute deviation).
- Trial 10 Cache offline error_bps predicted 7972, observed 3729 (113.78% absolute deviation).