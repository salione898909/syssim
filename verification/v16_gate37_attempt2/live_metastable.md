INVALID: baseline violates SLA

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 193.14 | 30.35 | 2933 | 0
Spike | 5625 | 352.88 | 89.72 | 21226 | 0
Final 10s | 4500 | 196.41 | 89.17 | 16995 | 0
