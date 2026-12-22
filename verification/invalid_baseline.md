INVALID: baseline violates SLA

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 195.39 | 86.80 | 8262 | 0
Spike | 5625 | 359.54 | 90.13 | 21265 | 0
Final 10s | 4500 | 195.71 | 88.68 | 16991 | 0
