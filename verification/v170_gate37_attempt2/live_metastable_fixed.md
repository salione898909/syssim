INVALID: baseline violates SLA

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 84.36 | 5.64 | 90 | 126
Spike | 5625 | 85.29 | 93.61 | 561 | 5266
Final 10s | 4500 | 14.30 | 0.00 | 0 | 0
