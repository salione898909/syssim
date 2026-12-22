INVALID: baseline violates SLA

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 26.50 | 1.15 | 12 | 26
Spike | 5625 | 75.52 | 97.22 | 560 | 5469
Final 10s | 4500 | 14.04 | 0.00 | 2 | 0
