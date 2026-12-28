# Blind validation • 1 trials

Locked "2026-12-27T10:41:47Z" UTC · SHA-256 `8f87b1a9a84e0f3319b5eac6e7b33532a7af13cabf8c5abf4766dc6c82348044`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 13015 | 12743 | 12743–12743 | 0.00 | +2.135% | 2.135% | INFO
High | p95_us | 16575 | 15799 | 15799–15799 | 0.00 | +4.912% | 4.912% | INFO
High | p99_us | 18479 | 17887 | 17887–17887 | 0.00 | +3.310% | 3.310% | PASS
High | ok_p50_us | 13015 | 12743 | 12743–12743 | 0.00 | +2.135% | 2.135% | INFO
High | ok_p95_us | 16575 | 15799 | 15799–15799 | 0.00 | +4.912% | 4.912% | INFO
High | ok_p99_us | 18479 | 17887 | 17887–17887 | 0.00 | +3.310% | 3.310% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 600 | 450 | 450–450 | 0.00 | +33.333% | 33.333% | FAIL
Cache offline | p50_us | 16303 | 15847 | 15847–15847 | 0.00 | +2.878% | 2.878% | INFO
Cache offline | p95_us | 19247 | 17391 | 17391–17391 | 0.00 | +10.672% | 10.672% | INFO
Cache offline | p99_us | 21311 | 18815 | 18815–18815 | 0.00 | +13.266% | 13.266% | PASS
Cache offline | ok_p50_us | 16303 | 15847 | 15847–15847 | 0.00 | +2.878% | 2.878% | INFO
Cache offline | ok_p95_us | 19247 | 17391 | 17391–17391 | 0.00 | +10.672% | 10.672% | INFO
Cache offline | ok_p99_us | 21311 | 18815 | 18815–18815 | 0.00 | +13.266% | 13.266% | PASS
Cache offline | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS

**INVALID**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 260052 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4780956 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

- Trial 1 invalid. Capacity not bracketed or low load exceeded 35%.
- Trial 1 Capacity max_sustainable_rps predicted 600, observed 450 (33.333% absolute deviation).
- Capacity outside ±50 RPS, observed 450–450 RPS.