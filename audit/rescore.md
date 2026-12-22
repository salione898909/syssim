# Retrospective validation (NOT A BLIND TEST) • 10 trials

Locked "2026-12-22T07:51:18Z" UTC · SHA-256 `606f4db295e0086df1985e1c2a2ac8edc1a444aa4d1ca5278d050d9825c7d9a2`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 25 (±25 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12431 | 12295 | 12263–12335 | 0.59 | +1.106% | 1.370% | INFO
High | p95_us | 15623 | 14667 | 14479–14935 | 3.11 | +6.518% | 7.901% | INFO
High | p99_us | 17391 | 16211 | 15983–16343 | 2.22 | +7.279% | 8.809% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 675 | 675 | 650–675 | 3.70 | within 1 step (±25 RPS) | 3.846% | PASS
Cache offline | p50_us | 50111 | 47711 | 47615–47775 | 0.34 | +5.030% | 5.242% | CENSORED
Cache offline | p95_us | 50111 | 49903 | 49727–50047 | 0.64 | +0.417% | 0.772% | CENSORED
Cache offline | p99_us | 50111 | 50623 | 50207–52351 | 4.24 | -1.011% | 4.279% | CENSORED
Cache offline | error_bps | 7972 | 3773.5 | 3708–3847 | 3.68 | +41.985 pp | 42.640 pp | FAIL

**FAIL**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

The error gate and censoring rule were added after the original commitment. This is a retrospective assessment, with the original predictions unchanged.

Saved observations SHA-256 `034d86f4864d6f44c2bb25ca9d35e381b51a443150b26dba311d5c39aec3beaa`. No new HTTP requests.

- Trial 1 Cache offline error_bps predicted 7972, observed 3777 (41.950 pp absolute deviation).
- Trial 2 Cache offline error_bps predicted 7972, observed 3847 (41.250 pp absolute deviation).
- Trial 3 Cache offline error_bps predicted 7972, observed 3791 (41.810 pp absolute deviation).
- Trial 4 Cache offline error_bps predicted 7972, observed 3777 (41.950 pp absolute deviation).
- Trial 5 Cache offline error_bps predicted 7972, observed 3708 (42.640 pp absolute deviation).
- Trial 6 Cache offline error_bps predicted 7972, observed 3729 (42.430 pp absolute deviation).
- Trial 7 Cache offline error_bps predicted 7972, observed 3736 (42.360 pp absolute deviation).
- Trial 8 Cache offline error_bps predicted 7972, observed 3770 (42.020 pp absolute deviation).
- Trial 9 Cache offline error_bps predicted 7972, observed 3805 (41.670 pp absolute deviation).
- Trial 10 Cache offline error_bps predicted 7972, observed 3729 (42.430 pp absolute deviation).