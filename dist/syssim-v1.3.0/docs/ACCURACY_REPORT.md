# SysSim 1.3.0 accuracy report

| Experiment | Decision |
|---|---|
| Original outage, rescored | FAIL |
| Retrospective timeout and error criteria, Gate 39 | PASS |
| Held-out three-connection model, Gate 40 | INCONCLUSIVE |
| Docker measurement | UNAVAILABLE |

## 1 — Why we failed v1.2 openly

At 480 RPS with the cache offline we predicted 79.72% errors against 37.735% observed at the median. That is a 2.11× overestimate, a 41.985 pp miss and a worst miss of 42.640 pp. All ten trials failed the new error limit. We introduced that limit after these observations. The old scorecard treated errors as informational.

The reference service stopped waiting for a DB connection after 34 ms. The model kept waiting until the request deadline. Of 1,440 simulated requests, 206 expired in the queue, 292 completed and 942 expired holding a connection. Those 942 consumed 68.29% of DB busy time. For those 942 requests the median wait was 35.568 ms. That left 2.083 ms for a 3.334 ms read. Of 1,032 admissions after more than 34 ms in the queue, 848 timed out. The trace in audit/events.jsonl has SHA-256 `621c9788ea7e20d5e3c439d5e4173998876607c5c89dee327bc078b9a82849ae`. The 1,148 deadline failures put ranks 720, 1,368 and 1,426 in the same HDR bucket. A 1.011% apparent p99 difference cannot establish completion latency. The archived live histograms cannot recover success-only percentiles.

Original prediction SHA-256 `606f4db295e0086df1985e1c2a2ac8edc1a444aa4d1ca5278d050d9825c7d9a2`

Original observations SHA-256 `034d86f4864d6f44c2bb25ca9d35e381b51a443150b26dba311d5c39aec3beaa`

### Retrospective validation (NOT A BLIND TEST) • 10 trials

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12431 | 12295 | 12263–12335 | 0.59 | +1.106% | 1.370% | INFO
High | p95_us | 15623 | 14667 | 14479–14935 | 3.11 | +6.518% | 7.901% | INFO
High | p99_us | 17391 | 16211 | 15983–16343 | 2.22 | +7.279% | 8.809% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 675 | 675 | 650–675 | 3.70 | within 1 step (±25 RPS) | 3.846% | PASS
Cache offline | p50_us | 50111 | 47711 | 47615–47775 | 0.34 | +5.030% | 5.242% | CENSORED
Cache offline | p95_us | 50111 | 49903 | 49727–50047 | 0.64 | +0.417% | 0.772% | CENSORED
Cache offline | p99_us | 50111 | 50623 | 50207–52351 | 4.24 | -1.011% | 4.279% | CENSORED
Cache offline | error_bps | 7972 | 3773.5 | 3708–3847 | 3.68 | +41.985 pp | 42.640 pp | FAIL

## 2 — The fix and retrospective check

The 34 ms pool_acquire_timeout bounds waiting for a connection. A zero value leaves the request deadline as the limit. The simulator counts slot time spent on requests that expire while holding a connection. In this retrospective outage db_zombie_slot_us was 290,519 of 3,021,065 busy slot µs, giving db_zombie_pct of 9.6164%. This is simulated occupancy. We did not measure slot ownership in the server.

**CLI verdict INCONCLUSIVE.** Outage errors were predicted at 42.77% against a measured median of 37.980%. The absolute differences were 4.790 pp at the median and 5.620 pp in the worst trial. Overall outage p99 was CENSORED. Its rank was 1,426, with 1,315 observations below its bucket and 125 deadline failures in the bucket. Success-only outage p99 was PASS. High-load p99 differed by 8.440% at the median and 11.000% at worst. Capacity was predicted at 675.0 RPS against 650.0–675.0 RPS measured.

