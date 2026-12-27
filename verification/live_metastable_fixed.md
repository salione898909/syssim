RECOVERED (PASS)

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 18.55 | 0.00 | 6 | 0
Spike | 5625 | 88.17 | 93.63 | 560 | 5266
Final 10s | 4500 | 14.40 | 0.00 | 0 | 0
