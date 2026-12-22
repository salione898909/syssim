# One service, one event, one locked prediction

Give us one real service topology and one outage or saturation event you have already measured.
Hold back the measured results until we send you our locked SHA-256 prediction.
We compare the prediction against your measured numbers under the fixed rules in [EXTERNAL_SCORING_PROTOCOL.md](EXTERNAL_SCORING_PROTOCOL.md), win or miss.

## Pre-lock publication consent (required before modeling)

Before we lock a prediction, your team must agree to the following so misses cannot quietly disappear:

- **Anonymized verdict publication:** You approve publishing at least the anonymized configuration summary, locked prediction, observed aggregate metrics, and final verdict (`PASS`, `FAIL`, or `INCONCLUSIVE`) regardless of outcome.
- **Withdrawal accounting:** If your team withdraws after the lock timestamp is posted, we do not publish private details, but we **do** increment a public withdrawal counter (with date and lock SHA-256 only).
- **No sensitive data:** Use aliases for services and endpoints. Never share secrets, customer identifiers, production records, internal IPs, or raw logs.

## Before we model the service (pre-incident state only)

Reply with approximate configuration values **as they were immediately before the event** and healthy aggregate calibration samples only.

| What we need | Your notes |
|---|---|
| Service | Request path alias, replicas, workers or concurrency per replica, request timeout |
| Cache | Healthy hit rate, client dial/read/write timeout, retry count/budget, fallback behavior on cache failure |
| Database | Engine, primary and replica split, `pool_max`, `pool_acquire_timeout`, mean query time or `max_iops` per lane |
| Healthy calibration | Two or three low-load RPS levels with p50, p95, p99 and CPU/RPS (include units and sample durations; prefer three for automated fitting) |
| Event trigger | Offered RPS, duration, dependency that failed or saturated, start time of the trigger |

**Keep private until after the lock:**

- Event latencies (p50, p95, p99, success-only p99)
- Error rates, error counts, and successful request counts
- Measured sustainable capacity or peak throughput
- **Recovery behavior** (whether the service recovered on its own, stayed degraded after the trigger ended, or required manual intervention)

Agree on the measurement window, error definition, comparable metrics, and anonymization aliases before we lock.

## What you receive before revealing any results

We send:
1. Frozen `.infra`, `.prof`, and `.op` model files
2. Frozen prediction JSON (`external_lock.json`)
3. `lock_sha256` and the `scoring_protocol_sha256` for [EXTERNAL_SCORING_PROTOCOL.md](EXTERNAL_SCORING_PROTOCOL.md)
4. A link to a public timestamped GitHub Issue / Gist comment posted **before** you reveal any outcome numbers

Verify the SHA-256 digests and public timestamp before sending us the event results.

## After the lock (reveal & scoring)

Send aggregate event results for the single incident (or by trial if you ran a repeatable staging replay):

- Total requests, error count (and error rate definition used), success count
- Overall p50, p95, p99 (mark unavailable metrics as `UNAVAILABLE`)
- Success-only p99 (if your telemetry separates HTTP 2xx/OK from errors)
- **Recovery behavior:** Did latency and error rate return to baseline after the trigger ended, stay elevated (metastable), or require a restart/traffic shed? Give the final 10s-60s post-trigger p99 and error rate if available.
- Any measured capacity sweep (optional; not required for single-incident tests)

We score strictly under [EXTERNAL_SCORING_PROTOCOL.md](EXTERNAL_SCORING_PROTOCOL.md) (aligned with [SCORING_SPEC_V14_1.md](SCORING_SPEC_V14_1.md)), publish the exact result (including misses, `INCONCLUSIVE` flags, and any post-lock notes), and keep your chosen aliases intact.
