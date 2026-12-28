METASTABLE FAILURE: This retry change means a 5s spike never recovers (recovery p99 183.56 ms, error 99.93%, retries 18000). Fix: add retry_budget: 10% or lower max_retries.

FIFO service simulation. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Base recovery p99 12000 us, errors 0 bps, pass true.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 12.00 | 0.00 | 0 | 0
Spike | 5625 | 156.00 | 99.62 | 22416 | 0
Final 10s | 4500 | 183.56 | 99.93 | 18000 | 0
