# Blind validation • 1 trials

Locked "2026-12-27T11:56:17Z" UTC · SHA-256 `2d74119f89231d4e2eaec525e0932c5c81d99b288e6422c015ecf9f819629b4b`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12871 | 12487 | 12487–12487 | 0.00 | +3.075% | 3.075% | INFO
High | p95_us | 20047 | 16119 | 16119–16119 | 0.00 | +24.369% | 24.369% | INFO
High | p99_us | 24031 | 20319 | 20319–20319 | 0.00 | +18.269% | 18.269% | PASS
High | ok_p50_us | 12871 | 12487 | 12487–12487 | 0.00 | +3.075% | 3.075% | INFO
High | ok_p95_us | 20047 | 16119 | 16119–16119 | 0.00 | +24.369% | 24.369% | INFO
High | ok_p99_us | 24031 | 20319 | 20319–20319 | 0.00 | +18.269% | 18.269% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 600 | 500 | 500–500 | 0.00 | +20.000% | 20.000% | FAIL
Cache offline | p50_us | 15991 | 15815 | 15815–15815 | 0.00 | +1.113% | 1.113% | INFO
Cache offline | p95_us | 24079 | 18991 | 18991–18991 | 0.00 | +26.792% | 26.792% | INFO
Cache offline | p99_us | 27919 | 29615 | 29615–29615 | 0.00 | -5.727% | 5.727% | PASS
Cache offline | ok_p50_us | 15991 | 15823 | 15823–15823 | 0.00 | +1.062% | 1.062% | INFO
Cache offline | ok_p95_us | 24079 | 18895 | 18895–18895 | 0.00 | +27.436% | 27.436% | INFO
Cache offline | ok_p99_us | 27919 | 29103 | 29103–29103 | 0.00 | -4.068% | 4.068% | PASS
Cache offline | error_bps | 0 | 69 | 69–69 | 0.00 | -0.690 pp | 0.690 pp | PASS

**FAIL**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 206708 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4774288 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1430].

- Capacity outside ±50 RPS, observed 500–500 RPS.
- Trial 1 Cache offline p95_us predicted 24079, observed 18991 (26.792% absolute deviation).
- Trial 1 Cache offline ok_p95_us predicted 24079, observed 18895 (27.436% absolute deviation).