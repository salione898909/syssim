METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 191.35 ms, error 90.84%, retries 17196). Fix: add retry_budget: 10% or lower max_retries.

HTTP client observations. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 15.09 | 0.00 | 0 | 0
Spike | 5625 | 377.05 | 91.20 | 21365 | 0
Final 10s | 4500 | 191.35 | 90.84 | 17196 | 0
