# Retrospective validation (NOT A BLIND TEST) • 10 trials

Locked "2026-12-22T12:40:15Z" UTC · SHA-256 `4a1639fc042ac9f4fbdec7f675600b7226b7f0d179f2a56390e31bbd5403e12c`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 25 (±25 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12447 | 12299 | 12263–12391 | 1.04 | +1.203% | 1.500% | INFO
High | p95_us | 15695 | 14711 | 14519–15191 | 4.57 | +6.689% | 8.100% | INFO
High | p99_us | 17679 | 16303 | 15927–16959 | 6.33 | +8.440% | 11.000% | PASS
High | ok_p50_us | 12447 | 12299 | 12263–12391 | 1.04 | +1.203% | 1.500% | INFO
High | ok_p95_us | 15695 | 14711 | 14519–15191 | 4.57 | +6.689% | 8.100% | INFO
High | ok_p99_us | 17679 | 16303 | 15927–16959 | 6.33 | +8.440% | 11.000% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 675 | 650 | 650–675 | 3.85 | +3.846% | 3.846% | PASS
Cache offline | p50_us | 47455 | 47727 | 47647–47807 | 0.34 | -0.570% | 0.736% | INFO
Cache offline | p95_us | 50111 | 49983 | 49759–50143 | 0.77 | +0.256% | 0.707% | CENSORED
Cache offline | p99_us | 50111 | 50719 | 50431–53279 | 5.62 | -1.199% | 5.946% | CENSORED
Cache offline | ok_p50_us | 47839 | 48591 | 48479–48671 | 0.40 | -1.548% | 1.709% | INFO
Cache offline | ok_p95_us | 49695 | 50127 | 49919–50303 | 0.77 | -0.862% | 1.209% | INFO
Cache offline | ok_p99_us | 49695 | 51215 | 50431–55423 | 9.75 | -2.968% | 10.335% | PASS
Cache offline | error_bps | 4277 | 3798 | 3715–3875 | 4.21 | +4.790 pp | 5.620 pp | PASS

**INCONCLUSIVE**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 213376 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440].

fault simulated DB busy 3021065 us, doomed 290519 us (9.6164%). Success count predicted 824, measured [882, 893, 899, 895, 890, 893, 899, 890, 905, 893].

No out-of-tolerance trials.
