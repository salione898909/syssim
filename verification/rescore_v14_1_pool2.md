# Retrospective validation (NOT A BLIND TEST) • 10 trials

Locked "2026-12-22T13:26:19Z" UTC · SHA-256 `788a9cd7b362863ba79c6760d98f75dbe1b4b1a2291efa6f49aad41e8bc4dae3`

Commit reference `local_unlocked_timestamp` (operator supplied).

Scoring v14.1 · Witness `none` (operator supplied)

Holdout 480 RPS. Capacity grid step_rps = 25 (±25 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12399 | 12295 | 12231–12367 | 1.11 | +0.846% | 1.374% | INFO
High | p95_us | 17823 | 17103 | 15399–17471 | 12.11 | +4.210% | 15.741% | INFO
High | p99_us | 20687 | 18767 | 18607–19039 | 2.30 | +10.231% | 11.179% | PASS
High | ok_p50_us | 12399 | 12295 | 12231–12367 | 1.11 | +0.846% | 1.374% | INFO
High | ok_p95_us | 17823 | 17103 | 15399–17471 | 12.11 | +4.210% | 15.741% | INFO
High | ok_p99_us | 20687 | 18767 | 18607–19039 | 2.30 | +10.231% | 11.179% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 675 | 650 | 650–650 | 0.00 | +3.846% | 3.846% | PASS
Cache offline | p50_us | 38975 | 39967 | 39775–40159 | 0.96 | -2.482% | 2.948% | INFO
Cache offline | p95_us | 44319 | 42367 | 42271–42783 | 1.21 | +4.607% | 4.845% | INFO
Cache offline | p99_us | 46495 | 43359 | 42975–54047 | 25.54 | +7.233% | 13.973% | PASS
Cache offline | ok_p50_us | 39903 | 40735 | 40479–40863 | 0.94 | -2.042% | 2.349% | INFO
Cache offline | ok_p95_us | 44703 | 42575 | 42431–42911 | 1.13 | +4.998% | 5.355% | INFO
Cache offline | ok_p99_us | 46783 | 43519 | 43071–47711 | 10.66 | +7.500% | 8.618% | PASS
Cache offline | error_bps | 2777 | 2968.5 | 2930–3048 | 3.98 | -1.915 pp | 2.710 pp | PASS

**PASS**

At 100 bps observed or above, predicting half or less fails independently of the band.

Retrospective comparison of a v14 lock under v14.1. Original verdict preserved.

High error limit at median 100 bps, median margin +100.00 bps, tightest trial margin +100.00 bps. 

Cache offline error limit at median 1000 bps, median margin +808.50 bps, tightest trial margin +729.00 bps. 

## Known Misses & Scope

Error limits use each observation independently. Healthy zero allows 100 bps. Otherwise use half rounded to nearest, bounded to 200–1000 bps. A zero prediction at 100 bps observed or above always fails. CENSORED earns no latency credit.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 412794 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440].

fault simulated DB busy 6022412 us, doomed 4922 us (0.0817%). Success count predicted 1040, measured [1010, 1016, 1001, 1016, 1017, 1008, 1008, 1011, 1018, 1014].

Saved observations SHA-256 `088869785f799a7afce46b599ca37c41e3897d545e00398e70fc96b0a19eb358`. No new HTTP requests.

No out-of-tolerance trials.
