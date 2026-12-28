# Blind validation • 1 trials

Locked "2026-12-27T10:40:31Z" UTC · SHA-256 `57374e6ef4e347f8a7db1def8fff81f6827cb73670e3b593e8023a0ba6b92cb6`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12719 | 12527 | 12527–12527 | 0.00 | +1.533% | 1.533% | INFO
High | p95_us | 18367 | 15615 | 15615–15615 | 0.00 | +17.624% | 17.624% | INFO
High | p99_us | 21023 | 17823 | 17823–17823 | 0.00 | +17.954% | 17.954% | PASS
High | ok_p50_us | 12719 | 12527 | 12527–12527 | 0.00 | +1.533% | 1.533% | INFO
High | ok_p95_us | 18367 | 15615 | 15615–15615 | 0.00 | +17.624% | 17.624% | INFO
High | ok_p99_us | 21023 | 17823 | 17823–17823 | 0.00 | +17.954% | 17.954% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 600 | 500 | 500–500 | 0.00 | +20.000% | 20.000% | FAIL
Cache offline | p50_us | 16007 | 15951 | 15951–15951 | 0.00 | +0.351% | 0.351% | INFO
Cache offline | p95_us | 21103 | 17503 | 17503–17503 | 0.00 | +20.568% | 20.568% | INFO
Cache offline | p99_us | 23935 | 18959 | 18959–18959 | 0.00 | +26.246% | 26.246% | FAIL
Cache offline | ok_p50_us | 16007 | 15951 | 15951–15951 | 0.00 | +0.351% | 0.351% | INFO
Cache offline | ok_p95_us | 21103 | 17503 | 17503–17503 | 0.00 | +20.568% | 20.568% | INFO
Cache offline | ok_p99_us | 23935 | 18959 | 18959–18959 | 0.00 | +26.246% | 26.246% | FAIL
Cache offline | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS

**FAIL**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 210042 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4774288 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

- Capacity outside ±50 RPS, observed 500–500 RPS.
- Trial 1 Cache offline p99_us predicted 23935, observed 18959 (26.246% absolute deviation).
- Trial 1 Cache offline ok_p99_us predicted 23935, observed 18959 (26.246% absolute deviation).