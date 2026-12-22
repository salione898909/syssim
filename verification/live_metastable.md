METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 195.82 ms, error 88.95%, retries 16961). Fix: add retry_budget: 10% or lower max_retries.

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 14.55 | 0.00 | 0 | 0
Spike | 5625 | 334.73 | 89.06 | 21089 | 0
Final 10s | 4500 | 195.82 | 88.95 | 16961 | 0
