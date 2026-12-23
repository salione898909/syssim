# Blind validation • 10 trials

Locked "2026-12-23T01:30:22Z" UTC · SHA-256 `d8d94b9d24608cff7357de8feaf7720566c787f4f8d984a19737b9ce1ca815d6`

Commit reference `30e4a124bb3e81b8082985669378aeef45d82480` (operator supplied).

Scoring v14.1 · Witness `https://github.com/salione898909/syssim/issues/2` (operator supplied)

Holdout 480 RPS. Capacity grid step_rps = 25 (±25 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12999 | 12771 | 12751–12791 | 0.31 | +1.785% | 1.945% | INFO
High | p95_us | 17295 | 13343 | 13223–14079 | 6.42 | +29.619% | 30.795% | INFO
High | p99_us | 19503 | 17351 | 17263–17391 | 0.74 | +12.403% | 12.976% | PASS
High | ok_p50_us | 12999 | 12771 | 12751–12791 | 0.31 | +1.785% | 1.945% | INFO
High | ok_p95_us | 17295 | 13343 | 13223–14079 | 6.42 | +29.619% | 30.795% | INFO
High | ok_p99_us | 19503 | 17351 | 17263–17391 | 0.74 | +12.403% | 12.976% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 650 | 650 | 650–650 | 0.00 | within 1 step (±25 RPS) | within 1 step (±25 RPS) | PASS
Cache offline | p50_us | 42655 | 28335 | 28319–28335 | 0.06 | +50.538% | 50.623% | INFO
Cache offline | p95_us | 46847 | 50303 | 50271–51263 | 1.97 | -6.870% | 8.614% | INFO
Cache offline | p99_us | 48223 | 51375 | 51295–59967 | 16.88 | -6.135% | 19.584% | PASS
Cache offline | ok_p50_us | 39583 | 23631 | 22927–24095 | 4.94 | +67.505% | 72.648% | INFO
Cache offline | ok_p95_us | 47103 | 31599 | 31295–32047 | 2.38 | +49.065% | 50.513% | INFO
Cache offline | ok_p99_us | 48191 | 32679 | 32495–32863 | 1.13 | +47.468% | 48.303% | FAIL
Cache offline | error_bps | 5451 | 5891.5 | 5854–5916 | 1.05 | -4.405 pp | 4.650 pp | PASS

**FAIL**

At 100 bps observed or above, predicting half or less fails independently of the band.

High error limit at median 100 bps, median margin +100.00 bps, tightest trial margin +100.00 bps. 

Cache offline error limit at median 1000 bps, median margin +559.50 bps, tightest trial margin +535.00 bps. 

## Known Misses & Scope

Error limits use each observation independently. Healthy zero allows 100 bps. Otherwise use half rounded to nearest, bounded to 200–1000 bps. A zero prediction at 100 bps observed or above always fails. CENSORED earns no latency credit.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 354893 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440].

fault simulated DB busy 2999822 us, doomed 8581 us (0.2861%). Success count predicted 655, measured [591, 597, 589, 590, 594, 588, 592, 591, 594, 596].

