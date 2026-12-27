# v1.6.1 public witness procedure

Push the reviewed candidate to main before running a new trial. Require the exact main commit to pass the Linux, Windows and macOS CI jobs. Use a clean checkout, Rust 1.88, Python 3.11+, Docker Compose v2 and authenticated GitHub CLI with repository write access. The launchers push evidence and create public issues and comments. Keep the checkout, terminal and containers intact between phases. An existing Git index.lock stops both launchers before any new issue. Check active Git operations and resolve the cause manually. The scripts never remove a lock.

Run each command separately. The example URLs assume GitHub assigns #5 and #6. Substitute the actual issue URL after checking the public body, creation time, edit history and commit digest. Save that revision before scoring. Do not start the Go lock until the preceding published results have passed CI.

## Windows PowerShell and Docker Desktop

```powershell
.\scripts\witness16.ps1 kutt lock
.\scripts\witness16.ps1 kutt score https://github.com/salione898909/syssim/issues/5
docker compose -p syssim-kutt-161 -f third-party-bench/compose.yml down -v
.\scripts\witness16.ps1 go lock
.\scripts\witness16.ps1 go score https://github.com/salione898909/syssim/issues/6
```

PowerShell generates ephemeral Kutt credentials in the current process. The bootstrap uses Git, Python, Docker Desktop and gh directly. WSL, bash and OpenSSL are unnecessary.

## Linux or macOS

```bash
export BENCH_DB_PASSWORD=$(python3 -c 'import secrets; print(secrets.token_hex(32))')
export BENCH_JWT=$(python3 -c 'import secrets; print(secrets.token_hex(32))')
bash scripts/witness16.sh kutt lock
bash scripts/witness16.sh kutt score https://github.com/salione898909/syssim/issues/5
docker compose -p syssim-kutt-161 -f third-party-bench/compose.yml down -v
bash scripts/witness16.sh go lock
bash scripts/witness16.sh go score https://github.com/salione898909/syssim/issues/6
```

Kutt uses pool 10 and third-party-bench/evidence-v161. Go D uses three slots, 23 ms acquisition, 8 ms Redis timeout, random selection and 480 RPS in docker-v161-d. This tuple is new relative to the supplied ledger. Calibration uses no outage-load data. Kutt uses the healthy SQL probe and Go D uses the Redis-only burst. Both differ from the historical serial calibration procedure. Scoring thresholds remain frozen.

Publish all attempts including invalid results and crashes. If interrupted, preserve and publish the partial output and explain the interruption on the issue. Never replace a lock or tune after disclosure. Update the scoreboard and report with actual results, review CI on the resulting commit, then consider the v1.6.1 tag.
