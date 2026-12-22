> **Early Access (`v1.4.1`).** SysSim is calibrated and verified on local test servers and is ready for early-access evaluation with platform teams—not yet claimed as validated across arbitrary production stacks. On our own v1.3 unseen server it underpredicted outage errors by about half (3.88% vs 8.575%), which drove the stricter v1.4 error gate and Redis offline-timeout physics documented below. Real Docker and third-party stack accuracy are measured and reported separately.

# SysSim 1.4.1 accuracy report

## Historical evidence through v1.3

| Experiment | Decision |
|---|---|
| Original outage, rescored | FAIL |
| Retrospective timeout and error criteria, Gate 39 | PASS (Gate 39 criteria only; CLI verdict INCONCLUSIVE) |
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

### Section 3 postscript — Why the three-connection model was optimistic

The v1.3 model assumed 154 reads/s per lane from 6,500 µs of work. In crates/syssim-live/src/bin/ref_server.rs the connection guard lives through a second sleep of 150 µs under the shared ledger mutex. Each completed read therefore requests 6,650 µs of sleep, before lock contention and scheduling overhead. This gives 150.38 reads/s per lane or 451.13 across three at best. The mutex serializes the final portion across connections. Linux sleeps can also overshoot. An illustrative 100–300 µs per sleep would matter here, but the original run did not record oversleep. This is a plausible contributor, not a measured decomposition of the 4.695 pp gap. The old fixture had no artificial Redis failure delay.

The historical 388 bps prediction differs from 857.5 by 469.5 bps. A hypothetical v14 comparison would allow only 429 bps. The recorded v1.3 verdict remains INCONCLUSIVE. The two v14 fixtures explicitly set ledger sleep to zero and enforce a 50 ms request deadline. Deadline enforcement makes the server behave more like the simulator, narrowing divergence by construction. The original hard server did not enforce that end-to-end cutoff.

## 4 — v1.4 preregistered matrix

**Provenance.** `6e268d6` and `d220a78` are internal pre-squash build commits that preceded the single initial public commit in [the GitHub repository](https://github.com/salione898909/syssim). They are local references, not public timestamps. The published [v14 specification](https://github.com/salione898909/syssim/blob/main/docs/SCORING_SPEC_V14.md) matches the archived file verbatim. Its SHA-256 is `2391e7f86721fc3a0725e4c49d347193353eb57f14659909694ce6ed34f25962`.

**Test B.** Omitting `offline_latency` also passed the v14 error gate. The prediction was 16.04% against 19.195% observed, a −3.155 pp miss. Including `offline_latency: 10ms` moved the signed miss from −3.16 pp under to +1.78 pp over. Both passed. The overall p99 prediction is in the deadline bucket, one request from CENSORED. Use successful-request `ok_p99_us` (+0.192% at the median) as the primary reliable tail metric for this fixture.

**Native Windows evidence.** The maintainer verified the v1.4.0-rc.1 executable in Windows 10 [Version 10.0.19045.6466] using `cmd.exe`. Running `dist\syssim-v1.4.0-rc.1\syssim.exe --version` returned `syssim-cli 1.4.0-rc.1`. The visual check used `syssim.exe tui examples\api\cluster.infra --profile examples\api\api.prof examples\api\load.op`. It covered [1] Overview with sparklines and [CHAOS !] replay and [7] Arch Map with L0–L4 and HOP INSPECTOR. That build displayed a cosmetic `SYSSIM v1.3` title. The v1.4.1 header uses the package version. The new Windows executable was cross-compiled and inspected on Linux. The native check applies to the earlier release.


The local scoring commit was `6e268d6bedd3c043395c62f7c24435fd7fff175c`. The protocol SHA-256 is `2391e7f86721fc3a0725e4c49d347193353eb57f14659909694ce6ed34f25962`. The model and fixture commit was `d220a78b4cde27aee4115c22df3cac8fef462548`. After freezing the experiment, the release parser gained a unitless zero spelling and zero overhead was omitted from standard simulation JSON for byte compatibility. Neither change alters request timing or scoring. The release binary replayed both locks and all saved trial scores offline. The server read each sidecar before its first holdout request. No local test has an independent public timestamp. Each configuration used a new process on the same host. A ten-trial range describes repeatability there, not variation across hosts.

Both configurations used 80, 120 and 160 RPS for calibration, 480 RPS online and offline, 25 RPS capacity steps, two DB slots, 40 service workers and a 50 ms deadline. A uses 5,800 µs work per slot, 172 IOPS per lane and a 24 ms acquisition timeout. B uses 5,000 µs, 200 IOPS per lane, 22 ms acquisition and 10 ms offline latency. The modeled injection window lasts three seconds. Requests reaching Redis after the simulated fault ends can see recovery while the server stays offline until the probe drains.

Read errors in basis points, where 100 bps equals one percentage point. Limits apply to the median and every individual trial separately. At zero observed errors the limit is 100 bps. Otherwise use half the observation rounded to the nearest integer with ties up and bounded to 200–1,000 bps. A zero prediction at 100 bps observed or more fails automatically. A censored offline p99 contributes no latency credit. A phase can still pass through successful p99 and error checks with at least 100 successes in every trial and the prediction. The allowed p99 differences are 25% at the median and 35% at worst.

### A · Heavy queueing

**PASS** on ten trials. Predicted outage errors were 27.77% against 29.685% at the median. The median limit was 1000 bps and the signed margin was +808.50 bps. The tightest individual margin was +729.00 bps. Negative margins miss the band. The independent missed-outage rule also applies.

Simulated db_zombie_pct was 0.0817%. Cache failure delay summed across requests was 0 µs. The fixture configuration and SHA-256 sidecar are in verification/v14_pool2_config.json and verification/v14_pool2.sha256.

#### Blind validation • 10 trials

Locked "2026-12-22T13:26:19Z" UTC · SHA-256 `788a9cd7b362863ba79c6760d98f75dbe1b4b1a2291efa6f49aad41e8bc4dae3`

Commit reference `local_unlocked_timestamp` (operator supplied).

Scoring v14 · Witness `none` (operator supplied)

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

High error limit at median 100 bps, median margin +100.00 bps, tightest trial margin +100.00 bps. 

Cache offline error limit at median 1000 bps, median margin +808.50 bps, tightest trial margin +729.00 bps. 

#### Known Misses & Scope

Error limits use each observation independently. Healthy zero allows 100 bps. Otherwise use half rounded to nearest, bounded to 200–1000 bps. A zero prediction at 100 bps observed or above always fails. CENSORED earns no latency credit.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 412794 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440].

