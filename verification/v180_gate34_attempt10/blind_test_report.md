# Blind validation • 1 trials

Locked "2026-12-27T10:43:03Z" UTC · SHA-256 `1d3b4c4f7ef575c03934b0096d4986e869fce8a83efbad11784e8caa12694953`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12607 | 12343 | 12343–12343 | 0.00 | +2.139% | 2.139% | INFO
High | p95_us | 16327 | 15615 | 15615–15615 | 0.00 | +4.560% | 4.560% | INFO
High | p99_us | 17951 | 24367 | 24367–24367 | 0.00 | -26.331% | 26.331% | FAIL
High | ok_p50_us | 12607 | 12343 | 12343–12343 | 0.00 | +2.139% | 2.139% | INFO
High | ok_p95_us | 16327 | 15647 | 15647–15647 | 0.00 | +4.346% | 4.346% | INFO
High | ok_p99_us | 17951 | 24367 | 24367–24367 | 0.00 | -26.331% | 26.331% | FAIL
High | error_bps | 0 | 20 | 20–20 | 0.00 | -0.200 pp | 0.200 pp | PASS
Capacity | max_sustainable_rps | 650 | 550 | 550–550 | 0.00 | +18.182% | 18.182% | FAIL
Cache offline | p50_us | 15919 | 15927 | 15927–15927 | 0.00 | -0.050% | 0.050% | INFO
Cache offline | p95_us | 18815 | 17711 | 17711–17711 | 0.00 | +6.233% | 6.233% | INFO
Cache offline | p99_us | 20607 | 19391 | 19391–19391 | 0.00 | +6.271% | 6.271% | PASS
Cache offline | ok_p50_us | 15919 | 15927 | 15927–15927 | 0.00 | -0.050% | 0.050% | INFO
Cache offline | ok_p95_us | 18815 | 17711 | 17711–17711 | 0.00 | +6.233% | 6.233% | INFO
Cache offline | ok_p99_us | 20607 | 19391 | 19391–19391 | 0.00 | +6.271% | 6.271% | PASS
Cache offline | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS

**FAIL**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 290058 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1437].

fault simulated DB busy 4780956 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

- Trial 1 High p99_us predicted 17951, observed 24367 (26.331% absolute deviation).
- Trial 1 High ok_p99_us predicted 17951, observed 24367 (26.331% absolute deviation).
- Capacity outside ±50 RPS, observed 550–550 RPS.