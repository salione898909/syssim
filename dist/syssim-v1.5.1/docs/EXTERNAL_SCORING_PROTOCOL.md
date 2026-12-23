# External Single-Incident Scoring Protocol (`v1.0`)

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

1. **Error-rate gate (mandatory, always evaluated):**
   - Healthy baseline (`obs_err_bps == 0`): `pred_err_bps <= 100` (`1.0 pp`).
   - Non-zero outage (`obs_err_bps >= 100`):
     - `FAIL (MISSED_OUTAGE)` if `pred_err_bps == 0`.
     - `FAIL (SEVERE_UNDERPREDICTION)` if `pred_err_bps * 2 <= obs_err_bps`.
     - `FAIL (OUT_OF_BAND)` if `|pred_err_bps - obs_err_bps| > clamp(round(0.50 * obs_err_bps), 200, 1000)`.
   - Otherwise `error_bps: PASS`.
2. **Latency gate (evaluated when `ok_p99_us` or uncensored `p99_us` is available):**
   - Absolute relative error `|pred - obs| / max(obs, 1) <= 0.25` (`25%`).
   - If simulated overall `p99_us` is deadline-pinned (`p99_censored: true`), it earns **no latency credit** (`CENSORED`).
   - When `p99_censored: true`, the incident may still pass if and only if `ok_p99_us` is supplied, `pred.ok_count >= 100`, `obs.ok_count >= 100`, `ok_p99_us` is within `25%`, and `error_bps` passes.
3. **Metastability recovery gate (only when `event_type == "retry_storm"`):**
   - `PASS` if `pred.recovered == obs.recovered`; otherwise `FAIL (WRONG_RECOVERY_REGIME)`.
4. **Precedence of Final Verdict:**
   1. Any `FAIL` gate -> **`FAIL`** (even if optional metrics are missing).
   2. Any missing required metric, or `p99_censored: true` without qualifying `ok_p99_us` -> **`INCONCLUSIVE`**.
   3. All required and supplied latency gates pass -> **`PASS`**.
   - Single-trial verdicts must always carry the label **`(n = 1 external incident; not a multi-trial statistical bound)`**.

## 5. Publication & Withdrawal Ledger

Maintain a public table in `docs/EXTERNAL_TRIALS_LEDGER.md`:

| Alias | Lock Date (UTC) | Witness URL | Event Type | Verdict | Notes |
|---|---|---|---|---|---|
| _(none yet)_ | - | - | - | - | Pre-lock commitments posted here |

Every post-lock test ends in exactly one row: `PASS`, `FAIL`, `INCONCLUSIVE`, or `WITHDRAWN` (count only, no private data). No locked test is ever deleted.


