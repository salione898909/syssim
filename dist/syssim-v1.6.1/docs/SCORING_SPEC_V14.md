# SysSim v1.4 preregistered scoring protocol

This profile applies only to new v14 locks. Preserve v13-audit scores, the original v1.2 failure and the v1.3 inconclusive decision. Local commits and digests provide integrity, not independent proof of time.

## Errors

Use stored basis points without rounding the median. For each phase test both the median and every individual observation independently. Zero observed permits 100 bps. Otherwise the inclusive limit is half the observed bps rounded to nearest integer (ties up), clamped to 200 through 1,000 bps. Zero predicted against at least 100 observed always fails as MISSED_OUTAGE. Report the largest absolute miss and the smallest signed margin over individual limits. Any failure blocks the run. At 857.5 bps the limit is 429 and 388 fails.

## Latency and capacity

Overall and successful p99 use absolute prediction error relative to observations with a one microsecond denominator floor. Require at most 25% at the median and 35% in every trial. Other percentiles are informational. Preserve HDR rank attribution. If the rank exceeds observations below its bucket and is reached by adding deadline failures there, mark it CENSORED with no latency credit. For an offline phase only, a censored overall p99 permits PASS (via ok_p99 + error gate) only when the prediction and each trial have at least 100 successes, uncensored success-only p99 passes both thresholds, errors pass both tests, and both statuses are printed. Success-only histograms exclude failures. Else remain INCONCLUSIVE or FAIL. Outside this exception the minimum for success scoring remains 50. Every capacity observation must be within one 25 RPS step. Use the original sweep SLA and delivery checks. INVALID, FAIL and INCONCLUSIVE cannot pass. Failed gates take precedence over insufficient evidence.

## Matrix fixed before collection

Use independent hard processes, 40 service workers, 50 ms enforced request deadline, two connections and zero ledger sleep. A uses 5,800 µs per lane (172 IOPS), 24 ms acquisition and no cache delay. B uses 5,000 µs (200 IOPS), 22 ms acquisition and 10 ms offline delay. B gets five serial stopped-cache requests at 1 RPS before the lock. Calibrate at 80, 120, 160 RPS online only. Freeze each prediction before ten trials at 480 RPS online and offline with the capacity sweep. No holdout tuning or replacement. Compare B without offline delay against the same observations as a separate retrospective ablation. Docker uses ten sequential healthy misses and ten stopped-cache calls at 1 RPS. Use the nonnegative difference of medians rounded to microseconds before locking. Record public witness URL separately from Git provenance.
