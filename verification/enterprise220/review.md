## Post-Mortem Counterfactual Section

Replayed 40 arrivals, seed 42. Baseline had 32 errors at 40.031 ms p99. Recommended fix **medium**. Rank by fewest errors, then lowest monthly cost, then name. Burn uses 99.9% availability and a 250 ms latency threshold.

Fix | Errors prevented | Prevented % | p99 saved ms | p99 saved % | Burn before → after | Monthly USD change | USD / 1k prevented
---|---:|---:|---:|---:|---:|---:|---:
medium | 32 | 100.000 | 0.000 | 0.000 | 800.000 → 0.000 | 275.290 | 8602.813
large | 32 | 100.000 | 0.000 | 0.000 | 800.000 → 0.000 | 575.600 | 17987.500
small | 10 | 31.250 | 0.000 | 0.000 | 800.000 → 550.000 | 50.060 | 5006.000
