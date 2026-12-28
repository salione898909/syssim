# Blind validation • 1 trials

Locked "2026-12-27T11:56:54Z" UTC · SHA-256 `c8ee81646e63db870cbcd44ca3310cfb8d4e5a01c2c4a2a1e9efdede89de3bc5`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12655 | 12343 | 12343–12343 | 0.00 | +2.528% | 2.528% | INFO
High | p95_us | 16183 | 14831 | 14831–14831 | 0.00 | +9.116% | 9.116% | INFO
High | p99_us | 17951 | 16319 | 16319–16319 | 0.00 | +10.001% | 10.001% | PASS
High | ok_p50_us | 12655 | 12343 | 12343–12343 | 0.00 | +2.528% | 2.528% | INFO
High | ok_p95_us | 16183 | 14831 | 14831–14831 | 0.00 | +9.116% | 9.116% | INFO
High | ok_p99_us | 17951 | 16319 | 16319–16319 | 0.00 | +10.001% | 10.001% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 650 | 400 | 400–400 | 0.00 | +62.500% | 62.500% | FAIL
Cache offline | p50_us | 15855 | 16047 | 16047–16047 | 0.00 | -1.196% | 1.196% | INFO
Cache offline | p95_us | 18815 | 25103 | 25103–25103 | 0.00 | -25.049% | 25.049% | INFO
Cache offline | p99_us | 20335 | 60703 | 60703–60703 | 0.00 | -66.501% | 66.501% | FAIL
Cache offline | ok_p50_us | 15855 | 16087 | 16087–16087 | 0.00 | -1.442% | 1.442% | INFO
Cache offline | ok_p95_us | 18815 | 24815 | 24815–24815 | 0.00 | -24.179% | 24.179% | INFO
Cache offline | ok_p99_us | 20335 | 60703 | 60703–60703 | 0.00 | -66.501% | 66.501% | FAIL
Cache offline | error_bps | 0 | 236 | 236–236 | 0.00 | -2.360 pp | 2.360 pp | PASS

**INVALID**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 250050 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

fault simulated DB busy 4780956 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1406].

- Trial 1 invalid. Capacity not bracketed or low load exceeded 35%.
- Trial 1 Capacity max_sustainable_rps predicted 650, observed 400 (62.500% absolute deviation).
- Capacity outside ±50 RPS, observed 400–400 RPS.
- Trial 1 Cache offline p95_us predicted 18815, observed 25103 (25.049% absolute deviation).
- Trial 1 Cache offline p99_us predicted 20335, observed 60703 (66.501% absolute deviation).
- Trial 1 Cache offline ok_p99_us predicted 20335, observed 60703 (66.501% absolute deviation).