# Infrastructure drift

2 differences

Source | Node | Change | Declared | Observed
---|---|---|---|---
compose | edge | CIRCUIT_BREAKER_DRIFT | `{"duration_us":400000,"enabled":true,"limit":2048,"threshold_bps":4000}` | `{"duration_us":400000,"enabled":true,"limit":2048,"threshold_bps":2500}`
compose | orders | REPLICA_DRIFT | `4` | `5`