Offline replay accounted for all 1,440 simulated outage requests. 824 succeeded, 498 expired waiting and 118 expired holding a connection. The trace in verification/v13_retro_events.jsonl has SHA-256 `53f9442a5ebf957da7cda912775dd651fc09b51a85f8a778b870f7eda6309d7c`.

The unchanged hard server limits the acquisition wait and has no separate enforced end-to-end deadline. The new fixture explicitly enforces its request timeout. The retrospective uses a new low-load calibration. The legacy_waits and timed_queue_drains tests hold the original v1.2 profile fixed to isolate the effect of the timeout.

Gate 39 requires a drop from above 50% to below 10% and outage error differences within 10 percentage points at both median and worst trial. The full CLI verdict below also considers latency and capacity. The original configuration and failure remain in audit/original.

### Retrospective validation (NOT A BLIND TEST) • 10 trials

Locked "2026-12-22T12:40:15Z" UTC · SHA-256 `4a1639fc042ac9f4fbdec7f675600b7226b7f0d179f2a56390e31bbd5403e12c`

Commit reference `local_unlocked_timestamp` (operator supplied).

Holdout 480 RPS. Capacity grid step_rps = 25 (±25 RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.

Phase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict
---|---|---:|---:|---:|---:|---:|---:|---
High | p50_us | 12447 | 12299 | 12263–12391 | 1.04 | +1.203% | 1.500% | INFO
High | p95_us | 15695 | 14711 | 14519–15191 | 4.57 | +6.689% | 8.100% | INFO
High | p99_us | 17679 | 16303 | 15927–16959 | 6.33 | +8.440% | 11.000% | PASS
High | ok_p50_us | 12447 | 12299 | 12263–12391 | 1.04 | +1.203% | 1.500% | INFO
High | ok_p95_us | 15695 | 14711 | 14519–15191 | 4.57 | +6.689% | 8.100% | INFO
High | ok_p99_us | 17679 | 16303 | 15927–16959 | 6.33 | +8.440% | 11.000% | PASS
High | error_bps | 0 | 0 | 0–0 | 0.00 | +0.000 pp | 0.000 pp | PASS
Capacity | max_sustainable_rps | 675 | 650 | 650–675 | 3.85 | +3.846% | 3.846% | PASS
Cache offline | p50_us | 47455 | 47727 | 47647–47807 | 0.34 | -0.570% | 0.736% | INFO
Cache offline | p95_us | 50111 | 49983 | 49759–50143 | 0.77 | +0.256% | 0.707% | CENSORED
Cache offline | p99_us | 50111 | 50719 | 50431–53279 | 5.62 | -1.199% | 5.946% | CENSORED
Cache offline | ok_p50_us | 47839 | 48591 | 48479–48671 | 0.40 | -1.548% | 1.709% | INFO
Cache offline | ok_p95_us | 49695 | 50127 | 49919–50303 | 0.77 | -0.862% | 1.209% | INFO
Cache offline | ok_p99_us | 49695 | 51215 | 50431–55423 | 9.75 | -2.968% | 10.335% | PASS
Cache offline | error_bps | 4277 | 3798 | 3715–3875 | 4.21 | +4.790 pp | 5.620 pp | PASS

**INCONCLUSIVE**

#### Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 213376 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440].

fault simulated DB busy 3021065 us, doomed 290519 us (9.6164%). Success count predicted 824, measured [882, 893, 899, 895, 890, 893, 899, 890, 905, 893].

No out-of-tolerance trials.

Evidence in verification/retrospective_v13.json has SHA-256 `c0d9c669a0973aef6804cb80e2ecd7fd1b4023b934b07af3a8e69981b82e183e`.

Trial | High p99 µs | High ok p99 µs | High error bps | Capacity RPS | Offline p99 µs | Offline ok p99 µs | Offline error bps | Offline successes
---:|---:|---:|---:|---:|---:|---:|---:|---:
1 | 16103 | 16103 | 0 | 675 | 53279 | 55423 | 3875 | 882
2 | 16959 | 16959 | 0 | 650 | 50751 | 51295 | 3798 | 893
3 | 16183 | 16183 | 0 | 675 | 50495 | 50943 | 3756 | 899
4 | 16431 | 16431 | 0 | 650 | 50687 | 50719 | 3784 | 895
5 | 16311 | 16311 | 0 | 650 | 51231 | 51295 | 3819 | 890
6 | 16255 | 16255 | 0 | 650 | 50591 | 50911 | 3798 | 893
7 | 16295 | 16295 | 0 | 650 | 50527 | 51135 | 3756 | 899
8 | 16311 | 16311 | 0 | 675 | 51039 | 51391 | 3819 | 890
9 | 16335 | 16335 | 0 | 650 | 50431 | 50431 | 3715 | 905
10 | 15927 | 15927 | 0 | 650 | 51679 | 51775 | 3798 | 893

## 3 — Fresh unseen blind test (v1.3)

We calibrated only at 80, 120 and 160 RPS with cache available. The fixture used three connections, 28 ms to acquire, 6,500 µs of work, 40 service workers and a 50 ms request deadline. Each simulated lane has 154 IOPS from rounding 1,000,000 / 6,500. Three lanes give about 462 operations per second. Both holdouts used 480 RPS. The same process served ten trials. The server witnessed the local digest before request 1,081. There was no public timestamp. No model adjustment followed scoring.

The error limit is 1,000 basis points at both median and worst trial. Capacity must be within ±25 RPS. The CLI p99 tolerance is 25% at the median and 35% in the worst trial. Gate 40 also checks that every high-load overall p99 stays within 25%. CENSORED records a percentile pinned to a deadline. It earns no latency pass. Success-only comparisons require at least 50 successes on both sides. Spread and worst differences describe this host and workload.

**CLI verdict INCONCLUSIVE.** Outage errors were predicted at 3.88% against a measured median of 8.575%. The absolute differences were 4.695 pp at the median and 5.140 pp in the worst trial. Overall outage p99 was CENSORED. Its rank was 1,426, with 1,423 observations below its bucket and 17 deadline failures in the bucket. Success-only outage p99 was PASS. High-load p99 differed by 10.806% at the median and 11.665% at worst. Capacity was predicted at 650.0 RPS against 650.0–675.0 RPS measured.

Offline replay accounted for all 1,440 simulated outage requests. 1,384 succeeded, 39 expired waiting and 17 expired holding a connection. The trace in verification/v13_unseen_events.jsonl has SHA-256 `6815d6ac9dc66456fb509560a85809293d83ec47d9a020590bc85a6f7c14cc4b`.

### Blind validation • 10 trials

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

#### Known Misses & Scope

Both median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 474062 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440].

