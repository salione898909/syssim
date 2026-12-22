# Blind validation • 10 trials

Locked "2026-12-22T12:43:00Z" UTC · SHA-256 `fdc6aca0b1a3d6096a667a8da8baf5541c85294ff298f3133c34d802eaaefb75`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 25 (±25 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12615 | 12303 | 12255–12343 | 0.72 | +2.536% | 2.938% | INFO
High | p95_us | 18079 | 18095 | 15991–18239 | 12.42 | -0.088% | 13.057% | INFO
High | p99_us | 21903 | 19767 | 19615–19887 | 1.38 | +10.806% | 11.665% | PASS
High | ok_p50_us | 12615 | 12303 | 12255–12343 | 0.72 | +2.536% | 2.938% | INFO
High | ok_p95_us | 18079 | 18095 | 15991–18239 | 12.42 | -0.088% | 13.057% | INFO
High | ok_p99_us | 21903 | 19767 | 19615–19887 | 1.38 | +10.806% | 11.665% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 650 | 650 | 650–675 | 3.85 | within 1 step (±25 RPS) | 3.704% | PASS
Cache offline | p50_us | 42399 | 44543 | 44319–44831 | 1.15 | -4.813% | 5.425% | INFO
Cache offline | p95_us | 47775 | 46783 | 46687–46943 | 0.55 | +2.120% | 2.330% | INFO
Cache offline | p99_us | 50111 | 47647 | 47391–47935 | 1.14 | +5.171% | 5.739% | CENSORED
Cache offline | ok_p50_us | 42399 | 44735 | 44511–44991 | 1.07 | -5.222% | 5.761% | INFO
Cache offline | ok_p95_us | 47455 | 46831 | 46751–47007 | 0.55 | +1.332% | 1.506% | INFO
Cache offline | ok_p99_us | 49247 | 47663 | 47391–47967 | 1.21 | +3.323% | 3.916% | PASS
Cache offline | error_bps | 388 | 857.5 | 798–902 | 12.13 | -4.695 pp | 5.140 pp | PASS

**INCONCLUSIVE**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 474062 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440].

fault simulated DB busy 9043468 us, doomed 81748 us (0.9039%). Success count predicted 1384, measured [1325, 1316, 1317, 1315, 1314, 1317, 1310, 1318, 1312, 1322].

No out-of-tolerance trials.
