INVALID: baseline violates SLA

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 35.93 | 1.68 | 19 | 38
Spike | 5625 | 88.71 | 93.45 | 560 | 5257
Final 10s | 4500 | 15.46 | 0.00 | 3 | 0
