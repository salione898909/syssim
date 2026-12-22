RECOVERED (PASS)

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 15.79 | 0.00 | 4 | 0
Spike | 5625 | 76.11 | 96.88 | 560 | 5450
Final 10s | 4500 | 14.66 | 0.00 | 0 | 0