fault simulated DB busy 6022412 us, doomed 4922 us (0.0817%). Success count predicted 1040, measured [1010, 1016, 1001, 1016, 1017, 1008, 1008, 1011, 1018, 1014].

No out-of-tolerance trials.

Evidence in verification/blind_test_v14_pool2.json has SHA-256 `088869785f799a7afce46b599ca37c41e3897d545e00398e70fc96b0a19eb358`.

Trial | High p99 µs | High ok p99 µs | High error bps | Capacity RPS | Offline p99 µs | Offline ok p99 µs | Offline error bps | Offline successes
---:|---:|---:|---:|---:|---:|---:|---:|---:
1 | 18703 | 18703 | 0 | 650 | 43807 | 43967 | 2986 | 1010
2 | 18799 | 18799 | 0 | 650 | 42975 | 43071 | 2944 | 1016
3 | 18671 | 18671 | 0 | 650 | 54047 | 47711 | 3048 | 1001
4 | 18607 | 18607 | 0 | 650 | 43007 | 43167 | 2944 | 1016
5 | 18751 | 18751 | 0 | 650 | 42975 | 43071 | 2937 | 1017
6 | 18783 | 18783 | 0 | 650 | 43519 | 43775 | 3000 | 1008
7 | 18831 | 18831 | 0 | 650 | 44447 | 44639 | 3000 | 1008
8 | 19039 | 19039 | 0 | 650 | 43199 | 43263 | 2979 | 1011
9 | 18815 | 18815 | 0 | 650 | 43551 | 43839 | 2930 | 1018
10 | 18703 | 18703 | 0 | 650 | 43135 | 43231 | 2958 | 1014

### B · Delayed cache failure

**PASS** on ten trials. Predicted outage errors were 20.97% against 19.195% at the median. The median limit was 960 bps and the signed margin was +782.50 bps. The tightest individual margin was +695.00 bps. Negative margins miss the band. The independent missed-outage rule also applies.

