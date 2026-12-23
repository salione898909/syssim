RECOVERED (PASS)

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 12.85 | 0.00 | 0 | 0
Spike | 5625 | 76.10 | 99.73 | 560 | 5610
Final 10s | 4500 | 12.86 | 0.00 | 0 | 0
