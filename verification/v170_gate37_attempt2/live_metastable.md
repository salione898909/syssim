METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 212.34 ms, error 80.42%, retries 16247). Fix: add retry_budget: 10% or lower max_retries.

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 15.03 | 0.00 | 1 | 0
Spike | 5625 | 345.87 | 88.71 | 21068 | 0
Final 10s | 4500 | 212.34 | 80.42 | 16247 | 0