Simulated db_zombie_pct was 5.9218%. Cache failure delay summed across requests was 14,340,000 µs. The fixture configuration and SHA-256 sidecar are in verification/v14_redis_timeout_config.json and verification/v14_redis_timeout.sha256.

**Rank sensitivity.** The p99 bucket had 1,319 observations below it and 106 deadline failures inside it. Their sum was 1,425, compared with rank 1,426. Overall p95 was CENSORED and overall p99 was PASS. The gap to the p99 censoring boundary was 1 request. The same HDR bucket can therefore have different verdicts for different ranks. Check the success-only distribution alongside this result.

The five serial pre-lock stopped-cache calls took [28746, 42850, 29597, 45624, 28980] µs at 1 RPS, median 29,597 µs. These are end-to-end observations including application and DB work. The configured 10 ms penalty comes from the server flag. The probe checks that the full path paid the expected minimum, without isolating the network component.

#### Blind validation • 10 trials

Locked "2026-12-22T13:29:07Z" UTC · SHA-256 `1ce96e894e72574b19f2e8111397bb99b82034e1ee993fab8565224cb28f1601`

Commit reference `local_unlocked_timestamp` (operator supplied).

Scoring v14 · Witness `none` (operator supplied)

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

High error limit at median 100 bps, median margin +100.00 bps, tightest trial margin +100.00 bps. 

Cache offline error limit at median 960 bps, median margin +782.50 bps, tightest trial margin +695.00 bps. 

#### Known Misses & Scope

Error limits use each observation independently. Healthy zero allows 100 bps. Otherwise use half rounded to nearest, bounded to 200–1000 bps. A zero prediction at 100 bps observed or above always fails. CENSORED earns no latency credit.

Success-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.

high simulated DB busy 365000 us, doomed 0 us (0.0000%). Success count predicted 1440, measured [1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440, 1440].

fault simulated DB busy 6016273 us, doomed 356273 us (5.9218%). Success count predicted 1138, measured [1160, 1163, 1172, 1151, 1168, 1164, 1154, 1165, 1148, 1166].

No out-of-tolerance trials.

Evidence in verification/blind_test_v14_redis_timeout.json has SHA-256 `f32daf4f6c48e7f1364e9f8046d6e644c408dd65944e57a69026d454c9b492b6`.

Trial | High p99 µs | High ok p99 µs | High error bps | Capacity RPS | Offline p99 µs | Offline ok p99 µs | Offline error bps | Offline successes
---:|---:|---:|---:|---:|---:|---:|---:|---:
1 | 18591 | 18591 | 0 | 650 | 50367 | 50111 | 1944 | 1160
2 | 18079 | 18079 | 0 | 650 | 50239 | 50015 | 1923 | 1163
3 | 17919 | 17919 | 0 | 675 | 49983 | 49919 | 1861 | 1172
4 | 17855 | 17855 | 0 | 650 | 50335 | 50335 | 2006 | 1151
5 | 17903 | 17903 | 0 | 650 | 50143 | 50015 | 1888 | 1168
6 | 17919 | 17919 | 0 | 650 | 50175 | 49951 | 1916 | 1164
7 | 17951 | 17951 | 0 | 650 | 50303 | 50111 | 1986 | 1154
8 | 18079 | 18079 | 0 | 650 | 50271 | 49951 | 1909 | 1165
9 | 17775 | 17775 | 0 | 650 | 51327 | 50975 | 2027 | 1148
10 | 17951 | 17951 | 0 | 650 | 50239 | 50015 | 1902 | 1166

### Retrospective ablation of B

The ablation removed only offline_latency. It reused the saved low-load cohorts, reproduced the fitted profile byte for byte and issued no new HTTP requests. The zero-delay prediction was 16.04% against the same 19.195% observed. The signed error was -3.155 pp. CACHE_OFFLINE_TIMEOUT_DRIFT fired. The smallest margin against the v14 error limits was +5.770 pp. The change stayed within the error band. The drift diagnostic identifies a possible cause even when a tolerance check passes. This is a retrospective comparison separate from the blind result. Raw comparison SHA-256 `0ffd28f2ab0a255795d875ee748b7d7c7593b87a3c148efbdd042e26f1386225`.

## 5 — Retry-storm recovery