- Trial 1 High p95_us predicted 17295, observed 13223 (30.795% absolute deviation).
- Trial 3 High p95_us predicted 17295, observed 13295 (30.086% absolute deviation).
- Trial 4 High p95_us predicted 17295, observed 13391 (29.154% absolute deviation).
- Trial 5 High p95_us predicted 17295, observed 13231 (30.716% absolute deviation).
- Trial 6 High p95_us predicted 17295, observed 13479 (28.311% absolute deviation).
- Trial 7 High p95_us predicted 17295, observed 13279 (30.243% absolute deviation).
- Trial 8 High p95_us predicted 17295, observed 13351 (29.541% absolute deviation).
- Trial 9 High p95_us predicted 17295, observed 13431 (28.769% absolute deviation).
- Trial 10 High p95_us predicted 17295, observed 13335 (29.696% absolute deviation).
- Trial 1 High ok_p95_us predicted 17295, observed 13223 (30.795% absolute deviation).
- Trial 3 High ok_p95_us predicted 17295, observed 13295 (30.086% absolute deviation).
- Trial 4 High ok_p95_us predicted 17295, observed 13391 (29.154% absolute deviation).
- Trial 5 High ok_p95_us predicted 17295, observed 13231 (30.716% absolute deviation).
- Trial 6 High ok_p95_us predicted 17295, observed 13479 (28.311% absolute deviation).
- Trial 7 High ok_p95_us predicted 17295, observed 13279 (30.243% absolute deviation).
- Trial 8 High ok_p95_us predicted 17295, observed 13351 (29.541% absolute deviation).
- Trial 9 High ok_p95_us predicted 17295, observed 13431 (28.769% absolute deviation).
- Trial 10 High ok_p95_us predicted 17295, observed 13335 (29.696% absolute deviation).
- Trial 1 Cache offline p50_us predicted 42655, observed 28335 (50.538% absolute deviation).
- Trial 2 Cache offline p50_us predicted 42655, observed 28319 (50.623% absolute deviation).
- Trial 3 Cache offline p50_us predicted 42655, observed 28335 (50.538% absolute deviation).
- Trial 4 Cache offline p50_us predicted 42655, observed 28335 (50.538% absolute deviation).
- Trial 5 Cache offline p50_us predicted 42655, observed 28319 (50.623% absolute deviation).
- Trial 6 Cache offline p50_us predicted 42655, observed 28335 (50.538% absolute deviation).
- Trial 7 Cache offline p50_us predicted 42655, observed 28335 (50.538% absolute deviation).
- Trial 8 Cache offline p50_us predicted 42655, observed 28335 (50.538% absolute deviation).
- Trial 9 Cache offline p50_us predicted 42655, observed 28319 (50.623% absolute deviation).
- Trial 10 Cache offline p50_us predicted 42655, observed 28335 (50.538% absolute deviation).
- Trial 1 Cache offline ok_p50_us predicted 39583, observed 23775 (66.490% absolute deviation).
- Trial 2 Cache offline ok_p50_us predicted 39583, observed 24095 (64.279% absolute deviation).
- Trial 3 Cache offline ok_p50_us predicted 39583, observed 23951 (65.267% absolute deviation).
- Trial 4 Cache offline ok_p50_us predicted 39583, observed 23519 (68.302% absolute deviation).
- Trial 5 Cache offline ok_p50_us predicted 39583, observed 23743 (66.714% absolute deviation).
- Trial 6 Cache offline ok_p50_us predicted 39583, observed 22927 (72.648% absolute deviation).
- Trial 7 Cache offline ok_p50_us predicted 39583, observed 23887 (65.709% absolute deviation).
- Trial 8 Cache offline ok_p50_us predicted 39583, observed 23215 (70.506% absolute deviation).
- Trial 9 Cache offline ok_p50_us predicted 39583, observed 22959 (72.407% absolute deviation).
- Trial 10 Cache offline ok_p50_us predicted 39583, observed 23519 (68.302% absolute deviation).
- Trial 1 Cache offline ok_p95_us predicted 47103, observed 31567 (49.216% absolute deviation).
- Trial 2 Cache offline ok_p95_us predicted 47103, observed 31743 (48.389% absolute deviation).
- Trial 3 Cache offline ok_p95_us predicted 47103, observed 31663 (48.764% absolute deviation).
- Trial 4 Cache offline ok_p95_us predicted 47103, observed 31535 (49.367% absolute deviation).
- Trial 5 Cache offline ok_p95_us predicted 47103, observed 31599 (49.065% absolute deviation).
- Trial 6 Cache offline ok_p95_us predicted 47103, observed 31487 (49.595% absolute deviation).
- Trial 7 Cache offline ok_p95_us predicted 47103, observed 32047 (46.981% absolute deviation).
- Trial 8 Cache offline ok_p95_us predicted 47103, observed 31679 (48.688% absolute deviation).
- Trial 9 Cache offline ok_p95_us predicted 47103, observed 31295 (50.513% absolute deviation).
- Trial 10 Cache offline ok_p95_us predicted 47103, observed 31599 (49.065% absolute deviation).
- Trial 1 Cache offline ok_p99_us predicted 48191, observed 32495 (48.303% absolute deviation).
- Trial 2 Cache offline ok_p99_us predicted 48191, observed 32831 (46.785% absolute deviation).
- Trial 3 Cache offline ok_p99_us predicted 48191, observed 32655 (47.576% absolute deviation).
- Trial 4 Cache offline ok_p99_us predicted 48191, observed 32719 (47.288% absolute deviation).
- Trial 5 Cache offline ok_p99_us predicted 48191, observed 32671 (47.504% absolute deviation).
- Trial 6 Cache offline ok_p99_us predicted 48191, observed 32687 (47.432% absolute deviation).
- Trial 7 Cache offline ok_p99_us predicted 48191, observed 32607 (47.793% absolute deviation).
- Trial 8 Cache offline ok_p99_us predicted 48191, observed 32863 (46.642% absolute deviation).
- Trial 9 Cache offline ok_p99_us predicted 48191, observed 32735 (47.216% absolute deviation).
- Trial 10 Cache offline ok_p99_us predicted 48191, observed 32655 (47.576% absolute deviation).