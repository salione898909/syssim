# Drift diagnosis

These are hypotheses. Change one parameter per experiment and validate on fresh holdouts.

- **Cache offline · POOL_DISCIPLINE_MISMATCH** Excess 1225.5 bps, at least 30% doomed DB time and success median at least 25% too high. FIFO may admit requests near their deadlines. Check the runtime. Go database/sql uses TakeRandom() (pool_discipline: random). Use pool_discipline: lifo only for newest-first pools.

- **Cache offline · DB_POOL_ACQUIRE_TIMEOUT_DRIFT** Excess 1225.5 bps, db_zombie_pct 59.74344897590232, p99 censored true. Inspect postgres db pool_max 1. Match pool_acquire_timeout to the application's DB connection acquisition timeout.

- **Capacity · WITHIN_GRID_RESOLUTION** Absolute difference 0 RPS at ±25 RPS. Use a finer grid before changing the model.
