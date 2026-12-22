# Blind validation • 1 trials

Locked "2026-12-22T15:13:52Z" UTC · SHA-256 `859898c1374ae939d933ca3a4afed6df6451a497f89bbcbe5e408361c1f0dc86`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12495 | 12383 | 12383–12383 | 0.00 | +0.904% | 0.904% | INFO
High | p95_us | 16031 | 14831 | 14831–14831 | 0.00 | +8.091% | 8.091% | INFO
High | p99_us | 17647 | 16287 | 16287–16287 | 0.00 | +8.350% | 8.350% | PASS
High | ok_p50_us | 12495 | 12383 | 12383–12383 | 0.00 | +0.904% | 0.904% | INFO
High | ok_p95_us | 16031 | 14831 | 14831–14831 | 0.00 | +8.091% | 8.091% | INFO
High | ok_p99_us | 17647 | 16287 | 16287–16287 | 0.00 | +8.350% | 8.350% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 650 | 650 | 650–650 | 0.00 | within 1 step (±50 RPS) | within 1 step (±50 RPS) | PASS
Cache offline | p50_us | 15719 | 15663 | 15663–15663 | 0.00 | +0.358% | 0.358% | INFO
Cache offline | p95_us | 18607 | 16735 | 16735–16735 | 0.00 | +11.186% | 11.186% | INFO
Cache offline | p99_us | 20239 | 17775 | 17775–17775 | 0.00 | +13.862% | 13.862% | PASS
Cache offline | ok_p50_us | 15719 | 15663 | 15663–15663 | 0.00 | +0.358% | 0.358% | INFO
Cache offline | ok_p95_us | 18607 | 16735 | 16735–16735 | 0.00 | +11.186% | 11.186% | INFO
Cache offline | ok_p99_us | 20239 | 17775 | 17775–17775 | 0.00 | +13.862% | 13.862% | PASS
Cache offline | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS

**PASS**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 216710 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4780956 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

No out-of-tolerance trials.
