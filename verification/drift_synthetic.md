# Drift diagnosis

These are hypotheses. Change one parameter per experiment and validate on fresh holdouts.

- **Cache offline · CACHE_OFFLINE_TIMEOUT_DRIFT** Median p50/p95/p99 and error offsets (observed minus predicted over observed) 0.0%, 0.0%, 66.7%, 0.0%. A stopped Redis client still pays DNS/TCP/DialTimeout before DB fallback. Measure healthy misses and stopped-cache calls at 1 RPS and set offline_latency on the redis node.

- **Cache offline · TAIL_DISPERSION_DRIFT** Median p50/p95/p99 and error offsets (observed minus predicted over observed) 0.0%, 0.0%, 66.7%, 0.0%. Refit endpoint service_sigma from isolated low-load percentiles. Check for unmodeled pauses.

- **Cache offline · DB_POOL_WAIT_DRIFT** Median p50/p95/p99 and error offsets (observed minus predicted over observed) 0.0%, 0.0%, 66.7%, 0.0%. Inspect db pool_max 1. Set pool_max to measured connections and max_iops to per-lane throughput. Check lock_contention and cancellation while waiting.

- **Capacity · WITHIN_GRID_RESOLUTION** Absolute difference 0 RPS at ±25 RPS. Use a finer grid before changing the model.
