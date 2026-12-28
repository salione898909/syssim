# Blind validation • 1 trials

Locked "2026-12-27T10:41:17Z" UTC · SHA-256 `1883cba06389da40d7acb2150c1bcf2d89d99eac97bbe6e4af01c2cfa3ddd571`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12983 | 12551 | 12551–12551 | 0.00 | +3.442% | 3.442% | INFO
High | p95_us | 16911 | 15831 | 15831–15831 | 0.00 | +6.822% | 6.822% | INFO
High | p99_us | 18447 | 24511 | 24511–24511 | 0.00 | -24.740% | 24.740% | PASS
High | ok_p50_us | 12983 | 12559 | 12559–12559 | 0.00 | +3.376% | 3.376% | INFO
High | ok_p95_us | 16911 | 15839 | 15839–15839 | 0.00 | +6.768% | 6.768% | INFO
High | ok_p99_us | 18447 | 24511 | 24511–24511 | 0.00 | -24.740% | 24.740% | PASS
High | error_bps | 0 | 34 | 34–34 | 0.00 | -0.340 pp | 0.340 pp | PASS
Capacity | max_sustainable_rps | 600 | 300 | 300–300 | 0.00 | +100.000% | 100.000% | FAIL
Cache offline | p50_us | 16127 | 15863 | 15863–15863 | 0.00 | +1.664% | 1.664% | INFO
Cache offline | p95_us | 19775 | 17103 | 17103–17103 | 0.00 | +15.623% | 15.623% | INFO
Cache offline | p99_us | 21887 | 18575 | 18575–18575 | 0.00 | +17.830% | 17.830% | PASS
Cache offline | ok_p50_us | 16127 | 15863 | 15863–15863 | 0.00 | +1.664% | 1.664% | INFO
Cache offline | ok_p95_us | 19775 | 17103 | 17103–17103 | 0.00 | +15.623% | 15.623% | INFO
Cache offline | ok_p99_us | 21887 | 18575 | 18575–18575 | 0.00 | +17.830% | 17.830% | PASS
Cache offline | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS

**INVALID**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 263386 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1435].

fault simulated DB busy 4777622 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

- Trial 1 invalid. Capacity not bracketed or low load exceeded 35%.
- Trial 1 Capacity max_sustainable_rps predicted 600, observed 300 (100.000% absolute deviation).
- Capacity outside ±50 RPS, observed 300–300 RPS.