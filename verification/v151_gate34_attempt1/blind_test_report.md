# Blind validation • 1 trials

Locked "2026-12-23T01:16:27Z" UTC · SHA-256 `b76d61787e9c2908e4cfc5bcfd8f97d14e992446c3a940acf4b84e2b84c0255e`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12503 | 12407 | 12407–12407 | 0.00 | +0.774% | 0.774% | INFO
High | p95_us | 16143 | 15223 | 15223–15223 | 0.00 | +6.043% | 6.043% | INFO
High | p99_us | 17567 | 16815 | 16815–16815 | 0.00 | +4.472% | 4.472% | PASS
High | ok_p50_us | 12503 | 12407 | 12407–12407 | 0.00 | +0.774% | 0.774% | INFO
High | ok_p95_us | 16143 | 15223 | 15223–15223 | 0.00 | +6.043% | 6.043% | INFO
High | ok_p99_us | 17567 | 16815 | 16815–16815 | 0.00 | +4.472% | 4.472% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 650 | 550 | 550–550 | 0.00 | +18.182% | 18.182% | FAIL
Cache offline | p50_us | 15727 | 15711 | 15711–15711 | 0.00 | +0.102% | 0.102% | INFO
Cache offline | p95_us | 18687 | 17279 | 17279–17279 | 0.00 | +8.149% | 8.149% | INFO
Cache offline | p99_us | 20191 | 19359 | 19359–19359 | 0.00 | +4.298% | 4.298% | PASS
Cache offline | ok_p50_us | 15727 | 15711 | 15711–15711 | 0.00 | +0.102% | 0.102% | INFO
Cache offline | ok_p95_us | 18687 | 17279 | 17279–17279 | 0.00 | +8.149% | 8.149% | INFO
Cache offline | ok_p99_us | 20191 | 19359 | 19359–19359 | 0.00 | +4.298% | 4.298% | PASS
Cache offline | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS

**FAIL**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 240048 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4780956 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

- Capacity outside ±50 RPS, observed 550–550 RPS.