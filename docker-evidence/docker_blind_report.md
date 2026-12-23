# Blind validation • 10 trials

Locked "2026-12-22T15:56:52Z" UTC · SHA-256 `eeb238282d5da74ad6b403200e5e44ea4de255ca64b47301ca878ee87c9a1a4d`

Commit reference `f01e38c86316c542544799497d1ff6ba40f60049` (operator supplied).

Scoring v14.1 · Witness `https://github.com/salione898909/syssim/issues/1` (operator supplied)

Holdout 480 RPS. Capacity grid step_rps = 25 (±25 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12783 | 12775 | 12751–12783 | 0.25 | +0.063% | 0.251% | INFO
High | p95_us | 16415 | 13271 | 13167–13631 | 3.50 | +23.691% | 24.668% | INFO
High | p99_us | 18287 | 17303 | 17231–17375 | 0.83 | +5.687% | 6.128% | PASS
High | ok_p50_us | 12783 | 12775 | 12751–12783 | 0.25 | +0.063% | 0.251% | INFO
High | ok_p95_us | 16415 | 13271 | 13167–13631 | 3.50 | +23.691% | 24.668% | INFO
High | ok_p99_us | 18287 | 17303 | 17231–17375 | 0.83 | +5.687% | 6.128% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 650 | 650 | 650–650 | 0.00 | within 1 step (±25 RPS) | within 1 step (±25 RPS) | PASS
Cache offline | p50_us | 50111 | 48063 | 48031–48063 | 0.07 | +4.261% | 4.331% | CENSORED
Cache offline | p95_us | 50111 | 50879 | 50303–51263 | 1.89 | -1.509% | 2.247% | CENSORED
Cache offline | p99_us | 50111 | 51759 | 51359–55519 | 8.04 | -3.184% | 9.741% | CENSORED
Cache offline | ok_p50_us | 49279 | 30911 | 30175–31727 | 5.02 | +59.422% | 63.311% | INFO
Cache offline | ok_p95_us | 49695 | 48143 | 47455–48799 | 2.79 | +3.224% | 4.720% | INFO
Cache offline | ok_p99_us | 49695 | 49999 | 49567–50175 | 1.22 | -0.608% | 0.957% | PASS
Cache offline | error_bps | 7444 | 6218.5 | 6159–6298 | 2.24 | +12.255 pp | 12.850 pp | FAIL

**FAIL**

At 100 bps observed or above, predicting half or less fails independently of the band.

High error limit at median 100 bps, median margin +100.00 bps, tightest trial margin +100.00 bps. 

Cache offline error limit at median 1000 bps, median margin -225.50 bps, tightest trial margin -285.00 bps. 

Cache offline p99_us: CENSORED · ok_p99_us: PASS · minimum successes 368 · No substitute pass

## Known Misses & Scope

Error limits use each observation independently. Healthy zero allows 100 bps. Otherwise use half rounded to nearest, bounded to 200–1000 bps. A zero prediction at 100 bps observed or above always fails. CENSORED earns no latency credit.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 236714 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440].

fault simulated DB busy 3014605 us, doomed 1801029 us (59.7434%). Success count predicted 368, measured [534, 553, 546, 533, 537, 537, 548, 543, 553, 547].

- Trial 1 Cache offline ok_p50_us predicted 49279, observed 31183 (58.032% absolute deviation).
- Trial 2 Cache offline ok_p50_us predicted 49279, observed 30975 (59.093% absolute deviation).
- Trial 3 Cache offline ok_p50_us predicted 49279, observed 30175 (63.311% absolute deviation).
- Trial 4 Cache offline ok_p50_us predicted 49279, observed 31519 (56.347% absolute deviation).
- Trial 5 Cache offline ok_p50_us predicted 49279, observed 31727 (55.322% absolute deviation).
- Trial 6 Cache offline ok_p50_us predicted 49279, observed 30847 (59.753% absolute deviation).
- Trial 7 Cache offline ok_p50_us predicted 49279, observed 30783 (60.085% absolute deviation).
- Trial 8 Cache offline ok_p50_us predicted 49279, observed 31359 (57.145% absolute deviation).
- Trial 9 Cache offline ok_p50_us predicted 49279, observed 30767 (60.168% absolute deviation).
- Trial 10 Cache offline ok_p50_us predicted 49279, observed 30383 (62.193% absolute deviation).
- Cache offline error gate failed. Minimum margin -285.00 bps 