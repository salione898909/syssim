METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 199.20 ms, error 87.71%, retries 16953). Fix: add retry_budget: 10% or lower max_retries.

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 15.43 | 0.00 | 0 | 0
Spike | 5625 | 440.42 | 85.67 | 20612 | 0
Final 10s | 4500 | 199.20 | 87.71 | 16953 | 0
