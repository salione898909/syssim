# Blind validation • 1 trials

Locked "2026-12-27T11:57:26Z" UTC · SHA-256 `34ddc2a09f17f62d2239f2e23bacdb41d0648d4ea4bb758d10243da150566fe6`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12663 | 12511 | 12511–12511 | 0.00 | +1.215% | 1.215% | INFO
High | p95_us | 16215 | 14951 | 14951–14951 | 0.00 | +8.454% | 8.454% | INFO
High | p99_us | 18127 | 16415 | 16415–16415 | 0.00 | +10.429% | 10.429% | PASS
High | ok_p50_us | 12663 | 12511 | 12511–12511 | 0.00 | +1.215% | 1.215% | INFO
High | ok_p95_us | 16215 | 14951 | 14951–14951 | 0.00 | +8.454% | 8.454% | INFO
High | ok_p99_us | 18127 | 16415 | 16415–16415 | 0.00 | +10.429% | 10.429% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 650 | 450 | 450–450 | 0.00 | +44.444% | 44.444% | FAIL
Cache offline | p50_us | 15911 | 15863 | 15863–15863 | 0.00 | +0.303% | 0.303% | INFO
Cache offline | p95_us | 18975 | 18447 | 18447–18447 | 0.00 | +2.862% | 2.862% | INFO
Cache offline | p99_us | 21135 | 26527 | 26527–26527 | 0.00 | -20.326% | 20.326% | PASS
Cache offline | ok_p50_us | 15911 | 15863 | 15863–15863 | 0.00 | +0.303% | 0.303% | INFO
Cache offline | ok_p95_us | 18975 | 18447 | 18447–18447 | 0.00 | +2.862% | 2.862% | INFO
Cache offline | ok_p99_us | 21135 | 26367 | 26367–26367 | 0.00 | -19.843% | 19.843% | PASS
Cache offline | error_bps | 0 | 6 | 6–6 | 0.00 | -0.060 pp | 0.060 pp | PASS

**INVALID**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 230046 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4780956 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1439].

- Trial 1 invalid. Capacity not bracketed or low load exceeded 35%.
- Trial 1 Capacity max_sustainable_rps predicted 650, observed 450 (44.444% absolute deviation).
- Capacity outside ±50 RPS, observed 450–450 RPS.