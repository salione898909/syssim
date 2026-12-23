RECOVERED (PASS)

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 14.89 | 0.00 | 0 | 0
Spike | 5625 | 76.69 | 97.24 | 560 | 5470
Final 10s | 4500 | 15.33 | 0.00 | 3 | 0
