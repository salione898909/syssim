# Blind validation • 1 trials

Locked "2026-12-27T05:29:07Z" UTC · SHA-256 `4f059cf4909e355402bf422558964084878cfef2f4179b84b628da1fc10d0578`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12863 | 12695 | 12695–12695 | 0.00 | +1.323% | 1.323% | INFO
High | p95_us | 16623 | 15783 | 15783–15783 | 0.00 | +5.322% | 5.322% | INFO
High | p99_us | 18047 | 17711 | 17711–17711 | 0.00 | +1.897% | 1.897% | PASS
High | ok_p50_us | 12863 | 12695 | 12695–12695 | 0.00 | +1.323% | 1.323% | INFO
High | ok_p95_us | 16623 | 15783 | 15783–15783 | 0.00 | +5.322% | 5.322% | INFO
High | ok_p99_us | 18047 | 17711 | 17711–17711 | 0.00 | +1.897% | 1.897% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 600 | 600 | 600–600 | 0.00 | within 1 step (±50 RPS) | within 1 step (±50 RPS) | PASS
Cache offline | p50_us | 15999 | 15671 | 15671–15671 | 0.00 | +2.093% | 2.093% | INFO
Cache offline | p95_us | 19663 | 16799 | 16799–16799 | 0.00 | +17.049% | 17.049% | INFO
Cache offline | p99_us | 21903 | 18639 | 18639–18639 | 0.00 | +17.512% | 17.512% | PASS
Cache offline | ok_p50_us | 15999 | 15671 | 15671–15671 | 0.00 | +2.093% | 2.093% | INFO
Cache offline | ok_p95_us | 19663 | 16799 | 16799–16799 | 0.00 | +17.049% | 17.049% | INFO
Cache offline | ok_p99_us | 21903 | 18639 | 18639–18639 | 0.00 | +17.512% | 17.512% | PASS
Cache offline | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS

**PASS**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 216710 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4777622 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

No out-of-tolerance trials.