fault simulated DB busy 9043468 us, doomed 81748 us (0.9039%). Success count predicted 1384, measured [1325, 1316, 1317, 1315, 1314, 1317, 1310, 1318, 1312, 1322].

No out-of-tolerance trials.

Evidence in verification/blind_test_v13_unseen.json has SHA-256 `a85cbd8342d59cdcfc8ab6f2f800e5c26b712dd02dcd9f7b14103f1a53eaeac3`.

Trial | High p99 µs | High ok p99 µs | High error bps | Capacity RPS | Offline p99 µs | Offline ok p99 µs | Offline error bps | Offline successes
---:|---:|---:|---:|---:|---:|---:|---:|---:
1 | 19727 | 19727 | 0 | 675 | 47391 | 47423 | 798 | 1325
2 | 19823 | 19823 | 0 | 650 | 47679 | 47711 | 861 | 1316
3 | 19775 | 19775 | 0 | 675 | 47807 | 47807 | 854 | 1317
4 | 19775 | 19775 | 0 | 650 | 47423 | 47455 | 868 | 1315
5 | 19887 | 19887 | 0 | 650 | 47935 | 47967 | 875 | 1314
6 | 19615 | 19615 | 0 | 650 | 47455 | 47455 | 854 | 1317
7 | 19615 | 19615 | 0 | 650 | 47807 | 47743 | 902 | 1310
8 | 19775 | 19775 | 0 | 650 | 47615 | 47615 | 847 | 1318
9 | 19759 | 19759 | 0 | 650 | 47839 | 47839 | 888 | 1312
10 | 19711 | 19711 | 0 | 675 | 47391 | 47391 | 819 | 1322

