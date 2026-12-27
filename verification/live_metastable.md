METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 205.45 ms, error 84.84%, retries 16583). Fix: add retry_budget: 10% or lower max_retries.

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 17.49 | 0.00 | 1 | 0
Spike | 5625 | 374.71 | 85.54 | 20621 | 0
Final 10s | 4500 | 205.45 | 84.84 | 16583 | 0
