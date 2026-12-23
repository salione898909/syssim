INVALID: baseline violates SLA

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 85.34 | 5.02 | 90 | 108
Spike | 5625 | 86.21 | 95.52 | 560 | 5368
Final 10s | 4500 | 16.58 | 0.00 | 9 | 0
