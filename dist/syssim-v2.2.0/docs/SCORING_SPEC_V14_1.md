# SysSim v14.1 scoring protocol

This is the default for new prediction locks in SysSim 1.4.1. Existing v13-audit and v14 locks retain their original decisions. A v14.1 comparison against a v14 lock is permitted only as a labeled offline retrospective. Do not replace the original report. Local digests demonstrate integrity, not publication time.

## Errors

Use stored basis points (100 bps = one percentage point) and the unrounded median. Evaluate the median and **each individual trial** independently in every phase. Any failure blocks a pass. Let P be the predicted error rate and O the observation, both in basis points.

1. At O = 0 allow P up to and including 100.
2. At O ≥ 100, P = 0 fails with `MISSED_OUTAGE`. Any prediction satisfying 2 × P ≤ O fails with `SEVERE_UNDERPREDICTION`, including exactly half. For zero predictions report the missed outage first.
3. For every O > 0, including 1–99 bps, also require |P − O| ≤ clamp(round(O / 2), 200, 1000), rounding ties up. The band cannot override either automatic failure.

Report the largest absolute miss and the smallest trial margin against the band. A positive band margin alone does not imply success. At 200 observed, predictions of 1 and 100 fail while 101 passes.

## Latency and capacity

Overall and successful p99 use absolute prediction error relative to observations with a one microsecond denominator floor. Require at most 25% at the median and 35% in every trial. Other percentiles are informational. Preserve HDR rank attribution. If the rank exceeds observations below its bucket and is reached by adding deadline failures there, mark it CENSORED with no latency credit. For an offline phase only, a censored overall p99 permits PASS (via ok_p99 + error gate) only when the prediction and each trial have at least 100 successes, uncensored success-only p99 passes both thresholds, errors pass both tests, and both statuses are printed. Success-only histograms exclude failures. Else remain INCONCLUSIVE or FAIL. Outside this exception the minimum for success scoring remains 50. Every capacity observation must be within one 25 RPS step. Use the original sweep SLA and delivery checks. INVALID, FAIL and INCONCLUSIVE cannot pass. Failed gates take precedence over insufficient evidence.

## Predefined Docker blind-test verdict

Only the result of `syssim blind-test --score-from-lock <lock> --scoring-profile v14.1` is official. The possible verdicts are PASS, INCONCLUSIVE, FAIL and INVALID. A process that fails before producing a verdict has no verdict. Never substitute INVALID for an execution failure.

The DB-stress heuristic (offline p99 ≥ twice healthy p99 with positive offline errors) and both retry-storm experiments are diagnostic companion checks. Neither their outcomes nor a diagnostic execution failure can reverse or replace an official verdict.

## Collection and publication

Use the frozen Docker workflow. Calibrate online at 80, 120 and 160 RPS. Collect ten sequential healthy misses and ten stopped-cache calls at 1 RPS, subtract median Redis durations, floor at zero and round to microseconds. Freeze the inputs and prediction before ten 480 RPS holdout trials and a 25 RPS capacity sweep. Publish WITNESS_POST.md and retain the host timestamp, revision and Git reference before scoring.

Every `--phase score` invocation must append a start and outcome to `attempt_log.jsonl`. After publication of the witness, publish the entire log verbatim with all reports, including crashes, timeouts, aborted runs, INVALID results and reruns. A hard kill or power loss may leave an unmatched start. Preserve it as evidence of an interrupted attempt. Never delete, edit, or select attempts by outcome. Publish the first attempt and identify every rerun separately.
