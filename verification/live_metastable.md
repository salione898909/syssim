METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 193.93 ms, error 89.75%, retries 17046). Fix: add retry_budget: 10% or lower max_retries.

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 15.80 | 0.00 | 4 | 0
Spike | 5625 | 381.35 | 90.04 | 21224 | 0
Final 10s | 4500 | 193.93 | 89.75 | 17046 | 0