## 4 — Metastable retry-storm PR gate and live reproduction

The PR enables four retries. The fix keeps the retries and sets `retry_budget: 10%`. Judge recovery over the final ten seconds only. The HTTP fixture uses real scheduling and timed work. Agreement on recovery does not establish numerical agreement during the spike.

### Four retries · Simulation

METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 183.56 ms, error 99.93%, retries 18000). Fix: add retry_budget: 10% or lower max_retries.

FIFO service simulation. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Base recovery p99 12000 us, errors 0 bps, pass true.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 12.00 | 0.00 | 0 | 0
Spike | 5625 | 156.00 | 99.62 | 22416 | 0
Final 10s | 4500 | 183.56 | 99.93 | 18000 | 0

metastable_pr.md SHA-256 `581a3f4b9bbd4c5f92e05795d56d3f55a075aa038371b98bb7ab2432255d95ac`

### Four retries · Loopback HTTP

METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 191.35 ms, error 90.84%, retries 17196). Fix: add retry_budget: 10% or lower max_retries.

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 15.09 | 0.00 | 0 | 0
Spike | 5625 | 377.05 | 91.20 | 21365 | 0
Final 10s | 4500 | 191.35 | 90.84 | 17196 | 0

live_metastable.md SHA-256 `e353f8a008e87cb85cf10bd9e5cee18de6ee65f3f05a4f03d9fc1dbb6b02aa83`

### Four retries with a 10% budget · Simulation

RECOVERED (PASS)

FIFO service simulation. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Base recovery p99 12000 us, errors 0 bps, pass true.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 12.00 | 0.00 | 0 | 0
Spike | 5625 | 72.89 | 99.62 | 560 | 5604
Final 10s | 4500 | 12.00 | 0.00 | 0 | 0

metastable_pr_fixed.md SHA-256 `a94bb8fed535d2f8689888ab23b8fccec9c41e5e01c2af4c0b5d90237d0dc068`

### Four retries with a 10% budget · Loopback HTTP

RECOVERED (PASS)

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 14.55 | 0.00 | 1 | 0
Spike | 5625 | 77.93 | 97.15 | 560 | 5465
Final 10s | 4500 | 14.00 | 0.00 | 0 | 0

live_metastable_fixed.md SHA-256 `d2d4e8bbf1276c2721ac2f7da90bd9ee6bc256bdbc9aa54ef780d7f401f11321`

## 5 — Docker stack and known scope limits

Docker was unavailable. Go compilation, Compose configuration and command-line checks ran. The real Go, Redis and Postgres experiment remains unmeasured. No public lock was pushed. For an independently timestamped test, run the following from a checkout with a public remote. Verify that the lock commit is visible on the remote before starting the second phase. Compare the published bytes and digest with the local files. The harness records the supplied reference without independently verifying the remote.

```sh
runner=benchmarks/blind_test_stack/run_docker_blind_test.py
python3 "$runner" --phase lock --out docker-evidence
git add -- docker-evidence/
git commit -m "Precommit Docker prediction" -- docker-evidence/
git push
git rev-parse HEAD
```

```sh
python3 "$runner" --phase score --out docker-evidence --commit-ref "$(git rev-parse HEAD)"
```

Go test compiled the API package, which has no Go test files. Go vet and go build ran separately. The Docker service uses a 35 ms acquisition timeout and one connection. DeathStarBench is model-checked and simulated only. It has not been live-benchmarked. Unmodeled phenomena include GC pauses, cold-cache warmup and kernel scheduler jitter. Loopback trials cannot establish a production accuracy bound.
