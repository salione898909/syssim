METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 204.66 ms, error 84.53%, retries 16487). Fix: add retry_budget: 10% or lower max_retries.

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 14.24 | 0.00 | 0 | 0
Spike | 5625 | 348.55 | 88.94 | 21072 | 0
Final 10s | 4500 | 204.66 | 84.53 | 16487 | 0
