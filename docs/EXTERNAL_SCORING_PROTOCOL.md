# External Single-Incident Scoring Protocol (`v1.1`)

This protocol governs how SysSim scores **external partner incidents and staging replays** where `syssim blind-test --target-url` cannot be pointed at a live loopback server. It requires **zero engine changes** and removes manual scoring discretion by fixing rules before any prediction is locked.

## 1. Scope & Applicability

- **In scope:** Single-service or small multi-hop cache-to-database outages, pool-saturation events, and post-spike retry-storm recovery events with pre-incident config and low-load healthy calibration.
- **Out of scope:** Unmodeled GC pauses, cold-cache warmup curves, kernel/hypervisor noisy neighbors, multi-tenant DB locks not reflected in `max_iops`/`pool_max`, and events where config changed mid-incident without disclosure.
- **Single-trial honesty:** Real production incidents are usually `n = 1` trial with no 25-RPS capacity sweep. This protocol explicitly handles `n = 1` and labels missing optional metrics as `NOT_COLLECTED` instead of guessing.

## 2. Required vs. Optional Metrics

| Metric | Required? | Definition |
|---|---|---|
| `total_requests` | Required | Total offered/observed requests in the agreed incident window |
| `error_count` / `error_bps` | Required | Failures matching the pre-agreed definition (e.g. HTTP 5xx + client timeouts), stored in basis points (`0..10000`) |
| `ok_count` | Required | Successful responses (`total_requests - error_count`) |
| `p99_us` | Optional (strongly recommended) | Overall p99 latency in microseconds (if mixed with timeouts, note whether timeout-pinned) |
| `ok_p99_us` | Optional | Success-only p99 latency (HTTP 2xx / OK only) |
| `recovered` | Required for metastability events | Boolean: returned to within `2x` healthy p99 and `< 1%` errors after trigger ended |
| `max_sustainable_rps` | Optional | Only scored if partner ran an explicit RPS sweep |

If any required metric (`total_requests`, `error_bps`, `ok_count`, or `recovered` for metastability tests) is missing, the official verdict is **`INCONCLUSIVE`**.

## 3. Lock Format (`external_lock.json`)

Before the partner reveals any incident outcomes, produce and hash `external_lock.json` containing `protocol`, `scoring_spec`, `alias`, `created_utc`, `event_type`, `model_files_sha256` (`infra`, `prof`, `op`), `prediction` (`error_bps`, `ok_count`, `p99_us`, `p99_censored`, `ok_p99_us`, `recovered`), and `consent_recorded: true`.

Post the SHA-256 of `external_lock.json`, the SHA-256 of this protocol file, and the alias to a public **GitHub Issue or Gist** so GitHub's server timestamps the commitment before outcomes are disclosed.

## 4. Exact Scoring Rules (Aligned with `SCORING_SPEC_V14_1.md`)

1. **Error rate**. Let p be predicted bps and o be observed bps. Both must be integers from 0 through 10000.
   - For o == 0, pass when p <= 100. Otherwise fail OUT_OF_BAND.
   - For 1 <= o <= 99, p == 0 fails MISSED_OUTAGE. Positive p passes only when abs(p - o) <= 200. Otherwise fail OUT_OF_BAND.
   - For o >= 100, reject p == 0 as MISSED_OUTAGE first. Reject 2 * p <= o as SEVERE_UNDERPREDICTION next. Otherwise fail OUT_OF_BAND if abs(p - o) > clamp(ceil(o / 2), 200, 1000).
   - The small-outage rule is specific to external protocol v1.1. The frozen multi-trial specification is unchanged.
2. **Mandatory latency evidence**. PASS requires at least one passing scored latency. Score overall p99 unless deadline-pinned (CENSORED). Score successful p99 only with at least 100 predicted and 100 observed successes. Each eligible supplied metric must satisfy abs(pred - obs) / max(obs, 1) <= 0.25. With neither eligible metric, including censored overall latency without a qualified successful tail, return INCONCLUSIVE unless another gate fails.
3. **Metastability recovery gate (only when `event_type == "retry_storm"`):**
   - `PASS` if `pred.recovered == obs.recovered`; otherwise `FAIL (WRONG_RECOVERY_REGIME)`.
4. **Precedence of Final Verdict:**
   1. Any `FAIL` gate -> **`FAIL`** (even if optional metrics are missing).
   2. Any missing required metric or no passing latency gate -> **`INCONCLUSIVE`**.
   3. All required gates and at least one eligible latency gate pass -> **`PASS`**.
   - Single-trial verdicts must always carry the label **`(n = 1 external incident; not a multi-trial statistical bound)`**.

## 5. Publication & Withdrawal Ledger

Maintain a public table in `docs/EXTERNAL_TRIALS_LEDGER.md`:

| Alias | Lock Date (UTC) | Witness URL | Event Type | Verdict | Notes |
|---|---|---|---|---|---|
| _(none yet)_ | - | - | - | - | Pre-lock commitments posted here |

Every post-lock test ends in exactly one row: `PASS`, `FAIL`, `INCONCLUSIVE`, or `WITHDRAWN` (count only, no private data). No locked test is ever deleted.


