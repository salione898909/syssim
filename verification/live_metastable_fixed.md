RECOVERED (PASS)

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 16.05 | 0.00 | 0 | 0
Spike | 5625 | 84.63 | 95.43 | 560 | 5368
Final 10s | 4500 | 14.11 | 0.00 | 0 | 0
