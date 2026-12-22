RECOVERED (PASS)

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 14.55 | 0.00 | 1 | 0
Spike | 5625 | 77.93 | 97.15 | 560 | 5465
Final 10s | 4500 | 14.00 | 0.00 | 0 | 0
