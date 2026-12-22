RECOVERED (PASS)

FIFO service simulation. 450 RPS for 5s, 1125 RPS for 5s, 450 RPS for 20s. Verdict covers only the final 10s of that recovery window.

Base recovery p99 12000 us, errors 0 bps, pass true.

Phase | Requests | p99 ms | Error % | Retries | Suppressed
---|---:|---:|---:|---:|---:
Baseline | 2250 | 12.00 | 0.00 | 0 | 0
Spike | 5625 | 72.89 | 99.62 | 560 | 5604
Final 10s | 4500 | 12.00 | 0.00 | 0 | 0
