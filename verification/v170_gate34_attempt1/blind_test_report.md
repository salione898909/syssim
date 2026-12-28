# Blind validation • 1 trials

Locked "2026-12-27T08:36:36Z" UTC · SHA-256 `2e6f564c62153a0403f7ae7a54ec118406e5408307f5642dd5ac33fedf5613f1`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12767 | 12743 | 12743–12743 | 0.00 | +0.188% | 0.188% | INFO
High | p95_us | 18207 | 19791 | 19791–19791 | 0.00 | -8.004% | 8.004% | INFO
High | p99_us | 21231 | 31711 | 31711–31711 | 0.00 | -33.048% | 33.048% | FAIL
High | ok_p50_us | 12767 | 12743 | 12743–12743 | 0.00 | +0.188% | 0.188% | INFO
High | ok_p95_us | 18207 | 19791 | 19791–19791 | 0.00 | -8.004% | 8.004% | INFO
High | ok_p99_us | 21231 | 31711 | 31711–31711 | 0.00 | -33.048% | 33.048% | FAIL
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 600 | 250 | 250–250 | 0.00 | +140.000% | 140.000% | FAIL
Cache offline | p50_us | 15919 | 15823 | 15823–15823 | 0.00 | +0.607% | 0.607% | INFO
Cache offline | p95_us | 21359 | 18367 | 18367–18367 | 0.00 | +16.290% | 16.290% | INFO
Cache offline | p99_us | 24815 | 21999 | 21999–21999 | 0.00 | +12.801% | 12.801% | PASS
Cache offline | ok_p50_us | 15919 | 15823 | 15823–15823 | 0.00 | +0.607% | 0.607% | INFO
Cache offline | ok_p95_us | 21359 | 18367 | 18367–18367 | 0.00 | +16.290% | 16.290% | INFO
Cache offline | ok_p99_us | 24815 | 21999 | 21999–21999 | 0.00 | +12.801% | 12.801% | PASS
Cache offline | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS

**INVALID**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 223378 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4777622 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

- Trial 1 invalid. Capacity not bracketed or low load exceeded 35%.
- Trial 1 High p99_us predicted 21231, observed 31711 (33.048% absolute deviation).
- Trial 1 High ok_p99_us predicted 21231, observed 31711 (33.048% absolute deviation).
- Trial 1 Capacity max_sustainable_rps predicted 600, observed 250 (140.000% absolute deviation).
- Capacity outside ±50 RPS, observed 250–250 RPS.