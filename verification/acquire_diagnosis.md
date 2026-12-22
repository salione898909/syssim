# Drift diagnosis

These are hypotheses. Change one parameter per experiment and validate on fresh holdouts.

- **Cache offline · DB_POOL_ACQUIRE_TIMEOUT_DRIFT** Excess 4198.5 bps, db_zombie_pct 68.28749039732453, p99 censored true. Inspect postgres db pool_max 1. Match pool_acquire_timeout to the application's DB connection acquisition timeout.

- **Cache offline · CACHE_OFFLINE_TIMEOUT_DRIFT** Median p50/p95/p99 and error offsets (observed minus predicted over observed) -5.0%, -0.4%, 1.0%, -111.3%. A stopped Redis client still pays DNS/TCP/DialTimeout before DB fallback. Measure healthy misses and stopped-cache calls at 1 RPS and set offline_latency on the redis node.

- **Cache offline · DB_POOL_WAIT_DRIFT** Median p50/p95/p99 and error offsets (observed minus predicted over observed) -5.0%, -0.4%, 1.0%, -111.3%. Inspect db pool_max 1. Set pool_max to measured connections and max_iops to per-lane throughput. Check lock_contention and cancellation while waiting.

- **Cache offline · RETRY_AMPLIFICATION_DRIFT** Median p50/p95/p99 and error offsets (observed minus predicted over observed) -5.0%, -0.4%, 1.0%, -111.3%. Compare attempt counters before attributing errors to retries. If amplified, test retry_budget: 10% or max_retries: 0.

- **Capacity · WITHIN_GRID_RESOLUTION** Absolute difference 0 RPS at ±25 RPS. Use a finer grid before changing the model.
