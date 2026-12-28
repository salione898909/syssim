METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 207.63 ms, error 82.11%, retries 16438). Fix: add retry_budget: 10% or lower max_retries.

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 15.88 | 0.00 | 2 | 0
Spike | 5625 | 287.93 | 82.95 | 20348 | 0
Final 10s | 4500 | 207.63 | 82.11 | 16438 | 0
