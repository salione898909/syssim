# Public lock and score procedure

Use an isolated Linux Docker host and a clean checkout on a pushed tracking branch of salione898909/syssim with gh authenticated. Commit the reviewed candidate first. Inspect the upstream pin and Compose files before building. This script pushes commits and publishes issues and results. Keep the Kutt containers and secrets alive between phases. Use the issued URLs even if GitHub assigns different numbers.

```bash
export BENCH_DB_PASSWORD=$(openssl rand -hex 24)
export BENCH_JWT=$(openssl rand -hex 32)
bash scripts/witness16.sh kutt lock
```

Check the public issue against third-party-bench/evidence/WITNESS_POST.md. Archive the original body, server creation timestamp, revision, commit and visible lock digest. Only then run the score. The example URL assumes GitHub assigned #3.

```bash
bash scripts/witness16.sh kutt score https://github.com/salione898909/syssim/issues/3
docker compose -p syssim-kutt-160 -f third-party-bench/compose.yml down -v
bash scripts/witness16.sh go lock
```

Repeat the public verification for docker-v160-c/WITNESS_POST.md before proceeding.

```bash
bash scripts/witness16.sh go score https://github.com/salione898909/syssim/issues/4
```

Run commands separately. The script commits and comments a nonzero outcome too. If interrupted, immediately publish the existing attempt log and partial outputs with a crash description. Never overwrite a prediction, tune against the results or discard an attempt. Update the scoreboard and report from the actual trial JSON before considering any tag. A witness timestamp establishes ordering only when independently checked. Both runs use the frozen scoring rules with disclosed procedure changes. Neither is an exact replication of the serial calibration procedure in the historical spec.
