METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 183.75 ms, error 99.91%, retries 18000). Fix: add retry_budget: 10% or lower max_retries.

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 12.97 | 0.00 | 0 | 0
Spike | 5625 | 641.66 | 99.73 | 22440 | 0
Final 10s | 4500 | 183.75 | 99.91 | 18000 | 0
