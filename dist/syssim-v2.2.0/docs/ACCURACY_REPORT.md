> **Early Access (v2.0.0 candidate).** Hosted CI and new operator witnesses are pending.

# SysSim 2.0.0 accuracy report
The v2.0 platform models are uncalibrated estimates. The bundled trace is a controlled local capture. Historical public verdicts below remain unchanged.


## Issue 5 and the fail-closed model

[Issue #5](https://github.com/salione898909/syssim/issues/5) crashed during the v1.6.1 Kutt outage. The runner received no successful HTTP responses. The supplied operator diagnosis points to ioredis offline queueing during Redis timeout and DNS errors. The crash left no completed score. The original evidence remains in third-party-bench/evidence-v161. Issue #3 was a separate Git lock failure before outage traffic.

For v1.7.0 the Kutt candidate assumes mandatory Redis. Synthetic all-failure observations exercise censorship and the error gate. Even an exact error match cannot earn a latency pass at zero successes. The frozen protocol leaves the result INCONCLUSIVE unless another gate fails or the trial is invalid. Kutt and Go are staged only. The model change follows the prior observation and is not independent evidence of accuracy.

The deterministic retry-storm test illustrates a tradeoff. A breaker cut doomed slot time from 531,726 to 138,190 microseconds and successful recovery p99 from 49,806 to 10,456 microseconds. It raised total errors from 76 to 92. These figures describe one synthetic schedule.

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

### Witnessed Docker test on v1.4.1

**FAIL.** The [Issue #1 commitment](https://github.com/salione898909/syssim/issues/1) names [f01e38c](https://github.com/salione898909/syssim/commit/f01e38c86316c542544799497d1ff6ba40f60049). The [ten-trial evidence at a8ab8f6](https://github.com/salione898909/syssim/tree/a8ab8f6/docker-evidence) records lock time 2026-12-22T15:56:52Z and SHA-256 `eeb238282d5da74ad6b403200e5e44ea4de255ca64b47301ca878ee87c9a1a4d`. The source archive carries the original files under docker-evidence/. These are recorded measurements from the maintainer's Docker host.

| Metric | Locked | Measured median | Result |
|---|---:|---:|---|
| High p50 at 480 RPS | 12,783 us | 12,775 us | +0.063% |
| High p99 | 18,287 us | 17,303 us | PASS +5.687% |
| High error rate | 0% | 0% | PASS |
| Capacity | 650 RPS | 650 RPS | PASS, zero spread |
| Cache offline, overall p99 | 50,111 us | 51,759 us | CENSORED |
| Cache offline, successful p99 | 49,695 us | 49,999 us | PASS -0.608% |
| Cache offline, successful p50 | 49,279 us | 30,911 us | +59.422% |
| Cache offline, errors | 74.44% | 62.185% | **FAIL +12.255 pp** |

The ten outage error rates ranged from 6,159 to 6,298 bps. The worst miss was 12.850 pp. Successful responses numbered 534, 553, 546, 533, 537, 537, 548, 543, 553 and 547. The simulation predicted 368. The separate DB stress check passed. Four retries produced 99.91% collapse errors and the 10% retry budget restored 0.00% recovery errors.

Offline replay of the original lock reproduced all ten trials, scores and censoring decisions. The event trace in `verification/v15_fifo_trace.jsonl` accounts for 1,440 simulated outage requests. Of 1,072 failures, 266 expired in the queue and 806 held a connection at expiry. Those 806 had a median of only 2.083 ms left when admitted.

The Go 1.24 API spends 12 ms in app work. The stopped Redis 7 probe measured 10.76 ms of additional delay, leaving about 27.2 ms for Postgres 16 under the 50 ms deadline. Both systems clamp a 35 ms acquisition wait to the remaining budget. FIFO admits old requests close to expiry. The simulation spent 1,801,029 of 3,014,605 busy DB microseconds (59.74%) on doomed requests. Its successful median was 49.28 ms versus 30.91 ms observed. Go [database/sql](https://github.com/golang/go/blob/go1.24.4/src/database/sql/sql.go) selects a waiter using TakeRandom(). The drift diagnostic identifies this scheduling mismatch. The comparison below tests how much it explains.

## 7 — v1.5 pool_discipline & unseen Docker validation

**RETROSPECTIVE — NOT A BLIND PASS.** The first three simulations vary only waiter selection. They use 1,440 offered requests in 3 seconds, seed 577, 480 RPS, one DB connection, 300 IOPS, measured offline delay, and the saved 12,509 us calibrated CPU cost and service-time variation. The original 40-worker approximation remains in place. The new optional admission cap is off. See verification/retrospective_v15.json in the source archive.

| Discipline | Doomed / busy DB time (us) | Doomed share | Successful p50 | Successful p99 | Successes | Error rate |
|---|---:|---:|---:|---:|---:|---:|
| FIFO | 1,801,029 / 3,014,605 | 59.74% | 49.279 ms | 49.695 ms | 368 | 74.44% |
| Random | 134,454 / 3,001,694 | 4.48% | 35.135 ms | 49.279 ms | 866 | 39.86% |
| LIFO | 0 / 2,997,266 | 0.00% | 28.159 ms | 33.951 ms | 905 | 37.15% |
| Random, 183 IOPS (retrospective) | 285,535 / 3,007,105 | 9.50% | 38.655 ms | 49.855 ms | 504 | 65.00% |
| Go, observed median | unavailable | unavailable | 30.911 ms | 49.999 ms | 544.5 | 62.185% |

**Random at 300 IOPS still fails the error gate.** It brings successful median latency closer, but underpredicts errors by 22.325 percentage points. That exceeds the frozen 10 pp limit. All four overall p99 predictions are CENSORED. The queue policy explains the simulated deadline pileup. The additional row below uses the healthy residual to investigate the throughput discrepancy. No parameter was fitted to outage results. A separate 12 ms CPU sensitivity test retains the calibrated dispersion. With exactly constant 12 ms service and zero dispersion, a diagnostic FIFO run produced only 24 successes and a 35.103 ms successful median, so the near-deadline median depends on variability.

### v1.5.1 healthy DB timing

**RETROSPECTIVE — NOT A BLIND PASS.** The original ten healthy misses have no SQL timer. Subtracting 12,000 us nominal application delay and 194.5 us median Redis time from 17,645.5 us median HTTP duration leaves 5,451 us. This residual includes HTTP, scheduling, connection acquisition and other overhead. It implies 183.45 IOPS, rounded to 183. The decision to revisit service time came after Issue #1. Only healthy pre-lock measurements supplied the numerical input.

| Simulation | Predicted errors | Signed miss vs 62.185% | Error gate |
|---|---:|---:|---|
| v1.4.1 FIFO at 300 IOPS | 74.44% | +12.255 pp | FAIL |
| v1.5.0 random at 300 IOPS | 39.86% | -22.325 pp | FAIL |
| v1.5.1 random at 183 IOPS | 65.00% | +2.815 pp | Within band, retrospective |

The new replay predicts 504 successes of 1,440. Successful p50 is 38,655 us and successful p99 is 49,855 us. Overall p99 remains CENSORED. The median success latency is about 25.1% high. See verification/retrospective_v151.json. The model engine and scoring thresholds are unchanged from v1.5.0.

Each fresh lock uses ten healthy forced misses at 1 RPS. X-Db-Us measures QueryRowContext through Scan after acquiring the connection. The runner rounds the median to microseconds, divides 1,000,000 by that value and rounds to the nearest whole IOPS with a minimum of one. It records the measured value even with an explicit --max-iops override. A missing or nonpositive healthy timing stops the lock. The stopped Redis probe separately determines offline_latency. Both new configurations retain the legacy 40-worker approximation to isolate queue policy and query time.

### Local audit repeatability

The first v1.5.1 Gate 34 loopback run predicted 650 RPS and measured 550 RPS, outside the allowed 50 RPS step. It failed. A separate process with other work paused predicted and measured 650 RPS and passed under unchanged rules. The cause of the variation is unknown. The source archive includes the first commitment and report under verification/v151_gate34_attempt1/, the second under verification/, and both in verification/v151.log. These are local loopback observations, independent of Docker A and B.

### Worldwide launch runbook

The maintainer runs these commands on a dedicated Linux Docker host in a reviewed public checkout using Bash, Git, Docker Engine and an authenticated GitHub CLI. Keep the same shell for Steps 1 and 2. The container shares the host network and Docker socket, so only run trusted code. Confirm main is current and the release files are in the working tree. Review the staged diff before pushing.

#### 1. Commit the audited candidate

```bash
set -euo pipefail
git switch main
git pull --ff-only origin main
git diff --exit-code HEAD -- docker-evidence docs/SCORING_SPEC_V14_1.md
git add -- .github .gitattributes Cargo.lock Cargo.toml crates scripts verification benchmarks/blind_test_stack docs README.md LICENSE CONTRIBUTING.md SECURITY.md install.sh install.ps1 editors studio verify_v*.py
git add -f -- dist/syssim-v1.5.1
git diff --cached --stat
git commit -m "Prepare SysSim v1.5.1 with healthy DB timing and verified installers"
git push origin main
```

#### 2. Lock both unseen configurations before either score

Use empty output paths. Skip the old configuration entirely. The Docker CLI in the Ubuntu container controls the host daemon. The API binds to a random loopback port. The two parameter lists stay identical between phases.

```bash
repo=salione898909/syssim
gh auth status
test ! -e docker-v151-a
test ! -e docker-v151-b
docker build -t syssim-audit:151 - <<'DOCKERFILE'
FROM ubuntu:24.04
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends python3 docker.io docker-compose-v2 ca-certificates && rm -rf /var/lib/apt/lists/*
DOCKERFILE
runner() {
  docker run --rm --network host --user "$(id -u):$(id -g)" \
    --group-add "$(stat -c %g /var/run/docker.sock)" -e HOME=/tmp \
    -v /var/run/docker.sock:/var/run/docker.sock -v "$PWD:/work" -w /work \
    syssim-audit:151 python3 benchmarks/blind_test_stack/run_docker_blind_test.py \
    --scoring-profile v14.1 --high-rps 480 --pool-discipline random "$@"
}
test_a() { runner --out docker-v151-a --pool-max 2 --acquire-timeout-ms 35 --redis-timeout-ms 10 "$@"; }
test_b() { runner --out docker-v151-b --pool-max 1 --acquire-timeout-ms 15 --redis-timeout-ms 15 "$@"; }
test_a --phase lock
test_b --phase lock
git add -f -- docker-v151-a docker-v151-b
git commit -m "Freeze both v1.5.1 Docker predictions before disclosure" -- docker-v151-a docker-v151-b
git push origin main
commit=$(git rev-parse HEAD)
witness_a=$(gh issue create --repo "$repo" --title "SysSim v1.5.1 Docker A prediction" --body-file docker-v151-a/WITNESS_POST.md)
witness_b=$(gh issue create --repo "$repo" --title "SysSim v1.5.1 Docker B prediction" --body-file docker-v151-b/WITNESS_POST.md)
printf '%s\n' "$commit" "$witness_a" "$witness_b"
gh issue view "$witness_a" --json body,createdAt,url
gh issue view "$witness_b" --json body,createdAt,url
```

Issues #2 and #3 are expected. GitHub assigns the actual numbers. Use the returned permalinks. Before proceeding, check both public timestamps, unedited bodies and hashes against the pushed commit. If publication is interrupted, recover existing links instead of replacing locks or posts.

```bash
status_a=0
status_b=0
test_a --phase score --commit-ref "$commit" --witness-url "$witness_a" || status_a=$?
test_b --phase score --commit-ref "$commit" --witness-url "$witness_b" || status_b=$?
printf 'A exit %s, B exit %s\n' "$status_a" "$status_b"
git add -f -- docker-v151-a docker-v151-b
git commit -m "Preserve every v1.5.1 Docker attempt and result" -- docker-v151-a docker-v151-b
git push origin main
python3 scripts/publish_results151.py
git diff -- docs/ACCURACY_REPORT.md
git add -- docs/ACCURACY_REPORT.md
git commit -m "Record both witnessed Docker outcomes" -- docs/ACCURACY_REPORT.md
git push origin main
```

Retain every attempt_log.jsonl entry, including interrupted runs. Inspect reports and companion checks separately. Investigate incomplete attempts before tagging. Review the README status against the published evidence.

#### 3. Check Windows 10 in cmd.exe

In the Windows checkout, verify checksums and confirm the title, printable borders, keyboard navigation and quit key. The bundled Windows GNU build and the native MSVC build produced by CI are separate binaries.

```bat
git switch main
git pull --ff-only origin main
powershell -NoProfile -Command "$d='dist/syssim-v1.5.1'; Get-Content ($d+'/SHA256SUMS.txt') | ForEach-Object { if ((Get-FileHash -Algorithm SHA256 -LiteralPath ($d+'/'+$_.Substring(66))).Hash -ne $_.Substring(0,64)) { throw 'Checksum mismatch' } }" && dist\syssim-v1.5.1\syssim.exe --version
dist\syssim-v1.5.1\syssim.exe tui examples\api\cluster.infra --profile examples\api\api.prof examples\api\load.op
```

#### 4. Publish the verified tag

After reviewing both public results, Windows verification and green CI, return to the main checkout. The tag workflow builds four native archives, checks SHA256SUMS.txt and publishes the assets. A manual workflow run from a branch builds artifacts without publishing.

```bash
git switch main
git pull --ff-only origin main
test -z "$(git status --porcelain)"
git tag v1.5.1 && git push origin v1.5.1
gh run list --workflow release.yml --limit 3
```

### Witnessed Docker results for v1.5.1

Issue #2 was published as FAIL in commit 27b5d12. The earlier proposed A configuration has no public lock or score. The commands above are retained only as historical context.

## 8 — v1.6.0 evidence and prospective procedure

Earlier commands describe historical releases. Use [the v1.6 witness procedure](WITNESS_16.md) for new trials. The two original Docker results remain FAIL. [Issue 1](https://github.com/salione898909/syssim/issues/1) missed error rate by +12.255 pp. [Issue 2](https://github.com/salione898909/syssim/issues/2) passed that gate by 559.5 bps, with -4.405 pp error delta, +12.4% high p99, 650 vs 650 RPS and -6.1% overall outage p99. Its sole failing gate was success p99, 48.191 vs 32.679 ms (+47.5%). The 15.512 ms excess almost equals the old serial 15.518 ms cache estimate. go-redis v9.7.0 internal/pool/pool.go dialConn short-circuits after PoolSize dial errors. This is a plausible mechanism. Its effect on prediction accuracy awaits a new public trial.

**No outage-load data** enters pre-lock calibration. In v1.6 the Go harness reads ten healthy forced misses at one per second for DB and Redis timings. While Redis is stopped only the dedicated Redis handler runs. It records the first stopped request (which may reuse a stale socket), warms with twice the configured pool size and measures 30 calls at concurrency ten. It subtracts the healthy Redis median from the median of the last 15 calls in start order, rounds to microseconds and floors at zero. Raw timings remain in docker_prelock_probe.json. This changes the acquisition procedure described in the frozen v14.1 document. Scoring bands and historical evidence remain unchanged. Public overrides of max_iops are prohibited.

### Controlled connection cancellation

Go 1.24.4, database/sql, lib/pq v1.10.9 and PostgreSQL 16.4 on loopback, trust authentication without TLS. The first UTC probe started 2026-12-23T01:54:30.203546346Z. See [60 timestamped records](../verification/pq_audit16.jsonl) and the [reproducer](../benchmarks/blind_test_stack/go_api/cmd/pq-audit/main.go). From go_api run `go run ./cmd/pq-audit` against a disposable local PostgreSQL server on port 55482. One open connection, 20 interleaved repetitions per condition, 15 ms context deadline, 100 ms pg_sleep. The queued case holds the only slot until the queued call returns.

| Case | Median query µs | Median next PID lookup µs | PID changes |
|---|---:|---:|---:|
| SELECT 1 | 152 | 93 | 0/20 |
| Queue timeout | 15,244 | 372.5 | 0/20 |
| Mid-query cancellation | 17,045.5 | 2,770 | 20/20 |

The waiting call returned context deadline exceeded. Mid-query cancellation returned a PostgreSQL cancellation error and left zero open connections. lib/pq conn_go18.go watchCancel (lines 102–139) sets cn.err to the context error, sends a separate cancel request and closes the original socket. The caller need not see literal driver.ErrBadConn. The next lookup includes reconnection, scheduling and query time. Its median exceeded the control by 2,677 µs. This experiment did not wait for normal sleep completion.

Postgres nodes accept optional `pool_reconnect: 2677us` as an illustrative, environment-specific cost. Default zero preserves old results. A cancelled in-flight DB request discards one connection. Healthy idle slots are reused first. Replacing a discarded slot occupies it before SQL service. Queue expiry alone never discards. This approximation excludes cancel acknowledgement latency and detailed handshake scheduling. Neither prospective trial uses this measured value. See section 9 for the subsequent attempts.

## 9 — v1.6.1 parallel database execution

| Public witness | Outcome | Evidence |
|---|---|---|
| [#1 FIFO, v1.4.1](https://github.com/salione898909/syssim/issues/1) | FAIL | Outage error +12.255 pp |
| [#2 Random, v1.5.1](https://github.com/salione898909/syssim/issues/2) | FAIL | Error -4.405 pp passed. Success p99 +15.512 ms failed |
| [#3 Kutt attempt 1](https://github.com/salione898909/syssim/issues/3) | CRASHED | The operator reported a stale Git index.lock before outage traffic. The [attempt log](../third-party-bench/evidence/attempt_log.jsonl) records START and CRASHED, without a measured verdict |
| [#4 Go C, v1.6.0](https://github.com/salione898909/syssim/issues/4) | FAIL | Outage error +38.750 pp and success p99 +163.172% |

The original Go C high-load p99 passed at +14.588%. Both healthy error rates were zero. Capacity passed at 625 versus 650 RPS. Overall outage p99 passed at -10.787%. During the outage, three connections accumulated 9,020,628 µs of busy time, including the drain after the three-second arrival window. The original implementation scheduled each database instance on one serial lane. Go C reads from the only replica. The same bottleneck affected single-primary writes. A single healthy query calibrated the rate at 220 IOPS, so three occupied connections still serviced only one query at a time.

Version 1.6.1 separates connection admission from SQL execution. With multiple connections, the host shares an execution budget across PostgreSQL primaries and replicas. One pool can use at most min(pool_max, storage cpu_cores) concurrent slots. Existing contention, service scaling and request deadlines still apply. A waiting connection occupies the pool even when all execution slots are busy. Busy and doomed time are summed over acquired slots until release, including waits for an execution slot. A queue expiration before acquisition adds neither. Single-connection models retain the prior scheduling path. The SQL budget is separate from application CPU. This approximation does not model shared CPU pressure from other processes.

### Retrospective only — RETROSPECTIVE — NOT A BLIND PASS

Run `python scripts/replay161.py` after a release build. [Machine-readable comparison](../verification/retro161.json). The replay validates the original locks, saved low-load cohorts, profile bytes, request and model digests, seed and timing. It sends no HTTP traffic. No fitting to outage observations or added contention constant was used.

| Go C, 480 RPS | Original lock | Parallel replay | Observed median |
|---|---:|---:|---:|
| Outage errors | 53.61% | 0.00% | 14.86% |
| Successes | 668 | 1,440 | 1,226 |
| Success p99 | 47.263 ms | 22.415 ms | 17.959 ms |
| Overall p99 | 45.919 ms | 22.415 ms | 51.471 ms |
| Busy connection time | 9,020,628 µs | 6,528,056 µs | Unmeasured |
| Capacity | 625 RPS | 625 RPS | 650 RPS |

**The replay still misses the outage.** The signed error difference reverses to -14.860 pp. Allowing parallel execution explains the previous simulated bottleneck but leaves an unexplained gap in real throughput and errors. The single-connection predictions for #1 and #2, including complete sweep rows, remain identical. New locks commit the execution mode. Old locks use serial behavior only for offline rescoring or explicit archival reconstruction from healthy cohorts.

The controlled integration test uses 1,000 offered RPS, 220 IOPS per backend and counts successes inside three seconds. Single and triple connection pools achieved 219.7 and 659 RPS on eight cores. Ten connections reached 878.7 RPS on four cores and 998.7 RPS on eight cores, where arrivals limited throughput. Both primary and replica reads were exercised. These are synthetic checks.
