# Blind validation • 1 trials

Locked "2026-12-23T01:17:18Z" UTC · SHA-256 `b9883b45b9870c88462fe3de3b0442b6d28aef64c18ea6d7206befde6f55eba5`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12447 | 12335 | 12335–12335 | 0.00 | +0.908% | 0.908% | INFO
High | p95_us | 15719 | 14895 | 14895–14895 | 0.00 | +5.532% | 5.532% | INFO
High | p99_us | 17359 | 16495 | 16495–16495 | 0.00 | +5.238% | 5.238% | PASS
High | ok_p50_us | 12447 | 12335 | 12335–12335 | 0.00 | +0.908% | 0.908% | INFO
High | ok_p95_us | 15719 | 14895 | 14895–14895 | 0.00 | +5.532% | 5.532% | INFO
High | ok_p99_us | 17359 | 16495 | 16495–16495 | 0.00 | +5.238% | 5.238% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 650 | 650 | 650–650 | 0.00 | within 1 step (±50 RPS) | within 1 step (±50 RPS) | PASS
Cache offline | p50_us | 15655 | 15687 | 15687–15687 | 0.00 | -0.204% | 0.204% | INFO
Cache offline | p95_us | 18367 | 17119 | 17119–17119 | 0.00 | +7.290% | 7.290% | INFO
Cache offline | p99_us | 19887 | 21471 | 21471–21471 | 0.00 | -7.377% | 7.377% | PASS
Cache offline | ok_p50_us | 15655 | 15687 | 15687–15687 | 0.00 | -0.204% | 0.204% | INFO
Cache offline | ok_p95_us | 18367 | 17119 | 17119–17119 | 0.00 | +7.290% | 7.290% | INFO
Cache offline | ok_p99_us | 19887 | 21471 | 21471–21471 | 0.00 | -7.377% | 7.377% | PASS
Cache offline | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS

**PASS**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 236714 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4780956 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

No out-of-tolerance trials.
