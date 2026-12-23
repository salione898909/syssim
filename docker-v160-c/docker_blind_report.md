# Blind validation • 10 trials

Locked "2026-12-23T08:20:29Z" UTC · SHA-256 `9fdd3287d8cda0e33643396a3d026ca0e2ffa4c3a03ad3f4efeda0e63dd5cb61`

Commit reference `32a169bc406a590e0871275f4d54ea24f3cc1962` (operator supplied).

Scoring v14.1 · Witness `https://github.com/salione898909/syssim/issues/4` (operator supplied)

Holdout 480 RPS. Capacity grid step_rps = 25 (±25 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 13135 | 12791 | 12775–12815 | 0.31 | +2.689% | 2.818% | INFO
High | p95_us | 17359 | 13395 | 13319–13575 | 1.91 | +29.593% | 30.333% | INFO
High | p99_us | 19983 | 17439 | 17359–17519 | 0.92 | +14.588% | 15.116% | PASS
High | ok_p50_us | 13135 | 12791 | 12775–12815 | 0.31 | +2.689% | 2.818% | INFO
High | ok_p95_us | 17359 | 13395 | 13319–13575 | 1.91 | +29.593% | 30.333% | INFO
High | ok_p99_us | 19983 | 17439 | 17359–17519 | 0.92 | +14.588% | 15.116% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 625 | 650 | 650–650 | 0.00 | -3.846% | 3.846% | PASS
Cache offline | p50_us | 32415 | 17087 | 17055–17231 | 1.03 | +89.706% | 90.062% | INFO
Cache offline | p95_us | 43199 | 50463 | 50335–51487 | 2.28 | -14.395% | 16.097% | INFO
Cache offline | p99_us | 45919 | 51471 | 51391–63999 | 24.50 | -10.787% | 28.250% | PASS
Cache offline | ok_p50_us | 34335 | 17063 | 17039–17183 | 0.84 | +101.225% | 101.508% | INFO
Cache offline | ok_p95_us | 44383 | 17375 | 17327–17679 | 2.03 | +155.442% | 156.149% | INFO
Cache offline | ok_p99_us | 47263 | 17959 | 17519–21023 | 19.51 | +163.172% | 169.781% | FAIL
Cache offline | error_bps | 5361 | 1486 | 1451–1500 | 3.30 | +38.750 pp | 39.100 pp | FAIL

**FAIL**

At 100 bps observed or above, predicting half or less fails independently of the band.

High error limit at median 100 bps, median margin +100.00 bps, tightest trial margin +100.00 bps. 

Cache offline error limit at median 743 bps, median margin -3132.00 bps, tightest trial margin -3184.00 bps. 

## Known Misses & Scope

Error limits use each observation independently. Healthy zero allows 100 bps. Otherwise use half rounded to nearest, bounded to 200–1000 bps. A zero prediction at 100 bps observed or above always fails. CENSORED earns no latency credit.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 374143 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440].

fault simulated DB busy 9020628 us, doomed 0 us (0.0000%). Success count predicted 668, measured [1227, 1227, 1224, 1225, 1225, 1231, 1230, 1229, 1225, 1225].

