> **Early Access** · SysSim v1.5.1 · Pending two fresh witnessed Docker tests.

# SysSim

SysSim is a deterministic microsecond distributed-systems simulator that predicts what happens when a cache fails onto a small database pool — with predictions SHA-256 locked in advance and misses published.

## 30-second quickstart

The installers fetch the latest published GitHub Release. Until the v1.5.1 tag is published, use the bundled executable in `dist/syssim-v1.5.1/` for this version. After publication, set `SYSSIM_VERSION=v1.5.1` to pin it. Review downloaded scripts before running them.

Linux x86_64 and macOS Intel or Apple silicon

```bash
curl -fsSL https://raw.githubusercontent.com/salione898909/syssim/main/install.sh | bash && export PATH="$HOME/.local/bin:$PATH"
```

Windows x86_64 PowerShell

```powershell
& ([scriptblock]::Create((Invoke-WebRequest -UseBasicParsing https://raw.githubusercontent.com/salione898909/syssim/main/install.ps1).Content))
```

Bash, cmd.exe or PowerShell 7

```sh
syssim init demo && syssim sim demo/cluster.infra --profile demo/api.prof demo/load.op
```

Windows PowerShell 5.1 users can run the two commands separately. `sim` aliases `run`.

## Accuracy

| Test | Outcome | Outage error difference |
|---|---|---:|
| [v1.2 audited](audit/rescore.md) | FAIL | +41.99 pp |
| [v1.4 unseen local matrix](docs/ACCURACY_REPORT.md) | PASS on both configurations | Published in Section 4 |
| [v1.4.1 witnessed Docker, Issue #1](https://github.com/salione898909/syssim/issues/1) | FAIL | +12.26 pp |
| v1.5.0 random selection, retrospective | FAIL | -22.325 pp |
| v1.5.1 random selection and healthy DB probe | Awaiting Issues #2 and #3 | No blind result yet |

Read [the accuracy report and Docker runbook](docs/ACCURACY_REPORT.md) and [the frozen scoring rules](docs/SCORING_SPEC_V14_1.md). The historical 183 IOPS residual yields a +2.815 pp retrospective miss. New locks time successful healthy SQL calls directly using X-Db-Us. The runner measures Redis offline latency separately. An explicit `--max-iops` override must match at lock and score. Neither calibration uses outage outcomes. Run `python3 scripts/audit151.py` for the full release checks.

**Bring one incident.** Read the [partner invitation](docs/EXTERNAL_BLIND_TEST_TEMPLATE.md), [external scoring protocol](docs/EXTERNAL_SCORING_PROTOCOL.md) and [public ledger](docs/EXTERNAL_TRIALS_LEDGER.md). Use `syssim external-test lock` before disclosure and `syssim external-test score` afterward.

## Modeling controls

Redis `offline_latency` (alias `client_timeout`) defaults to immediate fallback. Compose and Kubernetes export whole milliseconds rounded up. New predictions default to `--scoring-profile v14.1`.

Postgres accepts `pool_discipline: fifo` (default), `random` (Go database/sql) or `lifo` (newest first). Services accept `workers_per_replica: 8 max_in_flight: 40`. The latter admits up to 40 requests per live replica across app work and downstream calls. Excess requests fail immediately and increment `admission_rejects`. Zero or omission retains the legacy worker lifetime. The cap must be at least the worker count when enabled. The TUI shows the selected policy, enabled cap and doomed DB percentage.

## External pilot

Read the [single-incident protocol](docs/EXTERNAL_SCORING_PROTOCOL.md) and [public ledger](docs/EXTERNAL_TRIALS_LEDGER.md). Agree the incident window, failure definition, consent and alias first. Model the event in one self-contained scenario. Use cache_outage, pool_saturation or retry_storm. For retry_storm, include healthy and recovery traffic around the spike or timed fault. The scorer compares all post-trigger starts with the pre-trigger baseline, requiring p99 within 2x and errors below 1%.

```sh
sim=./dist/syssim-v1.5.1/syssim
"$sim" external-test lock cluster.infra --profile app.prof incident.op --alias pilot01 --event-type cache_outage --consent-recorded --out pilot01
```

Publish pilot01/WITNESS_POST.md and check its timestamp and digest before receiving observations. Supply a JSON object with total_requests, error_bps and ok_count. Include recovered for retry_storm. Include p99_us and ok_p99_us where available. Censored p99 requires success-only p99 with at least 100 successes on each side. Copy the printed row to the ledger. Retain the append-only external_attempt_log.jsonl with all completed scoring attempts. The JSON and Markdown summaries describe the latest score.

```sh
"$sim" external-test score --lock pilot01/external_lock.json --observed observed.json --witness-url "${WITNESS_URL:?Supply public permalink}" --out pilot01
```


Use the [one-page partner brief](docs/EXTERNAL_BLIND_TEST_TEMPLATE.md) to collect a topology while keeping event results private. Follow [the Docker publication procedure](docs/ACCURACY_REPORT.md) before any public score. Publish the entire append-only `attempt_log.jsonl`, including unsuccessful attempts. Only the locked CLI verdict counts. The stress and retry checks are separate diagnostics.

**Provenance.** `6e268d6` and `d220a78` are internal pre-squash build commits that preceded the single initial public commit in [the GitHub repository](https://github.com/salione898909/syssim). They are local references, not public timestamps. The published [v14 specification](https://github.com/salione898909/syssim/blob/main/docs/SCORING_SPEC_V14.md) matches the archived file verbatim. Its SHA-256 is `2391e7f86721fc3a0725e4c49d347193353eb57f14659909694ce6ed34f25962`.

**Test B.** Omitting `offline_latency` also passed the v14 error gate. The prediction was 16.04% against 19.195% observed, a −3.155 pp miss. Including `offline_latency: 10ms` moved the signed miss from −3.16 pp under to +1.78 pp over. Both passed. The overall p99 prediction is in the deadline bucket, one request from CENSORED. Use successful-request `ok_p99_us` (+0.192% at the median) as the primary reliable tail metric for this fixture.

**Native Windows evidence.** The maintainer verified the v1.4.0-rc.1 executable in Windows 10 [Version 10.0.19045.6466] using `cmd.exe`. Running `dist\syssim-v1.4.0-rc.1\syssim.exe --version` returned `syssim-cli 1.4.0-rc.1`. The visual check used `syssim.exe tui examples\api\cluster.infra --profile examples\api\api.prof examples\api\load.op`. It covered [1] Overview with sparklines and [CHAOS !] replay and [7] Arch Map with L0–L4 and HOP INSPECTOR. That build displayed a cosmetic `SYSSIM v1.3` title. The v1.5.1 header uses the package version. The new Windows executable was cross-compiled and inspected on Linux. The native check applies to the earlier release.

## Historical v1.3 workflow

Read the [accuracy report](docs/ACCURACY_REPORT.md) first. The [original audit](audit/rescore.md) supersedes the historical v1.2 pass. Its cache outage missed by 41.985 percentage points. The new [retrospective](verification/retrospective_v13.md) and [three-connection holdout](verification/blind_test_v13_unseen.md) are separate experiments. A local digest checks integrity. The report explains how to timestamp a Docker prediction publicly before scoring it.

On a Postgres node, `pool_acquire_timeout: 34ms` caps time waiting for a free connection. The earlier request deadline still wins. Omit the field or use `0ms` to retain the legacy deadline. Set this from your application configuration before calibration. Inspect `db_busy_us`, `db_zombie_slot_us` and `db_zombie_pct` to quantify slot time lost to failed requests.

For previously measured configurations use `--run-kind retrospective` in both phases. The historical `v13-audit` profile checks median and worst error differences against 10 percentage points. For a new lock, use the v14.1 rules above. Read overall and successful p99 together. A deadline-pinned percentile is CENSORED and fewer than 50 successes on either side yield INSUFFICIENT_OK. Run `python3 verify_v15.py` in a provisioned source checkout. Existing v1.3 experiment files are verified by digest without replacing the holdout. The verifier returns nonzero on a missed gate.

## Does a retry change prevent recovery?

The included PR example changes `max_retries` from 0 to 4. The fix keeps four attempts after the original request and adds `retry_budget: 10%`. The rolling one-second limit permits one retry per ten primary requests. The default 100% disables the limit. A suppressed attempt ends the retry loop and increments `retries_suppressed_by_budget`.

Open PowerShell at the extracted source root and run the paired checks.

    $sim = (Resolve-Path .\dist\syssim-v1.5.1\syssim.exe).Path
    cd benchmarks\blind_test_stack
    & $sim diff base.infra candidate.infra --profile app.prof load.op --metastable --md unsafe.md --json unsafe.json
    & $sim diff base.infra fixed.infra --profile app.prof load.op --metastable --md fixed.md --json fixed.json
    & $sim hunt fixed.infra --profile app.prof load.op --metastable

On Linux use the binary in dist/syssim-v1.5.1. Set `check_metastable: 'true'` in the composite action to run the extra check alongside ordinary policy and diff checks. The CLI flag selects the recovery experiment. In Tab 2 click Metastable or press m. Tab 5 exposes the service budget in Quick-Tune.

The default schedule drives 450 RPS for 5 seconds, 1,125 RPS for 5 seconds and 450 RPS for 20 seconds. Change it with `--spike-multiplier`, `--trigger-duration` and `--recovery-window`. The final ten seconds must satisfy both upper-bound service objectives, p99 at most three times baseline, and fewer retries than primaries. Exit 1 blocks a failed candidate. Exit 2 indicates invalid input, a failed baseline or an execution error. The headline “never recovers” is scoped to the observation window.

Read the [unsafe PR](verification/metastable_pr.md), [unsafe HTTP replay](verification/live_metastable.md), [fixed PR](verification/metastable_pr_fixed.md) and [fixed HTTP replay](verification/live_metastable_fixed.md). JSON alongside each report contains per-second cohorts grouped by scheduled start. The isolated FIFO model uses the first workload and first service, host CPU lanes, bounded admission, profile CPU time and client deadline. It keeps admitted work running after the deadline. It omits downstream fan-out, service dispersion and scaling. Use a single constant workload for this experiment. HTTP replay preconnects 128 TCP sockets before the clock starts, sends no warmup requests, uses 128 client threads, includes scheduling delay in latency, treats late responses as failed and waits at least one deadline for rejections. It measures a finite-window verdict. OS scheduling and worker contention can affect delivery and percentile estimates.

From the source root on Linux start the independent Rust fixture in one terminal.

    SYSSIM_STORM=1 cargo run --release --locked -p syssim-live --bin ref_server

From benchmarks/blind_test_stack in another terminal, set URL to the printed address and run both commands with SysSim on PATH. Start a fresh fixture for each independent trial and update URL.

    syssim live candidate.infra --profile app.prof load.op --target-url "$URL/api/order" --reproduce-metastable --json unsafe-live.json --md unsafe-live.md
    syssim live fixed.infra --profile app.prof load.op --target-url "$URL/api/order" --reproduce-metastable --json fixed-live.json --md fixed-live.md

## Historical v1.2 validation (superseded)

See the [scorecard](verification/blind_test_v12.md), [raw trials](verification/blind_test_v12.json), [precommit](verification/blind_prediction_v12.lock.json), [calibrated profile](verification/blind_calibrated_v12.prof), [diagnosis](verification/drift_diagnosis.md) and [verification log](verification/v12.log). The synthetic counterexample is labeled [separately](verification/drift_synthetic.md). Timing data applies only to the measured local process. A p99 pass can coexist with a material error-rate miss because deadlines bound latency. Inspect the measured errors and the Known Misses section before relying on the result.

For the hard fixture, replace SYSSIM_STORM=1 with SYSSIM_HARD=1 above. Keep that server running for both steps. From benchmarks/blind_test_stack use its new URL.

    syssim blind-test --scoring-profile v13-audit hard.infra --run-kind retrospective --profile stack.prof blind.op --target-url "$URL/api/order" --low-rps 80,120,160 --high-rps 480 --max-rps 900 --step-rps 25 --lock-only --lock-out prediction.lock.json --calibrated-prof calibrated.prof
    sha256sum prediction.lock.json
    syssim blind-test --scoring-profile v13-audit hard.infra --run-kind retrospective --profile calibrated.prof blind.op --target-url "$URL/api/order" --score-from-lock prediction.lock.json --step-rps 25 --repeats 10 --fault-trigger-url "$URL/admin/kill-cache" --fault-restore-url "$URL/admin/restore-cache" --json trials.json --md trials.md
    syssim explain-drift --blind-report trials.json --infra hard.infra --profile calibrated.prof --md diagnosis.md --json diagnosis.json

Publish the exact file digest independently before scoring if an external witness is required. A local sidecar alone cannot establish publication time. The inner prediction digest covers the compact JSON object before adding prediction_sha256. The UTC timestamp lives only in the lock. Scoring checks the file, request, model and calibrated profile before and after each trial. Use the same form body when replaying form POSTs. A lock-only run with Redis includes an outage prediction and requires both admin URLs when scored.

Each trial uses fresh client connections and a fresh request schedule on the same server, with cache restoration between trials and a single shared calibration. Trials are repeated measurements, not independent host samples. The hard fixture admits 40 calls, uses eight application workers and one DB connection with a 34 ms acquisition timeout. The reference server simulates processing and DB work using timed delays and real synchronization. A failed DB acquisition returns HTTP 503.

The [DeathStarBench guide](benchmarks/third_party/deathstar_social/README.md) describes how to run the public model. Docker uses a one-connection Postgres pool and a real Redis outage. The harness runs both retry configurations against /api/storm with retries owned by SysSim. For a separate upstream-only experiment, configure MAX_RETRIES and RETRY_BUDGET_PCT on the API and disable client retries to avoid double amplification.

## Single-run regression and measurement conventions

The included scorecard covers one run against a local, synthetic multi-tier server. It tests how well a model calibrated at low request rates predicts a held-out load, saturation and a cache outage. It does not establish a universal accuracy bound. Wall-clock measurements depend on the host, scheduling and competing work. The simulator remains seeded and deterministic.

### Read the evidence

The full source archive contains the [scorecard](verification/blind_test_report.md), [raw observations](verification/blind_test_report.json), [prediction lock](verification/blind_prediction.lock.json), [digest](verification/blind_prediction.lock.json.sha256), [fitted profile](verification/blind_calibrated.prof) and [verification log](verification/v13.log). Recompute SHA-256 on the exact lock bytes, including whitespace. The digest is a local integrity check. For independent publication, retain the Phase 2 digest separately before the measurements begin.

### Run the Docker experiment on Windows

Extract the archive and open PowerShell in the inner syssim directory. Start Docker Desktop with Linux containers, then run this command with Python 3.

    python .\benchmarks\blind_test_stack\run_docker_blind_test.py

The script uses a fresh Compose project and a random local port. Initial setup downloads Go dependencies and container images. The script starts a Go API, Redis and PostgreSQL, stops Redis for the fault measurement, starts it again, checks readiness and removes the temporary project and its volumes. The default local run writes to docker-retrospective-v15 and records local_unlocked_timestamp. Use a new output directory for each experiment. For a host-timestamped run follow the two-phase commands in the accuracy report, including the public witness URL. It uses a development-only workload with a programmed application delay, a real Redis lookup and a real SQL query that includes pg_sleep. The included Rust fixture score does not predict this Docker experiment's outcome.

### Run your own local test

Use an isolated HTTP/1.1 target with a repeatable GET route. Only loopback addresses with explicit ports are accepted. Supply one scenario with one workload and no scripted chaos. Use one synchronous application service. Copy the supplied stack files and adjust the topology and timings to describe your system before measuring. In PowerShell, from the extracted syssim directory, run the following after starting your target.

    $sim = (Resolve-Path .\dist\syssim-v1.5.1\syssim.exe).Path
    cd benchmarks\blind_test_stack
    & $sim blind-test stack.infra --profile stack.prof blind.op --target-url http://127.0.0.1:8080/api/order --low-rps 80,120,160 --high-rps 480 --max-rps 900

Add both --fault-trigger-url and --fault-restore-url only for a fixture implementing the two POST actions. The reference fixture supports /admin/kill-cache and /admin/restore-cache. The first Redis node is the modeled fault target. Restoration is attempted on ordinary error returns and handled interrupts. A forced process kill can prevent cleanup. Keep all input and output paths distinct. Use a fresh directory per experiment because output files are replaced.

For the standalone reference fixture, run cargo run --release --locked -p syssim-live --bin ref_server from the source root. It prints its assigned loopback address. Use that address for all three URLs. The full Python verifier starts its own fixture. It requires gofmt on PATH in addition to the tools listed below.

### Measurement rules

1. Three to eight ascending rates are measured for three seconds each. The supplied experiment uses 80, 120 and 160 RPS with paced cohorts of one, two and three. The server handles 1,080 calibration requests plus any separately logged pre-lock probes. Choose these rates from an independent conservative capacity estimate. The verifier checks the 35% limit retrospectively because capacity is unknown before the sweep.
2. The fit uses the median of the low-load medians after subtracting known synchronous overhead. Dispersion uses the median of ln(p99/p50) divided by 2.3263, clipped to 0 through 1.5. The error floor is a request-weighted mean in basis points. The USL regression uses cohort concurrency divided by observed median latency as a throughput proxy. The profile records raw coefficients and R-squared. If median spread is below 5% or R-squared below 0.9, curvature is treated as unidentified and the active coefficients are zero. R-squared measures this fit only.
3. The generated profile is recompiled. The command commits its predictions, low-load samples, model and profile fingerprints, thresholds and sweep grid before the high-load requests. The verifier checks the digest logged by the independent server on the first holdout request.
4. High-load and outage windows each run for three seconds. The v14.1 sweep uses one second per 25 RPS step from the multiple at or below the holdout to the largest multiple within the ceiling. The hard test resolves ±25 RPS. A passing step requires no more than 1% errors, p99 at most 50 ms and delivery at least 95% of offered load. Capacity is the last passing point before the first failure. An unbracketed result fails validation. These benchmark criteria are fixed independently of the input scenario's own assertions.
5. The v14.1 profile gates both error rates and p99. The signed error-rate difference uses percentage points. At 1% observed or above, a prediction of half the observed rate or less fails. Every trial and the median get their own error limits under [the scoring protocol](docs/SCORING_SPEC_V14_1.md). Successful and overall p99 use 25% median and 35% worst-case relative tolerances. Capacity must be within one 25 RPS step on every trial. Exit 0 indicates a valid passing scorecard, 1 a failed, invalid or inconclusive result, and 2 an execution or integrity error.

### Confidence and compatibility

[ESTIMATE] means the profile has no measurement declaration. [TELEMETRY] identifies an ingested profile. [CALIBRATED] identifies a declared empirical profile. A label records origin, not a validation result. Hand-edited provenance is a user assertion. Inspect the scorecard before relying on a calibrated model. Recompile older binary IR from text when upgrading.

A profile may declare provenance immediately inside its opening brace. An endpoint may set service_sigma in the range 0 to 1.5 and base_err_bps in the range 0 to 10000. Zero values preserve the old seeded path without additional random draws. Nonzero sigma treats CPU cost as the median of a log-normal service distribution. The empirical error floor is sampled on entry.

## Explore a full stack

Open PowerShell in the extracted syssim directory and try this first.

    $sim = (Resolve-Path .\dist\syssim-v1.5.1\syssim.exe).Path
    & $sim init checkout --template fullstack-go-kafka
    cd checkout
    & $sim tui cluster.infra --profile api.prof load.op --tab map

Tab 7 shows the five logical tiers. Press v to switch to machines or protocols. Select nodes with arrows or clicks. The inspector displays the configured synchronous path and cumulative model latency. These figures exclude contention, retries and dynamic cache outcomes. Host CPU estimates reflect scheduled service demand. Lag is the peak number of outstanding broker acknowledgements in the second. Use assert events.max_lag < 5000 for a scenario limit. Try polyglot-microservices or edge-ai-realtime for more templates. The offline Studio includes these presets under Topology with Route, Five layers and Machines views.

## Catalog and engine settings

    syssim catalog list --category service
    syssim catalog search vector
    syssim catalog inspect go_fiber
    syssim run cluster.infra --profile api.prof load.op --catalog custom.json

Copy an entry from crates/syssim-catalog/engines.json into a JSON array, give it a unique id and change the defaults. Pass the file on every invocation that references the new engine. The embedded profiles use family-level engineering estimates. Calibrate your model before capacity decisions. Custom engine declarations inherit the physics of the chosen node kind. The compiler retains engine metadata and translates frontend, realtime and AI nodes into service scheduling, databases into pooled storage, caches into cache operations, and brokers into partitioned queues. SSR, bundle cache misses and visit counts affect CPU estimates. AI output tokens are estimated at four bytes per token. Mesh overhead approximates a single sidecar hop.

These abstractions do not emulate individual storage engines, GPU kernels, complete consumer groups or every routing policy. Local image names beginning with local/ require an application build. Review image, networking, storage, provider settings and credentials before deployment. Terraform formatting and references are tested offline. No cloud plan or apply is performed.

## Live local HTTP comparison

Use an isolated development service. The client connects directly to loopback HTTP/1.1 on an explicit port. It runs one scenario with a single constant, ramp or spike workload. A supplied --rps switches both models to constant load. The client allows up to 32 workers, 1000 requests per second and 60 seconds. It reuses connections with Content-Length responses. It also consumes chunked responses. Other framing closes the connection. The command reports response latency, including connection setup where needed. It does not follow redirects or connect to TLS endpoints.

From the generated checkout directory, run the following against an already running development endpoint. Use --compose docker-compose.yml to start and remove a temporary local Compose project. Initial setup needs Docker and network access for images and language packages. The demonstration uses a Vite proxy, Fiber, stock Redis, one local PostgreSQL instance and a single Kafka broker with a Go consumer. Production replicas and cloud edge services only appear in the model. The example keeps the database inside its isolated demo network. Do not expose it to other networks.

    & $sim live cluster.infra --profile api.prof load.op --target-url http://127.0.0.1:5173/api/order --duration 5s --rps 20 --concurrency 4 --auto-calibrate-out calibrated.prof --json live.json --md live.md
    & $sim run cluster.infra --profile calibrated.prof load.op

Optional GET calibration issues 72 additional requests at three concurrency levels and fits a Universal Scalability Law curve. The fit is attached to the first backend service and preserves endpoint settings. Use a repeatable, read-only endpoint. Validate the resulting profile against independent traffic before extrapolating. POST supports --body-file and repeated --header options. The bundled verification/live_report.md measures a local test fixture with injected errors. It is independent of the Docker example.
## Cloud scenarios and terminal editor

Run these from the release directory. On Windows, replace syssim with .\syssim.exe.

    syssim init shop --template ecommerce
    syssim tui shop/cluster.infra --profile shop/api.prof shop/load.op
    syssim test examples/real_world --json scenarios.json
    syssim import --from-tfstate examples/real_world/sample.tfstate --out imported.infra
    syssim run imported.infra

Press 5 to open the editor. Click a line or press i to type. Use brackets to switch buffers, Ctrl+Space for snippets, Ctrl+F for formatting, Ctrl+Z/Y for history, Ctrl+S to save the active file and Esc to return to navigation. Edits recompile on idle. Save is blocked for expanded imports, changed files and in-memory presets. Start with init for writable examples. Snippets assume matching hosts, links and node names. Use t outside insert mode for themes, --no-fx to freeze packets, and Space or drag to inspect the replay ticker. Additional templates include ai-pipeline and fintech.

Terraform state supplies inventory. The importer infers a demonstration chain, which needs review against your application routes. With no operation file, run previews the first route at 100 rps for one second. The test command pairs each operation with sibling files by stem, then cluster.infra and api.prof. Supply --policy to enforce limits.

CDN hits stop the route. Shielding adds a second lookup with the same hit probability. Object storage uses the write latency when db_writes is positive. External calls use a 2% tail sample and a fixed second rate window. Throttles contribute to shed and errors. Prices are estimates. Canary replaces the preceding primary hop while retaining the common continuation. Shadow visits a separate destination asynchronously. Terraform includes example origin names, and local manifests use stand-ins for managed dependencies. Review all infrastructure before deployment.

## Run the bundled release

Extract the ZIP and open the inner `syssim` directory. The release bundle contains Linux x64 and cross-compiled Windows x64 binaries. Keep the examples folder beside the binary. On Windows, open PowerShell there and run

```powershell
.\dist\syssim-v1.5.1\syssim.exe tui
```

On Linux run `./dist/syssim-v1.5.1/syssim tui`. Press **5** in the preset picker to load Global Shop. Press Space to play, or drag to second 26. Check the failover badge and the service counts. Press **2** and click **Capacity Curve** for a load sweep.

To install for your user, run `.\install.ps1` in PowerShell or `bash install.sh` on Linux. The installers verify the selected archive against SHA256SUMS.txt before extraction. Use an archive from a trusted source. The checksum list travels with the binaries and cannot authenticate the publisher. The Windows installer adds a user PATH entry. On Linux add `$HOME/.local/bin` to PATH if needed. Windows and macOS runtime behavior was not tested.

To build for another platform such as macOS, install Rust and Python 3, then run `python3 scripts/release_bundle.py` from the source directory. The script rebuilds the local executable and replaces the generated distribution folder. To include a separately compiled Windows executable in a Linux build, set SYSSIM_WINDOWS_EXE to its path. An ordinary cross-build uses `rustup target add x86_64-pc-windows-gnu` and `cargo build --release --locked --target x86_64-pc-windows-gnu -p syssim-cli` with the MinGW toolchain.

## Create your first project

You can use the included executable directly. From the extracted syssim directory in Windows PowerShell, run

```powershell
$sim = (Resolve-Path .\dist\syssim-v1.5.1\syssim.exe).Path
& $sim init team-demo --template modular
Set-Location team-demo
& $sim check cluster.infra --profile api.prof load.op --policy policy.json
& $sim tui cluster.infra --profile api.prof load.op --watch
```

On Linux, use the following commands from the same directory.

```sh
sim="$PWD/dist/syssim-v1.5.1/syssim"
"$sim" init team-demo --template modular
cd team-demo
"$sim" check cluster.infra --profile api.prof load.op --policy policy.json
"$sim" tui cluster.infra --profile api.prof load.op --watch
```

Available templates are api, flash-sale, multi-region and modular. Flash-sale starts with the policy-compliant settings. The original Flash sale preset remains available for exploring a policy failure. Each template includes an example workflow for a trusted self-hosted GitHub runner labeled syssim with the CLI on PATH. The scaffolder checks destination files before writing. Use --force only if you intend to replace the generated files.

## Daily terminal controls

| Control | Action |
|---|---|
| Ctrl+P or : | Type a few letters to filter actions. Press Enter or click a result. |
| o | Open a file. Use arrows, Enter and Backspace to browse. Select cluster.infra first, then a custom profile or operation if needed. |
| W | Toggle watching. Each entry file and imported dependency is polled every 500 ms. Reload times use UTC. |
| x on Overview | Choose a fault, target, start and duration. Use arrows to change fields and Enter to run. Click the left arrow to decrement or the rest of the row to increment. |
| S | Write syssim_report.md and syssim_report.json in the current directory, replacing earlier reports. The first save may wait for a blast scan. |
| Mouse wheel | Scroll the pane beneath the pointer. Drag the replay line to scrub or double-click a blast cell within 400 ms to replay it. |

Try changing the replica count in services.infra while the modular demo is running. Setting replicas below min_replicas should show E011. Save a valid value to recover. Reloading disk files replaces temporary edits. Quick Chaos affects the first scenario in memory. Choose kill for a node, kill_region for a declared region or delay and loss for a link. Delay adds 50 ms and loss applies 10%. Clear Custom Faults restores the pre-injection scenario. Reports combine whole-run KPIs with the faults active at the selected second and up to five high-impact blast results.

## Team files and formatting

Use `import "hosts.infra"` before a cluster or among its declarations. Infrastructure and profile modules may contain declarations or a matching wrapper. The root wrapper supplies the project name. Operations import complete scenarios. Keep the same file extension and use forward slashes. Imports expand in source order, so declare hosts before nodes and links before routes. Repeated imports can produce duplicate declarations.

Each input file's directory anchors its own tree. E013 includes the cycle chain. E014 identifies missing files, absolute or escaping paths, invalid types and imports deeper than 16 levels. The resolver also checks canonical paths, caps the expanded source at 16 MiB and limits the number of files. The Rust API exposes FileResolver, resolve and compile_documents. The original string compiler and browser Studio still use self-contained texts. Paste a flattened source there.

Run `syssim fmt --check .` to print unified differences without writing. It exits 1 for differences, 0 for clean files and 2 for errors. `syssim fmt .` writes two-space indentation and normalized spacing while retaining comments. Formatting is a lexical operation. Run `syssim check` to validate semantics.

## VS Code and offline language server

The prebuilt client in editors/vscode invokes `syssim lsp` over standard input and output. Put syssim on PATH or set the user setting syssim.executable to an absolute executable path. With the code command available, open a trusted project using

```sh
code --extensionDevelopmentPath="/absolute/path/to/syssim/editors/vscode" "/absolute/path/to/team-demo"
```

Open cluster.infra first. The server recognizes api.prof and load.op alongside it. Open companion files with other names to supply their unsaved contents. It uses full-document synchronization, UTF-16 positions and static cost estimates excluding traffic. Use F12 for declarations, hover for details, Ctrl+Space for completions and Format Document for the shared formatter. The client is bundled for offline use. Developers rebuilding the client can run npm ci and npm run build in editors/vscode. See the client README for details.

## Global Shop and capacity

```sh
sim=./dist/syssim-v1.5.1/syssim
d=examples/multi_region
"$sim" run "$d/global_shop.infra" --profile "$d/global_shop.prof" "$d/region_failover.op" --json shop.json
"$sim" capacity "$d/global_shop.infra" --profile "$d/global_shop.prof" "$d/capacity.op" --min-rps 1000 --max-rps 4000 --steps 8 --json capacity.json --md capacity.md
"$sim" build examples/policy/production.infra --target compose --out exported
"$sim" drift examples/policy/production.infra --against-compose exported/docker-compose.yml --json drift.json --md drift.md
```

Hosts inherit the cluster region. A zone is descriptive metadata. To simulate a host failure replace `kill_region "us-east-1"` with `kill_host host_east`. Put a failover call immediately after the primary call from the same source. The simulator selects the alternate link when the primary is down or the gateway breaker opens. Existing requests can fail during the transition. This model does not copy application data between regions.

Global Shop sends 1,000 RPS initially and 2,000 RPS during the outage from seconds 20 to 40. It redirects 40,000 requests to Europe. Four requests fail at the boundary, which rounds down to zero whole basis points across 80,000 requests. Check the exact errors field. The first two seconds above target trigger a scale-up, followed by one second of startup. The third replica starts at second 23. After traffic returns to the primary, requests in transit finish and four low-load seconds bring the standby back to two replicas at second 45.

HPA uses peak worker occupancy each second. Above target it requests proportional capacity. Below 60% of target it removes one replica after the configured delay. The initial count must fall within the scaling bounds. E012 reports invalid bounds, floors and targets. The time series gives service replica counts by node ID, with zeros for other types. Counts reflect scripted outages at the start of each second. Prices use time-weighted provisioned replicas. Kubernetes and AWS use CPU utilization as a proxy. Cloud Run receives the minimum and maximum. These generated resources require deployment-specific networking and routing.

Capacity uses the first scenario and scales every workload relative to the first base rate, preserving windows and peaks. Supply SLA assertions such as `assert pool_timeouts == 0`. The sweep refines the highest passing sample to an adjacent failure within the requested range. Exactness assumes a monotonic transition. Autoscaling and stochastic workloads can create additional passing intervals. If all samples pass the result is capped at the upper bound. If none pass the maximum is null. The bottleneck uses the gateway for shed traffic and otherwise the largest accumulated modeled delay. Peak replicas is the largest service count, while the dashboard shows a total. The two-second capacity example isolates gateway saturation at 2,400 RPS. The regional scenario also asserts that scaling occurred, so low traffic can fail by design.

Drift reads exported snapshots. Add `--against-k8s kubernetes.yaml` or `--envoy envoy.yaml` as needed. Use the matching Envoy bootstrap for each deployment. The command compares normalized names and kinds, service replica and memory settings, Redis maximum memory, PostgreSQL counts and pool size, and gateway breaker settings. It returns 0 for a match, 1 for differences and 2 for errors. Heuristic image recognition, missing configuration and generated database names can affect matching. It does not contact clusters.

## Limits and verification

Input files are capped at 16 MiB. The depth limit is 64. YAML support excludes aliases and anchors. The compiler limits nodes to 1,024, links to 4,096 and chaos events to 100,000 including expansion at runtime. Ingestion limits spans to 100,000 total and 1,024 per trace. The kernel caps active faults at 4,096, aggregate lanes at one million, estimated arrivals at 100 million per run and in-flight requests at 1,048,576. Telemetry grows with simulated seconds and topology size. The simulator streams requests through reusable slots and bounded histograms. The 10-million-request benchmark in benchmarks/stream uses one gateway and one service at 100,000 RPS for 100 seconds. The one-million-request benchmark exercises Flash sale. Performance depends on hardware and workload.

The fixed negative cases verify rejection of selected invalid inputs. They cannot prove panic freedom for every possible input. Verification uses offline test resources and simulated infrastructure. See [capacity](verification/capacity.md), [drift](verification/drift.md), [terminal snapshot](verification/tui_v08_overview.txt) and the [release log](verification/v12.log) in the full source archive.

## Start the terminal UI
 
The terminal starts with ASCII and HA enabled. Click tabs, controls or presets, drag the replay bar, or double-click a heatmap cell to replay. Use the mouse wheel to scroll. The terminal renders printable ASCII on every platform. Resize if the dashboard is crowded. A 120x36 terminal fits all telemetry meters and the example assertions.

Extract the archive and open a terminal in the syssim directory. Install Rust with Cargo if needed. The release was tested with Rust 1.88.0 on x86-64 Linux. Fetch dependencies once while connected. With the Cargo cache populated you can build offline.

```sh
cargo fetch --locked
cargo build --release --locked --offline -p syssim-cli
./target/release/syssim tui
```

On Windows, use PowerShell in the extracted folder. With the Rust MSVC toolchain and C++ build tools installed, run the same Cargo commands followed by `.\target\release\syssim.exe tui`. For WSL use the Linux commands. Native Windows has not been tested.

The preset picker opens over Flash sale. Press Enter for the million-request example or 4 for the shorter fault lab. The production policy permits up to three retries. The original Flash sale uses four, so an SLA pass and a P004 policy failure can appear together. Choose preset 3 for the compliant case. Presets are embedded in the binary.

### A first drill

1. Press **p**, then **4**, then **2**. The grid shows single faults and their measured p99 and error rates. Press **c** and wait for the combined delay and loss result. Press **Enter** to replay it.
2. Press **5**, then **R** to restore the original buffers. Press **l** to select Orders and **-** to reduce replicas. Press **4** to compare the new cost and latency against the loaded infrastructure.
3. Press **3**, then **r**. Inspect the N-1 verification flag and the proposed changes. Press **a** to try a candidate in memory. Applying a candidate never writes to the original file.

| View | Keyboard controls |
|---|---|
| All | 1–6 switch tabs, ? opens help, p selects a preset, Esc dismisses a dialog, q or Ctrl+C quits. In the path field q types a character. |
| 1 Overview | Space toggles playback. h/l or arrows step one second, Shift+Left/Right step five, 0 resets. j/k scroll long lists. r reruns. |
| 2 Blast | Arrows or hjkl select a cell. Enter replays it. c tests up to 80 overlapping pairs, s switches between the synergy and the grid, r recomputes singles. b toggles the capacity table. |
| 3 Optimize | h toggles HA with a minimum of two replicas. m cycles the floor through 1, 2 and 3. r runs eight trials. j/k choose a recommendation. a applies and w saves after confirmation. |
| 4 Policy/Diff | j/k or Page Up/Down scroll the rules and deltas. The original infrastructure and working copy use the same active profile, operation and seed. |
| 5 Source/Tune | [ and ] switch files. j/k or Page Up/Down scroll. h/l select a node. Tab or Shift+Tab chooses a field. +/- adjust it and Enter increments or toggles. u undoes a change. R restores all three original buffers. |
| 6 Export/Ingest | [ and ] select Compose, Kubernetes, Envoy or Terraform. j/k or Page Up/Down scroll. e requests export. i opens telemetry input. |

**File handling.** Edits are held in memory. Switching presets discards them. Save an optimizer recommendation with w to `<infra>.optimized.infra` or export manifests under `./syssim-export/{docker,k8s,envoy,terraform}/`. Press y to approve writing the displayed files or n to cancel. Files are replaced individually. Quick-tune rejects invalid edits and displays the compiler diagnostic against the unchanged source. The simulator uses microseconds and bytes. Timeout increments are 1 ms, memory increments are 64 MiB, and the gateway rate changes by 100 rps.

**Telemetry.** Press i then Enter for the embedded OTLP and Prometheus sample, or type one JSON file path. To supply both, type `traces.json|metrics.json`. Press Enter to review the results, then Enter again to replace the active profile and operation. The sample needs a topology with an /order route.

**Reading the display.** The overview shows whole-run percentiles and a selected one-second bucket. Plots show the maximum per screen column, independently scaled. # marks fault windows. A star marks the modeled bottleneck. CHAOS indicates an overlapping fault, DEGRADED means at least 90% modeled load, and OOM marks a victim during that second. The overview, policy comparison and fault search use the first scenario. Optimization evaluates every scenario. The CLI run command reports all scenarios. The worker serializes compute jobs and ignores stale replies. A long search can delay a later computation while keyboard navigation remains available.

### Custom inputs and headless use

```sh
sim=./target/release/syssim
"$sim" tui examples/policy/production.infra --profile examples/flash_sale/order_api.prof examples/flash_sale/black_friday.op --policy examples/policy/production_policy.json --seed 42 --tick-ms 200 --tab policy
"$sim" tui --snapshot 120x36 --tab overview --ascii --no-color
NO_COLOR=1 "$sim" tui --snapshot 120x36 --tab blast > blast.txt
```

Choose `overview`, `blast`, `optimize`, `policy`, `source` or `export`. Supplying only an infrastructure file generates a 10-second preview on its first route at 100 rps. The default policy is embedded. The tick interval controls playback in milliseconds. `NO_COLOR` and `--no-color` disable color, and `--ascii` substitutes printable ASCII. Interactive terminals require a TTY for both input and output. Allocate one with `ssh -t` if needed. Below 60×18 a resize warning replaces the interface. Snapshots require no TTY, emit plain text with trailing spaces and support up to 65,535 cells. Blast and optimizer snapshots compute the requested results before printing.

[Overview](verification/tui_overview.txt) · [Blast](verification/tui_blast.txt) · [Optimize](verification/tui_optimize.txt) · [Policy](verification/tui_policy.txt) · [Source](verification/tui_source.txt) · [Export](verification/tui_export.txt) · [Release log](verification/v12.log)

## Browser Studio


Open [Studio](studio/index.html) directly in a current desktop browser. On Windows, extract the ZIP before opening the file. The prebuilt HTML embeds the WebAssembly engine, assets and examples. No server, account, external API or Rust installation is required to run Studio.

![Studio showing a cache outage at second 22](verification/studio.png)

## First simulation

1. Flash sale runs on startup. Replay starts two seconds into the injected cache outage. Move the slider from 19 to 22 to 25 seconds to inspect failure and recovery. Each KPI except monthly cost describes the selected second. The SLA badge describes the full scenario. Select it for individual assertions and JSON download.
2. Edit the topology, profile or operations in the left pane. Click an error message to jump to its source line. Run again with Ctrl+Enter or the Run button. The queue call is detached. The database receives writes and cache misses.
3. Open Cost & optimize, choose a trial count and inspect the proposed diffs. Apply replaces the in-memory infrastructure and reruns the scenario. Reset restores the selected example. Edited sources are local to this page and disappear on refresh.
4. Hunt faults tests single-fault counterexamples. Import reads Compose or multi-document Kubernetes YAML. Review inferred dependencies before applying. Compare accepts a candidate .infra and exports a Markdown PR report.
5. Export IaC offers Compose, Kubernetes, Envoy and Terraform. Save both Compose and Envoy in the same directory. Use a published application image and configure credentials, storage and networking before deployment.

Studio runs the same Rust compiler, simulator, pricing, search, comparison, import and emission code in a Web Worker. Native search uses Rayon. Browser trials execute sequentially inside the worker. A large search may take a while. Studio simulates or hunts the first scenario, while comparison and optimization evaluate every scenario. The CLI runs every scenario. The charts use independent vertical ranges per trace. Node utilization shows peak modeled use of the relevant worker, client, pool, queue or gateway rate limit. Memory charts sum host readings. Fault labels indicate overlap with the selected second.

## Native commands

From the workspace root in Bash or WSL with Rust 1.88 and Cargo installed, run the following.

```sh
cargo build --locked --release -p syssim-cli
sim=target/release/syssim
ex=examples/flash_sale
i="$ex/flash_sale.infra"
p="$ex/order_api.prof"
o="$ex/black_friday.op"
"$sim" check "$i" --profile "$p" "$o"
"$sim" run "$i" --profile "$p" "$o" --seed 42 --max-inflight 1048576 --json report.json --timeseries ts.json
"$sim" hunt "$i" --profile "$p" "$o" --budget 18 --out-counterexample fail.op
"$sim" optimize "$i" --profile "$p" "$o" --trials 16 --write-best optimized.infra
"$sim" diff "$i" optimized.infra --profile "$p" "$o" --md pr_report.md --json diff.json
"$sim" build "$i" --target docker --out deploy
"$sim" build "$i" --target k8s --out deploy
"$sim" import --from-compose deploy/docker-compose.yml --out imported.infra
"$sim" import --from-k8s deploy/kubernetes.yaml --out imported-k8s.infra
"$sim" fuzz "$i" --profile "$p" "$o" --trials 16
"$sim" calibrate --input examples/synthetic.csv --node orders --out fitted.prof
```

Use `"$sim" run "$i" --profile "$p" fail.op` to replay the expected SLA failure. Run exits 0 on pass, 1 on failed assertions and 2 for input or execution errors. Diff returns 1 for a failing candidate or for an increase in p99, error rate, OOM count or monthly cost. Other latency percentiles and peak host RAM are informational unless gated by SLA. A zero comparison denominator is shown as n/a.

## Production workflows

Select **Fault lab** for a fast two-second simulation. Choose **Blast radius** and select the Orders delay cell to load and run its scenario. **Cost & optimize** compares the cheapest ordinary and N-1 passing recommendations when the HA checkbox is selected. Studio keeps edits in memory. Export or copy them before resetting.

For a local telemetry demo use **Flash sale → Ingest telemetry → Load sample telemetry → Replace .prof and .op & run**. The bundled JSON is synthetic. You can also paste data or select local exports. Studio sends no telemetry to a server.

![Single-fault results for the Fault lab preset](verification/studio_v04.png)

After the native setup above, try these commands.

```sh
policy=examples/policy/production_policy.json
prod=examples/policy/production.infra
lab=examples/policy/compound.op
"$sim" check "$prod" --profile "$p" "$o" --policy "$policy"
"$sim" diff "$prod" "$prod" --profile "$p" "$o" --policy "$policy" --md pr.md --json pr.json
"$sim" optimize "$i" --profile "$p" "$o" --trials 3 --min-replicas 2 --ha-n-minus-1 --write-best safe.infra --json safe.json
"$sim" ingest --infra "$i" --from-otel examples/telemetry/otel_flash_sale.json --from-prom examples/telemetry/prom_flash_sale.json --out-prof observed.prof --out-op observed.op
"$sim" run "$i" --profile observed.prof observed.op
"$sim" build "$prod" --target terraform --out terraform
"$sim" import --from-compose deploy/docker-compose.yml --envoy deploy/envoy.yaml --out restored.infra
"$sim" hunt "$i" --profile "$p" "$lab" --matrix matrix.json --compound --budget 80 --out-counterexample pair.op
"$sim" run "$i" --profile "$p" pair.op
```

The last command intentionally exits 1. A 50 ms ingress delay and 5% query loss pass separately. Together they exceed the 100 ms p99 limit. Matrix tests replace scripted chaos in the first scenario. Link tests use the first inbound link. Compound search ranks up to 16 passing cases by OOM hosts, error rate and p99. It tries pairs on different nodes during the same 20–60% window. Minimality refers to removing either fault at fixed severity. The budget counts pairs separately from single trials. A successful hunt means a counterexample was found.

### HA and policy

Set `min_replicas: 2` next to `replicas` in a service. E011 points to an insufficient replica count. The optimizer applies the highest local, CLI and N-1 floor. N-1 tests remove one more instance of each service in turn for the entire scenario, preserving scripted faults. The recommendations report baseline costs and latencies. The verification flag requires every scenario and stress pass to succeed. Add `assert spof_count == 0` to count under-replicated services and Postgres groups. This test cannot establish failover across independent hosts.

[Production policy](examples/policy/production_policy.json) permits three retries. The original flash sale uses four, so the dedicated [compliant fixture](examples/policy/production.infra) sets three and declares a floor of two.

| ID | Condition |
|---|---|
| P001 | Monthly estimate above the USD cap |
| P002 | Service replica count below the minimum |
| P003 | Required gateway breaker disabled |
| P004 | Retry count above the limit |
| P005 | Retries enabled without required exponential backoff |
| P006 | OOM in a simulated scenario |
| P007 | p99 increase over the allowed percentage |
| P008 | Cost increase over the allowed percentage |

Check without an operation file covers static rules and cost excluding traffic. Provide a scenario for runtime checks. Diff compares both inputs under the same operation and profile. It applies the percentage allowances to cost and p99. A zero baseline permits no increase. Exit 0 means pass, 1 means SLA failure or regression, and 2 means policy, compilation or execution error. Policy errors take priority. Unknown policy fields are rejected.

The [PR workflow](.github/workflows/syssim-ci.yml) gates one example topology. Adjust its file paths to your project. The base branch must contain the action and policy before the workflow runs. The action compiles with Cargo unless SYSSIM_BIN points to an existing executable. Optional fault hunting is advisory. PR comments default to off and require gh plus permission to comment. The offline tests exercise the shell entrypoint and step summaries with no GitHub API calls.

### Telemetry and infrastructure boundaries

OTLP ingestion matches root HTTP routes to the supplied infrastructure and subtracts the union of direct child durations. Self-time is a CPU proxy. Median operation counts and payloads describe a typical request. Observed calls are recorded as profile comments and structured edges. Routing remains authoritative in the infrastructure. Prometheus input expects rate samples, including request rates per second, error ratios, and p99 seconds or explicitly named millisecond or microsecond values. Use one route per query. Aggregate series drive one workload on the first matched route. A 30% endpoint change with at least 80% directionally consistent intervals gives a ramp. Otherwise a peak at least 1.5 times the median gives a spike. SLA headroom is 25%, plus 10 basis points for errors. Matched concurrency and throughput samples drive USL fitting. With traces alone, the scenario defaults to 1 rps for 10 seconds.

The CLI reads explicit Envoy files, mounted files under the manifest directory, adjacent envoy.yaml or envoy.yml, or embedded Kubernetes ConfigMaps. It models the first route and associated cluster. Envoy max_requests supplies the imported rate approximation. Review multi-gateway routing manually.

Terraform export supports multiple regions for one cloud provider per module. AWS resources use provider aliases and regional network inputs. Studio combines the four files into one .tf download. AWS services use a private discovery namespace, while Cloud Run uses minimum and maximum scaling bounds. Memory and CPU round to supported tiers. Timeouts round up to whole seconds. Managed SQL uses one writer and the remaining instances as readers. The static estimate excludes traffic. Provide network IDs, project settings, images and sensitive variables as applicable. Review ingress listeners, permissions, network access, secrets and state protection before deployment. Offline HCL parsing and formatting do not exercise provider schemas, plans or cloud resources.

## Results and limits

[Verification log](verification/v12.log) · [Historical v0.4 log](verification/v04.log) · [Native report](verification/a.json) · [Replay buckets](verification/ts.json) · [Failure](verification/fail.op) · [Candidate](verification/optimized.infra) · [PR report](verification/pr_report.md)

The verification log records Linux wall time and peak RSS for both one-million-request runs. The HA example reduces Orders from four replicas to two while keeping p99 at 712 µs and the error rate at 528 basis points. The modeled monthly cost falls from $8,856.86 to $8,805.57. The live Docker/k6 benchmark remains unverified.

### Pricing and budget checks

Set cloud and region before host declarations or on individual hosts. The cloud defaults to aws. A host can override the cluster defaults. Use `assert monthly_cost < 10000` or `assert flash-sale.monthly_cost < 10000.00`. Monetary assertions are stored and compared in cents.

The [reference catalog](crates/syssim-cost/src/pricing.rs) is a fixed illustrative on-demand model. It uses planning assumptions rather than current vendor quotes. Replace rates with contract-specific values before forecasting. Each month is 730 hours, memory uses GiB, and line items are rounded to cents.

| USD rate | AWS | GCP | Azure |
|---|---:|---:|---:|
| vCPU·hour | 0.034 | 0.031 | 0.037 |
| GiB RAM·hour | 0.0045 | 0.0042 | 0.0048 |
| GiB Redis·hour | 0.048 | 0.045 | 0.052 |
| Postgres primary·hour | 0.20 | 0.19 | 0.21 |
| Postgres replica·hour | 0.16 | 0.15 | 0.17 |
| Provisioned IOPS per instance·month | 0.005 | 0.004 | 0.006 |
| Egress GiB | 0.09 | 0.12 | 0.087 |

The Singapore region names in the catalog use a factor of 1.15, the listed western European regions use 1.08 and others use 1.0. Host totals include base CPU and RAM, egress and all node fees. Each app replica reserves one additional core plus base memory. Gateway and queue each reserve one core. This additive capacity model can overstate cost if nodes share already-paid hosts. Successful output payload bytes are extrapolated at the scenario's average rate. A run with no successes returns null for unit cost. There are no discounts, taxes or egress tiers.

### Search and import semantics

Hunt clears scripted chaos and requires a passing baseline. It searches service replica loss, per-link delays in 1 ms steps up to 500 ms, integer load multipliers through 4× and database instance loss. Each search uses a fixed trial range with seed equal to base seed plus trial ID. The budget can stop before all axes are tested. Verified boundaries rerun the adjacent lower value with the failing seed. Binary search assumes a monotonic transition. An adjacent pass is local evidence, not proof of global minimality under stochastic or nonmonotonic behavior. The counterexample contains the first preferred failure and its exact seed.

Optimization considers the original and bounded single and paired changes. Native trials are capped at 512 and browser trials at 32. Every scenario must pass. The worst scenario values for monthly cost, p99 and error rate define dominance. Balanced minimizes normalized distance to the three-objective ideal. Highest safety uses the two performance dimensions within the asserted budget. A candidate may serve several roles. Search is bounded and does not guarantee a global optimum.

The importer reads Compose services and the first container of Kubernetes Deployments, StatefulSets, DaemonSets and Pods. It groups Postgres roles, uses image and environment heuristics, and creates a synthetic host with headroom. In the absence of references it infers gateway-to-app and app-to-store edges. It rejects explicit dependency cycles, omits inferred cycle-closing edges and creates a starter route from a selected entry point. It checks the output before writing. Sidecars, storage, credentials, actual routing, multiple namespaces and policy definitions require manual review.

## Rebuild and verify

```sh
rustup target add wasm32-unknown-unknown x86_64-pc-windows-gnu
rustup component add clippy rustfmt
cargo install wasm-bindgen-cli --version 0.2.105 --locked
sh studio/build.sh
python3 -m pip install playwright pyyaml tree-sitter tree-sitter-powershell
python3 -m playwright install chromium
cargo fetch --locked
python3 verify_v15.py
python3 verification/live_shapes.py
```

Use Linux x64 with MinGW for the Windows build or set SYSSIM_WINDOWS_EXE to a prebuilt Windows x64 executable from the same source. Provision the toolchain and Cargo cache once before disconnecting. The verifier forces Cargo offline and requires Terraform on PATH for the regional formatting gate. It writes the release ZIP one directory above the workspace. It also uses Node.js for the JS binding test, Python 3 and standard Linux tools. Set CHROMIUM_PATH for a system browser. Check the final line of the log for the 48-gate result. The historical v0.2 scripts and log are retained for the live calibration workflow. Provision Go and the cached modules in benchmarks/blind_test_stack/go_api for offline checks. A working Docker daemon enables the live Compose experiment. Preload its images and build dependencies before disconnecting. [Live validation instructions](benchmarks/real_vs_sim/README.md) cover that separate experiment.

## Language and migration

Recompile text sources when upgrading. The v0.3 serialized IR includes pricing metadata alongside StepIr plans and workload windows. Recompile older binary IR from source. The parser accepts linear route shorthand as well as ordered call blocks. Define hosts, nodes and directed links before routes. Each call uses the first matching directed link. A caller must already be reachable. Explicit plans cannot contain cycles.

```text
route /order {
  edge -> orders
  orders -> cache
  async orders -> events_queue
  on_miss orders -> db
}
```

The first step visits the entry node. Subsequent calls follow declaration order. An on_miss call uses the last cache result for that caller. On a hit it skips reads and sends any writes. A dead cache forces a miss. Async calls target queues and consume link capacity and queue depth. The originating request does not wait for acknowledgement. A retry can publish another message. The engine supports up to eight service stages per route.

* Comments support #, // and non-nesting /* ... */ blocks. Use quoted image names. Syntax errors use E000. E001–E010 report semantic failures with source locations.
* Durations use us, ms, s, m or h. Sizes use binary B, KB, MB, GB or TB. Bandwidth uses decimal Kbps, Mbps or Gbps. Percentages normalize to integer basis points. Rates range from 1 to 1,000,000 rps per source.
* Without a profile, each service uses 500 µs CPU time, 64 KiB per in-flight request, zero error leakage, 512 B input and 1 KiB output. Default operations are one cache lookup, one DB read and no writes. USL coefficients default to zero.
* [Window example](examples/flash_sale/windows.op) combines constant, ramp, spike and Poisson sources. Windows are half-open and default to the scenario duration. A spike centers its hold interval in the window. Omitted hold uses one third of the window. The square brackets around window and hold are optional.
* `chaos at 20s kill orders count 2 for 15s` removes two replicas. Postgres removes read replicas first, then primaries. Reads use the least busy live replica and fall back to primary lanes. Omitting count disables the whole node. Concurrent kills use the largest requested count. Other faults include delay, loss, partition, leak per admission and cpu_throttle. Omitted duration leaves the fault active.
* Assertions support <, <=, ==, !=, >= and > against p50, p95, p99, error_rate, HOST.oom_kills, HOST.max_ram and NODE.max_repl_lag.

## Kernel assumptions

The engine orders 32-byte aligned events by integer microseconds and sequence. PCG64 uses an explicit seed. The request arena starts small and reuses freed IDs. Its default ceiling is 1,048,576 concurrent client requests. Exceeding the configured limit returns an error. Fixed HDR histograms track latency, and one aggregate record per virtual second is retained. Time-series memory scales with host count and run length. A safety guard limits the horizon to ten million seconds.

Host memory includes active service replicas, in-flight allocations, leaks, modeled cache keys, and 8 MiB per active Postgres instance plus 64 KiB per checked-out connection. E004 reserves service base memory and Redis capacity at compile time. Runtime OOM scoring uses RSS per mille plus service adjustment. A kill invalidates leases and permits lazy restart after one second. Swap uses 4 KiB pages, swappiness and quadratic fault amplification across a modeled 128 MiB working set. The model approximates pressure and does not predict a specific Linux kernel without calibration.

Each database instance has an independent timeline. FIFO waiters retain request IDs and expire at their deadline. A sequence check prevents old timeout events from cancelling recycled IDs. The model approximates Redis eviction with key pressure and routes at request granularity. USL fitting uses Nelder–Mead with a least-squares throughput baseline. Provide CSV or a JSON array with concurrency and rps at three or more distinct levels. Optional fields are p50_us, p99_us, ram_mb and err_rate. Merge fitted usl declarations into a profile to retain endpoint costs.

## Deployable configuration

The emitter reads infrastructure only. [Compose](verification/docker-compose.yml) mounts [Envoy](verification/envoy.yaml) from the same directory. [Kubernetes](verification/kubernetes.yaml) mounts that bootstrap from a ConfigMap. Gateways listen on 8080 and application services on 80. Set max_requests for Envoy's concurrency limit. When omitted, the emitter uses the max_rps value. Concurrency and rate limits have different semantics. Envoy outlier detection uses whole percentages, so a fractional threshold returns an emission error. The simulator's rolling breaker and Envoy's per-host ejection model differ.

Set image to a published application image implementing your routes. The default ghcr.io/syssim-app/<name>:latest is a naming convention. The example image has not been pulled or verified. UPSTREAM_TIMEOUT_MS rounds up to a whole millisecond. Configure application dependencies, persistent volumes, secrets and network controls before production deployment.

Postgres uses distinct primary and replica workloads. The primary initializes replication access on a fresh data directory. Replicas wait for the primary and run pg_basebackup with standby configuration. Use one primary for this streaming replication design. Multiple independent primaries do not provide coordinated multi-writer replication or failover. Set POSTGRES_PASSWORD for Compose. Its fallback is for local tests only. Kubernetes requires a Secret named postgres with a password key for a single cluster. Multiple clusters prefix this name with the normalized node name.

