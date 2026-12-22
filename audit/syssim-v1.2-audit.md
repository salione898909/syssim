# SysSim v1.2 timeout audit

**FAIL on the original ten trials.** With the cache offline at 480 RPS, SysSim predicted 79.72% errors. The measured median was 37.735%, a 2.11× overestimate. The absolute miss was **41.985 percentage points** at the median and **42.640 points** in the worst trial. All ten trials exceeded the new 10-point limit.

This is a retrospective assessment of the existing low-load calibration, locked prediction and saved observations. The original gate treated errors as informational. The new rule was introduced after measurement. No holdout was repeated, no model parameters changed and no new deployment was tested. This audit supersedes the original accuracy verdict.

## Why the tail looked accurate

| Metric | Predicted | Observed median | Decision |
|---|---:|---:|---|
| Normal p99 | 17.391 ms | 16.211 ms | PASS |
| Normal errors | 0% | 0% | PASS |
| Sustainable capacity | 675 RPS | 675 RPS | Within one 25 RPS step |
| Outage p50 | 50.111 ms | 47.711 ms | CENSORED |
| Outage p95 | 50.111 ms | 49.903 ms | CENSORED |
| Outage p99 | 50.111 ms | 50.623 ms | CENSORED |
| Outage errors | 79.72% | 37.735% | FAIL |

The simulator recorded 292 completions below the deadline bucket. The other 1,148 requests failed at their deadline in that bucket. It therefore contains ranks 720, 1,368 and 1,426. The 50.111 ms value is the HDR bucket upper bound for a 50 ms service deadline plus the ingress delay. The apparent 1.01% p99 agreement cannot establish the time that successful completion would have required. The saved HTTP histograms mix successes and errors. They cannot establish live success-only p99.

## Where the DB time went

The replay reproduced both locked predictions exactly. The outage trace accounts for all 1,440 simulated requests. One DB slot served 1,230 admissions. Of those, 292 completed and 942 reached their deadline while holding the slot. Another 206 expired in the queue.

| Simulated outage evidence | Result |
|---|---:|
| Median wait among acquisitions that timed out | 35.568 ms |
| Median time left at those acquisitions | 2.083 ms |
| Required service time per DB read | 3.334 ms |
| Slot time consumed by requests that timed out | 2.067610 s of 3.027802 s (68.29%) |
| Acquisitions after more than 34 ms waiting | 1,032 |
| Of those, acquisitions that timed out | 848 |

Occupancy includes draining the last arrivals after the three-second injection window. Intervals were checked for overlap. The normal run had no timeouts and no wasted slot time.

One example in fault.csv starts at 1,529,166 µs. It entered the queue at 1,541,910 µs, took the connection at 1,577,184 µs and held it until 1,579,267 µs. That left 2,083 µs for 3,334 µs of required work. The next caller had to wait for its release.

## What the trace establishes

In hard mode, ref_server.rs limits the DB acquisition wait to 34 ms. The simulator schedules waiter expiry against the remaining request deadline. A wake before that deadline can acquire the slot even if the read cannot finish. The DB lane then remains occupied until the deadline. This mechanism explains substantial simulated capacity loss.

The 34 ms comparison annotates the existing trace. It cannot predict how many failures a separate acquisition timeout would prevent. Releasing waiters changes subsequent queue order and timing. Even 184 of the late admissions succeeded under the old schedule. Server scheduling and DB service times may contribute to the gap. A controlled retest is needed to quantify the effect.

## Scoring and provenance

For each phase, both the absolute difference against the observed median and the largest individual absolute difference must be at most 1,000 basis points. The scorer uses the stored basis-point values. A simulated quantile is censored when deadline failures in its HDR bucket reach the requested rank after accounting for lower buckets. A censored p99 cannot earn a pass. Without another failure it yields INCONCLUSIVE. In this audit the independent error gate yields FAIL and CLI exit 1.

The archive includes the source changes, original inputs, raw event stream, per-request CSVs and an offline replay script. The public commitment, new timeout parameter, fresh holdout and Docker run remain future work.

Original prediction lock SHA-256

`606f4db295e0086df1985e1c2a2ac8edc1a444aa4d1ca5278d050d9825c7d9a2`

Original observations SHA-256

`034d86f4864d6f44c2bb25ca9d35e381b51a443150b26dba311d5c39aec3beaa`
