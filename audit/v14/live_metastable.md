METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 210.81 ms, error 81.68%, retries 16264). Fix: add retry_budget: 10% or lower max_retries.

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 16.21 | 0.00 | 5 | 0
Spike | 5625 | 361.27 | 90.18 | 21218 | 0
Final 10s | 4500 | 210.81 | 81.68 | 16264 | 0
