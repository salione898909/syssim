# Blind validation • 1 trials

Locked "2026-12-27T10:43:43Z" UTC · SHA-256 `a17dca2f3f801c7392fd3a5f646bb41ab10031eba5cbf54f54c03880f4715ab8`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 13135 | 12991 | 12991–12991 | 0.00 | +1.108% | 1.108% | INFO
High | p95_us | 16911 | 19999 | 19999–19999 | 0.00 | -15.441% | 15.441% | INFO
High | p99_us | 18991 | 28239 | 28239–28239 | 0.00 | -32.749% | 32.749% | FAIL
High | ok_p50_us | 13135 | 12991 | 12991–12991 | 0.00 | +1.108% | 1.108% | INFO
High | ok_p95_us | 16911 | 19999 | 19999–19999 | 0.00 | -15.441% | 15.441% | INFO
High | ok_p99_us | 18991 | 28239 | 28239–28239 | 0.00 | -32.749% | 32.749% | FAIL
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 600 | 300 | 300–300 | 0.00 | +100.000% | 100.000% | FAIL
Cache offline | p50_us | 16359 | 16431 | 16431–16431 | 0.00 | -0.438% | 0.438% | INFO
Cache offline | p95_us | 19967 | 23247 | 23247–23247 | 0.00 | -14.109% | 14.109% | INFO
Cache offline | p99_us | 22063 | 34015 | 34015–34015 | 0.00 | -35.137% | 35.137% | FAIL
Cache offline | ok_p50_us | 16359 | 16431 | 16431–16431 | 0.00 | -0.438% | 0.438% | INFO
Cache offline | ok_p95_us | 19967 | 23247 | 23247–23247 | 0.00 | -14.109% | 14.109% | INFO
Cache offline | ok_p99_us | 22063 | 33887 | 33887–33887 | 0.00 | -34.892% | 34.892% | FAIL
Cache offline | error_bps | 0 | 34 | 34–34 | 0.00 | -0.340 pp | 0.340 pp | PASS

**INVALID**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 216710 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4777622 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1435].

- Trial 1 invalid. Capacity not bracketed or low load exceeded 35%.
- Trial 1 High p99_us predicted 18991, observed 28239 (32.749% absolute deviation).
- Trial 1 High ok_p99_us predicted 18991, observed 28239 (32.749% absolute deviation).
- Trial 1 Capacity max_sustainable_rps predicted 600, observed 300 (100.000% absolute deviation).
- Capacity outside ±50 RPS, observed 300–300 RPS.
- Trial 1 Cache offline p99_us predicted 22063, observed 34015 (35.137% absolute deviation).
- Trial 1 Cache offline ok_p99_us predicted 22063, observed 33887 (34.892% absolute deviation).