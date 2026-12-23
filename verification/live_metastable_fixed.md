RECOVERED (PASS)

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 14.98 | 0.00 | 0 | 0
Spike | 5625 | 84.29 | 96.14 | 560 | 5408
Final 10s | 4500 | 13.37 | 0.00 | 0 | 0
