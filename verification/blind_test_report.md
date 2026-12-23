# Blind validation • 1 trials

Locked "2026-12-23T05:44:16Z" UTC · SHA-256 `b604c7ab33d4d3ae3f9befceeaf1c52e3be23ec98ab978332039794092d5cdd2`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12519 | 12391 | 12391–12391 | 0.00 | +1.033% | 1.033% | INFO
High | p95_us | 16511 | 14831 | 14831–14831 | 0.00 | +11.328% | 11.328% | INFO
High | p99_us | 18031 | 16303 | 16303–16303 | 0.00 | +10.599% | 10.599% | PASS
High | ok_p50_us | 12519 | 12391 | 12391–12391 | 0.00 | +1.033% | 1.033% | INFO
High | ok_p95_us | 16511 | 14831 | 14831–14831 | 0.00 | +11.328% | 11.328% | INFO
High | ok_p99_us | 18031 | 16303 | 16303–16303 | 0.00 | +10.599% | 10.599% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 650 | 650 | 650–650 | 0.00 | within 1 step (±50 RPS) | within 1 step (±50 RPS) | PASS
Cache offline | p50_us | 15879 | 15815 | 15815–15815 | 0.00 | +0.405% | 0.405% | INFO
Cache offline | p95_us | 19071 | 17327 | 17327–17327 | 0.00 | +10.065% | 10.065% | INFO
Cache offline | p99_us | 20927 | 19391 | 19391–19391 | 0.00 | +7.921% | 7.921% | PASS
Cache offline | ok_p50_us | 15879 | 15815 | 15815–15815 | 0.00 | +0.405% | 0.405% | INFO
Cache offline | ok_p95_us | 19071 | 17327 | 17327–17327 | 0.00 | +10.065% | 10.065% | INFO
Cache offline | ok_p99_us | 20927 | 19391 | 19391–19391 | 0.00 | +7.921% | 7.921% | PASS
Cache offline | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS

**PASS**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 253384 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4780956 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

No out-of-tolerance trials.
