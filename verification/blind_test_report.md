# Blind validation • 1 trials

Locked "2026-12-22T13:24:34Z" UTC · SHA-256 `a34ee52cc4c23642e4c521b1d66131eca80c88581008aa8ce763102fb14bf6f4`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12479 | 12311 | 12311–12311 | 0.00 | +1.365% | 1.365% | INFO
High | p95_us | 15735 | 14631 | 14631–14631 | 0.00 | +7.546% | 7.546% | INFO
High | p99_us | 17439 | 16207 | 16207–16207 | 0.00 | +7.602% | 7.602% | PASS
High | ok_p50_us | 12479 | 12311 | 12311–12311 | 0.00 | +1.365% | 1.365% | INFO
High | ok_p95_us | 15735 | 14631 | 14631–14631 | 0.00 | +7.546% | 7.546% | INFO
High | ok_p99_us | 17439 | 16207 | 16207–16207 | 0.00 | +7.602% | 7.602% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 650 | 650 | 650–650 | 0.00 | within 1 step (±50 RPS) | within 1 step (±50 RPS) | PASS
Cache offline | p50_us | 15663 | 15623 | 15623–15623 | 0.00 | +0.256% | 0.256% | INFO
Cache offline | p95_us | 18351 | 16543 | 16543–16543 | 0.00 | +10.929% | 10.929% | INFO
Cache offline | p99_us | 19823 | 17711 | 17711–17711 | 0.00 | +11.925% | 11.925% | PASS
Cache offline | ok_p50_us | 15663 | 15623 | 15623–15623 | 0.00 | +0.256% | 0.256% | INFO
Cache offline | ok_p95_us | 18351 | 16543 | 16543–16543 | 0.00 | +10.929% | 10.929% | INFO
Cache offline | ok_p99_us | 19823 | 17711 | 17711–17711 | 0.00 | +11.925% | 11.925% | PASS
Cache offline | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS

**PASS**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 240048 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4780956 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

No out-of-tolerance trials.
