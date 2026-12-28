# Blind validation • 1 trials

Locked "2026-12-28T10:02:42Z" UTC · SHA-256 `02417e9860778a28754c41394d4cac996a593e0f655819f9f6c069b882204487`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12663 | 12551 | 12551–12551 | 0.00 | +0.892% | 0.892% | INFO
High | p95_us | 17295 | 15975 | 15975–15975 | 0.00 | +8.263% | 8.263% | INFO
High | p99_us | 19583 | 20191 | 20191–20191 | 0.00 | -3.011% | 3.011% | PASS
High | ok_p50_us | 12663 | 12551 | 12551–12551 | 0.00 | +0.892% | 0.892% | INFO
High | ok_p95_us | 17295 | 15975 | 15975–15975 | 0.00 | +8.263% | 8.263% | INFO
High | ok_p99_us | 19583 | 20191 | 20191–20191 | 0.00 | -3.011% | 3.011% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 600 | 650 | 650–650 | 0.00 | -7.692% | 7.692% | PASS
Cache offline | p50_us | 15879 | 15631 | 15631–15631 | 0.00 | +1.587% | 1.587% | INFO
Cache offline | p95_us | 20143 | 16815 | 16815–16815 | 0.00 | +19.792% | 19.792% | INFO
Cache offline | p99_us | 22767 | 18655 | 18655–18655 | 0.00 | +22.042% | 22.042% | PASS
Cache offline | ok_p50_us | 15879 | 15631 | 15631–15631 | 0.00 | +1.587% | 1.587% | INFO
Cache offline | ok_p95_us | 20143 | 16815 | 16815–16815 | 0.00 | +19.792% | 19.792% | INFO
Cache offline | ok_p99_us | 22767 | 18655 | 18655–18655 | 0.00 | +22.042% | 22.042% | PASS
Cache offline | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS

**PASS**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 210042 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4777622 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

No out-of-tolerance trials.