- Trial 1 High p95_us predicted 17359, observed 13423 (29.323% absolute deviation).
- Trial 2 High p95_us predicted 17359, observed 13351 (30.020% absolute deviation).
- Trial 3 High p95_us predicted 17359, observed 13359 (29.942% absolute deviation).
- Trial 4 High p95_us predicted 17359, observed 13415 (29.400% absolute deviation).
- Trial 5 High p95_us predicted 17359, observed 13575 (27.875% absolute deviation).
- Trial 6 High p95_us predicted 17359, observed 13567 (27.950% absolute deviation).
- Trial 7 High p95_us predicted 17359, observed 13319 (30.333% absolute deviation).
- Trial 8 High p95_us predicted 17359, observed 13375 (29.787% absolute deviation).
- Trial 9 High p95_us predicted 17359, observed 13495 (28.633% absolute deviation).
- Trial 10 High p95_us predicted 17359, observed 13351 (30.020% absolute deviation).
- Trial 1 High ok_p95_us predicted 17359, observed 13423 (29.323% absolute deviation).
- Trial 2 High ok_p95_us predicted 17359, observed 13351 (30.020% absolute deviation).
- Trial 3 High ok_p95_us predicted 17359, observed 13359 (29.942% absolute deviation).
- Trial 4 High ok_p95_us predicted 17359, observed 13415 (29.400% absolute deviation).
- Trial 5 High ok_p95_us predicted 17359, observed 13575 (27.875% absolute deviation).
- Trial 6 High ok_p95_us predicted 17359, observed 13567 (27.950% absolute deviation).
- Trial 7 High ok_p95_us predicted 17359, observed 13319 (30.333% absolute deviation).
- Trial 8 High ok_p95_us predicted 17359, observed 13375 (29.787% absolute deviation).
- Trial 9 High ok_p95_us predicted 17359, observed 13495 (28.633% absolute deviation).
- Trial 10 High ok_p95_us predicted 17359, observed 13351 (30.020% absolute deviation).
- Trial 1 Cache offline p50_us predicted 32415, observed 17071 (89.883% absolute deviation).
- Trial 2 Cache offline p50_us predicted 32415, observed 17071 (89.883% absolute deviation).
- Trial 3 Cache offline p50_us predicted 32415, observed 17119 (89.351% absolute deviation).
- Trial 4 Cache offline p50_us predicted 32415, observed 17103 (89.528% absolute deviation).
- Trial 5 Cache offline p50_us predicted 32415, observed 17135 (89.174% absolute deviation).
- Trial 6 Cache offline p50_us predicted 32415, observed 17055 (90.062% absolute deviation).
- Trial 7 Cache offline p50_us predicted 32415, observed 17087 (89.706% absolute deviation).
- Trial 8 Cache offline p50_us predicted 32415, observed 17055 (90.062% absolute deviation).
- Trial 9 Cache offline p50_us predicted 32415, observed 17087 (89.706% absolute deviation).
- Trial 10 Cache offline p50_us predicted 32415, observed 17231 (88.120% absolute deviation).
- Trial 1 Cache offline p99_us predicted 45919, observed 63999 (28.250% absolute deviation).
- Trial 1 Cache offline ok_p50_us predicted 34335, observed 17039 (101.508% absolute deviation).
- Trial 2 Cache offline ok_p50_us predicted 34335, observed 17055 (101.319% absolute deviation).
- Trial 3 Cache offline ok_p50_us predicted 34335, observed 17087 (100.942% absolute deviation).
- Trial 4 Cache offline ok_p50_us predicted 34335, observed 17087 (100.942% absolute deviation).
- Trial 5 Cache offline ok_p50_us predicted 34335, observed 17103 (100.754% absolute deviation).
- Trial 6 Cache offline ok_p50_us predicted 34335, observed 17039 (101.508% absolute deviation).
- Trial 7 Cache offline ok_p50_us predicted 34335, observed 17055 (101.319% absolute deviation).
- Trial 8 Cache offline ok_p50_us predicted 34335, observed 17039 (101.508% absolute deviation).
- Trial 9 Cache offline ok_p50_us predicted 34335, observed 17071 (101.131% absolute deviation).
- Trial 10 Cache offline ok_p50_us predicted 34335, observed 17183 (99.820% absolute deviation).
- Trial 1 Cache offline ok_p95_us predicted 44383, observed 17327 (156.149% absolute deviation).
- Trial 2 Cache offline ok_p95_us predicted 44383, observed 17343 (155.913% absolute deviation).
- Trial 3 Cache offline ok_p95_us predicted 44383, observed 17423 (154.738% absolute deviation).
- Trial 4 Cache offline ok_p95_us predicted 44383, observed 17375 (155.442% absolute deviation).
- Trial 5 Cache offline ok_p95_us predicted 44383, observed 17679 (151.049% absolute deviation).
- Trial 6 Cache offline ok_p95_us predicted 44383, observed 17391 (155.207% absolute deviation).
- Trial 7 Cache offline ok_p95_us predicted 44383, observed 17327 (156.149% absolute deviation).
- Trial 8 Cache offline ok_p95_us predicted 44383, observed 17375 (155.442% absolute deviation).
- Trial 9 Cache offline ok_p95_us predicted 44383, observed 17327 (156.149% absolute deviation).
- Trial 10 Cache offline ok_p95_us predicted 44383, observed 17647 (151.505% absolute deviation).
- Trial 1 Cache offline ok_p99_us predicted 47263, observed 17935 (163.524% absolute deviation).
- Trial 2 Cache offline ok_p99_us predicted 47263, observed 17519 (169.781% absolute deviation).
- Trial 3 Cache offline ok_p99_us predicted 47263, observed 18271 (158.678% absolute deviation).
- Trial 4 Cache offline ok_p99_us predicted 47263, observed 17919 (163.759% absolute deviation).
- Trial 5 Cache offline ok_p99_us predicted 47263, observed 18079 (161.425% absolute deviation).
- Trial 6 Cache offline ok_p99_us predicted 47263, observed 21023 (124.816% absolute deviation).
- Trial 7 Cache offline ok_p99_us predicted 47263, observed 18383 (157.102% absolute deviation).
- Trial 8 Cache offline ok_p99_us predicted 47263, observed 17663 (167.582% absolute deviation).
- Trial 9 Cache offline ok_p99_us predicted 47263, observed 17647 (167.825% absolute deviation).
- Trial 10 Cache offline ok_p99_us predicted 47263, observed 17983 (162.820% absolute deviation).
- Cache offline error gate failed. Minimum margin -3184.00 bps 