The PR enables four retries. The fix keeps four and caps retries at 10% of primaries. The recovery verdict covers the final ten seconds only. The original v1.3 tables remain in audit/v13. These tables and their digests refer to the original v1.4.0-rc.1 run preserved in audit/v14. The new regression run writes its results separately in verification.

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

METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 210.81 ms, error 81.68%, retries 16264). Fix: add retry_budget: 10% or lower max_retries.

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 16.21 | 0.00 | 5 | 0
Spike | 5625 | 361.27 | 90.18 | 21218 | 0
Final 10s | 4500 | 210.81 | 81.68 | 16264 | 0

live_metastable.md SHA-256 `051ac9741b5023aa7050e703484481bcc4cdd71c541d9e3210f37db62415d134`

### 10% retry budget · Simulation

RECOVERED (PASS)

FIFO service simulation. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Base recovery p99 12000 us, errors 0 bps, pass true.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 12.00 | 0.00 | 0 | 0
Spike | 5625 | 72.89 | 99.62 | 560 | 5604
Final 10s | 4500 | 12.00 | 0.00 | 0 | 0

metastable_pr_fixed.md SHA-256 `a94bb8fed535d2f8689888ab23b8fccec9c41e5e01c2af4c0b5d90237d0dc068`

### 10% retry budget · Loopback HTTP

RECOVERED (PASS)

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 15.79 | 0.00 | 4 | 0
Spike | 5625 | 76.11 | 96.88 | 560 | 5450
Final 10s | 4500 | 14.66 | 0.00 | 0 | 0

live_metastable_fixed.md SHA-256 `e85f4de8d9b708588f44062eba6317a3c4ba65a2dda36af8dbcfb1807f38c62e`

## 6 — v14.1 scoring and Docker publication

The [v14.1 scoring specification](SCORING_SPEC_V14_1.md) applies to new locks. Its SHA-256 is `bf42916ac0ead0a674ffc11c60a191e2303b69ef5e4a0f41e80860f42fbbd103`. At 100 bps observed or above, `pred * 2 <= obs` fails even inside the absolute band. At that threshold a zero prediction is labeled MISSED_OUTAGE. Apply the rule to the median and each individual trial. Only the locked CLI score determines the official verdict. DB stress and the two retry-storm checks are diagnostics. They cannot change it.

The saved A and B results above remain v14 evidence. Offline v14.1 comparisons also passed for both sets of ten observations. The separately labeled results are in `verification/rescore_v14_1_pool2.md` and `verification/rescore_v14_1_redis_timeout.md`. No new holdout measurements were made for these comparisons.

Publish `attempt_log.jsonl` verbatim with every report after posting the witness. Include crashes, aborted runs, timeouts, INVALID results, and reruns. A hard kill may leave just a start record. Retain it. The log is append-only by the harness, not externally immutable. Check the original host timestamp, revisions and digests independently.

### Docker and external validation

DOCKER_DAEMON_UNAVAILABLE. No live Docker measurements were collected. Go vet, build, Compose configuration, CLI and model checks ran.

The Go API uses one DB connection, 35 ms acquisition, a 50 ms deadline and 10 ms Redis client timeouts by default. The harness calibrates online first. At 1 RPS it forces healthy misses and measures ten stopped-cache calls. It subtracts median Redis call durations, floors the difference at zero and rounds to microseconds. This excludes DB and application time. The harness writes the measured delay into the locked infrastructure copy. The report records supplied evidence links. It does not independently verify remote timestamps.

From a public checkout with a configured remote, use a fresh output directory.

```sh
runner=benchmarks/blind_test_stack/run_docker_blind_test.py
python3 "$runner" --scoring-profile v14.1 --phase lock --out docker-evidence
git add -- docker-evidence/
git commit -m "Precommit Docker prediction" -- docker-evidence/
git push
commit=$(git rev-parse HEAD)
```

Post docker-evidence/WITNESS_POST.md publicly as a GitHub issue comment or versioned Gist. Confirm the visible hashes, server time and edit history before measuring. Git author dates can be backdated and hosted text can be edited. Supply the actual permalink as WITNESS_URL.

```sh
python3 "$runner" --scoring-profile v14.1 --phase score --out docker-evidence --commit-ref "$commit" --witness-url "${WITNESS_URL:?Set the published permalink}"
```

DeathStarBench remains model-checked and simulated only. No independent production stack was measured. GC pauses, cold-cache warmup and kernel scheduler jitter remain unmodeled.
