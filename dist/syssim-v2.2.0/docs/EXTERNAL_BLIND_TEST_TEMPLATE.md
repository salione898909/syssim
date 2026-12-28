# One service, one event, one locked prediction

Give us one real service topology and one outage or saturation event you’ve already measured.  
Hold back the measured results until we send you our locked SHA-256 prediction.  
We’ll compare the prediction with your results under the same published rules, win or miss.

## Before we model the service

Reply with approximate configuration values and aggregate measurements only. Use aliases for services. Please omit secrets, production records, customer identifiers, internal addresses and raw logs.

| What we need | Your notes |
|---|---|
| Service | Request path, replicas, workers or concurrency per replica, request timeout |
| Cache | Healthy hit rate, client timeout, retries and fallback on failure |
| Database | Engine, primary and replica split, pool_max, pool_acquire_timeout, mean query time or max_iops per lane |
| Healthy calibration | Two or three low-load RPS levels with p50, p95, p99 and CPU/RPS. Include units and sample durations. Prefer three for automated fitting. |
| Event | Offered RPS, duration, dependency that failed or saturated, timing and recovery behavior |

Keep event latencies, errors, successful request counts and measured capacity private for now. Agree on the measurement window, error definition, comparable metrics and anonymization before we lock.

## What you receive before revealing the result

We send the frozen `.infra`, `.prof` and `.op` files, prediction JSON, `lock_sha256` and a timestamped GitHub Issue link. Check the digest and public timestamp before sharing any holdout measurements.

## After the lock

Send aggregate event results by trial, including total requests, errors, overall p99, success count, successful p99 and any measured capacity sweep. Identify unavailable metrics. We score under [SCORING_SPEC_V14_1.md](SCORING_SPEC_V14_1.md), flag missing evidence and publish the agreed results verbatim, including misses. We anonymize service names on request. Only participate if your team can approve publication of the agreed non-sensitive evidence.
