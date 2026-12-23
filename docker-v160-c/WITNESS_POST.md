# SysSim v14.1 prediction witness
Scoring thresholds unchanged. Calibration now uses a stopped-cache burst on a Redis-only handler, with no outage-load data.
- Run kind blind

- scoring_spec_sha256 `bf42916ac0ead0a674ffc11c60a191e2303b69ef5e4a0f41e80860f42fbbd103`

All `--phase score` attempts after this timestamp—including crashes, `INVALID`, and reruns—will be published in `attempt_log.jsonl`.

- lock_sha256 `9fdd3287d8cda0e33643396a3d026ca0e2ffa4c3a03ad3f4efeda0e63dd5cb61`
- infra_sha256 `ae29024992e50ea084499024544b771aefbcb7f03648672a3d50f63501ec1888`
- calibration_sha256 `7d7954940461f8de7cfdbef3cae1e309938894b66657c714b11b4a2894ddc365`
- prelock_probe_sha256 `46f792e2440ace4a43d5c69489c5756e28918030b1b91effebbba8de2e2aaee7`
- low_cohorts_sha256 `eaf3648afdd1f54dfa62bbf9b01283ff2f69c06db384824d62b930966f641cf5`
- stack_config_sha256 `92b875ffb3f62dd4d0849effaa4328f50d456a2ca97e96c888dad3df85722c35`
- created_utc `2026-12-23T08:20:29Z`

Git commit dates can be backdated locally. Post `WITNESS_POST.md` as a GitHub Issue comment or public Gist so GitHub's server records an immutable timestamp, then pass `--witness-url <url>` to `--phase score`.

Check publication time and edit history independently. Comments can be edited or deleted. Archive a permalink to the original revision.
