# Blind validation • 1 trials

Locked "2026-12-27T10:42:22Z" UTC · SHA-256 `b00a6f5e75d0eca4386739971fa773ac9cedb0b98700c91ba2dd9c12cee5d310`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 50 (±50 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12839 | 12767 | 12767–12767 | 0.00 | +0.564% | 0.564% | INFO
High | p95_us | 16183 | 16359 | 16359–16359 | 0.00 | -1.076% | 1.076% | INFO
High | p99_us | 17887 | 27071 | 27071–27071 | 0.00 | -33.926% | 33.926% | FAIL
High | ok_p50_us | 12839 | 12767 | 12767–12767 | 0.00 | +0.564% | 0.564% | INFO
High | ok_p95_us | 16183 | 16359 | 16359–16359 | 0.00 | -1.076% | 1.076% | INFO
High | ok_p99_us | 17887 | 26111 | 26111–26111 | 0.00 | -31.496% | 31.496% | FAIL
High | error_bps | 0 | 6 | 6–6 | 0.00 | -0.060 pp | 0.060 pp | PASS
Capacity | max_sustainable_rps | 600 | 600 | 600–600 | 0.00 | within 1 step (±50 RPS) | within 1 step (±50 RPS) | PASS
Cache offline | p50_us | 16087 | 16119 | 16119–16119 | 0.00 | -0.199% | 0.199% | INFO
Cache offline | p95_us | 19023 | 19215 | 19215–19215 | 0.00 | -0.999% | 0.999% | INFO
Cache offline | p99_us | 20719 | 22911 | 22911–22911 | 0.00 | -9.567% | 9.567% | PASS
Cache offline | ok_p50_us | 16087 | 16119 | 16119–16119 | 0.00 | -0.199% | 0.199% | INFO
Cache offline | ok_p95_us | 19023 | 19215 | 19215–19215 | 0.00 | -0.999% | 0.999% | INFO
Cache offline | ok_p99_us | 20719 | 22911 | 22911–22911 | 0.00 | -9.567% | 9.567% | PASS
Cache offline | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS

**FAIL**

## Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 250050 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1439].

fault simulated DB busy 4780956 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440].

- Trial 1 High p99_us predicted 17887, observed 27071 (33.926% absolute deviation).
- Trial 1 High ok_p99_us predicted 17887, observed 26111 (31.496% absolute deviation).