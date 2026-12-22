# Retrospective validation (NOT A BLIND TEST) • 10 trials

Locked "2026-12-22T13:29:07Z" UTC · SHA-256 `1ce96e894e72574b19f2e8111397bb99b82034e1ee993fab8565224cb28f1601`

Commit reference `local_unlocked_timestamp` (operator supplied).

Scoring v14.1 · Witness `none` (operator supplied)

Holdout 480 RPS. Capacity grid step_rps = 25 (±25 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12527 | 12287 | 12239–12439 | 1.63 | +1.953% | 2.353% | INFO
High | p95_us | 17135 | 16315 | 15575–16879 | 7.99 | +5.026% | 10.016% | INFO
High | p99_us | 19535 | 17935 | 17775–18591 | 4.55 | +8.921% | 9.902% | PASS
High | ok_p50_us | 12527 | 12287 | 12239–12439 | 1.63 | +1.953% | 2.353% | INFO
High | ok_p95_us | 17135 | 16315 | 15575–16879 | 7.99 | +5.026% | 10.016% | INFO
High | ok_p99_us | 19535 | 17935 | 17775–18591 | 4.55 | +8.921% | 9.902% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 650 | 650 | 650–675 | 3.85 | within 1 step (±25 RPS) | 3.704% | PASS
Cache offline | p50_us | 46367 | 47423 | 46943–47775 | 1.75 | -2.227% | 2.947% | INFO
Cache offline | p95_us | 50111 | 49551 | 49343–49727 | 0.77 | +1.130% | 1.556% | CENSORED
Cache offline | p99_us | 50111 | 50255 | 49983–51327 | 2.67 | -0.287% | 2.369% | PASS
Cache offline | ok_p50_us | 46783 | 47775 | 47359–48063 | 1.47 | -2.076% | 2.663% | INFO
Cache offline | ok_p95_us | 49279 | 49567 | 49375–49663 | 0.58 | -0.581% | 0.773% | INFO
Cache offline | ok_p99_us | 50111 | 50015 | 49919–50975 | 2.11 | +0.192% | 1.695% | PASS
Cache offline | error_bps | 2097 | 1919.5 | 1861–2027 | 8.65 | +1.775 pp | 2.360 pp | PASS

**PASS**

At 100 bps observed or above, predicting half or less fails independently of the band.

Retrospective comparison of a v14 lock under v14.1. Original verdict preserved.

High error limit at median 100 bps, median margin +100.00 bps, tightest trial margin +100.00 bps. 

Cache offline error limit at median 960 bps, median margin +782.50 bps, tightest trial margin +695.00 bps. 

## Known Misses & Scope

Error limits use each observation independently. Healthy zero allows 100 bps. Otherwise use half rounded to nearest, bounded to 200–1000 bps. A zero prediction at 100 bps observed or above always fails. CENSORED earns no latency credit.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 365000 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440].

fault simulated DB busy 6016273 us, doomed 356273 us (5.9218%). Success count predicted 1138, measured [1160, 1163, 1172, 1151, 1168, 1164, 1154, 1165, 1148, 1166].

Saved observations SHA-256 `f32daf4f6c48e7f1364e9f8046d6e644c408dd65944e57a69026d454c9b492b6`. No new HTTP requests.

No out-of-tolerance trials.
